//! What a place in the program that reads a property remembers: where objects of a few shapes have it, if that isn't at
//! home. What a shape says about its objects' own properties never changes. What they inherit, or that they don't,
//! holds until something changes above them.

use super::*;
use ibex4_abi::{IS_ATOM, place};

/// `v.name`.
pub fn get_here(vm: Vm, v: V, name: R, here: R) -> Res<V> {
    if !is_ref(v) || vm.kind(v as R) != Kind::Object {
        return get(vm, v, name);
    }
    let (r, n) = (v as R, vm.shape(v as R));
    let Some(at) = seek(vm, r, name, here, true) else { return get(vm, v, name) };
    let e = here + 8 * (n % place::SHAPES);
    vm.set_w(e, n);
    vm.set_w(e + 4, at);
    Ok(found(vm, r, at, here))
}
/// `v[k]`, where `k` is one of a few names.
pub fn elem_here(vm: Vm, v: V, k: V, here: R) -> Res<V> {
    match elem(vm, v, k, here, true) {
        Some(x) => Ok(x),
        None => crate::ops::get_elem(vm, v, k),
    }
}
/// The same where the compiler knows nothing about `k`.
pub fn any_here(vm: Vm, v: V, k: V, here: R) -> Res<V> {
    match elem(vm, v, k, here, false) {
        Some(x) => Ok(x),
        None => crate::ops::get_any(vm, v, k),
    }
}
#[inline]
fn elem(vm: Vm, v: V, k: V, here: R, common: bool) -> Option<V> {
    if !is_ref(v) || !is_name(vm, k) || vm.kind(v as R) != Kind::Object {
        return None;
    }
    let (r, n, name) = (v as R, vm.shape(v as R), k as R);
    let at = seek(vm, r, name, here, common)?;
    let e = here + 16 * ((n ^ name >> 4) % place::NAMES);
    vm.set_d(e, n as u64 | (name as u64) << 32);
    vm.set_w(e + 8, at);
    Some(found(vm, r, at, here))
}
/// Is this the text or the symbol itself that names a property?
#[inline]
pub fn is_name(vm: Vm, k: V) -> bool {
    is_ref(k) && matches!(vm.shape(k as R), shape::STR1 | shape::STR2 | shape::SYMBOL) && vm.w(k as R + STR_HOME) & IS_ATOM != 0
}
fn found(vm: Vm, r: R, at: u32, here: R) -> V {
    if at < place::FAR {
        return vm.d(vm.extra(r) + at);
    }
    if vm.w(here + place::LISTED) == 0 {
        vm.set_w(here + place::LISTED, 1);
        vm.s().reads.push(here);
    }
    vm.d(at)
}
/// How far into its extra storage an object has a property, or the address where something above it does, where what's
/// `common` to all objects is, or where there's `undefined`. None if the shapes don't say, or if there's more to reading it.
fn seek(vm: Vm, r: R, name: R, here: R, common: bool) -> Option<u32> {
    let nothing = here + place::NOTHING;
    let mut s = info(vm, vm.shape(r));
    let mut o = r;
    loop {
        if s.dict || s.error != 0 {
            return None;
        }
        if let Some(i) = position(s, name) {
            let at = s.props[i].at;
            let far = if o == r { 0 } else { vm.extra(o) };
            return (at & (EXTRA | ACCESSOR) == EXTRA).then(|| far + 16 + 8 * (at & INDEX));
        }
        o = s.proto;
        match o {
            abi::EMPTY => return Some(nothing),
            0 if symbol::is(vm, name) => return None,
            0 if crate::builtin::ordinary(vm, name) => return Some(nothing),
            0 if !common => return None,
            0 => {
                let at = here + place::COMMON;
                if vm.d(at) == 0 {
                    vm.set_d(at, inherited(vm, abi::reference(r), "Object", name));
                    return Some(at);
                }
                return (vm.d(at) == inherited(vm, abi::reference(r), "Object", name)).then_some(at);
            }
            abi::INSIDE => return None,
            _ if !proto::is_above(vm, o) => return None,
            _ => s = info(vm, vm.shape(o)),
        }
    }
}
/// Something changes that others inherit from.
pub fn forget(vm: Vm) {
    for here in vm.s().reads.drain(..) {
        (0..place::NOTHING / 8).for_each(|i| vm.set_d(here + 8 * i, 0));
        vm.set_w(here + place::LISTED, 0);
    }
}
