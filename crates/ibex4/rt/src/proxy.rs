//! Proxies. Compiled code asks the handler before it gets here, so the runtime only makes them. Nothing here may treat one
//! like another object: whatever looks at one without being written for that stops the program.

use crate::vm::*;
use crate::{gc, object, sys};
use ibex4_abi::{self as abi, Kind, PROXY_HANDLER, PROXY_TARGET, shape};

/// Something looks at a proxy as if it were an ordinary object.
#[cold]
#[inline(never)]
pub fn met() -> ! {
    sys::unsupported("what the program does with a `Proxy` here")
}
pub fn is(vm: Vm, r: R) -> bool {
    vm.shape(r) == shape::PROXY
}
/// What a proxy stands for, or else the object itself.
pub fn target(vm: Vm, r: R) -> R {
    if is(vm, r) { vm.w(r + PROXY_TARGET) } else { r }
}
/// `new Proxy`.
pub fn new(vm: Vm, target: V, handler: V) -> Res<V> {
    let fits = |v: V| is_ref(v) && object::is_object(vm, v as R);
    if !fits(target) || !fits(handler) {
        return vm.type_error("Cannot create proxy with a non-object as target or handler");
    }
    let (t, h) = (target as R, handler as R);
    let plain = |r: R| !is(vm, r) && vm.kind(r) == Kind::Object && object::error_kind(vm, r).is_none() && object::native(vm, r).is_none();
    if !plain(t) || object::is_closed(vm, t) {
        sys::unsupported("a `Proxy` for this kind of object");
    }
    if !plain(h) {
        sys::unsupported("this kind of object as the handler of a `Proxy`");
    }
    let p = gc::object(vm, shape::PROXY, 16);
    vm.set_w(p + PROXY_TARGET, t);
    vm.set_w(p + PROXY_HANDLER, h);
    Ok(abi::reference(p))
}
