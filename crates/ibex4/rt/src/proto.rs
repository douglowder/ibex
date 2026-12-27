//! What objects inherit from. The shape of a class's instances says it. An object that a plain function made with `new`,
//! or `Object.create`, keeps it itself, under a name that nothing else knows.
//!
//! @ref LLP 0038#4-values-and-objects — a prototype is an object like any other

use crate::fail::{self, Say};
use crate::object::{self, ACCESSOR, FIXED, HIDDEN, READ_ONLY};
use crate::vm::*;
use crate::{sys, text};
use ibex4_abi::{self as abi, H_META, Kind, META_ABOVE};

/// What an object whose shape doesn't say so inherits from: zero for what every object does, and `EMPTY` for nothing.
pub fn inside(vm: Vm, r: R) -> R {
    match object::own(vm, r, vm.s().p.above).map_or(UNDEF, |s| s.get(vm)) {
        NULL => abi::EMPTY,
        UNDEF => 0,
        x => x as R,
    }
}
/// Does an object inherit nothing in the end, not even what every object does?
pub fn rootless(vm: Vm, mut r: R) -> bool {
    loop {
        match object::proto(vm, r) {
            0 => return false,
            abi::EMPTY => return true,
            p => r = p,
        }
    }
}

// ----- `prototype` -----
/// Has a function a `prototype` from the start? The shape of one that the program has given nothing doesn't list it.
pub fn has(vm: Vm, f: R) -> bool {
    vm.kind(f) == Kind::Function && !vm.s().shapes[vm.shape(f) as usize].bare
}
/// What a function has under `prototype`. `None` if nothing in the program has used it, so that nothing inherits from it.
pub fn of(vm: Vm, f: R) -> Option<V> {
    let n = &vm.s().names;
    if let Some(s) = object::own(vm, f, n.prototype) {
        return Some(s.get(vm));
    }
    let s = &vm.s().shapes[vm.shape(f) as usize];
    if s.bare {
        return Some(UNDEF);
    }
    if s.made != 0 {
        return Some(abi::reference(s.made));
    }
    s.maker.then(|| {
        // The first to ask makes it.
        let p = object::new(vm);
        object::define(vm, p, n.constructor, abi::reference(f), HIDDEN);
        object::define(vm, f, n.prototype, abi::reference(p), HIDDEN | FIXED);
        abi::reference(p)
    })
}
/// The same for a program that reads it.
pub fn read(vm: Vm, f: R) -> V {
    of(vm, f).unwrap_or_else(|| sys::unsupported("the `prototype` of this function"))
}
/// `f.prototype = x`. False if that's a property like any other.
pub fn assign(vm: Vm, f: R, x: V) -> Res<bool> {
    let name = vm.s().names.prototype;
    if !has(vm, f) || object::own(vm, f, name).is_some() {
        return Ok(false);
    }
    match object::told(vm, f).2 {
        _ if object::is_closed(vm, f) => return fail::fixed(vm, abi::reference(f), name, false),
        abi::FN_CLASS => return fail::fixed(vm, abi::reference(f), name, false),
        abi::FN_PLAIN => object::define(vm, f, name, x, HIDDEN | FIXED),
        _ => sys::unsupported("changing the `prototype` of this kind of function"),
    }
    Ok(true)
}
/// Makes `prototype` a property like others, before something changes what can be done with it. If the program has no use
/// for it, there's no need to.
pub fn show(vm: Vm, f: R) {
    let name = vm.s().names.prototype;
    if let (true, Some(x)) = (has(vm, f), of(vm, f)) {
        if object::own(vm, f, name).is_none() {
            object::define(vm, f, name, x, HIDDEN | FIXED | if object::told(vm, f).2 == abi::FN_CLASS { READ_ONLY } else { 0 });
        }
    }
}

// ----- inheriting -----
/// What the new objects of a plain function inherit from, or `undefined` if that's what every object does.
pub fn above(vm: Vm, f: R) -> R {
    let x = read(vm, f);
    if is_ref(x) && object::is_object(vm, x as R) { inherit(vm, x as R) } else { abi::UNDEF }
}
/// The same for `Object.create`.
pub fn create(vm: Vm, x: V) -> Res<R> {
    if x == NULL {
        return Ok(abi::NULL);
    }
    if !is_ref(x) || !object::is_object(vm, x as R) {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Object prototype may only be an Object or null: "), Say::Value(x)]);
    }
    Ok(inherit(vm, x as R))
}
/// A new object that inherits from this, or from nothing if it's `null`.
pub fn under(vm: Vm, x: R) -> R {
    if x == abi::NULL {
        return crate::regex::bare(vm);
    }
    if vm.s().inside == 0 {
        vm.s().inside = object::add_shape(vm, Kind::Object, 16, 0, object::Shape::under(abi::INSIDE));
    }
    let r = crate::gc::object(vm, vm.s().inside, 16);
    crate::private::define(vm, abi::reference(r), vm.s().p.above, abi::reference(x));
    r
}
/// Something inherits from this object from now on, and so from everything that it inherits from.
fn inherit(vm: Vm, p: R) -> R {
    if vm.kind(p) == Kind::Standard && crate::standard::class(vm, p) == "Object" {
        return abi::UNDEF;
    }
    if vm.s().heir == p && is_above(vm, p) {
        return p;
    }
    vm.s().heir = p;
    let mut o = p;
    while o != 0 && o != abi::EMPTY {
        if vm.kind(o) != Kind::Object {
            sys::unsupported("inheriting from something other than an ordinary object");
        }
        vm.set_w(o + H_META, vm.w(o + H_META) | META_ABOVE);
        if !vm.s().guarded && object::guards(vm, o) {
            guarded(vm);
        }
        o = object::proto(vm, o);
    }
    p
}
#[inline(always)]
pub fn is_above(vm: Vm, r: R) -> bool {
    vm.w(r + H_META) & META_ABOVE != 0
}
/// The prototypes of the program's classes are complete, and their instances inherit from them.
pub fn start(vm: Vm) {
    for c in &vm.s().classes {
        vm.set_w(c.at + H_META, vm.w(c.at + H_META) | META_ABOVE);
    }
}
/// Something that others inherit from gets a property with these attributes. What was learned about those others may not
/// hold any more.
pub fn changes(vm: Vm, attrs: u32) {
    object::forget(vm);
    if attrs & (READ_ONLY | ACCESSOR) != 0 {
        guarded(vm);
    }
}
/// From now on, whether a property can be stored depends on more than the shape of an object, if that doesn't say what the
/// object inherits from. For other objects it may have changed.
fn guarded(vm: Vm) {
    let s = vm.s();
    s.guarded = true;
    s.copies.clear();
    s.grown = [Default::default(); object::GROWN];
    for at in s.places.drain(..) {
        (0..abi::STEPS).for_each(|i| vm.set_d(at + 8 * i, 0));
    }
}
/// Does the shape of an object alone say whether anything objects to a store?
pub fn is_clear(vm: Vm, shape: u32) -> bool {
    !vm.s().guarded || vm.s().shapes[shape as usize].proto != abi::INSIDE
}
/// Does the first object inherit from the second?
pub fn is_under(vm: Vm, mut r: R, p: R) -> bool {
    if vm.kind(p) == Kind::Standard {
        return crate::standard::is_under(vm, abi::reference(r), p);
    }
    loop {
        r = object::proto(vm, r);
        if r == p {
            return true;
        }
        if r == 0 || r == abi::EMPTY {
            return false;
        }
    }
}

/// The name of what made an object: of the first `constructor` on the way up that is a function with a name, and which the
/// object is an instance of. Zero if that's `Object`, or if there's none because the object inherits nothing.
pub fn maker(vm: Vm, r: R) -> R {
    let n = &vm.s().names;
    let mut o = r;
    loop {
        match object::own(vm, o, n.constructor) {
            Some(s) if s.attrs & ACCESSOR == 0 => {
                let f = s.get(vm);
                if crate::callable(vm, f) {
                    let name = object::function_name(vm, f as R) as R;
                    if text::len(vm, name) > 0 && matches!(crate::ops::instance_of(vm, abi::reference(r), f), Ok(true)) {
                        return if text::same(vm, name, n.object_name) { 0 } else { name };
                    }
                }
            }
            Some(_) => {}
            // The compiler leaves them out where no part of the program asks for them.
            None => {
                if let Some(c) = vm.s().classes.iter().find(|c| c.at == o && o != r && !c.named && text::len(vm, c.name) > 0) {
                    return c.name;
                }
            }
        }
        o = match object::proto(vm, o) {
            0 => return 0,
            abi::EMPTY if o == r => return 0,
            abi::EMPTY => sys::unsupported("printing an object whose prototype inherits nothing"),
            p => p,
        };
    }
}
