//! Objects and their shapes. A shape lists an object's properties in order. Each one is at its name's home inside
//! the object when the home is free and can hold the value, and otherwise in the object's extra storage. An object
//! with many properties keeps them all in a table instead.
//!
//! @ref LLP 0038#4-values-and-objects — homes, extra storage, and dictionaries for the rest

use crate::dict;
use crate::fail::{self, Say};
use crate::gc;
use crate::map;
use crate::private;
use crate::proto;
use crate::symbol;
use crate::table::Pairs;
use crate::text::{self, Text};
use crate::vm::*;
use alloc::boxed::Box;
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind, MAX_SHAPES, NO_HOME, STR_HOME, Store, sh, shape};

mod adopt;
mod forms;
mod places;
pub use adopt::*;
pub use forms::*;
pub use places::*;

/// Where a property is: in extra storage at this index, or at home. Then its attributes.
pub const EXTRA: u32 = 1 << 31;
pub const READ_ONLY: u32 = 1 << 30;
pub const HIDDEN: u32 = 1 << 29;
pub const FIXED: u32 = 1 << 28;
/// The value is a pair of functions.
pub const ACCESSOR: u32 = 1 << 27;
/// Not the object's own: what an error inherits under this name, kept at home because compiled code reads it there.
pub const LENT: u32 = 1 << 26;
/// Nothing lists a property whose name is a symbol, so all of those are hidden. This one isn't enumerable either, which
/// whoever copies it has to know.
const UNCOPIED: u32 = 1 << 25;
const ATTRS: u32 = READ_ONLY | HIDDEN | FIXED | ACCESSOR | LENT | UNCOPIED;
const INDEX: u32 = 0xFF_FFFF;
/// What the first number of a pair says that isn't a shape: that the other is the hash of a list of names, or a size.
const FORMS: u32 = u32::MAX;
const SIZES: u32 = u32::MAX - 1;
/// Past this many properties, an object uses a table.
const MANY: usize = 64;

#[derive(Clone, Copy)]
pub struct Prop {
    pub name: R,
    pub at: u32,
}
impl Prop {
    pub fn attrs(self) -> u32 {
        self.at & ATTRS
    }
}
#[derive(Default)]
pub struct Shape {
    pub props: Vec<Prop>,
    /// For longer lists, positions by the name's address.
    index: Vec<u8>,
    /// The properties that `Object.keys` lists, in its order, once something has asked.
    listed: Option<Box<[Prop]>>,
    /// Some of its names are symbols.
    pub symbols: bool,
    /// What objects inherit from: zero for `Object.prototype`, and `EMPTY` for nothing.
    pub proto: R,
    /// For a class, its instances' prototype.
    pub made: R,
    /// Slots of extra storage given out.
    extras: u32,
    pub dict: bool,
    /// Made by `JSON.parse`, in a program that checks what it makes its own objects from.
    parsed: bool,
    /// No properties can be added.
    pub closed: bool,
    /// For errors, one more than the position of their built-in class in `abi::ERRORS`.
    pub error: u8,
    /// Made by one of the language's own classes written in JavaScript, one of `abi::NATIVE`, or what those inherit from.
    pub native: u8,
    /// A closure. What it captured is described by `sh::CAPS`, and leaves no room for properties.
    closure: bool,
    /// A function without a `prototype`.
    pub bare: bool,
    /// One that gets its own when something asks for it.
    pub maker: bool,
    /// Do the classes of an error say themselves what its `name` and its `message` are as long as it has none?
    pub named: bool,
    pub told: bool,
    caps: u32,
}

impl Shape {
    /// Without properties, or, if it's of tables, without any that it knows of.
    pub fn empty(dict: bool) -> Shape {
        Shape { dict, ..Default::default() }
    }
    pub fn under(proto: R) -> Shape {
        Shape { proto, ..Default::default() }
    }
    pub fn names(&self) -> impl Iterator<Item = R> {
        self.props.iter().map(|p| p.name)
    }
    /// For errors of the built-in class at this position in `abi::ERRORS`.
    pub fn error(kind: usize) -> Shape {
        Shape { error: kind as u8 + 1, ..Default::default() }
    }
}

// What changed, in the low bits of a name in the table of steps between shapes.
const ADD_HOME: u32 = 0;
const ADD_EXTRA: u32 = 1;
const MOVE: u32 = 2;
const DELETE: u32 = 3;
const SET_ATTRS: u32 = 4;
const CLOSE: u32 = 5;
const DICT: u32 = 6;

/// A name's home: offset, storage, and whether its untyped numbers are integers.
pub fn home(vm: Vm, name: R) -> (u32, Store, bool) {
    let w = vm.w(name + STR_HOME);
    (w & 0xFFFF, Store::from_u8((w >> 16) as u8), w >> 18 & 1 != 0)
}
fn fits(how: (u32, Store, bool), v: V) -> bool {
    match how.1 {
        Store::I32 => !is_ref(v) && int32(v).is_some(),
        Store::F64 => !is_ref(v),
        Store::Ref => is_ref(v),
        Store::Any => !how.2 || is_ref(v) || int32(v).is_some(),
    }
}
/// Reads a slot of memory as a value.
#[inline]
pub fn load(vm: Vm, at: u32, s: Store) -> V {
    match s {
        Store::I32 => abi::int(vm.get(at)),
        Store::Ref => abi::reference(vm.w(at)),
        _ => vm.d(at),
    }
}
/// Writes a value that is known to fit.
#[inline]
pub fn save(vm: Vm, at: u32, s: Store, int: bool, v: V) {
    match s {
        Store::I32 => vm.set_w(at, int32(v).unwrap_or_else(|| crate::sys::die("an integer slot was given something else")) as u32),
        Store::F64 => vm.set(at, number(v)),
        Store::Ref => vm.set_w(at, v as u32),
        Store::Any if is_ref(v) => vm.set_d(at, v),
        Store::Any if int => vm.set_d(at, abi::int(number(v) as i32)),
        Store::Any => vm.set(at, number(v)),
    }
}

pub fn add_shape(vm: Vm, kind: Kind, size: u32, aux: u32, s: Shape) -> u32 {
    let n = vm.s().shapes.len() as u32;
    vm.s().shapes.push(Shape::default());
    set_shape(vm, n, kind, size, aux, s);
    n
}
/// Fills in a shape and the record of it that compiled code reads.
pub fn set_shape(vm: Vm, n: u32, kind: Kind, size: u32, aux: u32, mut s: Shape) {
    let rec = record(n);
    vm.set(rec + sh::KIND, kind as u8);
    vm.set(rec + sh::FLAGS, (kind == Kind::Object && !s.dict && !s.closed && s.error == 0 && s.props.iter().all(|p| p.attrs() == unlisted(vm, p.name) || private::is(vm, p.name))) as u8);
    vm.set(rec + sh::SIZE, size as u16);
    vm.set_w(rec + sh::PROTO, s.proto);
    vm.set_w(rec + sh::AUX, aux);
    vm.set_w(rec + sh::CAPS, s.caps);
    vm.set_w(rec + sh::WHOLE, (kind == Kind::Object && !s.dict && s.error == 0 && s.props.iter().all(|p| p.at & (EXTRA | ACCESSOR) == 0)) as u32);
    vm.set_w(rec + sh::TYPE, crate::ops::type_name(vm, n));
    if s.closure {
        // Not names, but not free either.
        (abi::FN_CAPS..size.min(sh::MAX_SIZE)).step_by(4).for_each(|off| vm.set_w(rec + sh::ROW + off, 1));
    }
    let (mut refs, mut anys) = (0u64, 0u64);
    if !s.dict {
        for p in s.props.iter().filter(|p| p.at & EXTRA == 0) {
            let (off, store, _) = home(vm, p.name);
            // Compiled code reads what it finds here, so an accessor only shows that the place is taken.
            vm.set_w(rec + sh::ROW + off, if p.at & ACCESSOR != 0 { 1 } else { p.name });
            if store.size() == 8 {
                // Not a name, but not free either.
                vm.set_w(rec + sh::ROW + off + 4, 1);
            }
            match store {
                Store::Ref => refs |= 1 << (off / 4),
                Store::Any => anys |= 1 << (off / 4),
                _ => {}
            }
        }
    }
    vm.set_d(rec + sh::REFS, refs);
    vm.set_d(rec + sh::ANYS, anys);
    if s.props.len() > 8 {
        s.index = alloc::vec![0; 256];
        for (i, p) in s.props.iter().enumerate() {
            let mut k = p.name as usize / 8 & 255;
            while s.index[k] != 0 {
                k = (k + 1) & 255;
            }
            s.index[k] = i as u8 + 1;
        }
    }
    s.symbols = s.props.iter().any(|p| symbol::is(vm, p.name));
    vm.s().gc.fresh.extend(s.names().chain([s.proto, s.made]));
    vm.s().shapes[n as usize] = s;
}
/// A shape made for the program by the compiler, with every property at home.
pub fn fixed_shape(vm: Vm, d: &abi::ShapeRec, names: &[R], kind: Kind) {
    let prop = |&how: &R| {
        let name = how & !(abi::NAME_HIDDEN | abi::NAME_LENT);
        let lent = if how & abi::NAME_LENT != 0 { LENT } else { 0 };
        Prop { name, at: kept(vm, name, if how & abi::NAME_HIDDEN != 0 { HIDDEN } else { 0 }) | lent }
    };
    let props = names.iter().map(prop).collect();
    add_shape(vm, kind, d.size, d.aux, Shape { props, proto: d.proto, made: d.made, error: d.error as u8, native: (d.error >> abi::NATIVE_SHIFT) as u8, closure: kind == Kind::Function && d.kind & abi::KIND_CLASS == 0, bare: d.kind & abi::KIND_BARE != 0, maker: d.kind & abi::KIND_MAKER != 0, named: d.kind & abi::KIND_NAMED != 0, told: d.kind & abi::KIND_TOLD != 0, caps: d.caps, ..Default::default() });
    if kind == Kind::Stream {
        let refs = record(vm.s().shapes.len() as u32 - 1) + sh::REFS;
        vm.set_d(refs, vm.d(refs) | 1 << (abi::STREAM_QUEUE / 4));
    }
}
/// The value of the property that a compiled shape lists at this position.
pub fn nth(vm: Vm, r: R, i: usize) -> V {
    let (off, store, _) = home(vm, info(vm, vm.shape(r)).props[i].name);
    load(vm, r + off, store)
}
fn info(vm: Vm, s: u32) -> &'static Shape {
    &vm.s().shapes[s as usize]
}
/// The property that a shape has under a name.
pub fn prop(vm: Vm, s: u32, name: R) -> Option<Prop> {
    let s = info(vm, s);
    position(s, name).map(|i| s.props[i])
}
/// How many slots of extra storage a shape uses.
pub fn extras(vm: Vm, s: u32) -> u32 {
    info(vm, s).extras
}
fn position(s: &Shape, name: R) -> Option<usize> {
    if s.index.is_empty() {
        return s.props.iter().position(|p| p.name == name);
    }
    let mut k = name as usize / 8 & 255;
    while s.index[k] != 0 {
        let i = s.index[k] as usize - 1;
        if s.props[i].name == name {
            return Some(i);
        }
        k = (k + 1) & 255;
    }
    None
}
/// The shape an object gets when one property changes.
fn step(vm: Vm, from: u32, name: R, op: u32, attrs: u32) -> u32 {
    let key = Pairs::key(from | attrs >> 25 << 16, name | op);
    if let Some(n) = vm.s().steps.get(key) {
        return n;
    }
    let old = info(vm, from);
    let mut s = Shape { props: old.props.clone(), proto: old.proto, made: old.made, extras: old.extras, closed: old.closed, error: old.error, native: old.native, closure: old.closure, bare: old.bare, maker: old.maker, named: old.named, told: old.told, caps: old.caps, dict: old.dict, parsed: old.parsed, ..Default::default() };
    let at = position(old, name);
    match op {
        ADD_HOME => s.props.push(Prop { name, at: attrs }),
        ADD_EXTRA => {
            s.props.push(Prop { name, at: EXTRA | attrs | s.extras });
            s.extras += 1;
        }
        MOVE => {
            s.props[at.unwrap()].at = EXTRA | s.props[at.unwrap()].at & ATTRS | s.extras;
            s.extras += 1;
        }
        DELETE => drop(s.props.remove(at.unwrap())),
        SET_ATTRS => s.props[at.unwrap()].at = s.props[at.unwrap()].at & !ATTRS | attrs,
        CLOSE => {
            // Private fields can still be written.
            s.closed = true;
            s.props.iter_mut().filter(|p| p.at & LENT == 0 && !private::is(vm, p.name)).for_each(|p| p.at |= attrs);
        }
        _ => {
            s.dict = true;
            s.props.clear();
        }
    }
    let rec = record(from);
    let n = add_shape(vm, vm.kind_of(from), vm.get::<u16>(rec + sh::SIZE) as u32, vm.w(rec + sh::AUX), s);
    vm.s().steps.set(key, n);
    n
}
pub fn new(vm: Vm) -> R {
    gc::object(vm, shape::PLAIN, 16)
}

/// Where a property's value is.
#[derive(Clone, Copy)]
pub struct Slot {
    /// The object the slot is in, for the write barrier, and the slot itself.
    holder: R,
    at: u32,
    store: Store,
    int: bool,
    pub attrs: u32,
}
impl Slot {
    pub fn get(self, vm: Vm) -> V {
        load(vm, self.at, self.store)
    }
    fn set(self, vm: Vm, v: V) {
        save(vm, self.at, self.store, self.int, v);
        vm.barrier(self.holder);
    }
}
fn slot_of(vm: Vm, r: R, p: Prop) -> Slot {
    if p.at & EXTRA != 0 {
        let x = vm.extra(r);
        return Slot { holder: x, at: x + 16 + 8 * (p.at & INDEX), store: Store::Any, int: false, attrs: p.at & ATTRS };
    }
    let (off, store, int) = home(vm, p.name);
    Slot { holder: r, at: r + off, store, int, attrs: p.at & ATTRS }
}
/// Finds a property that's at home in an object without looking through its shape: the key is a symbol or a string whose
/// name is known, and the name says where to look. Whatever is less usual is left to `lookup`.
#[inline(always)]
fn quick(vm: Vm, r: R, k: V) -> Option<(u32, Store, bool)> {
    if !is_ref(k) || !matches!(vm.shape(k as R), shape::STR1 | shape::STR2 | shape::SYMBOL) {
        return None;
    }
    let mut name = k as R;
    let mut h = vm.w(name + STR_HOME);
    if h & abi::IS_ATOM == 0 {
        if h == 0 {
            return None;
        }
        name = h << 1;
        h = vm.w(name + STR_HOME);
    }
    let off = h & 0xFFFF;
    (off < sh::MAX_SIZE && vm.w(record(vm.shape(r)) + sh::ROW + off) == name).then(|| (r + off, Store::from_u8((h >> 16) as u8), h >> 18 & 1 != 0))
}
#[inline(always)]
pub fn quick_get(vm: Vm, r: R, k: V) -> Option<V> {
    quick(vm, r, k).map(|(at, store, _)| load(vm, at, store))
}
#[inline(always)]
pub fn quick_set(vm: Vm, r: R, k: V, x: V) -> bool {
    match quick(vm, r, k) {
        Some((at, store, int)) if vm.get::<u8>(record(vm.shape(r)) + sh::FLAGS) == 1 && fits((0, store, int), x) => {
            save(vm, at, store, int, x);
            vm.barrier(r);
            true
        }
        _ => false,
    }
}
/// The value under a string, if that says it all: the object has ordinary properties, all of them at home, and inherits
/// only what every object does.
#[inline]
pub fn plain_get(vm: Vm, r: R, k: V) -> Option<V> {
    let rec = record(vm.shape(r));
    if !is_ref(k) || vm.get::<u8>(rec + sh::FLAGS) != 1 || vm.w(rec + sh::PROTO) != 0 || vm.extra(r) != 0 {
        return None;
    }
    let k = k as R;
    if !matches!(vm.shape(k), shape::STR1 | shape::STR2 | shape::SYMBOL) || !crate::builtin::ordinary(vm, k) {
        return None;
    }
    let name = text::known(vm, k);
    let off = if name == 0 { NO_HOME } else { vm.w(name + STR_HOME) & 0xFFFF };
    if off < sh::MAX_SIZE && vm.w(rec + sh::ROW + off) == name { quick_get(vm, r, abi::reference(name)) } else { Some(UNDEF) }
}
/// Has it surely a property of its own under this name, rather than one that's lent to it?
#[inline(always)]
pub fn quick_own(vm: Vm, r: R, k: V) -> bool {
    quick(vm, r, k).is_some() && vm.get::<u8>(record(vm.shape(r)) + sh::FLAGS) == 1
}
/// The object's own property with this name, which must be an atom.
#[inline]
pub fn own(vm: Vm, r: R, name: R) -> Option<Slot> {
    held(vm, r, name).filter(|s| s.attrs & LENT == 0)
}
/// The same, or what is lent to it.
#[inline]
pub fn held(vm: Vm, r: R, name: R) -> Option<Slot> {
    let s = info(vm, vm.shape(r));
    if s.dict {
        let t = vm.extra(r);
        let (e, attrs) = if dict::is(vm, r) {
            (Some(dict::find(vm, r, dict::key_of(vm, name))).filter(|&e| e != 0)?, unlisted(vm, name))
        } else {
            let e = map::find(vm, t, abi::reference(name))?;
            (e, vm.w(e + map::ATTRS))
        };
        return Some(Slot { holder: t, at: e + map::VALUE, store: Store::Any, int: false, attrs });
    }
    position(s, name).map(|i| slot_of(vm, r, s.props[i]))
}

/// What storing something under a name did to an ordinary object.
#[derive(Clone, Copy, Default)]
pub struct Grown {
    from: u32,
    name: R,
    /// The shape that it got, or still has.
    to: u32,
    /// `EXTRA` and the slot, if the value isn't at its name's home.
    at: u32,
    /// Does assigning do the same as defining? Only if nothing that these objects inherit from objects.
    free: bool,
}
pub const GROWN: usize = 1024;
fn grown(vm: Vm, from: u32, name: R) -> &'static mut Grown {
    &mut vm.s().grown[(from.wrapping_mul(37) ^ name >> 3) as usize % GROWN]
}
/// `r.name = x` for an ordinary object, if that has been done before or changes nothing but the value.
#[inline]
fn quick_put(vm: Vm, r: R, name: R, x: V, define: bool) -> bool {
    quick_set(vm, r, abi::reference(name), x) || again(vm, r, name, x, define)
}
/// The same if it's not at home already.
#[inline]
pub fn again(vm: Vm, r: R, name: R, x: V, define: bool) -> bool {
    let from = vm.shape(r);
    let g = *grown(vm, from, name);
    if g.from != from || g.name != name || !define && !g.free || vm.w(r + abi::H_META) & abi::META_ABOVE != 0 {
        return false;
    }
    if g.at & EXTRA == 0 {
        let how = home(vm, name);
        if !fits(how, x) {
            return false;
        }
        save(vm, r + how.0, how.1, how.2, x);
    } else {
        let (e, i) = (vm.extra(r), g.at & INDEX);
        if e == 0 || i >= vm.w(e + 8) {
            return false;
        }
        vm.set_d(e + 16 + 8 * i, x);
        vm.barrier(e);
    }
    vm.s().step = g;
    vm.set_w(r, g.to);
    vm.barrier(r);
    true
}
/// Remembers that.
fn learn(vm: Vm, from: u32, name: R, to: u32, at: u32, attrs: u32) {
    if attrs == unlisted(vm, name) && name != vm.s().names.proto {
        vm.s().step = Grown { from, name, to, at, free: vm.w(record(from) + sh::PROTO) == 0 };
        if vm.get::<u8>(record(from) + sh::FLAGS) == 1 {
            *grown(vm, from, name) = vm.s().step;
        }
    }
}
/// Do the shape and nothing else say which properties an object has?
pub fn says(vm: Vm, r: R) -> bool {
    let s = info(vm, vm.shape(r));
    vm.kind(r) == Kind::Object && !s.dict && s.error == 0
}
/// Nothing lists a property whose name is a symbol.
fn unlisted(vm: Vm, name: R) -> u32 {
    if symbol::is(vm, name) { HIDDEN } else { 0 }
}
/// What is kept of the attributes that a program gives a property, and the other way around.
fn kept(vm: Vm, name: R, attrs: u32) -> u32 {
    if !symbol::is(vm, name) { attrs } else if attrs & HIDDEN != 0 { attrs | UNCOPIED } else { attrs | HIDDEN }
}
pub fn given_as(vm: Vm, name: R, attrs: u32) -> u32 {
    if symbol::is(vm, name) && attrs & UNCOPIED == 0 { attrs & !HIDDEN } else { attrs & !UNCOPIED }
}
/// Adds a property that the object doesn't have.
pub fn add(vm: Vm, r: R, name: R, v: V, attrs: u32) {
    let attrs = kept(vm, name, attrs);
    if proto::is_above(vm, r) {
        proto::changes(vm, attrs);
    }
    if info(vm, vm.shape(r)).error != 0 && held(vm, r, name).is_some() {
        take(vm, r, name);
    }
    if dict::is(vm, r) {
        if attrs == unlisted(vm, name) {
            return dict::add(vm, r, dict::key_of(vm, name), v);
        }
        attributed(vm, r);
    }
    let n = vm.shape(r);
    let s = info(vm, n);
    if !s.dict && (s.props.len() >= MANY || vm.s().shapes.len() as u32 + 8 > MAX_SHAPES) {
        to_table(vm, r);
    }
    if info(vm, vm.shape(r)).dict {
        vm.s().symbolic |= symbol::is(vm, name);
        let (t, e) = map::insert(vm, vm.extra(r), abi::reference(name));
        vm.set_d(e + map::VALUE, v);
        vm.set_w(e + map::ATTRS, attrs);
        vm.barrier(t);
        if t != vm.extra(r) {
            vm.set_extra(r, t);
        }
        return;
    }
    let how = home(vm, name);
    let rec = record(n);
    // The home of a name that only has a getter or a setter here may be the home of another property too.
    let room = attrs & ACCESSOR == 0 && how.0 != NO_HOME && how.0 + how.1.size() <= vm.get::<u16>(rec + sh::SIZE) as u32 && vm.w(rec + sh::ROW + how.0) == 0 && (how.1.size() == 4 || vm.w(rec + sh::ROW + how.0 + 4) == 0);
    if room && fits(how, v) {
        let to = step(vm, n, name, ADD_HOME, attrs);
        learn(vm, n, name, to, 0, attrs);
        save(vm, r + how.0, how.1, how.2, v);
        vm.set_w(r, to);
        return vm.barrier(r);
    }
    let i = s.extras;
    let to = step(vm, n, name, ADD_EXTRA, attrs);
    learn(vm, n, name, to, EXTRA | i, attrs);
    put_extra(vm, r, i, v);
    vm.set_w(r, to);
}
/// Writes to a slot of extra storage, making it larger if needed.
fn put_extra(vm: Vm, r: R, i: u32, v: V) {
    let x = make_room(vm, r, i + 1);
    vm.set_d(x + 16 + 8 * i, v);
    vm.barrier(x);
}
/// Sees to it that an object has so many slots of extra storage, which it gives.
pub fn make_room(vm: Vm, r: R, need: u32) -> R {
    let x = vm.extra(r);
    let cap = if x == 0 { 0 } else { vm.w(x + 8) };
    if need <= cap {
        return x;
    }
    let n = need.next_power_of_two().max(4);
    if proto::is_above(vm, r) {
        forget(vm);
    }
    let y = gc::object(vm, shape::EXTRA, 16 + 8 * n);
    vm.set_w(y + 8, n);
    (0..cap).for_each(|k| vm.set_d(y + 16 + 8 * k, vm.d(x + 16 + 8 * k)));
    vm.set_extra(r, y);
    y
}
/// Writes to a property the object has, moving it if its home can't hold the value.
pub fn write(vm: Vm, r: R, name: R, s: Slot, v: V) {
    if s.holder == r && !fits((0, s.store, s.int), v) {
        let n = vm.shape(r);
        let i = info(vm, n).extras;
        let to = step(vm, n, name, MOVE, 0);
        put_extra(vm, r, i, v);
        return vm.set_w(r, to);
    }
    s.set(vm, v);
}
/// Has an object that is still empty keep in a table what it's about to get from another one's, or from a long list.
pub fn like(vm: Vm, r: R, from: R) {
    let tables = |r: R| dict::is(vm, r) || info(vm, vm.shape(r)).dict;
    let many = if vm.kind(from) == Kind::Object { tables(from) } else { positions(vm, from) > 16 };
    if many && vm.kind(r) == Kind::Object && !tables(r) && names(vm, r).is_empty() {
        to_table(vm, r);
    }
}
fn to_table(vm: Vm, r: R) {
    let s = info(vm, vm.shape(r));
    vm.s().symbolic |= s.symbols;
    let t = map::new_table(vm, (s.props.len() as u32 + 1).next_power_of_two() * 2);
    for &p in &s.props {
        let v = slot_of(vm, r, p).get(vm);
        let (_, e) = map::insert(vm, t, abi::reference(p.name));
        vm.set_d(e + map::VALUE, v);
        vm.set_w(e + map::ATTRS, p.attrs());
    }
    let n = step(vm, vm.shape(r), 0, DICT, 0);
    if !s.closure {
        let size = gc::size(vm, r);
        unsafe { core::ptr::write_bytes(vm.at(r + 8), 0, size as usize - 8) };
    }
    vm.set_w(r, n);
    vm.set_extra(r, t);
}
/// Gives a dictionary a table that has room for attributes, with atoms for keys.
fn attributed(vm: Vm, r: R) {
    let old = vm.extra(r);
    let t = map::new_table(vm, (vm.w(old + abi::TABLE_LIVE) + 1).next_power_of_two() * 2);
    map::each(vm, old, |e| {
        let name = dict::name(vm, vm.d(e));
        let (_, n) = map::insert(vm, t, abi::reference(name));
        vm.set_d(n + map::VALUE, vm.d(e + map::VALUE));
        vm.set_w(n + map::ATTRS, unlisted(vm, name));
    });
    let n = step(vm, vm.shape(r), 0, DICT, 0);
    vm.set_w(r, n);
    vm.set_extra(r, t);
}
/// Removes a property. An error then shows what it inherits.
pub fn remove(vm: Vm, r: R, name: R) {
    take(vm, r, name);
    lend(vm, r, name);
}
fn take(vm: Vm, r: R, name: R) {
    if proto::is_above(vm, r) {
        forget(vm);
    }
    let s = info(vm, vm.shape(r));
    if dict::is(vm, r) {
        return dict::delete(vm, r, dict::key_of(vm, name));
    }
    if s.dict {
        let t = vm.extra(r);
        // Attributes are where a hash would be.
        return map::find(vm, t, abi::reference(name)).into_iter().for_each(|e| map::erase(vm, t, e));
    }
    if vm.s().shapes.len() as u32 + 8 > MAX_SHAPES {
        to_table(vm, r);
        return take(vm, r, name);
    }
    let n = step(vm, vm.shape(r), name, DELETE, 0);
    let slot = held(vm, r, name).unwrap();
    if matches!(slot.store, Store::Ref | Store::Any) {
        save(vm, slot.at, slot.store, slot.int, NULL);
    }
    vm.set_w(r, n);
}
fn set_attrs(vm: Vm, r: R, name: R, attrs: u32) {
    if proto::is_above(vm, r) {
        proto::changes(vm, attrs);
    }
    if dict::is(vm, r) {
        attributed(vm, r);
    }
    if info(vm, vm.shape(r)).dict {
        if let Some(e) = map::find(vm, vm.extra(r), abi::reference(name)) {
            vm.set_w(e + map::ATTRS, attrs);
        }
        return;
    }
    let n = step(vm, vm.shape(r), name, SET_ATTRS, attrs);
    vm.set_w(r, n);
}
pub fn freeze(vm: Vm, r: R) {
    if !is_plain(vm, r) {
        return;
    }
    proto::show(vm, r);
    if proto::is_above(vm, r) {
        proto::changes(vm, READ_ONLY);
    }
    if dict::is(vm, r) {
        attributed(vm, r);
    }
    if info(vm, vm.shape(r)).dict {
        map::each(vm, vm.extra(r), |e| if !private::is(vm, vm.w(e)) { vm.set_w(e + map::ATTRS, vm.w(e + map::ATTRS) | READ_ONLY | FIXED) });
    }
    let n = step(vm, vm.shape(r), 0, CLOSE, READ_ONLY | FIXED);
    vm.set_w(r, n);
}
/// Does it have a property that can't just be assigned to?
pub fn guards(vm: Vm, r: R) -> bool {
    let odd = |name: R, attrs: u32| attrs & (READ_ONLY | ACCESSOR) != 0 && !private::is(vm, name);
    let s = info(vm, vm.shape(r));
    let mut any = s.props.iter().any(|p| odd(p.name, p.at));
    if s.dict && !dict::is(vm, r) {
        map::each(vm, vm.extra(r), |e| any |= odd(vm.w(e), vm.w(e + map::ATTRS)));
    }
    any
}
/// Can no properties be added?
pub fn is_closed(vm: Vm, r: R) -> bool {
    info(vm, vm.shape(r)).closed
}
/// Is this an object whose properties are all in its shape or its table?
#[inline]
pub fn is_plain(vm: Vm, r: R) -> bool {
    matches!(vm.kind(r), Kind::Object | Kind::Function)
}
pub fn is_object(vm: Vm, r: R) -> bool {
    crate::proxy::is(vm, r) || !matches!(vm.kind(r), Kind::Oddball | Kind::Str1 | Kind::Str2 | Kind::Rope | Kind::Symbol | Kind::BigInt)
}

/// The object that holds what a program added to an array or another built-in object, or 0.
pub fn added(vm: Vm, r: R) -> R {
    if matches!(vm.kind(r), Kind::Arr | Kind::Typed | Kind::Buffer | Kind::Map | Kind::Set | Kind::WeakMap | Kind::WeakSet | Kind::Regex | Kind::Promise | Kind::Builtin) { vm.extra(r) } else { 0 }
}
/// The same, but there is one from now on.
pub fn adding(vm: Vm, r: R) -> R {
    let mut x = vm.extra(r);
    if x == 0 {
        x = new(vm);
        vm.set_extra(r, x);
    }
    x
}
/// The object's own properties, in the order JavaScript lists them: small whole numbers first, by size.
pub fn names(vm: Vm, r: R) -> Vec<Prop> {
    let s = info(vm, vm.shape(r));
    let mut out: Vec<Prop> = Vec::new();
    if dict::is(vm, r) {
        dict::names(vm, r, |name| out.push(Prop { name, at: unlisted(vm, name) }));
    } else if s.dict {
        map::each(vm, vm.extra(r), |e| out.push(Prop { name: vm.w(e), at: vm.w(e + map::ATTRS) }));
    } else {
        out.extend_from_slice(&s.props);
    }
    out.retain(|p| p.at & LENT == 0);
    in_order(vm, vm.shape(r), out)
}
/// The properties that `Object.keys` lists for an object whose shape knows them all.
pub fn listed(vm: Vm, r: R) -> Option<&'static [Prop]> {
    if !is_plain(vm, r) {
        return None;
    }
    let s = &mut vm.s().shapes[vm.shape(r) as usize];
    if s.dict {
        return None;
    }
    if s.listed.is_none() {
        let list = in_order(vm, vm.shape(r), s.props.iter().copied().filter(|p| p.at & (LENT | HIDDEN) == 0).collect());
        s.listed = Some(list.into_boxed_slice());
    }
    // The list stays where it is, whatever happens to the shapes.
    s.listed.as_ref().map(|l| unsafe { core::slice::from_raw_parts(l.as_ptr(), l.len()) })
}
/// The properties named by symbols that a copy gets as well.
pub fn copied(vm: Vm, r: R) -> Vec<Prop> {
    symbols(vm, r).into_iter().filter(|p| p.at & UNCOPIED == 0).collect()
}
/// All of an object's own.
pub fn symbols(vm: Vm, r: R) -> Vec<Prop> {
    let r = if is_plain(vm, r) { r } else { added(vm, r) };
    if r == 0 {
        return Vec::new();
    }
    let s = info(vm, vm.shape(r));
    if !(s.symbols || s.dict && vm.s().symbolic) {
        return Vec::new();
    }
    names(vm, r).into_iter().filter(|p| symbol::is(vm, p.name)).collect()
}
/// What a property on such a list holds. `None` if a function has to say so.
pub fn value_of(vm: Vm, r: R, p: Prop) -> Option<V> {
    (p.at & ACCESSOR == 0).then(|| slot_of(vm, r, p).get(vm))
}
fn in_order(vm: Vm, shape: u32, mut out: Vec<Prop>) -> Vec<Prop> {
    // A function has these from the start, so they stay first when its class defines them as fields.
    let n = &vm.s().names;
    if vm.kind_of(shape) == Kind::Function && out.iter().any(|p| p.name == n.length || p.name == n.name) {
        out.sort_by_key(|p| if p.name == n.length { 0 } else { 2 - (p.name == n.name) as u32 });
    }
    if out.iter().any(|p| index(vm, p.name).is_some()) {
        out.sort_by_key(|p| index(vm, p.name).map_or(u64::MAX, |i| i as u64));
    }
    out
}
/// The number that a name is the usual way of writing, if it can be an array index. A symbol has an address where a string
/// has its length, which is never this short.
pub fn index(vm: Vm, name: R) -> Option<u32> {
    let n = text::len(vm, name);
    if n == 0 || n > 10 {
        return None;
    }
    let text::Text::One(s) = text::text(vm, name) else { return None };
    if s[0] == b'0' && n > 1 || !s.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let x = s.iter().fold(0u64, |x, &c| x * 10 + (c - b'0') as u64);
    (x < u32::MAX as u64).then_some(x as u32)
}

/// What an object inherits from: zero for what every object of its kind does, and `EMPTY` for nothing.
#[inline]
pub fn proto(vm: Vm, r: R) -> R {
    match info(vm, vm.shape(r)).proto {
        abi::INSIDE => proto::inside(vm, r),
        p => p,
    }
}
/// The name of the class with this prototype, or else of what it inherits from.
pub fn class_from(vm: Vm, mut p: R) -> R {
    while p != 0 && p != abi::EMPTY {
        if let Some(c) = vm.s().classes.iter().find(|c| c.at == p && text::len(vm, c.name) > 0) {
            return c.name;
        }
        if let Some(f) = own(vm, p, vm.s().names.constructor).filter(|s| s.attrs & ACCESSOR == 0).map(|s| s.get(vm)).filter(|&f| crate::callable(vm, f)) {
            let name = function_name(vm, f as R) as R;
            if text::len(vm, name) > 0 {
                return name;
            }
        }
        p = proto(vm, p);
    }
    0
}
fn getter(vm: Vm, pair: V, this: V) -> Res<V> {
    let f = vm.d(pair as R + 16);
    if f == UNDEF { Ok(UNDEF) } else { crate::call(vm, f, this, &[]) }
}
/// Finds a property on an object or whatever it inherits from.
pub fn lookup(vm: Vm, r: R, name: R) -> Option<Slot> {
    let mut o = r;
    loop {
        if let Some(s) = held(vm, o, name) {
            return Some(s);
        }
        o = proto(vm, o);
        if o == 0 || o == abi::EMPTY {
            return None;
        }
    }
}
/// Can a loop go through this, or fail because there's nothing?
pub fn listed_by(vm: Vm, v: V) -> bool {
    is_ref(v)
        && match vm.kind(v as R) {
            Kind::Oddball => nullish(v),
            Kind::Str1 | Kind::Str2 | Kind::Rope | Kind::Arr | Kind::Typed | Kind::Map | Kind::Set | Kind::Iter | Kind::Generator => true,
            _ => vm.s().names.iterator != 0 && lookup(vm, v as R, vm.s().names.iterator).is_some_and(|s| s.attrs & ACCESSOR != 0 || !nullish(s.get(vm))),
        }
}
/// The built-in class whose methods such an object has.
fn class_of(vm: Vm, r: R) -> &'static str {
    match vm.kind(r) {
        Kind::Object if error_kind(vm, r).is_some() => "Error",
        Kind::Object => "Object",
        _ => "Function",
    }
}
/// `v.name`, where the name is an atom.
pub fn get(vm: Vm, v: V, name: R) -> Res<V> {
    if !is_ref(v) {
        return Ok(inherited(vm, v, "Number", name));
    }
    let r = v as R;
    let n = &vm.s().names;
    let class = match vm.kind(r) {
        Kind::Object if let Some(x) = quick_get(vm, r, abi::reference(name)) => return Ok(x),
        Kind::Function if tells(vm, r, name) => return Ok(about(vm, r, name)),
        Kind::Function if name == n.prototype => return Ok(if proto::has(vm, r) { proto::read(vm, r) } else { own(vm, r, name).map_or(UNDEF, |s| s.get(vm)) }),
        Kind::Object | Kind::Function => {
            if let Some(s) = lookup(vm, r, name) {
                let x = s.get(vm);
                return if s.attrs & ACCESSOR != 0 { getter(vm, x, v) } else { Ok(x) };
            }
            if proto::rootless(vm, r) {
                return Ok(UNDEF);
            }
            no_characters(vm, r, name);
            class_of(vm, r)
        }
        Kind::Str1 | Kind::Str2 | Kind::Rope => {
            if name == n.length {
                return Ok(abi::int(text::len(vm, r) as i32));
            }
            if let Some(i) = index(vm, name) {
                let t = text::text(vm, r);
                return Ok(if (i as usize) < t.len() { abi::reference(text::one(vm, t.at(i as usize))) } else { UNDEF });
            }
            "String"
        }
        Kind::Arr | Kind::Typed => {
            if name == n.length {
                return Ok(abi::int(vm.get(r + abi::ARR_LEN)));
            }
            if let Some(i) = index(vm, name) {
                return Ok(crate::array::at(vm, r, i));
            }
            if vm.kind(r) == Kind::Typed {
                if let Some(x) = crate::typed::get(vm, r, name) {
                    return Ok(x);
                }
                "Typed"
            } else {
                "Array"
            }
        }
        Kind::Map | Kind::Set => {
            if name == n.size {
                return Ok(abi::int(vm.get(r + abi::MAP_SIZE)));
            }
            if vm.kind(r) == Kind::Map { "Map" } else { "Set" }
        }
        Kind::Oddball if nullish(v) => return fail::nullish(vm, v, Some(abi::reference(name)), false),
        Kind::Regex => match crate::regex::get(vm, r, name) {
            Some(x) => return Ok(x),
            None => "RegExp",
        },
        Kind::Buffer => match crate::typed::get(vm, r, name) {
            Some(x) => return Ok(x),
            None => "ArrayBuffer",
        },
        Kind::Builtin if name == n.name => return Ok(function_name(vm, r)),
        Kind::Builtin if name == n.length => return Ok(abi::int(abi::expects(crate::builtin::name(vm.w(r + 8))))),
        Kind::Builtin if name == n.prototype && !abi::is_class(crate::builtin::name(vm.w(r + 8))) => return Ok(if added(vm, r) == 0 { UNDEF } else { own(vm, added(vm, r), name).map_or(UNDEF, |s| s.get(vm)) }),
        Kind::Builtin => {
            let mine = added(vm, r);
            if !symbol::is(vm, name) && (mine == 0 || own(vm, mine, name).is_none()) {
                if let Some(x) = crate::builtin::of_class(vm, r, name) {
                    return Ok(x);
                }
            }
            "Function"
        }
        Kind::Standard => return Ok(crate::standard::get(vm, r, name)),
        Kind::WeakMap => "WeakMap",
        Kind::WeakSet => "WeakSet",
        Kind::Promise => "Promise",
        Kind::Iter | Kind::Generator => "Iterator",
        Kind::Stream => "AsyncGenerator",
        Kind::Symbol if name == n.description => return Ok(symbol::about(vm, r)),
        Kind::Symbol => "Symbol",
        Kind::Oddball => "Boolean",
        _ => "Object",
    };
    match added(vm, r) {
        0 => {}
        x => {
            if let Some(s) = own(vm, x, name) {
                return Ok(s.get(vm));
            }
        }
    }
    Ok(inherited(vm, v, class, name))
}
/// Which of the language's own classes written in JavaScript made an object.
pub fn native(vm: Vm, r: R) -> Option<&'static str> {
    let n = if vm.kind(r) == Kind::Object { info(vm, vm.shape(r)).native as u32 } else { 0 };
    (n != 0 && n & abi::NATIVE_ABOVE == 0).then(|| abi::NATIVE[n as usize - 1])
}
/// Is this what `new String` makes?
pub fn is_text(vm: Vm, r: R) -> bool {
    vm.kind(r) == Kind::Object && info(vm, vm.shape(r)).native == abi::NATIVE_TEXT
}
/// Stops if the program asks for a character of such an object as its property, or for all its properties if there's no
/// name. Then its length counts too.
#[inline]
pub fn no_characters(vm: Vm, r: R, name: R) {
    if is_text(vm, r) && (name == 0 || index(vm, name).is_some()) {
        crate::sys::unsupported("the characters or the length of an object that `new String` made as its properties")
    }
}
/// Which of them something is, or the objects that it made inherit from.
pub fn native_class(vm: Vm, r: R) -> Option<&'static str> {
    let n = if matches!(vm.kind(r), Kind::Object | Kind::Function) { info(vm, vm.shape(r)).native as u32 } else { 0 };
    (n & abi::NATIVE_ABOVE != 0).then(|| abi::NATIVE[(n & !abi::NATIVE_ABOVE) as usize - 1])
}
/// What an object is about that `native` says something of.
pub fn inner(vm: Vm, r: R) -> V {
    own(vm, r, info(vm, vm.shape(r)).made).unwrap().get(vm)
}
/// What a value has under `Symbol.toStringTag` without any help from the program.
pub fn standard_tag(vm: Vm, v: V) -> Option<R> {
    let mut r = v as R;
    while is_ref(v) && vm.kind(r) == Kind::Object {
        if let Some(name) = native_class(vm, r).filter(|_| abi::has_tag(info(vm, vm.shape(r)).native & !(abi::NATIVE_ABOVE as u8))) {
            return Some(text::new(vm, name));
        }
        r = proto(vm, r);
        if r == 0 || r == EMPTY as R {
            return None;
        }
    }
    let name = match if is_ref(v) { vm.kind(r) } else { Kind::Free } {
        Kind::Map => "Map",
        Kind::Set => "Set",
        Kind::WeakMap => "WeakMap",
        Kind::WeakSet => "WeakSet",
        Kind::Promise => "Promise",
        Kind::Symbol => "Symbol",
        Kind::Buffer => "ArrayBuffer",
        Kind::Standard => crate::standard::tag(vm, r)?,
        Kind::Typed => abi::TYPED_NAMES[(vm.shape(r) - shape::TYPED) as usize],
        Kind::Iter | Kind::Generator | Kind::Stream => map::tag(vm, r),
        Kind::Function if told(vm, r).2 == abi::FN_ASYNC => "AsyncFunction",
        Kind::Function if told(vm, r).2 == abi::FN_GENERATOR => "GeneratorFunction",
        Kind::Function if told(vm, r).2 == abi::FN_STREAM => "AsyncGeneratorFunction",
        _ => return None,
    };
    Some(text::new(vm, name))
}
/// What a value has from the built-in class that it belongs to.
fn inherited(vm: Vm, v: V, class: &str, name: R) -> V {
    if let ("Error", Some(x)) = (class, if class == "Error" { bequest(vm, v as R, name) } else { None }) {
        return x;
    }
    if name == vm.s().names.tag {
        return standard_tag(vm, v).map_or(UNDEF, abi::reference);
    }
    // Only generators can be told to stop, or to throw.
    if class == "Iterator" && vm.kind(v as R) == Kind::Iter && !symbol::is(vm, name) && ["return", "throw"].iter().any(|n| text::text(vm, name).iter().eq(n.encode_utf16())) {
        return UNDEF;
    }
    if name == vm.s().names.constructor {
        let (r, kind) = (v as R, if is_ref(v) { vm.kind(v as R) } else { Kind::Free });
        let class = match kind {
            Kind::Typed => abi::TYPED_NAMES[(vm.shape(r) - shape::TYPED) as usize],
            Kind::Object => error_kind(vm, r).map_or(class, |k| abi::ERRORS[k]),
            Kind::Oddball => "Boolean",
            Kind::Symbol => "Symbol",
            Kind::Function if matches!(told(vm, r).2, abi::FN_ASYNC | abi::FN_GENERATOR | abi::FN_STREAM) => crate::sys::unsupported("the constructor of this kind of function"),
            _ => class,
        };
        if let Some(x) = crate::builtin::class_named(vm, class) {
            return x;
        }
    }
    crate::builtin::member(vm, class, name)
}
/// Did the program put something there under this name?
pub fn given(vm: Vm, v: V, name: R) -> bool {
    if !is_ref(v) || !is_object(vm, v as R) {
        return false;
    }
    let r = v as R;
    if is_plain(vm, r) {
        return lookup(vm, r, name).is_some();
    }
    matches!(vm.kind(r), Kind::Arr | Kind::Typed) && index(vm, name).is_some() || added(vm, r) != 0 && own(vm, added(vm, r), name).is_some()
}
/// Is this the `name` or `length` that every function has, unless its class defines another?
pub fn tells(vm: Vm, f: R, name: R) -> bool {
    let n = &vm.s().names;
    vm.kind(f) == Kind::Function && (name == n.name || name == n.length) && own(vm, f, name).is_none()
}
/// A function's name or 0, how many arguments it expects, and what kind it is.
pub fn told(vm: Vm, f: R) -> (R, u32, u32) {
    let [name, how] = unsafe { *vm.s().p.about.add(vm.w(record(vm.shape(f)) + sh::AUX) as usize) };
    (name, how & 0xFFFF, how >> 16)
}
fn about(vm: Vm, f: R, name: R) -> V {
    if told(vm, f).2 == abi::FN_BOUND {
        crate::sys::unsupported("the name and the `length` of a function that `bind` gave");
    }
    if name == vm.s().names.length { abi::int(told(vm, f).1 as i32) } else { function_name(vm, f) }
}
pub fn function_name(vm: Vm, f: R) -> V {
    if vm.kind(f) == Kind::Builtin {
        let n = match crate::builtin::name(vm.w(f + 8)) {
            "Function.prototype" => "",
            n => n.rsplit(['.', '#']).next().unwrap(),
        };
        let r = text::new(vm, n);
        return abi::reference(text::atom(vm, r));
    }
    match told(vm, f).0 {
        _ if told(vm, f).2 == abi::FN_BOUND => crate::sys::unsupported("the name of a function that `bind` gave"),
        0 => crate::sys::unsupported("the name of a function that gets it from an expression"),
        n => abi::reference(n),
    }
}
/// `v.name = x`, or with `define` a property written in an object literal, which ignores everything inherited.
pub fn set(vm: Vm, v: V, name: R, x: V, define: bool) -> Res<()> {
    if !is_ref(v) {
        return fail::on_primitive(vm, v, name);
    }
    let r = v as R;
    match vm.kind(r) {
        Kind::Object if quick_put(vm, r, name, x, define) => return Ok(()),
        Kind::Object if is_text(vm, r) => no_characters(vm, r, name),
        Kind::Function if !define && tells(vm, r, name) => return fail::fixed(vm, v, name, false),
        Kind::Function if name == vm.s().names.prototype && proto::assign(vm, r, x)? => return Ok(()),
        Kind::Object | Kind::Function => {}
        Kind::Arr | Kind::Typed => {
            if let Some(i) = index(vm, name) {
                return crate::array::set_at(vm, r, i, x);
            }
            if name == vm.s().names.length && vm.kind(r) == Kind::Arr {
                return crate::array::set_len(vm, r, x);
            }
            if name == vm.s().names.length {
                return fail::fixed(vm, v, name, true);
            }
            return set_added(vm, v, name, x);
        }
        Kind::Map | Kind::Set if name == vm.s().names.size => return fail::fixed(vm, v, name, true),
        Kind::Regex if crate::regex::set(vm, r, name, x)? => return Ok(()),
        Kind::Regex | Kind::Map | Kind::Set | Kind::WeakMap | Kind::WeakSet | Kind::Promise | Kind::Builtin | Kind::Buffer => return set_added(vm, v, name, x),
        Kind::Oddball if nullish(v) => return fail::nullish(vm, v, Some(abi::reference(name)), true),
        Kind::Oddball | Kind::Str1 | Kind::Str2 | Kind::Rope | Kind::Symbol => return fail::on_primitive(vm, v, name),
        Kind::Iter | Kind::Generator | Kind::Stream if name == vm.s().names.tag => return fail::fixed(vm, v, name, false),
        Kind::Standard => crate::sys::unsupported("changing what a built-in class has for its instances"),
        _ => crate::sys::unsupported("adding properties to this kind of object"),
    }
    match if define { own(vm, r, name) } else { lookup(vm, r, name) } {
        Some(s) if s.attrs & if define { READ_ONLY } else { READ_ONLY | ACCESSOR } != 0 => {
            if s.attrs & ACCESSOR != 0 {
                let f = vm.d(s.get(vm) as R + 24);
                if f != UNDEF {
                    return crate::call(vm, f, v, &[x]).map(|_| ());
                }
            }
            return fail::fixed(vm, v, name, s.attrs & ACCESSOR != 0);
        }
        _ => {}
    }
    let from = vm.shape(r);
    match own(vm, r, name) {
        Some(s) if define && s.attrs & !unlisted(vm, name) != 0 => self::define(vm, r, name, x, 0),
        Some(s) => {
            write(vm, r, name, s, x);
            if s.holder != r && vm.kind(r) == Kind::Object && !info(vm, from).dict {
                learn(vm, from, name, from, EXTRA | (s.at - s.holder - 16) / 8, s.attrs);
            }
        }
        None if info(vm, vm.shape(r)).closed => return fail::fail(vm, fail::TYPE, &[Say::Text("Cannot add property "), Say::Value(abi::reference(name)), Say::Text(", object is not extensible")]),
        None if name == vm.s().names.proto && !define => crate::sys::unsupported("changing the prototype of an object"),
        None if name == vm.s().names.tag && !define && standard_tag(vm, v).is_some() => return fail::fixed(vm, v, name, false),
        None => add(vm, r, name, x, 0),
    }
    let g = grown(vm, from, name);
    if !define && g.from == from && g.name == name && proto::is_clear(vm, from) {
        g.free = true;
    }
    Ok(())
}
/// A named property of an array or another built-in object.
fn set_added(vm: Vm, v: V, name: R, x: V) -> Res<()> {
    let r = adding(vm, v as R);
    if name == vm.s().names.tag && standard_tag(vm, v).is_some() && own(vm, r, name).is_none() {
        return fail::fixed(vm, v, name, vm.kind(v as R) == Kind::Typed);
    }
    if matches!(vm.kind(v as R), Kind::Typed | Kind::Buffer) && crate::typed::get(vm, v as R, name).is_some() {
        return fail::fixed(vm, v, name, !text::text(vm, name).same(text::Text::One(b"BYTES_PER_ELEMENT")));
    }
    match own(vm, r, name) {
        Some(s) if s.attrs & READ_ONLY != 0 => fail::fixed(vm, v, name, false),
        Some(s) => {
            write(vm, r, name, s, x);
            Ok(())
        }
        None => set(vm, abi::reference(r), name, x, true),
    }
}
/// The same for one place in the program. If all it took was a step from one shape to another, compiled code does that by
/// itself from then on. Whether anything objects depends on the first shape alone, or `proto::is_clear` says no.
pub fn set_here(vm: Vm, v: V, name: R, x: V, define: bool, place: R) -> Res<()> {
    let from = if is_ref(v) { vm.shape(v as R) } else { 0 };
    vm.s().step = Grown::default();
    set(vm, v, name, x, define)?;
    let g = vm.s().step;
    if from != 0 && g.from == from && g.name == name && g.at & EXTRA == 0 && g.to == vm.shape(v as R) && !proto::is_above(vm, v as R) && (define || proto::is_clear(vm, from)) {
        let at = place + 8 * (from % abi::STEPS);
        if vm.w(at) == 0 {
            vm.s().places.push(place);
        }
        vm.set_w(at, from);
        vm.set_w(at + 4, g.to);
    }
    Ok(())
}
/// Defines a property with attributes, replacing any that's there.
pub fn define(vm: Vm, r: R, name: R, v: V, attrs: u32) {
    match own(vm, r, name) {
        Some(s) => {
            write(vm, r, name, s, v);
            let attrs = kept(vm, name, attrs);
            if attrs != s.attrs {
                set_attrs(vm, r, name, attrs);
            }
        }
        None => add(vm, r, name, v, attrs),
    }
}
/// The getter and the setter of a property that has them.
pub fn pair(vm: Vm, x: V) -> (V, V) {
    (vm.d(x as R + 16), vm.d(x as R + 24))
}
/// Adds a getter or a setter. A property that has neither yet gets these attributes.
pub fn define_accessor(vm: Vm, r: R, name: R, f: V, setter: bool, attrs: u32) {
    let pair = match own(vm, r, name) {
        Some(s) if s.attrs & ACCESSOR != 0 => s.get(vm) as R,
        _ => {
            let p = gc::object(vm, shape::EXTRA, 32);
            vm.set_w(p + 8, 2);
            vm.set_d(p + 16, UNDEF);
            vm.set_d(p + 24, UNDEF);
            define(vm, r, name, abi::reference(p), ACCESSOR | attrs);
            p
        }
    };
    vm.set_d(pair + 16 + 8 * setter as u32, f);
    vm.barrier(pair);
}
/// How many positions a list or a text has.
pub fn positions(vm: Vm, r: R) -> u32 {
    match vm.kind(r) {
        Kind::Arr | Kind::Typed => vm.w(r + abi::ARR_LEN),
        Kind::Str1 | Kind::Str2 | Kind::Rope => text::len(vm, r) as u32,
        _ => 0,
    }
}
/// Names of the properties that `Object.keys` lists.
pub fn key_list(vm: Vm, v: V) -> Res<Vec<R>> {
    if !is_ref(v) {
        return Ok(Vec::new());
    }
    let r = v as R;
    if let Some(list) = listed(vm, r) {
        return Ok(list.iter().map(|p| p.name).collect());
    }
    match vm.kind(r) {
        Kind::Object | Kind::Function => return Ok(names(vm, r).iter().filter(|p| p.at & HIDDEN == 0).map(|p| p.name).collect()),
        Kind::Oddball if nullish(v) => return fail::to_object(vm),
        _ => {}
    }
    let mut out = Vec::new();
    for i in 0..positions(vm, r) {
        if vm.kind(r) == Kind::Arr && crate::array::raw(vm, r, i) == EMPTY {
            continue;
        }
        let s = crate::num::to_text(vm, i as f64);
        // Kept alive by the table of atoms.
        out.push(text::atom(vm, s));
    }
    match added(vm, r) {
        0 => {}
        x => out.extend(names(vm, x).iter().filter(|p| p.at & HIDDEN == 0).map(|p| p.name)),
    }
    Ok(out)
}
/// What a program added to a built-in object, for printing.
pub fn added_names(vm: Vm, r: R) -> Vec<Prop> {
    match added(vm, r) {
        0 => Vec::new(),
        x => names(vm, x),
    }
}
/// Does the object itself have this property?
pub fn has_own(vm: Vm, r: R, name: R) -> bool {
    if is_plain(vm, r) {
        no_characters(vm, r, if name == vm.s().names.length { 0 } else { name });
        return own(vm, r, name).is_some() || tells(vm, r, name) || name == vm.s().names.prototype && proto::has(vm, r);
    }
    if let (Kind::Arr | Kind::Typed, Some(i)) = (vm.kind(r), index(vm, name)) {
        return i < vm.w(r + abi::ARR_LEN) && crate::array::raw(vm, r, i) != EMPTY;
    }
    if let (Kind::Str1 | Kind::Str2 | Kind::Rope, Some(i)) = (vm.kind(r), index(vm, name)) {
        return (i as usize) < text::len(vm, r);
    }
    let x = added(vm, r);
    x != 0 && own(vm, x, name).is_some()
        || match vm.kind(r) {
            Kind::Arr | Kind::Str1 | Kind::Str2 | Kind::Rope => name == vm.s().names.length,
            Kind::Regex => name == vm.s().names.last_index,
            Kind::Standard => crate::standard::has_own(vm, r, name),
            Kind::Builtin if crate::builtin::name(vm.w(r + 8)) == "Function.prototype" => crate::standard::lists(vm, abi::own_names("Function"), name),
            Kind::Builtin => name == vm.s().names.name || name == vm.s().names.length || !symbol::is(vm, name) && crate::builtin::of_class(vm, r, name).is_some(),
            _ => false,
        }
}
/// Is this a property that loops over the object visit?
pub fn is_listed(vm: Vm, r: R, name: R) -> bool {
    if index(vm, name).is_some() && positions(vm, r) > 0 {
        return has_own(vm, r, name);
    }
    let x = if is_plain(vm, r) { r } else { added(vm, r) };
    x != 0 && own(vm, x, name).is_some_and(|s| given_as(vm, name, s.attrs) & HIDDEN == 0)
}
/// Deletes a property that something other than its shape or table holds.
pub fn remove_added(vm: Vm, r: R, name: R) {
    let x = added(vm, r);
    if x != 0 && own(vm, x, name).is_some() {
        remove(vm, x, name);
    }
}
pub fn has(vm: Vm, v: V, name: R) -> Res<bool> {
    let r = v as R;
    if is_plain(vm, r) {
        no_characters(vm, r, name);
        let class = class_of(vm, r);
        if name == vm.s().names.prototype && class == "Function" {
            return Ok(has_own(vm, r, name));
        }
        let tagged = || name == vm.s().names.tag && standard_tag(vm, v).is_some();
        return Ok(lookup(vm, r, name).is_some() || has_own(vm, r, name) || bequest(vm, r, name).is_some() || !proto::rootless(vm, r) && (crate::builtin::knows(vm, class, name) || tagged()));
    }
    if has_own(vm, r, name) {
        return Ok(true);
    }
    if let (Kind::Arr | Kind::Typed, Some(_)) = (vm.kind(r), index(vm, name)) {
        return Ok(false);
    }
    Ok(get(vm, v, name)? != UNDEF)
}

/// A property key: an atom for the name a value stands for.
pub fn key(vm: Vm, k: V) -> Res<R> {
    if is_ref(k) && (text::is(vm, k as R) || symbol::is(vm, k as R)) {
        return Ok(text::atom(vm, k as R));
    }
    if let Some(n) = if is_ref(k) { None } else { int32(k) } {
        return Ok(number_name(vm, n));
    }
    let k = crate::ops::primitive(vm, k, true)?;
    let s = if is_ref(k) && symbol::is(vm, k as R) { k as R } else { crate::ops::to_str(vm, k)? };
    Ok(text::atom(vm, s))
}
/// The atom for a whole number.
pub fn number_name(vm: Vm, n: i32) -> R {
    let e = &mut vm.s().numbers[n as usize & 1023];
    if e.0 != n || e.1 == 0 {
        // Names are never thrown away.
        *e = (n, text::atom(vm, crate::num::to_text(vm, n as f64)));
    }
    e.1
}

/// What the program gives an error as its message, as text.
pub fn message(vm: Vm, x: V) -> Res<V> {
    if x == UNDEF { Ok(x) } else { crate::ops::to_str(vm, x).map(abi::reference) }
}
/// A new error, whose class is at this position in `abi::ERRORS`.
pub fn new_error(vm: Vm, kind: i32, message: V) -> R {
    let s = shape::ERROR + kind as u32;
    let e = gc::object(vm, s, vm.get::<u16>(record(s) + sh::SIZE) as u32);
    init_error(vm, e, kind, message);
    e
}
/// The position of an error's class, or of the built-in class that its own one extends.
pub fn error_kind(vm: Vm, r: R) -> Option<usize> {
    (info(vm, vm.shape(r)).error as usize).checked_sub(1)
}
pub fn syntax_error<T>(vm: Vm, message: R) -> Res<T> {
    let e = new_error(vm, 4, abi::reference(message));
    vm.throw(abi::reference(e))
}
fn error_name(vm: Vm, kind: usize) -> R {
    let n = &vm.s().names;
    [n.error, n.type_error, n.range_error, n.reference_error, n.syntax_error, n.eval_error, n.uri_error][kind]
}
/// What an error inherits under a name from its built-in class.
fn bequest(vm: Vm, e: R, name: R) -> Option<V> {
    let n = &vm.s().names;
    match error_kind(vm, e) {
        Some(k) if name == n.name => Some(abi::reference(error_name(vm, k))),
        Some(_) if name == n.message => Some(abi::reference(n.empty)),
        _ => None,
    }
}
/// Gives an error what it inherits under a name, unless its own class has something else there.
fn lend(vm: Vm, e: R, name: R) {
    let (n, s) = (&vm.s().names, info(vm, vm.shape(e)));
    if let Some(x) = bequest(vm, e, name).filter(|_| !(s.named && name == n.name || s.told && name == n.message)) {
        add(vm, e, name, x, HIDDEN | LENT);
    }
}
/// What filling in an error of some shape did, with a message or without one: where its stack, message and name are.
pub struct Filled {
    from: u32,
    given: bool,
    to: u32,
    places: [Place; 3],
}
/// Gives an object what every error has.
pub fn init_error(vm: Vm, e: R, kind: i32, message: V) {
    let n = &vm.s().names;
    let (name, given, from) = (error_name(vm, kind as usize), message != UNDEF, vm.shape(e));
    let m = if given { crate::ops::to_str(vm, message).unwrap_or(n.empty) } else { n.empty };
    let (m, end) = (text::flat(vm, m), Text::One(b"\n    at <native code>"));
    // Its class can have given it another name.
    let given_name = Some(proto(vm, e)).filter(|&p| p != 0 && info(vm, from).named).and_then(|p| lookup(vm, p, n.name)).map(|s| s.get(vm));
    let title = given_name.filter(|&x| crate::ops::is_str(vm, x)).map_or(name, |x| text::flat(vm, x as R));
    let stack = match text::len(vm, m) {
        0 => text::joined(vm, &[text::text(vm, title), end]),
        _ => text::joined(vm, &[text::text(vm, title), Text::One(b": "), text::text(vm, m), end]),
    };
    if let Some(f) = vm.s().errors.iter().find(|f| f.from == from && f.given == given) {
        for (p, x) in f.places.into_iter().zip([stack, m, name]) {
            p.put(vm, e, abi::reference(x));
        }
        return vm.set_w(e, f.to);
    }
    let lent = |k: R| held(vm, e, k).is_none_or(|s| s.attrs & LENT != 0);
    let usual = lent(n.message) && lent(n.name) && held(vm, e, n.stack).is_none();
    define(vm, e, n.stack, abi::reference(stack), HIDDEN);
    if given {
        // Listed only if it will be a field.
        let attrs = held(vm, e, n.message).map_or(HIDDEN, |s| s.attrs & HIDDEN);
        define(vm, e, n.message, abi::reference(m), attrs);
    }
    for (k, x) in [(n.message, n.empty), (n.name, name)] {
        match held(vm, e, k) {
            Some(s) if s.attrs & LENT != 0 => s.set(vm, abi::reference(x)),
            // Its own, or its constructor is about to make it so.
            Some(s) if given || k == n.name || s.attrs & HIDDEN == 0 => {}
            Some(_) => remove(vm, e, k),
            None => lend(vm, e, k),
        }
    }
    // The next one gets the same in one go, if nothing depends on what its class has.
    let (to, all) = (vm.shape(e), [(n.stack, stack), (n.message, m), (n.name, name)]);
    let at = all.map(|(k, x)| prop(vm, to, k).filter(|p| p.at & EXTRA == 0 && slot_of(vm, e, *p).get(vm) == abi::reference(x)));
    if let (true, [Some(a), Some(b), Some(c)]) = (usual && !info(vm, to).dict, at) {
        vm.s().errors.push(Filled { from, given, to, places: [a, b, c].map(|p| Place::of(vm, &p)) });
    }
}
/// Errors have room for their properties at home, where compiled code reads them.
pub fn error_size(vm: Vm) -> u32 {
    let n = &vm.s().names;
    let end = |name: R| {
        let (off, s, _) = home(vm, name);
        if off == NO_HOME { 16 } else { off + s.size() }
    };
    end(n.message).max(end(n.name)).max(end(n.stack)).max(16).next_multiple_of(8)
}
