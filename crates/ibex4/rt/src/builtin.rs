//! The built-in functions, all called the same way: the VM, `this`, the arguments, and the shapes for arrays in
//! the result. A program links only the ones it can name.

use crate::array::{self, place};
use crate::letters;
use crate::lists;
use crate::num;
use crate::fail::{self, Say};
use crate::object;
use crate::ops::{self, to_number, to_str, truthy};
use crate::text::{self, Out, Text};
use crate::vm::*;
use crate::{frozen, json, map, promise, regex, symbol, sys, typed as ta};
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind, shape};

pub type Builtin = fn(Vm, V, &[V], u32) -> Res<V>;

macro_rules! names {
    ($($id:ident $name:literal,)*) => { const NAMES: &[&str] = &[$($name,)*]; };
}
abi::builtins!(names);
pub const COUNT: usize = NAMES.len();

pub fn name(id: u32) -> &'static str {
    NAMES[id as usize]
}
pub fn find(id: u32) -> Builtin {
    match unsafe { *(vm_program().builtins as *const (Option<Builtin>, usize)).add(id as usize) }.0 {
        Some(f) => f,
        None => {
            sys::print(2, b"ibex4: this program uses ");
            sys::print(2, name(id).as_bytes());
            sys::print(2, b" through a name computed at run time, which isn't supported yet\n");
            sys::die("stopped");
        }
    }
}
fn vm_program() -> &'static abi::Program {
    unsafe { &*(&raw const crate::ibex4_program) }
}
/// A method that every value of a class has, as a function object, or undefined.
pub fn member(vm: Vm, class: &str, name: R) -> V {
    match method(vm, class, name) {
        0 => UNDEF,
        MISSING => {
            crate::fail::missing(vm, name);
        }
        id => abi::reference(object_for(vm, id - 1)),
    }
}
/// What a built-in class has under a name, by the whole name in the list.
pub fn part(vm: Vm, class: &str, name: &str) -> Option<R> {
    NAMES.iter().position(|n| n.split_once('.') == Some((class, name))).map(|i| object_for(vm, i as u32))
}
pub fn part_value(vm: Vm, class: &str, name: &str) -> V {
    part(vm, class, name).map_or(UNDEF, abi::reference)
}
/// The function object of a built-in class.
pub fn class_named(vm: Vm, name: &str) -> Option<V> {
    NAMES.iter().position(|n| *n == name).map(|i| abi::reference(object_for(vm, i as u32)))
}
/// Does every value of a class have this, whether or not it works yet?
pub fn knows(vm: Vm, class: &str, name: R) -> bool {
    method(vm, class, name) != 0
}
/// The language has it, but not this runtime.
const MISSING: u32 = u32::MAX;
/// Is this a name that no built-in object has? It can be any string in one piece.
#[inline(always)]
pub fn ordinary(vm: Vm, name: R) -> bool {
    match vm.w(name + abi::STR_HOME) {
        h if h & (abi::IS_ATOM | abi::ASKED) == abi::IS_ATOM | abi::ASKED => h & abi::ORDINARY != 0,
        _ => unasked(vm, name),
    }
}
#[inline(never)]
fn unasked(vm: Vm, name: R) -> bool {
    text::is_ordinary(vm, name, || {
        let methods = NAMES.iter().filter_map(|n| n.split_once('#')).map(|n| n.1);
        methods.chain(abi::OWN.iter().flat_map(|s| s.1.split(' ')).filter(|n| !abi::VALUES.contains(n))).chain(abi::ABOUT_BYTES)
    })
}
pub fn number_of(name: &str) -> u32 {
    NAMES.iter().position(|x| *x == name).unwrap() as u32
}
/// One more than the number of a class's method, 0 without one, or `MISSING`.
fn method(vm: Vm, class: &str, name: R) -> u32 {
    if name == vm.s().names.iterator {
        let n = match class {
            "Array" | "Typed" => "Array#values",
            "Map" => "Map#entries",
            "Set" => "Set#values",
            "Iterator" => "%itself",
            "String" => "%points",
            _ => return 0,
        };
        return number_of(n) + 1;
    }
    if name == vm.s().names.async_iterator && class == "AsyncGenerator" {
        return number_of("%asyncItself") + 1;
    }
    // Nearly every name that isn't found on an object isn't one of ours either.
    if ordinary(vm, name) {
        return 0;
    }
    let [a, b, ..] = *class.as_bytes() else { unreachable!() };
    let key = crate::table::Pairs::key(u32::MAX - 2 - ((class.len() as u32 * 32 + (a & 31) as u32) * 32 + (b & 31) as u32), name);
    if let Some(id) = vm.s().steps.get(key) {
        return id;
    }
    let t = text::text(vm, name);
    let is = |n: &'static str| t.same(Text::One(n.as_bytes())) || class == "Set" && n == "values" && t.same(Text::One(b"keys"));
    let of = |class: &str| NAMES.iter().position(|n| n.strip_prefix(class).and_then(|n| n.strip_prefix('#')).is_some_and(is));
    let list = || if class == "Typed" && !abi::NOT_TYPED.into_iter().any(is) { of("Array") } else { None };
    let missing = || abi::has_method(class, is);
    let id = match of(class).or_else(list).or_else(|| of("Object")) {
        Some(i) => i as u32 + 1,
        None if missing() => MISSING,
        None => 0,
    };
    vm.s().steps.set(key, id);
    id
}
/// What a built-in class has under a name, such as `from` in `Array.from`.
pub fn of_class(vm: Vm, f: R, name: R) -> Option<V> {
    let (class, t) = (self::name(vm.w(f + 8)), text::text(vm, name));
    let is = |n: &'static str| t.same(Text::One(n.as_bytes()));
    if let Some(k) = abi::TYPED_NAMES.iter().position(|n| *n == class) {
        if is("BYTES_PER_ELEMENT") {
            return Some(abi::int(abi::TYPED_SIZES[k] as i32));
        }
    }
    if is("prototype") {
        return part(vm, class, "prototype").map(abi::reference);
    }
    if let Some(c) = abi::CONSTANTS.iter().find(|c| c.0.split_once('.').is_some_and(|(c, n)| c == class && is(n))) {
        return Some(num(c.1));
    }
    if abi::STATICS.iter().any(|(c, list)| *c == class && list.split(' ').any(is)) {
        crate::fail::missing(vm, name);
    }
    let (of, dot) = if abi::TYPED_NAMES.contains(&class) { ("TypedArray", '#') } else { (class, '.') };
    let id = NAMES.iter().position(|n| n.split_once(dot).is_some_and(|(c, n)| c == of && is(n)))?;
    Some(abi::reference(object_for(vm, id as u32)))
}
pub fn object_for(vm: Vm, id: u32) -> R {
    let list = &mut vm.s().builtins;
    if list[id as usize] == 0 {
        // There's only one object for each, and compiled code may already know it.
        let mut r = unsafe { *vm_program().builtins.add(id as usize) }[1] as R;
        if r == 0 {
            r = crate::gc::object(vm, if abi::standard(name(id)).is_some() { shape::STANDARD } else { shape::BUILTIN }, 16);
            vm.set_w(r + 8, id);
            vm.s().gc.fresh.push(r);
        }
        list[id as usize] = r;
    }
    list[id as usize]
}

pub fn arg(a: &[V], i: usize) -> V {
    a.get(i).copied().unwrap_or(UNDEF)
}
pub fn number_arg(vm: Vm, a: &[V], i: usize) -> Res<f64> {
    to_number(vm, arg(a, i))
}
/// An optional position, relative to the end when it's negative.
pub fn position(vm: Vm, a: &[V], i: usize, len: usize, other: usize) -> Res<usize> {
    let v = arg(a, i);
    if v == UNDEF {
        return Ok(other);
    }
    Ok(place(num::integer(to_number(vm, v)?), len as u32) as usize)
}
/// Where `splice` starts, and how many elements it takes out.
pub fn cut(vm: Vm, a: &[V], n: u32) -> Res<(u32, u32)> {
    let at = position(vm, a, 0, n as usize, 0)? as u32;
    let k = match a.len() {
        0 => 0,
        1 => n - at,
        _ => num::integer(number_arg(vm, a, 1)?).clamp(0, (n - at) as i64) as u32,
    };
    Ok((at, k))
}
/// How many elements a search backwards from a position goes through.
fn from_end(at: i64, len: u32) -> u32 {
    if at < 0 { (len as i64 + at + 1).max(0) as u32 } else { (at + 1).min(len as i64) as u32 }
}
pub fn str_arg(vm: Vm, a: &[V], i: usize) -> Res<R> {
    let r = to_str(vm, arg(a, i))?;
    Ok(text::flat(vm, r))
}
fn is_symbol(vm: Vm, v: V) -> bool {
    is_ref(v) && symbol::is(vm, v as R)
}
pub fn string_of(r: R) -> Res<V> {
    Ok(abi::reference(r))
}
fn error_of(vm: Vm, kind: i32, a: &[V]) -> Res<V> {
    let m = object::message(vm, arg(a, 0))?;
    string_of(object::new_error(vm, kind, m))
}
/// The array that a method was called on.
fn array_of(vm: Vm, this: V) -> Res<R> {
    if is_ref(this) && matches!(vm.kind(this as R), Kind::Arr | Kind::Typed) {
        return Ok(this as R);
    }
    if nullish(this) {
        return fail::to_object(vm);
    }
    sys::unsupported("an array method called on something that isn't an array")
}
/// The string that a method was called on.
pub fn this_text(vm: Vm, this: V) -> Res<R> {
    if nullish(this) {
        return fail::nullish(vm, this, None, false);
    }
    let r = to_str(vm, this)?;
    Ok(text::flat(vm, r))
}
pub fn undefined() -> Res<V> {
    Ok(UNDEF)
}

macro_rules! builtins {
    ($(fn $id:ident($vm:ident, $this:ident, $a:ident, $made:ident) $body:block)*) => {
        $(#[unsafe(export_name = concat!("ibex4_b_", stringify!($id)))]
        #[allow(unused_variables)]
        pub fn $id($vm: Vm, $this: V, $a: &[V], $made: u32) -> Res<V> $body)*
    };
}
pub(crate) use builtins;
macro_rules! math {
    ($($id:ident $x:ident $body:expr;)*) => {
        builtins! { $(fn $id(vm, this, a, made) { let $x = number_arg(vm, a, 0)?; Ok(num($body)) })* }
    };
}
pub fn round_to(x: f64, how: u32) -> f64 {
    let r: f64;
    unsafe {
        match how {
            0 => core::arch::asm!("frintm {0:d}, {1:d}", out(vreg) r, in(vreg) x, options(pure, nomem, nostack)),
            1 => core::arch::asm!("frintp {0:d}, {1:d}", out(vreg) r, in(vreg) x, options(pure, nomem, nostack)),
            _ => core::arch::asm!("fsqrt {0:d}, {1:d}", out(vreg) r, in(vreg) x, options(pure, nomem, nostack)),
        }
    }
    r
}
fn round(x: f64) -> f64 {
    let c = round_to(x, 1);
    round_to(if c - 0.5 > x { c - 1.0 } else { c }, 1)
}
pub fn power(x: f64, y: f64) -> f64 {
    // C says that one to any power is one, and JavaScript says it isn't when the power is NaN or infinite.
    if y.is_nan() || (x == 1.0 || x == -1.0) && y.is_infinite() {
        return f64::NAN;
    }
    // Exact ones, and cubes in twice the precision, as compiled code computes them.
    let n = y as i32;
    if n as f64 == y && (2..=64).contains(&n) {
        let square = x * x;
        if n == 3 && square > 1e-90 && square < 1e90 {
            return -less(less(square, x, x) * x, square, x);
        }
        let (mut r, mut z, mut k) = (1.0, x, n);
        while k > 0 {
            if k & 1 != 0 {
                r *= z;
            }
            z *= z;
            k >>= 1;
        }
        if n == 2 || num::trunc(x) == x && r.abs() < (1u64 << 53) as f64 {
            return r;
        }
    }
    unsafe { sys::pow(x, y) }
}
/// `x - a * b`, rounded once.
#[inline(always)]
pub fn less(x: f64, a: f64, b: f64) -> f64 {
    let r: f64;
    unsafe { core::arch::asm!("fmsub {0:d}, {1:d}, {2:d}, {3:d}", out(vreg) r, in(vreg) a, in(vreg) b, in(vreg) x, options(pure, nomem, nostack)) };
    r
}
extern "C" fn clz32(x: f64) -> f64 {
    num::int32(x).leading_zeros() as f64
}
extern "C" fn fround(x: f64) -> f64 {
    x as f32 as f64
}
/// In the order of `abi::MATH1`.
pub static MATH1: [unsafe extern "C" fn(f64) -> f64; abi::MATH1.len()] = [
    sys::sin, sys::cos, sys::tan, sys::atan, sys::exp, sys::log, sys::log2, sys::log10, sys::cbrt, sys::acos, sys::acosh, sys::asin, sys::asinh, sys::atanh,
    sys::cosh, sys::expm1, sys::log1p, sys::sinh, sys::tanh, clz32, fround,
];
pub fn sign(x: f64) -> f64 {
    if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { x }
}
math! {
    math_floor x round_to(x, 0);
    math_ceil x round_to(x, 1);
    math_round x round(x);
    math_trunc x num::trunc(x);
    math_abs x x.abs();
    math_sqrt x round_to(x, 2);
    math_sin x unsafe { sys::sin(x) };
    math_cos x unsafe { sys::cos(x) };
    math_tan x unsafe { sys::tan(x) };
    math_atan x unsafe { sys::atan(x) };
    math_exp x unsafe { sys::exp(x) };
    math_log x unsafe { sys::log(x) };
    math_log2 x unsafe { sys::log2(x) };
    math_log10 x unsafe { sys::log10(x) };
    math_cbrt x unsafe { sys::cbrt(x) };
    math_acos x unsafe { sys::acos(x) };
    math_acosh x unsafe { sys::acosh(x) };
    math_asin x unsafe { sys::asin(x) };
    math_asinh x unsafe { sys::asinh(x) };
    math_atanh x unsafe { sys::atanh(x) };
    math_cosh x unsafe { sys::cosh(x) };
    math_expm1 x unsafe { sys::expm1(x) };
    math_log1p x unsafe { sys::log1p(x) };
    math_sinh x unsafe { sys::sinh(x) };
    math_tanh x unsafe { sys::tanh(x) };
    math_sign x sign(x);
    math_clz32 x num::int32(x).leading_zeros() as f64;
    math_fround x x as f32 as f64;
}

fn fold(vm: Vm, a: &[V], start: f64, f: impl Fn(f64, f64) -> f64) -> Res<V> {
    let mut x = start;
    for &v in a {
        let y = to_number(vm, v)?;
        x = if x.is_nan() || y.is_nan() { f64::NAN } else { f(x, y) };
    }
    Ok(num(x))
}
fn random(vm: Vm) -> f64 {
    let r = &mut vm.s().random;
    if *r == [0, 0] {
        unsafe { sys::arc4random_buf(r.as_mut_ptr() as *mut u8, 16) };
    }
    let (mut a, b) = (r[0], r[1]);
    r[0] = b;
    a ^= a << 23;
    a ^= a >> 17 ^ b ^ b >> 26;
    r[1] = a;
    (a.wrapping_add(b) >> 11) as f64 / (1u64 << 53) as f64
}
fn typed(vm: Vm, k: u32, a: &[V]) -> Res<V> {
    ta::from_values(vm, shape::TYPED + k, arg(a, 0), arg(a, 1), arg(a, 2)).map(abi::reference)
}

/// The two parts of an entry.
pub fn pair(vm: Vm, p: V) -> Res<(V, V)> {
    if !is_ref(p) || !object::is_object(vm, p as R) {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Iterator value "), Say::Value(p), Say::Text(" is not an entry object")]);
    }
    if vm.kind(p as R) == Kind::Arr {
        return Ok((array::at(vm, p as R, 0), array::at(vm, p as R, 1)));
    }
    Ok((ops::get_elem(vm, p, abi::int(0))?, ops::get_elem(vm, p, abi::int(1))?))
}
/// Appends an array's elements to another, opening arrays inside it down to a depth.
fn flatten(vm: Vm, out: R, r: R, depth: f64) {
    for i in 0..array::len(vm, r) {
        let x = array::raw(vm, r, i);
        if is_ref(x) && vm.kind(x as R) == Kind::Arr && depth >= 1.0 {
            flatten(vm, out, x as R, depth - 1.0);
        } else if x != EMPTY {
            array::push(vm, out, x);
        }
    }
}
/// The first or last element that a function says yes to. Missing ones count as undefined.
fn search(vm: Vm, this: V, f: V, last: bool) -> Res<Option<(u32, V)>> {
    let r = array_of(vm, this)?;
    fail::need(vm, f, abi::NEED_CALLBACK)?;
    let n = array::len(vm, r);
    for k in 0..n {
        let i = if last { n - 1 - k } else { k };
        let x = array::at(vm, r, i);
        if truthy(vm, crate::call(vm, f, UNDEF, &[x, abi::int(i as i32), this])?) {
            return Ok(Some((i, x)));
        }
    }
    Ok(None)
}
/// How many elements an array has that aren't missing.
fn there(vm: Vm, r: R) -> u32 {
    (0..array::len(vm, r)).filter(|&i| array::raw(vm, r, i) != EMPTY).count() as u32
}
/// Merge sort with a function that compares. Undefined goes last without being compared, and what's missing after it.
fn sort_with(vm: Vm, r: R, f: V) -> Res<()> {
    let n = array::len(vm, r);
    let some = there(vm, r);
    let (mut from, mut to) = (array::new(vm, 0, 0, n), array::new(vm, 0, n, n));
    (0..n).map(|i| array::at(vm, r, i)).filter(|&x| x != UNDEF).for_each(|x| array::push(vm, from, x));
    let m = array::len(vm, from);
    let mut width = 1;
    while width < m {
        for lo in (0..m).step_by(2 * width as usize) {
            let (mid, hi) = ((lo + width).min(m), (lo + 2 * width).min(m));
            let (mut i, mut j) = (lo, mid);
            for k in lo..hi {
                let left = i < mid && (j >= hi || {
                    let c = crate::call(vm, f, UNDEF, &[array::at(vm, from, j), array::at(vm, from, i)])?;
                    !(to_number(vm, c)? < 0.0)
                });
                array::put(vm, to, k, array::at(vm, from, if left { i } else { j }));
                if left { i += 1 } else { j += 1 }
            }
        }
        core::mem::swap(&mut from, &mut to);
        width *= 2;
    }
    put_back(vm, r, m, |i| array::at(vm, from, i), some);
    Ok(())
}
/// The text that a method of strings looks for.
fn not_regex(vm: Vm, a: &[V], name: &'static str) -> Res<R> {
    if is_ref(arg(a, 0)) && vm.kind(arg(a, 0) as R) == Kind::Regex {
        let said = [Say::Text("First argument to String.prototype."), Say::Text(name), Say::Text(" must not be a regular expression")];
        return fail::fail(vm, fail::TYPE, &said);
    }
    str_arg(vm, a, 0)
}
/// `Object.is`.
pub fn is_same(vm: Vm, x: V, y: V) -> bool {
    let zero = |v: V| (!is_ref(v)).then(|| crate::vm::number(v)).filter(|&n| n == 0.0);
    if let (Some(x), Some(y)) = (zero(x), zero(y)) { x.is_sign_negative() == y.is_sign_negative() } else { ops::same_value_zero(vm, x, y) }
}
/// Puts `m` sorted elements back into their array, then undefined for the others that were there. The rest are missing.
fn put_back(vm: Vm, r: R, m: u32, of: impl Fn(u32) -> V, some: u32) {
    (0..array::len(vm, r)).for_each(|i| array::put(vm, r, i, if i < m { of(i) } else if i < some { UNDEF } else { EMPTY }));
}
/// First the same values, each where the original has it, and then copies in the place of objects.
fn clone_props(vm: Vm, v: V, base: usize, copied: impl Fn(R), seen: R) -> Res<()> {
    let mut names = object::key_list(vm, v)?;
    let mut failed = Ok(());
    // A getter can take away others.
    names.retain(|&n| {
        let there = failed.is_ok() && (!object::is_plain(vm, v as R) || object::own(vm, v as R, n).is_some());
        if there {
            object::get(vm, v, n).map(|x| vm.s().temps.push(x)).unwrap_or_else(|e| failed = Err(e));
        }
        there
    });
    failed?;
    let o = object::build(vm, &names, base, object::is_parsed(vm, v as R));
    copied(o);
    for (i, &n) in names.iter().enumerate() {
        let old = vm.s().temps[base + i];
        let x = clone(vm, old, seen)?;
        if x != old {
            object::set(vm, abi::reference(o), n, x, true)?;
        }
    }
    Ok(())
}
/// `next`, `throw` and `return` on an iterator.
fn go_on(vm: Vm, this: V, sent: V, mode: i32) -> Res<V> {
    let it = this as R;
    let kind = if is_ref(this) { vm.kind(it) } else { Kind::Free };
    let (done, x) = match kind {
        Kind::Generator => {
            let done = map::resume(vm, it, sent, mode)?;
            (done, map::kept(vm, it, done))
        }
        Kind::Iter if mode == 0 => {
            let done = map::step(vm, it)?;
            (done, if done { UNDEF } else { map::item(vm, it) })
        }
        _ => return vm.type_error("next method called on incompatible receiver"),
    };
    let o = object::new(vm);
    for (k, x) in [("value", x), ("done", boolean_value(done))] {
        let k = text::new(vm, k);
        let k = text::atom(vm, k);
        object::define(vm, o, k, x, 0);
    }
    string_of(o)
}
/// A copy of a value and everything in it. `seen` is a map from what has been copied to its copy, which is in there
/// before what's inside it is copied, since that can lead back to it.
fn clone(vm: Vm, v: V, seen: R) -> Res<V> {
    if is_symbol(vm, v) {
        sys::unsupported("cloning a symbol");
    }
    if !is_ref(v) || !object::is_object(vm, v as R) {
        return Ok(v);
    }
    if let Some(x) = map::get(vm, seen, v) {
        return Ok(x);
    }
    vm.room()?;
    let r = v as R;
    let copied = |new: R| map::set(vm, seen, v, abi::reference(new));
    match vm.kind(r) {
        Kind::Object => {
            if object::proto(vm, r) != 0 || object::error_kind(vm, r).is_some() {
                sys::unsupported("cloning an object of a class");
            }
            let base = vm.s().temps.len();
            let done = clone_props(vm, v, base, copied, seen);
            vm.s().temps.truncate(base);
            done?;
        }
        Kind::Arr => {
            let a = array::part(vm, r, 0, array::len(vm, r), vm.shape(r));
            copied(a);
            for i in 0..array::len(vm, a) {
                let x = clone(vm, array::raw(vm, a, i), seen)?;
                array::put(vm, a, i, x);
            }
        }
        Kind::Typed => {
            // Others that look at the same buffer look at the same copy.
            let b = clone(vm, abi::reference(ta::buffer(vm, r)), seen)?;
            copied(ta::from_values(vm, vm.shape(r), b, num(ta::offset(vm, r) as f64), num(array::len(vm, r) as f64))?);
        }
        Kind::Buffer => copied(ta::cut(vm, r, 0, array::len(vm, r))),
        Kind::Map | Kind::Set => {
            let set = vm.kind(r) == Kind::Set;
            let m = map::new(vm, set);
            copied(m);
            let (keys, vals) = (map::iterate(vm, v, 1, 0)?, map::iterate(vm, v, 0, 0)?);
            while !map::step(vm, keys)? {
                map::step(vm, vals)?;
                let k = clone(vm, map::item(vm, keys), seen)?;
                let x = if set { UNDEF } else { clone(vm, map::item(vm, vals), seen)? };
                map::set(vm, m, k, x);
            }
        }
        Kind::Regex => copied(crate::regex::construct(vm, &[v])? as R),
        _ => sys::unsupported("cloning a function, a promise or an iterator"),
    }
    Ok(map::get(vm, seen, v).unwrap())
}

builtins! {
    // ----- Math and numbers -----
    fn math_min(vm, this, a, made) { fold(vm, a, f64::INFINITY, |x, y| if x < y || x == y && x.is_sign_negative() { x } else { y }) }
    fn math_max(vm, this, a, made) { fold(vm, a, f64::NEG_INFINITY, |x, y| if x > y || x == y && x.is_sign_positive() { x } else { y }) }
    fn math_imul(vm, this, a, made) { Ok(abi::int(num::int32(number_arg(vm, a, 0)?).wrapping_mul(num::int32(number_arg(vm, a, 1)?)))) }
    fn math_atan2(vm, this, a, made) { Ok(num(unsafe { sys::atan2(number_arg(vm, a, 0)?, number_arg(vm, a, 1)?) })) }
    fn math_pow(vm, this, a, made) { Ok(num(power(number_arg(vm, a, 0)?, number_arg(vm, a, 1)?))) }
    fn math_hypot(vm, this, a, made) {
        let (mut few, mut many) = ([0.0; 8], alloc::vec![0.0; if a.len() > 8 { a.len() } else { 0 }]);
        let all = if a.len() > 8 { &mut many[..] } else { &mut few[..a.len()] };
        for (x, &v) in all.iter_mut().zip(a) {
            *x = to_number(vm, v)?;
        }
        Ok(num(num::hypot(all)))
    }
    fn math_random(vm, this, a, made) { Ok(num(random(vm))) }
    fn number(vm, this, a, made) { Ok(if a.is_empty() { abi::int(0) } else { num(to_number(vm, a[0])?) }) }
    fn boolean(vm, this, a, made) { Ok(boolean_value(truthy(vm, arg(a, 0)))) }
    fn is_nan(vm, this, a, made) { Ok(boolean_value(number_arg(vm, a, 0)?.is_nan())) }
    fn is_finite(vm, this, a, made) { Ok(boolean_value(number_arg(vm, a, 0)?.is_finite())) }
    fn number_is_integer(vm, this, a, made) { Ok(boolean_value(whole(arg(a, 0)))) }
    fn number_is_safe_integer(vm, this, a, made) { Ok(boolean_value(whole(arg(a, 0)) && crate::vm::number(a[0]).abs() < (1u64 << 53) as f64)) }
    fn number_is_nan(vm, this, a, made) { Ok(boolean_value(!is_ref(arg(a, 0)) && crate::vm::number(a[0]).is_nan())) }
    fn number_is_finite(vm, this, a, made) { Ok(boolean_value(!is_ref(arg(a, 0)) && crate::vm::number(a[0]).is_finite())) }
    fn parse_float(vm, this, a, made) {
        Ok(num(letters::parse_float(text::view(vm, str_arg(vm, a, 0)?))))
    }
    fn parse_int(vm, this, a, made) {
        let s = str_arg(vm, a, 0)?;
        let base = num::int32(number_arg(vm, a, 1)?);
        Ok(num(letters::parse_int(text::view(vm, s), base)))
    }
    fn number_to_string(vm, this, a, made) {
        let base = if arg(a, 0) == UNDEF { 10 } else { num::integer(number_arg(vm, a, 0)?) };
        if !(2..=36).contains(&base) {
            return vm.range_error("toString() radix argument must be between 2 and 36");
        }
        string_of(letters::based(vm, to_number(vm, this)?, base as u32))
    }
    fn number_to_fixed(vm, this, a, made) {
        let n = num::integer(number_arg(vm, a, 0)?);
        if !(0..=100).contains(&n) && arg(a, 0) != UNDEF {
            return vm.range_error("toFixed() digits argument must be between 0 and 100");
        }
        string_of(num::fixed(vm, to_number(vm, this)?, n as usize))
    }
    fn number_to_precision(vm, this, a, made) {
        let (x, n) = (to_number(vm, this)?, num::integer(number_arg(vm, a, 0)?));
        if arg(a, 0) == UNDEF || !x.is_finite() {
            return string_of(num::to_text(vm, x));
        }
        if !(1..=100).contains(&n) {
            return vm.range_error("toPrecision() argument must be between 1 and 100");
        }
        string_of(num::precise(vm, x, Some(n as usize), false))
    }
    fn number_to_exponential(vm, this, a, made) {
        let (x, n) = (to_number(vm, this)?, num::integer(number_arg(vm, a, 0)?));
        if !x.is_finite() {
            return string_of(num::to_text(vm, x));
        }
        if !(0..=100).contains(&n) {
            return vm.range_error("toExponential() argument must be between 0 and 100");
        }
        string_of(num::precise(vm, x, (arg(a, 0) != UNDEF).then_some(n as usize + 1), true))
    }

    // ----- objects -----
    fn json_stringify(vm, this, a, made) { json::stringify(vm, arg(a, 0), arg(a, 1), arg(a, 2)) }
    fn json_parse(vm, this, a, made) {
        if crate::callable(vm, arg(a, 1)) { sys::unsupported("`JSON.parse` with a function, called as a value") }
        crate::parse::parse(vm, str_arg(vm, a, 0)?)
    }
    // The class that something was made with. Its prototype knows, whatever the object itself has under that name.
    fn class(vm, this, a, made) { object::get(vm, abi::reference(object::proto(vm, arg(a, 0) as R)), vm.s().names.constructor) }
    fn object_is(vm, this, a, made) { Ok(boolean_value(is_same(vm, arg(a, 0), arg(a, 1)))) }
    fn number_value_of(vm, this, a, made) { if is_ref(this) { sys::unsupported("`valueOf` called on something else") } else { Ok(this) } }
    fn string_value_of(vm, this, a, made) { if ops::is_str(vm, this) { Ok(this) } else { vm.type_error("String.prototype.valueOf requires that 'this' be a String") } }
    fn string_to_string(vm, this, a, made) { if ops::is_str(vm, this) { Ok(this) } else { vm.type_error("String.prototype.toString requires that 'this' be a String") } }
    fn boolean_value_of(vm, this, a, made) { if matches!(this, TRUE | FALSE) { Ok(this) } else { vm.type_error("Boolean.prototype.valueOf requires that 'this' be a Boolean") } }
    fn boolean_to_string(vm, this, a, made) {
        match this {
            TRUE | FALSE => string_of(to_str(vm, this)?),
            _ => vm.type_error("Boolean.prototype.toString requires that 'this' be a Boolean"),
        }
    }
    fn array_to_string(vm, this, a, made) {
        match if is_ref(this) { vm.kind(this as R) } else { Kind::Free } {
            Kind::Arr | Kind::Typed => ops::standard_text(vm, this as R),
            _ => sys::unsupported("`Array.prototype.toString` called on something else"),
        }
    }
    fn error_to_string(vm, this, a, made) {
        if !is_ref(this) || vm.kind(this as R) != Kind::Object || object::error_kind(vm, this as R).is_none() {
            sys::unsupported("`Error.prototype.toString` called on something else");
        }
        ops::standard_text(vm, this as R)
    }
    fn regex_to_string(vm, this, a, made) {
        if !is_ref(this) || vm.kind(this as R) != Kind::Regex {
            sys::unsupported("`RegExp.prototype.toString` called on something else");
        }
        string_of(to_str(vm, this)?)
    }
    fn function_to_string(vm, this, a, made) {
        if !crate::callable(vm, this) {
            return vm.type_error("Function.prototype.toString requires that 'this' be a Function");
        }
        string_of(to_str(vm, this)?)
    }
    fn object_value_of(vm, this, a, made) {
        if is_ref(this) && nullish(this) {
            return fail::to_object(vm);
        }
        Ok(this)
    }
    fn object_to_string(vm, this, a, made) { string_of(ops::class_text(vm, this)?) }
    fn object_has_own(vm, this, a, made) {
        let name = object::key(vm, arg(a, 0))?;
        if !is_ref(this) {
            return Ok(FALSE);
        }
        if nullish(this) {
            return fail::to_object(vm);
        }
        Ok(boolean_value(object::has_own(vm, this as R, name)))
    }
    fn object_has_own_of(vm, this, a, made) { object_has_own(vm, arg(a, 0), a.get(1..).unwrap_or(&[]), made) }
    fn structured_clone(vm, this, a, made) { clone(vm, arg(a, 0), map::new(vm, false)) }
    fn error(vm, this, a, made) { error_of(vm, 0, a) }
    fn type_error(vm, this, a, made) { error_of(vm, 1, a) }
    fn range_error(vm, this, a, made) { error_of(vm, 2, a) }
    fn reference_error(vm, this, a, made) { error_of(vm, 3, a) }
    fn syntax_error(vm, this, a, made) { error_of(vm, 4, a) }
    fn eval_error(vm, this, a, made) { error_of(vm, 5, a) }
    fn uri_error(vm, this, a, made) { error_of(vm, 6, a) }
    fn performance_now(vm, this, a, made) { Ok(num(crate::elapsed(vm))) }
    fn date_now(vm, this, a, made) { Ok(num((unsafe { sys::clock_gettime_nsec_np(0) } / 1_000_000) as f64)) }

    // ----- functions -----
    fn function_call(vm, this, a, made) { crate::call(vm, this, arg(a, 0), a.get(1..).unwrap_or(&[])) }
    fn function_apply(vm, this, a, made) {
        if nullish(arg(a, 1)) {
            return crate::call(vm, this, arg(a, 0), &[]);
        }
        let list = array::items(vm, a[1], 0)?;
        crate::call(vm, this, arg(a, 0), &list.iter().collect::<Vec<V>>())
    }
    fn function_bind(vm, this, a, made) { sys::unsupported("`bind` that isn't called directly") }
    fn proxy(vm, this, a, made) { crate::proxy::new(vm, arg(a, 0), arg(a, 1)) }
    fn target(vm, this, a, made) { crate::proxy::met() }
    fn handler(vm, this, a, made) { crate::proxy::met() }
    fn trap(vm, this, a, made) { crate::proxy::met() }
    fn promise(vm, this, a, made) { sys::unsupported("making a promise") }
    fn promise_resolve(vm, this, a, made) { Ok(promise::of(vm, arg(a, 0))) }
    fn promise_reject(vm, this, a, made) {
        let p = promise::new(vm);
        promise::settle(vm, p, abi::REJECTED, arg(a, 0));
        string_of(p)
    }
    fn promise_all(vm, this, a, made) { sys::unsupported("Promise.all") }
    fn promise_all_settled(vm, this, a, made) { sys::unsupported("Promise.allSettled") }
    fn promise_race(vm, this, a, made) { sys::unsupported("Promise.race") }
    fn promise_with_resolvers(vm, this, a, made) { sys::unsupported("Promise.withResolvers") }
    fn promise_then(vm, this, a, made) { promise::then(vm, this, arg(a, 0), arg(a, 1)) }
    fn promise_catch(vm, this, a, made) { promise::then(vm, this, UNDEF, arg(a, 0)) }
    fn promise_finally(vm, this, a, made) { sys::unsupported("finally") }
    fn string_match_all(vm, this, a, made) { sys::unsupported("matchAll through a variable") }
    fn pending(vm, this, a, made) { string_of(promise::new(vm)) }
    fn fulfill(vm, this, a, made) { promise::decide(vm, arg(a, 0) as R, abi::FULFILLED, arg(a, 1)); Ok(UNDEF) }
    fn reject(vm, this, a, made) { promise::decide(vm, arg(a, 0) as R, abi::REJECTED, arg(a, 1)); Ok(UNDEF) }
    fn settled(vm, this, a, made) { Ok(promise::settled(vm, arg(a, 0))) }
    fn fulfilled(vm, this, a, made) { Ok(boolean_value(promise::outcome(vm, arg(a, 0) as R).0)) }
    fn adopt(vm, this, a, made) { sys::unsupported("waiting for this") }
    fn lock(vm, this, a, made) { Ok(boolean_value(promise::lock(vm, arg(a, 0) as R))) }
    fn finish(vm, this, a, made) { promise::finish_with(vm, arg(a, 0) as R, arg(a, 1)); Ok(UNDEF) }
    fn fail(vm, this, a, made) { promise::settle(vm, arg(a, 0) as R, abi::REJECTED, arg(a, 1)); Ok(UNDEF) }
    fn queue_microtask(vm, this, a, made) { promise::microtask(vm, arg(a, 0)) }
    fn set_timeout(vm, this, a, made) { promise::timer(vm, a, false) }
    fn set_interval(vm, this, a, made) { promise::timer(vm, a, true) }
    fn clear_timeout(vm, this, a, made) { promise::clear(vm, arg(a, 0)); Ok(UNDEF) }
    fn clear_interval(vm, this, a, made) { promise::clear(vm, arg(a, 0)); Ok(UNDEF) }
    fn iterator_next(vm, this, a, made) { go_on(vm, this, arg(a, 0), 0) }
    fn iterator_throw(vm, this, a, made) { go_on(vm, this, arg(a, 0), 1) }
    fn iterator_return(vm, this, a, made) { go_on(vm, this, arg(a, 0), 2) }

    // ----- arrays -----
    fn array(vm, this, a, made) {
        if let [n] = *a {
            if !is_ref(n) {
                let x = array::length(vm, crate::vm::number(n))?;
                let r = array::new(vm, made & 255, x, 0);
                array::fill(vm, r, 0, x, EMPTY);
                return string_of(r);
            }
        }
        string_of(array::of(vm, made & 255, a))
    }
    // `new Array(n).fill(x)`.
    fn filled(vm, this, a, made) {
        if is_ref(a[0]) {
            return string_of(array::of(vm, made & 255, &a[1..]));
        }
        let n = array::length(vm, crate::vm::number(a[0]))?;
        string_of(array::filled(vm, made & 255, n, a[1]))
    }
    fn array_is_array(vm, this, a, made) {
        let x = arg(a, 0);
        Ok(boolean_value(is_ref(x) && (vm.kind(x as R) == Kind::Arr || x == part_value(vm, "Array", "prototype"))))
    }
    fn array_from(vm, this, a, made) { sys::unsupported("Array.from") }
    fn object_create(vm, this, a, made) { crate::proto::create(vm, arg(a, 0)).map(|x| abi::reference(crate::proto::under(vm, x))) }
    fn iterable(vm, this, a, made) { sys::unsupported("going over this") }
    fn points(vm, this, a, made) { sys::unsupported("going over a string this way") }
    fn itself(vm, this, a, made) {
        if !is_ref(this) || !matches!(vm.kind(this as R), Kind::Iter | Kind::Generator) {
            sys::unsupported("`Symbol.iterator` of an iterator, called on something else");
        }
        Ok(this)
    }
    fn iterator(vm, this, a, made) {
        let x = arg(a, 0);
        if is_ref(x) && object::is_plain(vm, x as R) { object::get(vm, x, vm.s().names.iterator) } else { Ok(UNDEF) }
    }
    fn own(vm, this, a, made) {
        let x = arg(a, 0);
        Ok(if is_ref(x) && object::is_plain(vm, x as R) { x } else { UNDEF })
    }
    fn plain(vm, this, a, made) { Ok(if object::listed_by(vm, arg(a, 0)) { UNDEF } else { arg(a, 0) }) }
    fn bare(vm, this, a, made) { Ok(abi::reference(crate::regex::bare(vm))) }
    fn function(vm, this, a, made) { sys::unsupported("making a function from text") }
    fn object(vm, this, a, made) {
        match arg(a, 0) {
            x if !is_ref(x) => sys::unsupported("an object around a number"),
            x if nullish(x) => string_of(object::new(vm)),
            x if object::is_object(vm, x as R) => Ok(x),
            _ => sys::unsupported("an object around a primitive value"),
        }
    }
    fn object_group_by(vm, this, a, made) { sys::unsupported("Object.groupBy") }
    fn map_group_by(vm, this, a, made) { sys::unsupported("Map.groupBy") }
    fn array_of_items(vm, this, a, made) { string_of(array::of(vm, made & 255, a)) }
    fn like(vm, this, a, made) { string_of(ta::new(vm, vm.shape(a[0] as R), crate::vm::number(a[1]) as u32)) }
    fn call(vm, this, a, made) { crate::call(vm, a[0], a[1], &a[2..]) }
    fn apply(vm, this, a, made) { function_apply(vm, a[0], &a[1..], made) }
    fn array_push(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "push", a, a.len() as u32)?;
        a.iter().for_each(|&x| array::push(vm, r, x));
        Ok(abi::int(array::len(vm, r) as i32))
    }
    fn array_pop(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "pop", a, a.len() as u32)?;
        let n = array::len(vm, r);
        if n == 0 {
            return undefined();
        }
        let x = array::at(vm, r, n - 1);
        vm.set_w(r + abi::ARR_LEN, n - 1);
        Ok(x)
    }
    fn array_shift(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "shift", a, a.len() as u32)?;
        let n = array::len(vm, r);
        if n == 0 {
            return undefined();
        }
        let x = array::at(vm, r, 0);
        lists::shift(vm, r);
        Ok(x)
    }
    fn array_unshift(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "unshift", a, a.len() as u32)?;
        lists::splice(vm, r, 0, 0, a.len() as u32);
        a.iter().enumerate().for_each(|(i, &x)| array::put(vm, r, i as u32, x));
        Ok(abi::int(array::len(vm, r) as i32))
    }
    fn array_slice(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r) as usize;
        let (from, to) = (position(vm, a, 0, n, 0)?, position(vm, a, 1, n, n)?);
        string_of(array::part(vm, r, from as u32, to as u32, made & 255))
    }
    fn array_splice(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "splice", a, a.len() as u32)?;
        let n = array::len(vm, r);
        let (at, cut) = cut(vm, a, n)?;
        let gone = array::part(vm, r, at, at + cut, made & 255);
        let new = a.get(2..).unwrap_or(&[]);
        lists::splice(vm, r, at as i32, cut as i32, new.len() as u32);
        new.iter().enumerate().for_each(|(i, &x)| array::put(vm, r, at + i as u32, x));
        string_of(gone)
    }
    fn array_concat(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let out = lists::concat(vm, r, 0, a.len() as u32, made & 255);
        for &x in a {
            if is_ref(x) && vm.kind(x as R) == Kind::Arr {
                lists::add(vm, out, x as R);
            } else {
                array::push(vm, out, x);
            }
        }
        string_of(out)
    }
    fn array_join(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let by = if arg(a, 0) == UNDEF { vm.s().names.comma } else { str_arg(vm, a, 0)? };
        string_of(ops::join(vm, r, by)?)
    }
    fn array_reverse(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "reverse", a, a.len() as u32)?;
        if vm.kind(r) == Kind::Arr {
            lists::reverse(vm, r);
            return Ok(this);
        }
        let n = array::len(vm, r);
        for i in 0..n / 2 {
            let (x, y) = (array::raw(vm, r, i), array::raw(vm, r, n - 1 - i));
            array::put(vm, r, i, y);
            array::put(vm, r, n - 1 - i, x);
        }
        Ok(this)
    }
    fn array_index_of(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r);
        let from = position(vm, a, 1, n as usize, 0)? as u32;
        Ok(abi::int(lists::find(vm, r, arg(a, 0), from as i32, false)))
    }
    fn array_last_index_of(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r);
        let to = if a.len() > 1 { from_end(num::integer(number_arg(vm, a, 1)?), n) } else { n };
        Ok(abi::int(lists::find_last(vm, r, arg(a, 0), to)))
    }
    fn array_includes(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r);
        let from = position(vm, a, 1, n as usize, 0)? as u32;
        Ok(boolean_value(lists::find(vm, r, arg(a, 0), from as i32, true) >= 0))
    }
    fn array_fill(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "fill", a, a.len() as u32)?;
        let n = array::len(vm, r) as usize;
        let x = if vm.kind(r) == Kind::Typed { num(number_arg(vm, a, 0)?) } else { arg(a, 0) };
        let (from, to) = (position(vm, a, 1, n, 0)?, position(vm, a, 2, n, n)?);
        array::fill(vm, r, from as u32, to.min(array::len(vm, r) as usize) as u32, x);
        Ok(this)
    }
    fn array_at(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let i = num::integer(number_arg(vm, a, 0)?);
        let i = if i < 0 { i + array::len(vm, r) as i64 } else { i };
        Ok(if i < 0 || i > u32::MAX as i64 { UNDEF } else { array::at(vm, r, i as u32) })
    }
    fn array_map(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r);
        let out = array::new(vm, made & 255, 0, n);
        each(vm, r, arg(a, 0), arg(a, 1), |i, _, y| {
            if array::len(vm, out) < i {
                array::no_gaps();
            }
            array::push(vm, out, y);
            Ok(true)
        })?;
        if array::len(vm, out) < n {
            array::no_gaps();
        }
        string_of(out)
    }
    fn array_filter(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let out = array::new(vm, made & 255, 0, 0);
        each(vm, r, arg(a, 0), arg(a, 1), |_, x, y| { if truthy(vm, y) { array::push(vm, out, x) } Ok(true) })?;
        string_of(out)
    }
    fn array_reduce(vm, this, a, made) {
        let r = array_of(vm, this)?;
        fail::need(vm, arg(a, 0), abi::NEED_CALLBACK)?;
        let mut i = 0;
        let mut acc = arg(a, 1);
        let n = array::len(vm, r);
        let gap = |i| i >= array::len(vm, r) || array::raw(vm, r, i) == EMPTY;
        if a.len() < 2 {
            while i < n && gap(i) {
                i += 1;
            }
            if i >= n {
                return vm.type_error("Reduce of empty array with no initial value");
            }
            acc = array::at(vm, r, i);
            i += 1;
        }
        while i < n {
            if !gap(i) {
                acc = crate::call(vm, arg(a, 0), UNDEF, &[acc, array::at(vm, r, i), abi::int(i as i32), this])?;
            }
            i += 1;
        }
        Ok(acc)
    }
    fn array_for_each(vm, this, a, made) { each(vm, array_of(vm, this)?, arg(a, 0), arg(a, 1), |_, _, _| Ok(true)).map(|_| UNDEF) }
    fn array_some(vm, this, a, made) { Ok(boolean_value(!each(vm, array_of(vm, this)?, arg(a, 0), arg(a, 1), |_, _, y| Ok(!truthy(vm, y)))?)) }
    fn array_every(vm, this, a, made) { Ok(boolean_value(each(vm, array_of(vm, this)?, arg(a, 0), arg(a, 1), |_, _, y| Ok(truthy(vm, y)))?)) }
    fn array_find(vm, this, a, made) { Ok(search(vm, this, arg(a, 0), false)?.map_or(UNDEF, |x| x.1)) }
    fn array_find_index(vm, this, a, made) { Ok(abi::int(search(vm, this, arg(a, 0), false)?.map_or(-1, |x| x.0 as i32))) }
    fn array_flat(vm, this, a, made) {
        let out = array::new(vm, 0, 0, 0);
        let depth = if arg(a, 0) == UNDEF { 1.0 } else { number_arg(vm, a, 0)? };
        flatten(vm, out, array_of(vm, this)?, depth);
        string_of(out)
    }
    fn array_flat_map(vm, this, a, made) {
        let out = array::new(vm, 0, 0, 0);
        each(vm, array_of(vm, this)?, arg(a, 0), arg(a, 1), |_, _, y| {
            if is_ref(y) && vm.kind(y as R) == Kind::Arr { flatten(vm, out, y as R, 0.0) } else { array::push(vm, out, y) }
            Ok(true)
        })?;
        string_of(out)
    }
    fn array_reduce_right(vm, this, a, made) {
        let r = array_of(vm, this)?;
        fail::need(vm, arg(a, 0), abi::NEED_CALLBACK)?;
        let mut i = array::len(vm, r);
        let mut acc = arg(a, 1);
        let gap = |i| i >= array::len(vm, r) || array::raw(vm, r, i) == EMPTY;
        if a.len() < 2 {
            while i > 0 && gap(i - 1) {
                i -= 1;
            }
            if i == 0 {
                return vm.type_error("Reduce of empty array with no initial value");
            }
            i -= 1;
            acc = array::at(vm, r, i);
        }
        while i > 0 {
            i -= 1;
            if !gap(i) {
                acc = crate::call(vm, arg(a, 0), UNDEF, &[acc, array::at(vm, r, i), abi::int(i as i32), this])?;
            }
        }
        Ok(acc)
    }
    fn array_find_last(vm, this, a, made) { Ok(search(vm, this, arg(a, 0), true)?.map_or(UNDEF, |x| x.1)) }
    fn array_find_last_index(vm, this, a, made) { Ok(abi::int(search(vm, this, arg(a, 0), true)?.map_or(-1, |x| x.0 as i32))) }
    fn array_to_reversed(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r);
        let out = array::new(vm, 0, 0, n);
        (0..n).rev().for_each(|i| array::push(vm, out, array::at(vm, r, i)));
        string_of(out)
    }
    fn array_with(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r) as i64;
        let i = num::integer(number_arg(vm, a, 0)?);
        let i = if i < 0 { i + n } else { i };
        if i < 0 || i >= n {
            return fail::fail(vm, fail::RANGE, &[Say::Text("Invalid index : "), Say::Value(arg(a, 0))]);
        }
        let out = array::new(vm, made & 255, 0, n as u32);
        (0..n as u32).for_each(|k| array::push(vm, out, if k as i64 == i { arg(a, 1) } else { array::at(vm, r, k) }));
        string_of(out)
    }
    fn array_to_spliced(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r);
        let (at, cut) = cut(vm, a, n)?;
        let out = array::new(vm, made & 255, 0, n);
        (0..at).for_each(|k| array::push(vm, out, array::at(vm, r, k)));
        a.iter().skip(2).for_each(|&x| array::push(vm, out, x));
        (at + cut..n).for_each(|k| array::push(vm, out, array::at(vm, r, k)));
        string_of(out)
    }
    fn array_to_sorted(vm, this, a, made) {
        fail::need(vm, arg(a, 0), abi::NEED_ORDER)?;
        let r = array_of(vm, this)?;
        let out = array::new(vm, 0, 0, array::len(vm, r));
        (0..array::len(vm, r)).for_each(|i| array::push(vm, out, array::at(vm, r, i)));
        array_sort(vm, abi::reference(out), a, made)
    }
    fn array_sort(vm, this, a, made) {
        fail::need(vm, arg(a, 0), abi::NEED_ORDER)?;
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "sort", a, a.len() as u32)?;
        if arg(a, 0) != UNDEF {
            return sort_with(vm, r, a[0]).map(|()| this);
        }
        if vm.kind(r) == Kind::Typed {
            array::sort_typed(vm, r);
            return Ok(this);
        }
        if array::sort_texts(vm, r) {
            return Ok(this);
        }
        // Undefined goes last, and the rest is ordered as text.
        let some = there(vm, r);
        let mut list: Vec<(R, V)> = Vec::new();
        let base = vm.s().temps.len();
        for i in 0..array::len(vm, r) {
            let x = array::at(vm, r, i);
            if x == UNDEF {
                continue;
            }
            vm.s().temps.push(x);
            let s = to_str(vm, x)?;
            let s = text::flat(vm, s);
            vm.s().temps.push(abi::reference(s));
            list.push((s, x));
        }
        list.sort_by(|x, y| text::compare(vm, x.0, y.0));
        put_back(vm, r, list.len() as u32, |i| list[i as usize].1, some);
        vm.s().temps.truncate(base);
        Ok(this)
    }
    fn array_copy_within(vm, this, a, made) {
        let r = array_of(vm, this)?;
        frozen::guard(vm, r, "copyWithin", a, a.len() as u32)?;
        let n = array::len(vm, r) as usize;
        let (to, from, end) = (position(vm, a, 0, n, 0)?, position(vm, a, 1, n, 0)?, position(vm, a, 2, n, n)?);
        let k = (end.max(from) - from).min(n - to);
        slide(vm, r, from as u32, to as u32, k as u32);
        Ok(this)
    }
    fn array_keys(vm, this, a, made) { string_of(map::iterate(vm, this, 1, 0)?) }
    fn array_values(vm, this, a, made) { string_of(map::iterate(vm, this, 0, 0)?) }
    fn array_entries(vm, this, a, made) { string_of(map::iterate(vm, this, 2 | made & !255, 0)?) }
    fn int8_array(vm, this, a, made) { typed(vm, 0, a) }
    fn uint8_array(vm, this, a, made) { typed(vm, 1, a) }
    fn uint8_clamped_array(vm, this, a, made) { typed(vm, 2, a) }
    fn int16_array(vm, this, a, made) { typed(vm, 3, a) }
    fn uint16_array(vm, this, a, made) { typed(vm, 4, a) }
    fn int32_array(vm, this, a, made) { typed(vm, 5, a) }
    fn uint32_array(vm, this, a, made) { typed(vm, 6, a) }
    fn float32_array(vm, this, a, made) { typed(vm, 7, a) }
    fn float64_array(vm, this, a, made) { typed(vm, 8, a) }
    fn typed_fill(vm, this, a, made) { array_fill(vm, this, a, made) }
    fn typed_set(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let at = num::integer(if a.len() > 1 { number_arg(vm, a, 1)? } else { 0.0 });
        ta::set(vm, r, arg(a, 0), at)?;
        undefined()
    }
    fn typed_subarray(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r) as usize;
        let (from, to) = (position(vm, a, 0, n, 0)?, position(vm, a, 1, n, n)?);
        string_of(ta::sub(vm, r, from as u32, to.max(from) as u32 - from as u32))
    }
    fn array_buffer(vm, this, a, made) { string_of(ta::buffer_of(vm, arg(a, 0), arg(a, 1))?) }
    fn array_buffer_is_view(vm, this, a, made) { Ok(boolean_value(is_ref(arg(a, 0)) && (vm.kind(arg(a, 0) as R) == Kind::Typed || object::native(vm, arg(a, 0) as R) == Some("DataView")))) }
    fn buffer_of(vm, this, a, made) { sys::unsupported("this function here") }
    fn load(vm, this, a, made) { sys::unsupported("this function here") }
    fn store(vm, this, a, made) { sys::unsupported("this function here") }
    fn value(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_parse(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_of(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_with(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_clip(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_local(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_utc(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_part(vm, this, a, made) { sys::unsupported("this function here") }
    fn date_text(vm, this, a, made) { sys::unsupported("this function here") }
    fn array_buffer_slice(vm, this, a, made) {
        if !is_ref(this) || vm.kind(this as R) != Kind::Buffer {
            return fail::not_receiver(vm, this, text::new(vm, "ArrayBuffer.prototype.slice"));
        }
        let n = array::len(vm, this as R) as usize;
        let (from, to) = (position(vm, a, 0, n, 0)?, position(vm, a, 1, n, n)?);
        string_of(ta::cut(vm, this as R, from as u32, to as u32))
    }
    fn typed_slice(vm, this, a, made) {
        let r = array_of(vm, this)?;
        let n = array::len(vm, r) as usize;
        let (from, to) = (position(vm, a, 0, n, 0)?, position(vm, a, 1, n, n)?);
        string_of(ta::part(vm, r, from as u32, to as u32))
    }
    fn typed_map(vm, this, a, made) { string_of(ta::map(vm, array_of(vm, this)?, arg(a, 0), arg(a, 1))?) }
    fn typed_filter(vm, this, a, made) { string_of(ta::filter(vm, array_of(vm, this)?, arg(a, 0), arg(a, 1))?) }
    fn typed_with(vm, this, a, made) { string_of(ta::with(vm, array_of(vm, this)?, arg(a, 0), arg(a, 1))?) }
    fn typed_to_sorted(vm, this, a, made) {
        fail::need(vm, arg(a, 0), abi::NEED_ORDER)?;
        let r = array_of(vm, this)?;
        array_sort(vm, abi::reference(ta::part(vm, r, 0, array::len(vm, r))), a, made)
    }
    fn typed_to_reversed(vm, this, a, made) {
        let r = array_of(vm, this)?;
        array_reverse(vm, abi::reference(ta::part(vm, r, 0, array::len(vm, r))), a, made)
    }
    fn typed_array_from(vm, this, a, made) { sys::unsupported("`from` of a typed array under a name computed at run time") }
    fn typed_array_of(vm, this, a, made) { sys::unsupported("`of` of a typed array under a name computed at run time") }

    // ----- maps and sets -----
    fn map(vm, this, a, made) {
        if is_ref(arg(a, 0)) && vm.kind(a[0] as R) == Kind::Map {
            return string_of(map::twin(vm, a[0] as R));
        }
        let m = map::new(vm, false);
        if !nullish(arg(a, 0)) {
            map::go_over(vm, a[0], |p| pair(vm, p).map(|(k, x)| map::set(vm, m, k, x)))?;
        }
        string_of(m)
    }
    fn set(vm, this, a, made) {
        let from = if is_ref(arg(a, 0)) && vm.kind(a[0] as R) == Kind::Arr { a[0] as R } else { 0 };
        if from != 0 {
            let m = map::for_some(vm, true, array::len(vm, from));
            map::add_all(vm, m, from);
            return string_of(m);
        }
        if is_ref(arg(a, 0)) && vm.kind(a[0] as R) == Kind::Set {
            return string_of(map::twin(vm, a[0] as R));
        }
        let m = map::new(vm, true);
        if !nullish(arg(a, 0)) {
            for x in array::items(vm, a[0], made)?.iter() {
                map::set(vm, m, x, UNDEF);
            }
        }
        string_of(m)
    }
    fn weak_map(vm, this, a, made) {
        let m = string_of(map::new_weak(vm, false))?;
        if !nullish(arg(a, 0)) {
            map::go_over(vm, a[0], |p| pair(vm, p).and_then(|(k, x)| weak_map_set(vm, m, &[k, x], 0).map(drop)))?;
        }
        Ok(m)
    }
    fn weak_set(vm, this, a, made) {
        let m = string_of(map::new_weak(vm, true))?;
        if !nullish(arg(a, 0)) {
            map::go_over(vm, a[0], |x| weak_set_add(vm, m, &[x], 0).map(drop))?;
        }
        Ok(m)
    }
    fn weak_map_get(vm, this, a, made) { under(vm, this, "WeakMap.prototype.get", a) }
    fn weak_map_set(vm, this, a, made) {
        let m = collection(vm, this, "WeakMap.prototype.set")?;
        if !map::holds_weakly(vm, arg(a, 0)) {
            return vm.type_error("Invalid value used as weak map key");
        }
        map::set(vm, m, a[0], arg(a, 1));
        Ok(this)
    }
    fn weak_map_has(vm, this, a, made) { holds(vm, this, "WeakMap.prototype.has", a) }
    fn weak_map_delete(vm, this, a, made) { remove(vm, this, "WeakMap.prototype.delete", a) }
    fn weak_set_add(vm, this, a, made) {
        let m = collection(vm, this, "WeakSet.prototype.add")?;
        if !map::holds_weakly(vm, arg(a, 0)) {
            return vm.type_error("Invalid value used in weak set");
        }
        map::set(vm, m, a[0], UNDEF);
        Ok(this)
    }
    fn weak_set_has(vm, this, a, made) { holds(vm, this, "WeakSet.prototype.has", a) }
    fn weak_set_delete(vm, this, a, made) { remove(vm, this, "WeakSet.prototype.delete", a) }
    fn map_get(vm, this, a, made) { under(vm, this, "Map.prototype.get", a) }
    fn map_set(vm, this, a, made) { map::set(vm, collection(vm, this, "Map.prototype.set")?, arg(a, 0), arg(a, 1)); Ok(this) }
    fn map_has(vm, this, a, made) { holds(vm, this, "Map.prototype.has", a) }
    fn map_delete(vm, this, a, made) { remove(vm, this, "Map.prototype.delete", a) }
    fn map_clear(vm, this, a, made) { map::clear(vm, collection(vm, this, "Map.prototype.clear")?); undefined() }
    fn map_keys(vm, this, a, made) { go_over(vm, this, "Map.prototype.keys", 1) }
    fn map_values(vm, this, a, made) { go_over(vm, this, "Map.prototype.values", 0) }
    fn map_entries(vm, this, a, made) { go_over(vm, this, "Map.prototype.entries", 2 | made & !255) }
    fn map_for_each(vm, this, a, made) { tell_all(vm, this, "Map.prototype.forEach", a) }
    fn set_has(vm, this, a, made) { holds(vm, this, "Set.prototype.has", a) }
    fn set_add(vm, this, a, made) { map::set(vm, collection(vm, this, "Set.prototype.add")?, arg(a, 0), UNDEF); Ok(this) }
    fn set_delete(vm, this, a, made) { remove(vm, this, "Set.prototype.delete", a) }
    fn set_clear(vm, this, a, made) { map::clear(vm, collection(vm, this, "Set.prototype.clear")?); undefined() }
    fn set_values(vm, this, a, made) { go_over(vm, this, "Set.prototype.values", 0) }
    fn set_entries(vm, this, a, made) { go_over(vm, this, "Set.prototype.entries", 2 | made & !255) }
    fn set_for_each(vm, this, a, made) { tell_all(vm, this, "Set.prototype.forEach", a) }

    // ----- strings -----
    fn string(vm, this, a, made) {
        string_of(match a {
            [] => abi::BLANK,
            &[v, ..] if is_symbol(vm, v) => symbol::shown(vm, v as R),
            _ => to_str(vm, a[0])?,
        })
    }
    fn symbol(vm, this, a, made) { symbol::make(vm, arg(a, 0)) }
    fn symbol_for(vm, this, a, made) { symbol::shared(vm, arg(a, 0)) }
    fn symbol_key_for(vm, this, a, made) { symbol::key_for(vm, arg(a, 0)) }
    fn symbol_to_string(vm, this, a, made) {
        if is_symbol(vm, this) { string_of(symbol::shown(vm, this as R)) } else { vm.type_error("Symbol.prototype.toString requires that 'this' be a Symbol") }
    }
    fn symbol_value_of(vm, this, a, made) { if is_symbol(vm, this) { Ok(this) } else { vm.type_error("Symbol.prototype.valueOf requires that 'this' be a Symbol") } }
    fn string_from_char_code(vm, this, a, made) {
        let mut o = Out::new(vm);
        for i in 0..a.len() {
            o.push(num::int32(number_arg(vm, a, i)?) as u16);
        }
        string_of(o.done(vm))
    }
    fn string_char_code_at(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let i = num::integer(number_arg(vm, a, 0)?);
        let t = text::view(vm, s);
        Ok(if i < 0 || i as usize >= t.len() { num(f64::NAN) } else { abi::int(t.at(i as usize) as i32) })
    }
    fn string_code_point_at(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let i = num::integer(number_arg(vm, a, 0)?);
        let t = text::view(vm, s);
        Ok(if i < 0 || i as usize >= t.len() { UNDEF } else { abi::int(t.point(i as usize).0 as i32) })
    }
    fn string_char_at(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let i = num::integer(number_arg(vm, a, 0)?);
        let t = text::view(vm, s);
        string_of(if i < 0 || i as usize >= t.len() { abi::BLANK } else { text::one(vm, t.at(i as usize)) })
    }
    fn string_at(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let t = text::view(vm, s);
        let i = num::integer(number_arg(vm, a, 0)?);
        let i = if i < 0 { i + t.len() as i64 } else { i };
        if i < 0 || i as usize >= t.len() { undefined() } else { string_of(text::one(vm, t.at(i as usize))) }
    }
    fn string_slice(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let n = text::len(vm, s);
        let (from, to) = (position(vm, a, 0, n, 0)?, position(vm, a, 1, n, n)?);
        string_of(text::part(vm, s, from, to))
    }
    fn string_substring(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let n = text::len(vm, s) as i64;
        let from = num::integer(number_arg(vm, a, 0)?).clamp(0, n);
        let to = if arg(a, 1) == UNDEF { n } else { num::integer(number_arg(vm, a, 1)?).clamp(0, n) };
        string_of(text::part(vm, s, from.min(to) as usize, from.max(to) as usize))
    }
    fn string_substr(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let n = text::len(vm, s) as i64;
        let from = num::integer(number_arg(vm, a, 0)?).clamp(-n, n);
        let from = if from < 0 { n + from } else { from };
        let more = if arg(a, 1) == UNDEF { n - from } else { num::integer(number_arg(vm, a, 1)?).clamp(0, n - from) };
        string_of(text::part(vm, s, from as usize, (from + more) as usize))
    }
    fn string_index_of(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let x = str_arg(vm, a, 0)?;
        let from = num::integer(number_arg(vm, a, 1)?).clamp(0, text::len(vm, s) as i64) as usize;
        Ok(abi::int(text::view(vm, s).find(text::view(vm, x), from).map_or(-1, |i| i as i32)))
    }
    fn string_last_index_of(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let x = str_arg(vm, a, 0)?;
        let (t, x) = (text::view(vm, s), text::view(vm, x));
        let from = number_arg(vm, a, 1)?;
        let top = if from.is_nan() { t.len() } else { num::integer(from).clamp(0, t.len() as i64) as usize };
        Ok(abi::int(letters::last(t, x, top)))
    }
    fn string_includes(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let x = not_regex(vm, a, "includes")?;
        let from = num::integer(number_arg(vm, a, 1)?).clamp(0, text::len(vm, s) as i64) as usize;
        Ok(boolean_value(text::view(vm, s).find(text::view(vm, x), from).is_some()))
    }
    fn string_starts_with(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let x = not_regex(vm, a, "startsWith")?;
        let (t, x) = (text::view(vm, s), text::view(vm, x));
        let from = num::integer(number_arg(vm, a, 1)?).clamp(0, t.len() as i64) as usize;
        Ok(boolean_value(from + x.len() <= t.len() && t.part(from, from + x.len()).same(x)))
    }
    fn string_ends_with(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let x = not_regex(vm, a, "endsWith")?;
        let (t, x) = (text::view(vm, s), text::view(vm, x));
        let to = if arg(a, 1) == UNDEF { t.len() } else { num::integer(number_arg(vm, a, 1)?).clamp(0, t.len() as i64) as usize };
        Ok(boolean_value(x.len() <= to && t.part(to - x.len(), to).same(x)))
    }
    fn string_split(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let limit = if arg(a, 1) == UNDEF { u32::MAX } else { num::int32(number_arg(vm, a, 1)?) as u32 };
        let out = array::new(vm, made & 255, 0, 0);
        if let Some(re) = regex::of(vm, arg(a, 0)) {
            regex::split(vm, re, s, limit, out);
            return string_of(out);
        }
        let by = str_arg(vm, a, 0)?;
        if limit == 0 {
            return string_of(out);
        }
        if arg(a, 0) == UNDEF {
            array::push(vm, out, abi::reference(s));
            return string_of(out);
        }
        let (t, x) = (text::view(vm, s), text::view(vm, by));
        if let (Text::One(t), Text::One(&[c])) = (t, x) {
            regex::split_byte(vm, s, t, c, limit, out);
            return string_of(out);
        }
        if x.len() == 0 {
            if let (Text::One(_), u32::MAX) = (t, limit) {
                array::push_chars(vm, out, s);
                return string_of(out);
            }
            for i in 0..t.len().min(limit as usize) {
                let c = text::one(vm, t.at(i));
                array::push(vm, out, abi::reference(c));
            }
            return string_of(out);
        }
        let mut from = 0;
        while array::len(vm, out) < limit {
            let to = t.find(x, from);
            let p = text::part(vm, s, from, to.unwrap_or(t.len()));
            array::push(vm, out, abi::reference(p));
            match to {
                Some(i) => from = i + x.len(),
                None => break,
            }
        }
        string_of(out)
    }
    fn string_repeat(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let n = number_arg(vm, a, 0)?;
        text::repeated(vm, s, n).and_then(string_of)
    }
    fn string_trim(vm, this, a, made) { trimmed(vm, this, true, true) }
    fn string_trim_start(vm, this, a, made) { trimmed(vm, this, true, false) }
    fn string_trim_end(vm, this, a, made) { trimmed(vm, this, false, true) }
    fn string_pad_start(vm, this, a, made) { pad(vm, this, a, true) }
    fn string_pad_end(vm, this, a, made) { pad(vm, this, a, false) }
    fn string_to_upper(vm, this, a, made) { cased(vm, this, true) }
    fn string_to_lower(vm, this, a, made) { cased(vm, this, false) }
    fn string_replace(vm, this, a, made) { regex::replace(vm, this_text(vm, this)?, arg(a, 0), arg(a, 1), false) }
    fn string_replace_all(vm, this, a, made) { regex::replace(vm, this_text(vm, this)?, arg(a, 0), arg(a, 1), true) }
    fn string_concat(vm, this, a, made) {
        let mut s = this_text(vm, this)?;
        for &x in a {
            let x = to_str(vm, x)?;
            s = crate::join::concat(vm, s, x)?;
        }
        string_of(s)
    }
    fn string_match(vm, this, a, made) { regex::matches(vm, this_text(vm, this)?, arg(a, 0), made) }
    fn string_search(vm, this, a, made) { regex::search(vm, this_text(vm, this)?, arg(a, 0)) }
    fn regex(vm, this, a, made) { regex::construct(vm, a) }
    fn regex_test(vm, this, a, made) { regex::test(vm, this, str_arg(vm, a, 0)?) }
    fn regex_exec(vm, this, a, made) { regex::exec(vm, this, str_arg(vm, a, 0)?, made) }
    fn regex_find(vm, this, a, made) { regex::look(vm, arg(a, 0), arg(a, 1), arg(a, 2), arg(a, 3)) }
}
pub fn boolean_value(b: bool) -> V {
    crate::vm::boolean(b)
}
fn whole(v: V) -> bool {
    !is_ref(v) && crate::vm::number(v).is_finite() && num::trunc(crate::vm::number(v)) == crate::vm::number(v)
}
/// What a method of `Map`, `Set`, `WeakMap` or `WeakSet` is called on, which has to be one of those.
fn collection(vm: Vm, this: V, method: &str) -> Res<R> {
    let kind = match method.split('.').next().unwrap() {
        "Map" => Kind::Map,
        "Set" => Kind::Set,
        "WeakMap" => Kind::WeakMap,
        _ => Kind::WeakSet,
    };
    if is_ref(this) && vm.kind(this as R) == kind {
        return Ok(this as R);
    }
    if is_ref(this) && object::native(vm, this as R).is_some_and(abi::is_base) && !object::is_text(vm, this as R) {
        sys::unsupported("calling a method of a built-in class on an object of a class that extends it");
    }
    fail::not_receiver(vm, this, text::new(vm, method))
}
fn under(vm: Vm, this: V, method: &str, a: &[V]) -> Res<V> {
    Ok(map::get(vm, collection(vm, this, method)?, arg(a, 0)).unwrap_or(UNDEF))
}
fn holds(vm: Vm, this: V, method: &str, a: &[V]) -> Res<V> {
    Ok(boolean_value(map::get(vm, collection(vm, this, method)?, arg(a, 0)).is_some()))
}
fn remove(vm: Vm, this: V, method: &str, a: &[V]) -> Res<V> {
    Ok(boolean_value(map::delete(vm, collection(vm, this, method)?, arg(a, 0))))
}
fn go_over(vm: Vm, this: V, method: &str, what: u32) -> Res<V> {
    collection(vm, this, method)?;
    string_of(map::iterate(vm, this, what, 0)?)
}
fn tell_all(vm: Vm, this: V, method: &str, a: &[V]) -> Res<V> {
    collection(vm, this, method)?;
    fail::need(vm, arg(a, 0), abi::NEED_CALLBACK)?;
    let (keys, vals) = (map::iterate(vm, this, 1, 0)?, map::iterate(vm, this, 0, 0)?);
    while !map::step(vm, keys)? {
        map::step(vm, vals)?;
        crate::call(vm, arg(a, 0), arg(a, 1), &[map::item(vm, vals), map::item(vm, keys), this])?;
    }
    undefined()
}
/// Moves elements within an array.
fn slide(vm: Vm, a: R, from: u32, to: u32, n: u32) {
    if from == to {
        return;
    }
    let size = match vm.shape(a) {
        shape::ARR_I32 | shape::ARR_REF => 4,
        s if s >= shape::TYPED => abi::TYPED_SIZES[(s - shape::TYPED) as usize] as u32,
        _ => 8,
    };
    let p = vm.w(a + abi::ARR_STORE);
    // Safe for the collector: nothing is lost, and the storage still holds only what it held.
    unsafe { core::ptr::copy(vm.at(p + from * size), vm.at(p + to * size), (n * size) as usize) };
}
/// Calls a function on each element until it's told to stop. Returns whether it got to the end.
pub fn each(vm: Vm, a: R, f: V, own: V, mut then: impl FnMut(u32, V, V) -> Res<bool>) -> Res<bool> {
    fail::need(vm, f, abi::NEED_CALLBACK)?;
    let n = array::len(vm, a);
    for i in 0..n {
        if i >= array::len(vm, a) || array::raw(vm, a, i) == EMPTY {
            continue;
        }
        let x = array::raw(vm, a, i);
        let y = crate::call(vm, f, own, &[x, abi::int(i as i32), abi::reference(a)])?;
        if !then(i, x, y)? {
            return Ok(false);
        }
    }
    Ok(true)
}
fn trimmed(vm: Vm, this: V, start: bool, end: bool) -> Res<V> {
    let s = this_text(vm, this)?;
    string_of(letters::trimmed(vm, s, start, end))
}
fn pad(vm: Vm, this: V, a: &[V], start: bool) -> Res<V> {
    let s = this_text(vm, this)?;
    let n = number_arg(vm, a, 0)?;
    // What it's filled with isn't looked at if there's nothing to fill.
    let full = !(n >= text::len(vm, s) as f64 + 1.0);
    let by = if full || arg(a, 1) == UNDEF { text::one(vm, 32) } else { str_arg(vm, a, 1)? };
    text::padded(vm, s, by, n, start).and_then(string_of)
}
fn cased(vm: Vm, this: V, up: bool) -> Res<V> {
    let s = this_text(vm, this)?;
    string_of(letters::cased(vm, s, up))
}
