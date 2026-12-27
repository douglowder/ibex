//! Private names: `#x`. No text is equal to one, so only the class that declares it can ask for it. Otherwise it's a
//! property that is never listed.
//!
//! @ref LLP 0038#4-values-and-objects — a private name has a home like any other name

use crate::fail::{self, Say};
use crate::object::{self, ACCESSOR, HIDDEN, Slot};
use crate::text;
use crate::vm::*;
use ibex4_abi::{self as abi, PRIVATE, PRIVATE_METHOD, PRIVATE_STATIC, STR_HOME};

/// Is this the private name of a class?
pub fn is(vm: Vm, name: R) -> bool {
    text::is_atom(vm, name) && vm.w(name + STR_HOME) & PRIVATE != 0
}
/// Methods and accessors come from an object's class. Fields and what is static it must have itself.
pub fn find(vm: Vm, v: V, name: R) -> Option<Slot> {
    if !is_ref(v) || !object::is_plain(vm, v as R) {
        return None;
    }
    let mut r = v as R;
    if vm.w(name + STR_HOME) & (PRIVATE_METHOD | PRIVATE_STATIC) == PRIVATE_METHOD {
        // Only what the class itself made has them, and the shape of that says what it inherits from.
        while object::own(vm, r, name).is_none() {
            r = vm.s().shapes[vm.shape(r) as usize].proto;
            if matches!(r, 0 | abi::EMPTY | abi::INSIDE) {
                return None;
            }
        }
    }
    object::own(vm, r, name)
}
fn missing<T>(vm: Vm, v: V, name: R, class: R, set: bool) -> Res<T> {
    let how = vm.w(name + STR_HOME);
    let (name, class) = (abi::reference(name), abi::reference(class));
    let method = how & PRIVATE_METHOD != 0;
    if method && how & PRIVATE_STATIC != 0 {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Receiver must be class "), Say::Value(class)]);
    }
    if v == UNDEF || v == NULL {
        return fail::nullish(vm, v, Some(if method { class } else { name }), set && !method);
    }
    if method {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Receiver must be an instance of class "), Say::Value(class)]);
    }
    let (what, of) = if set { ("Cannot write private member ", " to") } else { ("Cannot read private member ", " from") };
    fail::fail(vm, fail::TYPE, &[Say::Text(what), Say::Value(name), Say::Text(of), Say::Text(" an object whose class did not declare it")])
}
fn lacks<T>(vm: Vm, name: R, what: &'static str) -> Res<T> {
    fail::fail(vm, fail::TYPE, &[Say::Text("'"), Say::Value(abi::reference(name)), Say::Text("' was defined without a "), Say::Text(what)])
}
pub fn get(vm: Vm, v: V, name: R, class: R) -> Res<V> {
    let Some(s) = find(vm, v, name) else { return missing(vm, v, name, class, false) };
    let x = s.get(vm);
    if s.attrs & ACCESSOR == 0 {
        return Ok(x);
    }
    match vm.d(x as R + 16) {
        UNDEF => lacks(vm, name, "getter"),
        f => crate::call(vm, f, v, &[]),
    }
}
pub fn set(vm: Vm, v: V, name: R, x: V, class: R) -> Res<()> {
    let Some(s) = find(vm, v, name) else { return missing(vm, v, name, class, true) };
    if s.attrs & ACCESSOR != 0 {
        return match vm.d(s.get(vm) as R + 24) {
            UNDEF => lacks(vm, name, "setter"),
            f => crate::call(vm, f, v, &[x]).map(|_| ()),
        };
    }
    if vm.w(name + STR_HOME) & PRIVATE_METHOD != 0 {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Private method '"), Say::Value(abi::reference(name)), Say::Text("' is not writable")]);
    }
    object::write(vm, v as R, name, s, x);
    Ok(())
}
pub fn define(vm: Vm, v: V, name: R, x: V) {
    object::define(vm, v as R, name, x, HIDDEN);
}
