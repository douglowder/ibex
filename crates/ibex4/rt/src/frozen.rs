//! Frozen objects. Where the properties are in the shape, that says so. An array, a `Map` or a `Set` is frozen when the
//! object with its named properties is. Compiled code looks for such an object before it changes an array that types say
//! could be frozen, and asks here if there is one.
use crate::builtin::{cut, position};
use crate::fail::{self, Say};
use crate::vm::*;
use crate::{array, num, object, ops, sys};
use ibex4_abi::{self as abi, Kind};

pub fn is(vm: Vm, r: R) -> bool {
    match vm.kind(r) {
        Kind::Object | Kind::Function => object::is_closed(vm, r),
        Kind::Arr | Kind::Typed | Kind::Map | Kind::Set | Kind::WeakMap | Kind::WeakSet | Kind::Regex => vm.extra(r) != 0 && object::is_closed(vm, vm.extra(r)),
        _ => false,
    }
}
pub fn freeze(vm: Vm, r: R) -> Res<()> {
    match vm.kind(r) {
        Kind::Object | Kind::Function => object::freeze(vm, r),
        Kind::Typed if array::len(vm, r) > 0 => return vm.type_error("Cannot freeze array buffer views with elements"),
        Kind::Regex if crate::regex::moves(vm, r) => sys::unsupported("freezing a regular expression that remembers a position"),
        Kind::Arr | Kind::Typed | Kind::Map | Kind::Set | Kind::WeakMap | Kind::WeakSet | Kind::Regex => object::freeze(vm, object::adding(vm, r)),
        _ => sys::unsupported("freezing this kind of object"),
    }
    Ok(())
}
fn at(vm: Vm, i: u32) -> R {
    num::to_text(vm, i as f64)
}
fn locked(vm: Vm, r: R, i: u32) -> Res<()> {
    fail::fixed(vm, abi::reference(r), at(vm, i), false)
}
fn added(vm: Vm, i: u32) -> Res<()> {
    fail::fail(vm, fail::TYPE, &[Say::Text("Cannot add property "), Say::Value(abi::reference(at(vm, i))), Say::Text(", object is not extensible")])
}
/// Before an element is written.
pub fn elem(vm: Vm, r: R, i: u32) -> Res<()> {
    match is(vm, r) {
        false => Ok(()),
        _ if i < array::len(vm, r) => locked(vm, r, i),
        _ => added(vm, i),
    }
}
/// Before an element is removed.
pub fn remove(vm: Vm, r: R, i: u32) -> Res<()> {
    if !is(vm, r) || i >= array::len(vm, r) {
        return Ok(());
    }
    fail::fail(vm, fail::TYPE, &[Say::Text("Cannot delete property '"), Say::Value(abi::reference(at(vm, i))), Say::Text("' of "), Say::Value(abi::reference(r))])
}
pub fn length(vm: Vm, r: R) -> Res<()> {
    if is(vm, r) { fail::fixed(vm, abi::reference(r), vm.s().names.length, false) } else { Ok(()) }
}
/// Before a store under any key. Those that aren't positions are looked at where they're written.
pub fn key(vm: Vm, v: V, k: V) -> Res<()> {
    match ops::spot(k) {
        Some(i) if is_ref(v) && !nullish(v) && vm.kind(v as R) == Kind::Arr => elem(vm, v as R, i),
        _ => Ok(()),
    }
}
/// Before one of the methods that change an array. What fails is what fails first when they do as the language says.
pub fn guard(vm: Vm, r: R, method: &str, a: &[V], count: u32) -> Res<()> {
    if vm.kind(r) != Kind::Arr || !is(vm, r) {
        return Ok(());
    }
    let n = array::len(vm, r);
    match method {
        "push" if count > 0 => added(vm, n),
        "unshift" if count > 0 => added(vm, if n == 0 { 0 } else { n + count - 1 }),
        "pop" if n > 0 => remove(vm, r, n - 1),
        "shift" if n == 1 => remove(vm, r, 0),
        "shift" if n > 1 => locked(vm, r, 0),
        "splice" => {
            let ((at, gone), new) = (cut(vm, a, n)?, count.saturating_sub(2));
            let moves = at + gone < n;
            match () {
                _ if new < gone && moves => locked(vm, r, at + new),
                _ if new < gone => remove(vm, r, n - 1),
                _ if new > gone && moves => added(vm, n - gone + new - 1),
                _ if new > 0 => elem(vm, r, at),
                _ => length(vm, r),
            }
        }
        "reverse" | "sort" if n < 2 => Ok(()),
        "reverse" | "sort" => locked(vm, r, 0),
        "fill" => {
            let (from, to) = (position(vm, a, 1, n as usize, 0)?, position(vm, a, 2, n as usize, n as usize)?);
            if from < to { locked(vm, r, from as u32) } else { Ok(()) }
        }
        "copyWithin" => {
            let n = n as usize;
            let (to, from, end) = (position(vm, a, 0, n, 0)?, position(vm, a, 1, n, 0)?, position(vm, a, 2, n, n)?);
            match (end.max(from) - from).min(n - to) {
                0 => Ok(()),
                k if from < to && to < from + k => locked(vm, r, (to + k - 1) as u32),
                _ => locked(vm, r, to as u32),
            }
        }
        _ => length(vm, r),
    }
}
