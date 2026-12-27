//! Objects that are filled under names computed at run time. They keep everything in a table from the start, laid out
//! like a `Map`'s, so compiled code finds entries itself. Whole numbers are keys as they are. Other names are whatever
//! strings the program came with, so using one as a key doesn't make it live forever.
//!
//! No property here has attributes. An object that gets some, or is frozen, moves to a shape of its own.
//!
//! @ref LLP 0038#4-values-and-objects — dictionaries are tables from birth

use crate::builtin;
use crate::map;
use crate::object;
use crate::symbol;
use crate::text;
use crate::vm::*;
use ibex4_abi::{self as abi, shape};

#[inline(always)]
pub fn is(vm: Vm, r: R) -> bool {
    vm.shape(r) == shape::DICT
}
/// The key for a name, which is a string in one piece.
#[inline]
pub fn key_of(vm: Vm, name: R) -> V {
    match object::index(vm, name) {
        Some(i) if i <= i32::MAX as u32 => abi::int(i as i32),
        Some(_) => {
            vm.s().large = true;
            abi::reference(name)
        }
        None => abi::reference(name),
    }
}
/// Is this key the name that says what an object inherits from?
fn is_proto(vm: Vm, k: V) -> bool {
    is_ref(k) && !symbol::is(vm, k as R) && text::same(vm, k as R, vm.s().names.proto)
}
/// Is the key of an entry a symbol, which nothing lists? `State.symbolic` says whether there's any.
pub fn symbolic(vm: Vm, e: u32) -> bool {
    is_ref(vm.d(e)) && vm.d(e) != EMPTY && symbol::is(vm, vm.w(e))
}
/// The key that a value stands for, which isn't an object: turning one into text can change the dictionary.
#[inline]
pub fn key(vm: Vm, k: V) -> Res<V> {
    if !is_ref(k) {
        if let Some(n) = int32(k).filter(|&n| n >= 0) {
            return Ok(abi::int(n));
        }
    } else if text::is(vm, k as R) {
        return Ok(key_of(vm, text::flat(vm, k as R)));
    } else if symbol::is(vm, k as R) {
        return Ok(k);
    }
    let s = crate::ops::to_str(vm, k)?;
    Ok(key_of(vm, text::flat(vm, s)))
}
/// The atom for a key.
pub fn name(vm: Vm, k: V) -> R {
    if is_ref(k) { text::atom(vm, k as R) } else { object::number_name(vm, number(k) as i32) }
}
/// The entry for a key, or 0.
#[inline]
pub fn find(vm: Vm, r: R, k: V) -> u32 {
    map::find_any(vm, vm.extra(r), k)
}
/// The value under a key, or one that every object inherits.
pub fn get(vm: Vm, r: R, k: V) -> V {
    match find(vm, r, k) {
        0 if !is_ref(k) || builtin::ordinary(vm, k as R) => UNDEF,
        0 => builtin::member(vm, "Object", text::atom(vm, k as R)),
        e => vm.d(e + map::VALUE),
    }
}
pub fn has(vm: Vm, r: R, k: V) -> bool {
    find(vm, r, k) != 0 || is_ref(k) && !builtin::ordinary(vm, k as R) && builtin::knows(vm, "Object", text::atom(vm, k as R))
}
/// The key that a number written as text stands for, which compiled code leaves to us.
#[inline]
fn number_in(vm: Vm, k: V) -> Option<V> {
    if !is_ref(k) || symbol::is(vm, k as R) {
        return None;
    }
    let c = text::text(vm, k as R);
    if c.len() == 0 || !matches!(c.at(0), 0x30..=0x39) { None } else { Some(key_of(vm, k as R)).filter(|&n| !is_ref(n)) }
}
/// The same as `get`, `has` and `assign`, when a key wasn't found as it is.
pub fn missed(vm: Vm, r: R, k: V) -> V {
    match number_in(vm, k) {
        Some(n) => get(vm, r, n),
        None if !is_ref(k) || builtin::ordinary(vm, k as R) => UNDEF,
        None => builtin::member(vm, "Object", text::atom(vm, k as R)),
    }
}
pub fn there(vm: Vm, r: R, k: V, all: bool) -> bool {
    match number_in(vm, k) {
        Some(n) => find(vm, r, n) != 0,
        None => all && is_ref(k) && !builtin::ordinary(vm, k as R) && builtin::knows(vm, "Object", text::atom(vm, k as R)),
    }
}
pub fn put_missed(vm: Vm, r: R, k: V, v: V) {
    match number_in(vm, k) {
        Some(n) => put(vm, r, n, v),
        None if is_proto(vm, k) => crate::sys::unsupported("changing the prototype of an object"),
        None => add(vm, r, k, v),
    }
}
/// `r[k] = v`. In an object literal, `put` does the same without a thought for what is inherited.
pub fn assign(vm: Vm, r: R, k: V, v: V) {
    if is_proto(vm, k) && find(vm, r, k) == 0 {
        crate::sys::unsupported("changing the prototype of an object");
    }
    put(vm, r, k, v);
}
pub fn put(vm: Vm, r: R, k: V, v: V) {
    match find(vm, r, k) {
        0 => add(vm, r, k, v),
        e => {
            vm.set_d(e + map::VALUE, v);
            vm.barrier(vm.extra(r));
        }
    }
}
/// The same for a key that isn't there yet.
pub fn add(vm: Vm, r: R, k: V, v: V) {
    vm.s().symbolic |= is_ref(k) && symbol::is(vm, k as R);
    let old = vm.extra(r);
    let h = map::hash(vm, k);
    // See LLP 0038.024 §3 — the shared empty table never needs copying.
    let (t, e) = if old == abi::NO_TABLE { map::first_entry(vm, k, h) } else { map::insert_as(vm, old, k, h, true) };
    vm.set_d(e + map::VALUE, v);
    vm.barrier(t);
    if t != old {
        vm.set_extra(r, t);
    }
}
pub fn delete(vm: Vm, r: R, k: V) {
    let e = find(vm, r, k);
    if e != 0 {
        map::erase(vm, vm.extra(r), e);
    }
}
/// Lists the names, as atoms, which take the place of the program's own strings.
pub fn names(vm: Vm, r: R, mut f: impl FnMut(R)) {
    let t = vm.extra(r);
    map::each(vm, t, |e| {
        let k = vm.d(e);
        let n = name(vm, k);
        if is_ref(k) && n != k as R {
            vm.set_d(e, abi::reference(n));
            vm.barrier(t);
        }
        f(n);
    });
}
