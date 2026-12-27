//! Symbols. Each is the name of a property by itself. Where a string keeps its hash and its home a symbol does too, so
//! most of what works with names needn't know which one it has. Those that the compiler knows are in the image.
//!
//! @ref LLP 0038#4-values-and-objects — a symbol is a name that no text is equal to

use crate::fail::{self, Say};
use crate::text::{self, Out};
use crate::vm::*;
use crate::{gc, ops};
use ibex4_abi::{self as abi, SYM_ABOUT, SYM_SHARED, shape};

#[inline(always)]
pub fn is(vm: Vm, r: R) -> bool {
    vm.shape(r) == shape::SYMBOL
}
/// A new one, described by a text or by nothing (`EMPTY`).
pub fn new(vm: Vm, about: R, shared: bool) -> R {
    let r = gc::object(vm, shape::SYMBOL, abi::SYM_SIZE);
    vm.set_w(r + SYM_ABOUT, about);
    vm.set_w(r + abi::STR_HASH, abi::hash_key(abi::reference(r)));
    vm.set_w(r + abi::STR_HOME, abi::IS_ATOM | abi::ASKED | abi::ORDINARY | abi::NO_HOME);
    vm.set_w(r + SYM_SHARED, shared as u32);
    r
}
/// `Symbol(text)`, called as a function.
pub fn make(vm: Vm, about: V) -> Res<V> {
    let about = if about == UNDEF { abi::EMPTY } else { ops::to_str(vm, about)? };
    Ok(abi::reference(new(vm, about, false)))
}
/// The one that the registry has under a text.
pub fn shared(vm: Vm, text: V) -> Res<V> {
    let s = ops::to_str(vm, text)?;
    let s = text::flat(vm, s);
    let known = unsafe { core::slice::from_raw_parts(vm.s().p.symbols, vm.s().p.nsymbols as usize) };
    let is = |&r: &R| vm.w(r + SYM_SHARED) != 0 && text::same(vm, text::flat(vm, vm.w(r + SYM_ABOUT)), s);
    if let Some(r) = known.iter().chain(&vm.s().registry).copied().find(is) {
        return Ok(abi::reference(r));
    }
    let r = new(vm, s, true);
    vm.s().registry.push(r);
    vm.s().gc.fresh.push(r);
    Ok(abi::reference(r))
}
pub fn key_for(vm: Vm, v: V) -> Res<V> {
    if !is_ref(v) || !is(vm, v as R) {
        return fail::fail(vm, fail::TYPE, &[Say::Value(v), Say::Text(" is not a symbol")]);
    }
    Ok(if vm.w(v as R + SYM_SHARED) != 0 { about(vm, v as R) } else { UNDEF })
}
/// The text that describes one, or undefined.
pub fn about(vm: Vm, r: R) -> V {
    match vm.w(r + SYM_ABOUT) {
        abi::EMPTY => UNDEF,
        s => abi::reference(s),
    }
}
/// How one is written for people to read.
pub fn write(vm: Vm, o: &mut Out, r: R) {
    o.ascii(b"Symbol(");
    if about(vm, r) != UNDEF {
        o.text(text::text(vm, vm.w(r + SYM_ABOUT)));
    }
    o.ascii(b")");
}
pub fn shown(vm: Vm, r: R) -> R {
    let mut o = Out::default();
    write(vm, &mut o, r);
    o.done(vm)
}
