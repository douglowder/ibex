//! What a compiled program needs while it runs: memory, strings, objects, and the built-in functions. It is
//! linked into every executable, less whatever that program can't reach.
//!
//! @ref LLP 0038#8-built-ins — one static library, and only the parts a program uses
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod array;
mod builtin;
mod console;
mod date;
mod decimal;
mod dict;
mod fail;
mod frozen;
mod gc;
mod grow;
mod join;
mod json;
mod letters;
mod listing;
mod lists;
mod locale;
mod map;
mod num;
mod object;
mod objects;
mod ops;
mod parse;
mod private;
mod promise;
mod proto;
mod proxy;
mod regex;
mod show;
mod standard;
mod stream;
mod symbol;
mod sys;
mod table;
mod text;
mod typed;
mod unwind;
mod uri;
mod vm;

use alloc::boxed::Box;
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind, sh, shape, vm as at};
use fail::Say;
use object::Shape;
use vm::*;

unsafe extern "C" {
    static ibex4_program: abi::Program;
}

/// Room left for the runtime's own frames when compiled code has used up its stack.
const STACK_SPARE: usize = 256 << 10;

fn boot() -> Vm {
    let p: &'static abi::Program = unsafe { &*(&raw const ibex4_program) };
    // More than the cage, so that some 4 GB of it starts at a multiple of 4 GB. An index is at most a gigabyte or so
    // past its base, and must not reach anyone else's memory. Compiled code may load something before it knows whether
    // the reference is any good, and a list's storage has a header in front, so what's just below is readable too.
    let m = sys::reserve(16 << 30);
    let vm = Vm(((m as usize + (1 << 32)) & !((1 << 32) - 1)) as *mut u8);
    debug_assert_eq!(unsafe { *(vm.0.sub(8) as *const u64) }, 0);
    let (top, depth) = unsafe {
        let t = sys::pthread_self();
        (sys::pthread_get_stackaddr_np(t), sys::pthread_get_stacksize_np(t))
    };
    // Arithmetic never makes a NaN that could be taken for a tagged value.
    unsafe { core::arch::asm!("mrs {0}, fpcr", "orr {0}, {0}, #(1 << 25)", "msr fpcr, {0}", out(reg) _) };
    let stress = unsafe {
        let s = sys::getenv(c"IBEX4_STRESS".as_ptr() as *const u8);
        match if s.is_null() { 0 } else { *s } {
            0 => gc::Stress::Off,
            b'2' => gc::Stress::Check,
            _ => gc::Stress::Always,
        }
    };
    vm.install(Box::new(State {
        p,
        gc: gc::Gc::new(top, stress),
        shapes: Vec::new(),
        steps: Default::default(),
        atoms: Default::default(),
        small: [0; 256],
        usual: Default::default(),
        numbers: [(0, 0); 1024],
        whole: [(0, 0); 1024],
        builtins: alloc::vec![0; builtin::COUNT],
        temps: Vec::new(),
        joining: Vec::new(),
        names: Default::default(),
        classes: Vec::new(),
        inside: 0,
        heir: 0,
        guarded: false,
        places: Vec::new(),
        reads: Vec::new(),
        tasks: Default::default(),
        printing: Default::default(),
        parsing: Default::default(),
        regexes: Default::default(),
        scratch: Default::default(),
        naming: Vec::new(),
        forms: Vec::new(),
        copies: Vec::new(),
        grown: [Default::default(); object::GROWN],
        step: Default::default(),
        large: false,
        symbolic: false,
        registry: Vec::new(),
        errors: Vec::new(),
        form: 0,
        start: unsafe { sys::clock_gettime_nsec_np(8) },
        random: [0; 2],
        console: Default::default(),
        zone: Default::default(),
        orders: Default::default(),
        #[cfg(debug_assertions)]
        still: false,
    }));
    vm.set(at::STACK_LIMIT, top - depth + STACK_SPARE);
    vm.set_d(at::EXC, UNDEF);
    for (r, s) in [(abi::NULL, shape::NULL), (abi::UNDEF, shape::UNDEF), (abi::FALSE, shape::FALSE), (abi::TRUE, shape::TRUE), (abi::EMPTY, shape::EMPTY)] {
        vm.set_d(r, s as u64);
    }
    // The storage that all empty arrays share.
    vm.set_d(abi::NO_STORE - abi::ELEM_DATA, shape::ELEM_RAW8 as u64 | (abi::META_OLD as u64) << 32);
    vm.set_d(abi::NO_TABLE, shape::TABLE as u64 | (abi::META_OLD as u64) << 32);
    vm.set_w(abi::NO_TABLE + abi::TABLE_END, abi::TABLE_BUCKETS + 4);

    let fixed: &[(u32, Kind, u32)] = &[
        (shape::NULL, Kind::Oddball, 8), (shape::UNDEF, Kind::Oddball, 8), (shape::FALSE, Kind::Oddball, 8), (shape::TRUE, Kind::Oddball, 8),
        (shape::EMPTY, Kind::Oddball, 8), (shape::HOLE, Kind::Oddball, 8), (shape::HALF, Kind::Oddball, 4), (shape::STR1, Kind::Str1, 0), (shape::STR2, Kind::Str2, 0), (shape::ROPE, Kind::Rope, abi::ROPE_SIZE),
        (shape::SYMBOL, Kind::Symbol, abi::SYM_SIZE), (shape::BIGINT, Kind::BigInt, 16), (shape::ARR_I32, Kind::Arr, 16), (shape::ARR_F64, Kind::Arr, 16),
        (shape::ARR_REF, Kind::Arr, 16), (shape::ARR_ANY, Kind::Arr, 16), (shape::ARR_ANYI, Kind::Arr, 16), (shape::ELEM_RAW4, Kind::Elem, 0),
        (shape::ELEM_RAW8, Kind::Elem, 0), (shape::ELEM_REF, Kind::Elem, 0), (shape::ELEM_ANY, Kind::Elem, 0), (shape::CELL_REF, Kind::Cell, 16),
        (shape::CELL_ANY, Kind::Cell, 16), (shape::CELL_RAW, Kind::Cell, 16), (shape::TABLE, Kind::Table, 0), (shape::MAP, Kind::Map, 16),
        (shape::SET, Kind::Set, 16), (shape::REGEX, Kind::Regex, 32), (shape::ITER, Kind::Iter, abi::ITER_SIZE),
        (shape::PROMISE, Kind::Promise, abi::PROMISE_SIZE), (shape::REACTION, Kind::Reaction, promise::REACTION_SIZE),
        (shape::BUILTIN, Kind::Builtin, 16), (shape::EXTRA, Kind::Extra, 0), (shape::PLAIN, Kind::Object, 16),
        (shape::DICT, Kind::Object, abi::DICT_SIZE), (shape::ELEM_BYTES, Kind::Elem, 0), (shape::BUFFER, Kind::Buffer, abi::TYPED_SIZE),
        (shape::STANDARD, Kind::Standard, 16), (shape::WEAK_MAP, Kind::WeakMap, 16), (shape::WEAK_SET, Kind::WeakSet, 16), (shape::WEAK, Kind::Table, 0),
        (shape::PROXY, Kind::Proxy, 16),
    ];
    let kind = |n: u32| {
        if (shape::TYPED..shape::TYPED_END).contains(&n) {
            return (Kind::Typed, abi::TYPED_SIZE);
        }
        fixed.iter().find(|f| f.0 == n).map_or((Kind::Free, 0), |f| (f.1, f.2))
    };
    for n in 0..shape::FIRST {
        let (k, size) = kind(n);
        object::add_shape(vm, k, size, 0, Shape::empty(n == shape::DICT));
    }
    // Which words of these hold references, and which hold values.
    let words = |s: u32, refs: u64, anys: u64| {
        vm.set_d(record(s) + sh::REFS, refs);
        vm.set_d(record(s) + sh::ANYS, anys);
    };
    words(shape::ROPE, 1 << 4 | 1 << 5, 0);
    words(shape::SYMBOL, 1 << 2, 0);
    words(shape::CELL_REF, 1 << 2, 0);
    words(shape::CELL_ANY, 0, 1 << 2);
    words(shape::MAP, 1 << 3, 0);
    words(shape::SET, 1 << 3, 0);
    words(shape::WEAK_MAP, 1 << 3, 0);
    words(shape::WEAK_SET, 1 << 3, 0);
    words(shape::ITER, 1 << 4, 0);
    words(shape::REGEX, 1 << 2 | 1 << 3, 1 << 4);
    words(shape::PROMISE, 1 << 2, 1 << 4);
    words(shape::PROXY, 1 << 2 | 1 << 3, 0);
    words(shape::REACTION, 1 << 2 | 1 << 3, 1 << 4 | 1 << 6);

    let list = |p: *const u32, n: u32| unsafe { core::slice::from_raw_parts(p, n as usize) };
    unsafe { core::ptr::copy_nonoverlapping(p.image, vm.at(abi::IMAGE), p.image_len as usize) };
    text::start(vm, list(p.homes, p.nhomes));
    list(p.atoms, p.natoms).iter().for_each(|&r| text::adopt(vm, r));
    let mut names = p.names;
    for i in 0..p.nshapes as usize {
        let d = unsafe { &*p.shapes.add(i) };
        // The compiler writes the kind as a number from the same list.
        let k = unsafe { core::mem::transmute::<u8, Kind>(d.kind as u8) };
        object::fixed_shape(vm, d, list(names, d.names), k);
        names = names.wrapping_add(d.names as usize);
    }
    gc::start(vm);
    vm.s().names = text::Names::new(vm);
    (0..vm.s().shapes.len() as u32).for_each(|n| vm.set_w(record(n) + sh::TYPE, ops::type_name(vm, n)));
    for (i, s) in (0..abi::ERRORS.len()).zip(shape::ERROR..) {
        object::set_shape(vm, s, Kind::Object, object::error_size(vm), 0, Shape::error(i));
    }
    for i in 0..p.nmethods as usize {
        let [o, name, f, what] = unsafe { *p.methods.add(i) };
        match what & 255 {
            // Each prototype has a shape of its own, which says what it inherits from.
            3 => {
                let mut s = Shape::under(name);
                s.native = (what >> abi::NATIVE_SHIFT) as u8;
                vm.set_w(o, object::add_shape(vm, Kind::Object, 16, 0, s));
                vm.s().classes.push(Class { at: o, name: f, named: false, error: (what >> abi::ERROR_SHIFT) as u8 });
            }
            0 => {
                if name == vm.s().names.constructor {
                    vm.s().classes.iter_mut().filter(|c| c.at == o).for_each(|c| c.named = true);
                }
                object::define(vm, o, name, abi::reference(f), object::HIDDEN);
            }
            k => object::define_accessor(vm, o, name, abi::reference(f), k == 2, object::HIDDEN),
        }
    }
    proto::start(vm);
    for i in 0..p.nglobals as usize {
        let [off, how] = unsafe { *p.globals.add(i) };
        let v = if how & abi::EARLY != 0 { EMPTY } else if how & abi::MISSING != 0 { UNDEF } else { continue };
        object::save(vm, off, abi::Store::from_u8(how as u8), false, v);
    }
    vm
}

#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let vm = boot();
    // It returns false if it still waits for something.
    match unwind::run(vm, vm.s().p.main, 0, UNDEF, &[]).and_then(|v| promise::finish(vm, v == FALSE)) {
        Ok(status) => status,
        Err(Thrown) => {
            let e = vm.d(at::EXC);
            sys::print(2, b"Uncaught ");
            let _ = show::log(vm, 2, &[e], 0);
            1
        }
    }
}

/// Milliseconds since the program started.
pub fn elapsed(vm: Vm) -> f64 {
    (unsafe { sys::clock_gettime_nsec_np(8) } - vm.s().start) as f64 / 1e6
}
/// The code behind a function's shape, or a generator's, which has a second function to stop it.
fn code(vm: Vm, shape: u32, nth: u32) -> u32 {
    let n = vm.w(record(shape) + sh::AUX) + nth;
    let code = unsafe { *vm.s().p.calls.add(n as usize) };
    if code == abi::NO_CODE {
        let name = unsafe { *vm.s().p.about.add(n as usize) }[0];
        if name != 0 {
            sys::print(2, &ops::utf8(vm, name));
            sys::print(2, b": ");
        }
        sys::die("the runtime called a function that was compiled without a way in");
    }
    code
}
/// Calls any function.
pub fn call(vm: Vm, f: V, this: V, args: &[V]) -> Res<V> {
    if is_ref(f) {
        let r = f as R;
        match vm.kind(r) {
            Kind::Function if object::told(vm, r).2 == abi::FN_CLASS => {
                let n = object::function_name(vm, r);
                let native = object::native_class(vm, r);
                if native == Some("Date") {
                    sys::unsupported("calling `Date` without `new` under another name");
                }
                if native.is_some() {
                    return fail::fail(vm, fail::TYPE, &[Say::Text("Constructor "), Say::Value(n), Say::Text(" requires 'new'")]);
                }
                return fail::fail(vm, fail::TYPE, &[Say::Text("Class constructor "), Say::Value(n), Say::Text(" cannot be invoked without 'new'")]);
            },
            Kind::Function => return unwind::run(vm, code(vm, vm.shape(r), 0), r, this, args),
            Kind::Builtin => return builtin::find(vm.w(r + 8))(vm, this, args, 0),
            _ => {}
        }
    }
    fail::not_function(vm, f, 0)
}
/// Can anything call this?
fn callable(vm: Vm, f: V) -> bool {
    is_ref(f) && matches!(vm.kind(f as R), Kind::Function | Kind::Builtin)
}
/// Runs something with the arguments that compiled code left in the VM, copied out before anything can overwrite them.
#[inline(always)]
fn with_arguments<T>(vm: Vm, n: i32, run: impl FnOnce(&[V]) -> T) -> T {
    let mut a = [const { core::mem::MaybeUninit::<V>::uninit() }; at::NARGS as usize];
    for i in 0..n as usize {
        a[i].write(vm.d(at::ARGS + 8 * i as u32));
        rarely();
    }
    run(unsafe { core::slice::from_raw_parts(a.as_ptr() as *const V, n as usize) })
}

macro_rules! ty {
    (Loose) => { V };
    (Ref) => { R };
    (I32) => { i32 };
    (Bool) => { u32 };
    (Ptr) => { *const V };
    (F64) => { f64 };
    (None) => { () };
}
macro_rules! check {
    ($($name:ident($($a:ident),*) -> $r:ident $flags:literal,)*) => {
        $(const _: extern "C" fn(Vm $(, ty!($a))*) -> ty!($r) = entry::$name;)*
    };
}
// Every function in the list the compiler works from exists, with the signature it expects.
abi::runtime!(check);

/// What the list says each function may do.
macro_rules! flags {
    ($($name:ident($($a:ident),*) -> $r:ident $flags:literal,)*) => {
        #[allow(non_upper_case_globals, dead_code)]
        mod flags { $(pub const $name: &str = $flags;)* }
        #[cfg(debug_assertions)]
        const NAMES: &[&str] = &[$(stringify!($name)),*];
    };
}
abi::runtime!(flags);

/// The functions compiled code calls. One that can fail continues in the nearest handler when it does.
mod entry {
    use super::*;
    use ibex4_abi::reference;

    macro_rules! entries {
        ($(fn $name:ident($vm:ident $(, $a:ident: $t:ty)*) $(-> $r:ty)? $body:block)*) => {
            $(#[unsafe(export_name = concat!("ibex4_", stringify!($name)))]
            pub extern "C" fn $name($vm: Vm $(, $a: $t)*) $(-> $r)? {
                let _ = $vm;
                #[cfg(debug_assertions)]
                let _still = gc::Still::new($vm, !flags::$name.contains('g'));
                $body
            })*
        };
    }
    /// The same for functions that can fail.
    macro_rules! fallible {
        ($(fn $name:ident($vm:ident $(, $a:ident: $t:ty)*) -> $r:ty $body:block)*) => {
            $(#[unsafe(export_name = concat!("ibex4_", stringify!($name)))]
            pub extern "C" fn $name($vm: Vm $(, $a: $t)*) -> $r {
                let r: Res<$r> = (|| $body)();
                match r {
                    Ok(x) => x,
                    Err(Thrown) => unwind::unwind($vm),
                }
            })*
        };
    }
    fallible! {
        fn throw_value(vm, v: V) -> () { vm.throw(v) }
        // A property's key is empty when nothing says what it is.
        fn throw_destructure(vm, v: V, key: V, name: R) -> () { fail::destructure(vm, v, (key != EMPTY).then_some(key), name) }
        fn throw_nullish(vm, v: V, key: V, set: i32) -> () { fail::nullish(vm, v, (key != EMPTY).then_some(key), set != 0) }
        fn throw_not_function(vm, f: V, name: R) -> () { fail::not_function(vm, f, name) }
        fn throw_not_constructor(vm, f: V, name: R) -> () { fail::not_constructor(vm, f, name) }
        fn throw_not_parent(vm, v: V) -> () { fail::not_parent(vm, v) }
        fn throw_receiver(vm, v: V, name: R) -> () { fail::not_receiver(vm, v, name) }
        fn value(vm, v: V, number: i32) -> V { if number != 0 { ops::primitive(vm, v, false) } else { ops::usual(vm, v) } }
        fn throw_undeclared(vm, name: R) -> () { reference_error(vm, b"", name, b" is not defined") }
        fn throw_dead_zone(vm, name: R) -> () { reference_error(vm, b"Cannot access '", name, b"' before initialization") }
        fn throw_not_iterable(vm, v: V, name: R) -> () { fail::not_iterable(vm, v, name) }
        fn throw_overflow(vm) -> () { vm.range_error("Maximum call stack size exceeded") }
        fn throw_not_callable(vm, f: V, what: i32) -> () { fail::need(vm, f, what as u32) }
        fn need_function(vm, f: V, what: i32) -> () { fail::need(vm, f, what as u32) }
        fn throw_running(vm) -> () { vm.type_error("Generator is already running") }
        fn throw_no_throw(vm) -> () { fail::no_throw(vm) }
        fn no_gaps(_vm) -> () { array::no_gaps() }
        fn stop(vm, why: R) -> () {
            let mut line = alloc::vec::Vec::new();
            text::text(vm, why).utf8(&mut line);
            sys::stop(&line)
        }
        fn arr_changed(_vm) -> () { array::changed() }
        fn arr_put(vm, a: R, i: V, x: V) -> () { array::put_next(vm, a, i, x); Ok(()) }
        fn to_number(vm, v: V) -> f64 { ops::to_number(vm, v) }
        fn to_str(vm, v: V) -> R { ops::to_str(vm, v) }
        fn to_key(vm, v: V) -> R {
            let k = ops::primitive(vm, v, true)?;
            if is_ref(k) && symbol::is(vm, k as R) { Ok(k as R) } else { ops::to_str(vm, k) }
        }
        fn plus_str(vm, v: V) -> R { ops::plus_str(vm, v) }
        fn add(vm, a: V, b: V) -> V { ops::add(vm, a, b) }
        fn compare(vm, a: V, b: V, k: i32) -> u32 { ops::compare(vm, a, b, k).map(u32::from) }
        fn loose_eq(vm, a: V, b: V) -> u32 { ops::loose_eq(vm, a, b).map(u32::from) }
        fn inherit(vm, x: V) -> R { proto::create(vm, x) }
        fn instance_of(vm, v: V, c: V) -> u32 { ops::instance_of(vm, v, c).map(u32::from) }
        fn has_own(vm, o: V, k: V) -> u32 {
            if is_ref(o) && object::quick_own(vm, o as R, k) {
                return Ok(1);
            }
            let name = object::key(vm, k)?;
            if is_ref(o) && nullish(o) {
                return fail::to_object(vm);
            }
            Ok((is_ref(o) && object::has_own(vm, o as R, name)) as u32)
        }
        fn has(vm, k: V, o: V) -> u32 {
            if !is_ref(o) || !object::is_object(vm, o as R) {
                return fail::fail(vm, fail::TYPE, &[Say::Text("Cannot use 'in' operator to search for '"), Say::Value(k), Say::Text("' in "), Say::Value(o)]);
            }
            if is_ref(k) && text::is(vm, k as R) && private::is(vm, k as R) {
                return Ok(private::find(vm, o, k as R).is_some() as u32);
            }
            let k = ops::primitive(vm, k, true)?;
            if dict::is(vm, o as R) {
                return Ok(dict::has(vm, o as R, dict::key(vm, k)?) as u32);
            }
            let k = object::key(vm, k)?;
            object::has(vm, o, k).map(u32::from)
        }
        fn concat(vm, a: R, b: R) -> R { join::concat(vm, a, b) }
        fn join(vm, n: i32) -> R { join::join(vm, n as usize) }
        fn text_add(vm, r: R, to: *const V, n: i32) -> R { grow::add(vm, r, to as u64, n as usize) }
        fn get_prop(vm, v: V, name: R) -> V { object::get(vm, v, name) }
        fn get_here(vm, v: V, name: R, here: R) -> V { object::get_here(vm, v, name, here) }
        fn elem_here(vm, v: V, k: V, here: R) -> V { object::elem_here(vm, v, k, here) }
        fn any_here(vm, v: V, k: V, here: R) -> V { object::any_here(vm, v, k, here) }
        fn set_prop(vm, v: V, name: R, x: V) -> () { object::set(vm, v, name, x, false) }
        fn def_prop(vm, v: V, name: R, x: V) -> () { object::set(vm, v, name, x, true) }
        fn grow_prop(vm, v: V, name: R, x: V, define: i32, place: R) -> () { object::set_here(vm, v, name, x, define != 0, place) }
        fn get_private(vm, v: V, name: R, class: R) -> V { private::get(vm, v, name, class) }
        fn set_private(vm, v: V, name: R, x: V, class: R) -> () { private::set(vm, v, name, x, class) }
        fn def_private(vm, v: V, name: R, x: V) -> () { Ok(private::define(vm, v, name, x)) }
        fn def_accessor(vm, r: R, name: R, f: V, setter: i32) -> () { Ok(object::define_accessor(vm, r, name, f, setter != 0, 0)) }
        fn get_elem(vm, v: V, k: V) -> V { ops::get_elem(vm, v, k) }
        fn get_any(vm, v: V, k: V) -> V { ops::get_any(vm, v, k) }
        fn set_elem(vm, v: V, k: V, x: V) -> () { ops::set_elem(vm, v, k, x, false) }
        fn def_elem(vm, v: V, k: V, x: V) -> () { ops::set_elem(vm, v, k, x, true) }
        fn delete(vm, v: V, k: V) -> u32 { ops::delete(vm, v, k).map(u32::from) }
        fn keys(vm, v: V) -> R { listing::for_in(vm, v) }
        fn list(vm, v: V, what: i32, made: i32) -> R { listing::list(vm, v, what as u32, made as u32) }
        fn count(vm, v: V) -> i32 { listing::count(vm, v) }
        fn copy_props(vm, to: R, from: V, skip: R) -> () { listing::copy_props(vm, to, from, skip) }
        fn copy_rest(vm, to: R, from: V, skip: R, keys: R) -> () { listing::copy_rest(vm, to, from, skip, keys) }
        fn arr_grow(vm, a: R, need: i32) -> R { Ok(array::grow(vm, a, need as u32)) }
        fn arr_splice(vm, a: R, at: i32, cut: i32, room: i32) -> i32 { Ok(lists::splice(vm, a, at, cut, room as u32) as i32) }
        fn arr_add(vm, a: R, b: R) -> () { Ok(lists::add(vm, a, b)) }
        fn arr_append(vm, a: R, b: R, more: i32) -> () { Ok(array::append(vm, a, b, more as u32)) }
        fn arr_join(vm, a: R, by: R) -> R { ops::join(vm, a, by) }
        fn typed_set(vm, a: R, b: R, at: i32) -> () { typed::set(vm, a, abi::reference(b), at as i64) }
        fn arr_push_all(vm, a: R, v: V, what: i32, name: R) -> () {
            if !map::iterable(vm, v) {
                return fail::not_spread(vm, v, name, what & 1 != 0);
            }
            let kind = vm.kind(v as R);
            if kind == Kind::Arr {
                array::append(vm, a, v as R, 0);
            } else if matches!(kind, Kind::Map | Kind::Set) {
                map::spread(vm, a, v as R, what as u32 & !255);
            } else if text::is(vm, v as R) {
                array::push_chars(vm, a, v as R);
            } else {
                let it = map::iterate(vm, v, 3 | what as u32 & !255, name)?;
                while !map::drain(vm, a, it) && !map::step(vm, it)? {
                    array::push(vm, a, map::item(vm, it));
                }
            }
            Ok(())
        }
        fn typed_new(vm, s: i32, n: i32) -> R {
            if n < 0 { typed::bad_length(vm, abi::int(n)) } else { Ok(typed::new(vm, s as u32, n as u32)) }
        }
        fn typed_from(vm, s: i32, v: V, from: V, len: V) -> R { typed::from_values(vm, s as u32, v, from, len) }
        fn map_add(vm, m: R, k: V, v: V) -> () { map::add(vm, m, k, v); Ok(()) }
        fn resolve(vm, p: R, v: V) -> () { promise::resolve(vm, p, v); Ok(()) }
        fn settle(vm, p: R, v: V, state: i32) -> () { promise::settle(vm, p, state as u32, v); Ok(()) }
        fn park(vm, frame: R, v: V) -> () { promise::park(vm, frame, v); Ok(()) }
        fn async_check(vm, v: V, name: R) -> () { stream::check(vm, v, name) }
        fn stream_ask(vm, it: R, who: R, sent: V, how: i32) -> () { stream::ask(vm, it, who, sent, how) }
        fn stream_take(vm, it: R) -> R { Ok(stream::take(vm, it)) }
        fn wake(vm, who: R, v: V, state: i32) -> () { stream::wake(vm, who, v, state as u32); Ok(()) }
        fn iter_new(vm, v: V, what: i32, name: R) -> R { map::iterate(vm, v, what as u32, name) }
        fn iter_step(vm, it: R, sent: V, mode: i32) -> u32 {
            match mode {
                _ if vm.kind(it) == Kind::Generator => map::resume(vm, it, sent, mode),
                0 => map::step(vm, it),
                1 => fail::no_throw(vm),
                _ => Ok(true),
            }.map(u32::from)
        }
        fn regex_test(vm, r: R, s: R) -> u32 { regex::is_in(vm, r, s).map(|b| b as u32) }
        fn regex_spots(vm, r: R, s: R, n: i32) -> u32 { regex::spots(vm, r, s, n as u32).map(|b| b as u32) }
        fn regex_new(vm, s: R, f: R) -> R { regex::new(vm, s, f) }
        fn str_repeat(vm, s: R, n: i32) -> R { text::repeated(vm, s, n as f64) }
        fn str_put(vm, s: R, x: R, by: R, all: i32) -> R { letters::put(vm, s, x, by, all != 0) }
        fn str_pad(vm, s: R, n: i32, by: R, before: i32) -> R { text::padded(vm, s, by, n as f64, before != 0) }
        fn regex_put(vm, s: R, r: R, how: R, all: i32) -> R { regex::put(vm, s, r, how, all != 0) }
        fn new_error(vm, kind: i32, m: V) -> R { object::message(vm, m).map(|m| object::new_error(vm, kind, m)) }
        fn error_init(vm, e: R, kind: i32, m: V) -> () { object::message(vm, m).map(|m| object::init_error(vm, e, kind, m)) }
        fn arr_guard_at(vm, v: V, k: V) -> () { frozen::key(vm, v, k) }
        fn arr_guard(vm, method: i32, v: V, n: i32, count: i32) -> () {
            if !is_ref(v) || nullish(v) {
                return Ok(());
            }
            super::with_arguments(vm, n, |a| frozen::guard(vm, v as R, abi::CHANGES[method as usize], a, count as u32))
        }
        fn builtin(vm, id: i32, this: V, n: i32, made: i32) -> V {
            super::with_arguments(vm, n, |a| super::builtin::find(id as u32)(vm, this, a, made as u32))
        }
        fn builtin_items(vm, id: i32, this: V, list: R, made: i32) -> V {
            let a = array::items(vm, abi::reference(list), 0)?;
            super::builtin::find(id as u32)(vm, this, &a.iter().collect::<Vec<V>>(), made as u32)
        }
        fn call(vm, f: V, this: V, n: i32, name: R) -> V {
            if name != 0 && !callable(vm, f) {
                return fail::not_function(vm, f, name);
            }
            super::with_arguments(vm, n, |a| super::call(vm, f, this, a))
        }
    }
    entries! {
        fn above(vm, f: R) -> R { proto::above(vm, f) }
        fn name(vm, s: R) -> R { text::atom(vm, s) }
        fn typed_buffer(vm, a: R) -> R { typed::buffer(vm, a) }
        fn typed_offset(vm, a: R) -> i32 { typed::offset(vm, a) as i32 }
        fn date_parse(vm, s: R) -> f64 { date::parse(vm, text::view(vm, s)) }
        fn date_of(vm, y: f64, m: f64, d: f64, h: f64, min: f64, s: f64, ms: f64) -> f64 { date::from_parts([y, m, d, h, min, s, ms]) }
        fn date_with(vm, t: f64, k: i32, n: i32, a: f64, b: f64, c: f64, d: f64) -> f64 { date::with(t, k, n, [a, b, c, d]) }
        fn date_local(vm, t: f64) -> f64 { date::local(vm, t) }
        fn date_utc(vm, t: f64) -> f64 { date::from_local(vm, t) }
        fn date_part(vm, t: f64, k: i32) -> f64 { date::part(t, k) }
        fn date_text(vm, t: f64, how: i32) -> R { date::text(vm, t, how) }
        fn num_to_str(vm, x: f64) -> R { num::to_text(vm, x) }
        fn int_to_str(vm, x: i32) -> R { letters::whole(vm, x) }
        // These take strings in one piece.
        fn str_same(vm, s: R, from: i32, to: i32, x: R) -> u32 { letters::part(vm, s, from, to).same(text::view(vm, x)) as u32 }
        fn str_at(vm, s: R, from: i32, x: R) -> u32 {
            let (s, x, from) = (text::view(vm, s), text::view(vm, x), from as usize);
            (from.min(s.len()) + x.len() <= s.len() && s.part(from.min(s.len()), from.min(s.len()) + x.len()).same(x)) as u32
        }
        fn str_case(vm, s: R, up: i32) -> R { letters::cased(vm, s, up != 0) }
        fn str_trim(vm, s: R, start: i32, end: i32) -> R { letters::trimmed(vm, s, start != 0, end != 0) }
        fn str_last(vm, s: R, x: R) -> i32 { letters::last(text::view(vm, s), text::view(vm, x), usize::MAX) }
        fn str_order(vm, s: R, x: R) -> i32 { letters::order(text::view(vm, s), text::view(vm, x)) }
        fn str_code(vm, s: R, i: i32) -> i32 { text::view(vm, s).point(i as usize).0 as i32 }
        fn str_unit(vm, s: R, i: i32) -> i32 { text::last(vm, s, text::len(vm, s) - i as usize).at(0) as i32 }
        fn parse_int(vm, s: R, base: i32) -> f64 { letters::parse_int(text::view(vm, s), base) }
        fn parse_num(vm, s: R) -> f64 { letters::number_of(text::view(vm, s)) }
        fn parse_float(vm, s: R) -> f64 { letters::parse_float(text::view(vm, s)) }
        fn num_based(vm, x: f64, base: i32) -> R { letters::based(vm, x, base as u32) }
        fn regex_first(vm, r: R, s: R) -> i32 { regex::first(vm, r, s) }
        fn truthy(vm, v: V) -> u32 { ops::truthy(vm, v) as u32 }
        fn adopt(vm, to: V, k: V, v: V) -> V { object::adopt(vm, to, k, v) }
        fn stay(vm, to: V, v: V, lists: i32) -> () { object::stay(vm, to, v, lists != 0) }
        fn fmod(vm, x: f64, y: f64) -> f64 { unsafe { sys::fmod(x, y) } }
        fn check_type(vm, x: V, what: i32, lo: f64, hi: f64, shaped: i32, f: i32, v: i32) -> () { ops::check_type(vm, x, what as u32, (lo, hi), (shaped & 1 != 0, shaped & 2 != 0 && (shaped & 4 == 0 || ops::is_numeral(vm, x))), (f, v)) }
        fn pow(vm, x: f64, y: f64) -> f64 { super::builtin::power(x, y) }
        fn math1(vm, x: f64, id: i32) -> f64 { unsafe { super::builtin::MATH1[id as usize](x) } }
        fn atan2(vm, x: f64, y: f64) -> f64 { unsafe { sys::atan2(x, y) } }
        fn hypot(vm, x: f64, y: f64) -> f64 { unsafe { sys::hypot(x, y) } }
        fn strict_eq(vm, a: V, b: V) -> u32 { ops::strict_eq(vm, a, b) as u32 }
        fn str_eq(vm, a: R, b: R) -> u32 { text::same(vm, a, b) as u32 }
        fn str_cmp(vm, a: R, b: R) -> i32 { text::compare(vm, a, b) as i32 }
        fn regex_scan(vm, rows: R, s: R, at: i32) -> i32 { regex::scan(vm, rows, s, at as usize).map_or(-1, |i| i as i32) }
        fn regex_scan2(vm, rows: R, s: R, at: i32) -> i32 { regex::scan2(vm, rows, s, at as usize).map_or(-1, |i| i as i32) }
        fn regex_far(vm, rows: R, c: i32) -> u32 { regex::far(vm, rows, c as u16) as u32 }
        fn str_find(vm, s: R, x: R, from: i32) -> i32 {
            let s = text::view(vm, s);
            s.find(text::view(vm, x), (from.max(0) as usize).min(s.len())).map_or(-1, |i| i as i32)
        }
        // Is one text part of another, at its start or at its end?
        fn str_has(vm, s: R, x: R, end: i32) -> u32 {
            let (x, n) = (text::view(vm, x), text::len(vm, x));
            (n <= text::len(vm, s) && if end != 0 { text::last(vm, s, n) } else { text::view(vm, s).part(0, n) }.same(x)) as u32
        }
        fn flat(vm, s: R) -> R { text::flat(vm, s) }
        fn text_done(vm, r: R, to: *const V) -> R { grow::done(vm, r, to as u64) }
        fn put_int(vm, to: *const V, x: i32) -> *const V { unsafe { to.byte_add(num::int(x as i64, to as *mut u8)) } }
        fn put_num(vm, to: *const V, x: f64) -> *const V { unsafe { to.byte_add(join::digits(x.to_bits(), to as *mut u8)) } }
        fn str_slice(vm, s: R, from: i32, to: i32) -> R { text::slice(vm, s, from, to, text::part) }
        fn str_piece(vm, s: R, from: i32, to: i32) -> R { text::slice(vm, s, from, to, text::piece) }
        fn str_chars(vm, s: R, made: i32) -> R { array::chars(vm, s, made as u32) }
        fn str_points(vm, s: R) -> R { if text::has_pairs(vm, s) { letters::points(vm, s) } else { s } }
        fn str_point(vm, s: R, i: i32) -> R {
            if text::is(vm, s) { text::one(vm, text::view(vm, s).at(i as usize)) } else { text::point(vm, array::at(vm, s, i as u32) as u32) }
        }
        fn arr_new(vm, s: i32, n: i32) -> R { array::new(vm, s as u32, n as u32, 0) }
        fn arr_copy(vm, s: i32, n: i32, from: i32) -> R { array::copy(vm, s as u32, n as u32, from as u32) }
        fn arr_args(vm, args: *const V, from: i32, n: i32, s: i32) -> R {
            let a = array::new(vm, s as u32, 0, (n - from).max(0) as u32);
            (from..n).for_each(|i| array::push(vm, a, unsafe { *args.add(i as usize) }));
            a
        }
        fn arr_slice(vm, a: R, from: i32, to: i32, s: i32) -> R {
            let n = array::len(vm, a);
            array::part(vm, a, array::place(from as i64, n), array::place(to as i64, n), s as u32)
        }
        fn arr_find_int(vm, a: R, x: i32, from: i32) -> i32 { lists::find4(vm, a, x as u32, from) }
        fn arr_find_ref(vm, a: R, x: R, from: i32) -> i32 { lists::find4(vm, a, x, from) }
        fn arr_find_num(vm, a: R, x: f64, from: i32, nan: i32) -> i32 { lists::find_num(vm, a, x, from, nan != 0) }
        fn arr_find_text(vm, a: R, x: R, from: i32) -> i32 { lists::find_text(vm, a, x, from) }
        fn arr_find(vm, a: R, x: V, from: i32, like: i32) -> i32 { lists::find(vm, a, x, from, like != 0) }
        fn arr_shift(vm, a: R) -> () { lists::shift(vm, a) }
        fn arr_cut(vm, a: R, at: i32, cut: i32, s: i32) -> R { lists::cut(vm, a, at, cut, s as u32) }
        fn arr_concat(vm, a: R, b: R, room: i32, s: i32) -> R { lists::concat(vm, a, b, room as u32, s as u32) }
        fn arr_spread(vm, a: R, more: i32, s: i32) -> R { lists::spread(vm, a, more as u32, s as u32) }
        fn arr_reverse(vm, a: R) -> () { lists::reverse(vm, a) }
        fn typed_move(vm, a: R, b: R, at: i32) -> () { typed::copy(vm, b, a, at as u32) }
        fn arr_trim(vm, a: R, n: i32) -> () { lists::trim(vm, a, n as u32) }
        fn arr_most(vm, a: R, min: i32) -> f64 { lists::most(vm, a, min != 0) }
        fn arr_sort(vm, a: R, down: i32) -> u32 { lists::sort(vm, a, down != 0) as u32 }
        fn map_new(vm, k: i32) -> R { map::new(vm, k == 1) }
        fn map_key(vm, k: V) -> V { map::normal(vm, k) }
        fn map_find_any(vm, t: R, k: V) -> R { map::find_any(vm, t, k) }
        // What a dictionary gives for a key that isn't in its table in this form, though it may be there in another.
        // Compiled code asks these when it hasn't found the key. It can only be there if it's a number written as text.
        fn dict_miss(vm, r: R, k: V) -> V { dict::missed(vm, r, k) }
        fn dict_has(vm, r: R, k: V, all: i32) -> u32 { dict::there(vm, r, k, all != 0) as u32 }
        fn dict_put(vm, r: R, k: V, x: V) -> () { dict::put_missed(vm, r, k, x) }
        fn map_find(vm, t: *const V, _mask: i32, _hash: i32, k: V) -> R { map::find_any(vm, (t as u64 - vm.0 as u64) as R, k) }
        fn map_find_text(vm, t: *const V, _mask: i32, _hash: i32, k: V) -> R { map::find_any(vm, (t as u64 - vm.0 as u64) as R, k) }
        fn map_now(vm, t: R) -> R { map::now(vm, t) }
        fn map_spot(vm, t: R, at: i32) -> i32 { map::spot(vm, t, at as u32) as i32 }
        fn map_skip(vm, t: R, at: i32) -> i32 { map::skip(vm, t, at as u32) as i32 }
        fn map_items(vm, t: R, at: i32, w: i32, s: i32, more: i32) -> R { map::items(vm, t, at as u32, w as u32, s as u32, more as u32) }
        fn iter_value(vm, it: R, returned: i32) -> V {
            if returned == 0 { map::item(vm, it) } else if vm.kind(it) == Kind::Generator { map::kept(vm, it, true) } else { UNDEF }
        }
        fn is_ready(vm, v: V) -> u32 { promise::is_ready(vm, v) as u32 }
        fn settled(vm, v: V) -> V { promise::settled(vm, v) }
        fn stream_first(vm, it: R) -> V { stream::first(vm, it).0 }
        fn stream_mode(vm, it: R) -> i32 { stream::first(vm, it).1 }
        fn now(vm) -> f64 { elapsed(vm) }
        fn interrupt(vm) { }
    }
    fn reference_error<T>(vm: Vm, a: &[u8], name: R, b: &[u8]) -> Res<T> {
        let mut o = text::Out::default();
        o.ascii(a);
        o.text(text::text(vm, name));
        o.ascii(b);
        let m = o.done(vm);
        let e = object::new_error(vm, 3, reference(m));
        vm.throw(reference(e))
    }
}
