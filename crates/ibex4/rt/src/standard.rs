//! What the instances of built-in classes inherit from, such as `Object.prototype`. Nothing can change it, so it has no
//! properties for the rest of the runtime: whoever looks at one asks here.
//!
//! @ref LLP 0038#4-values-and-objects — a prototype is an object like any other

use crate::fail;
use crate::text::{self, Text};
use crate::vm::*;
use crate::{builtin, object, symbol, sys};
use ibex4_abi::{self as abi, Kind};

/// The class whose instances inherit from this object.
pub fn class(vm: Vm, r: R) -> &'static str {
    abi::standard(builtin::name(vm.w(r + 8))).unwrap()
}
/// What the instances of a class inherit from.
pub fn of(vm: Vm, class: &str) -> R {
    builtin::part(vm, class, "prototype").unwrap()
}
/// Has the class whose instances inherit from this a tag for them?
fn tagged(class: &str) -> bool {
    matches!(class, "Map" | "Set" | "WeakMap" | "WeakSet" | "Promise" | "Symbol" | "ArrayBuffer")
}
pub fn tag(vm: Vm, r: R) -> Option<&'static str> {
    Some(class(vm, r)).filter(|c| tagged(c))
}
pub fn has_own(vm: Vm, r: R, name: R) -> bool {
    let (n, class) = (&vm.s().names, class(vm, r));
    if symbol::is(vm, name) {
        return name == n.iterator && matches!(class, "Array" | "String" | "Map" | "Set") || name == n.tag && tagged(class);
    }
    lists(vm, abi::own_names(class), name)
}
pub fn lists(vm: Vm, all: &'static str, name: R) -> bool {
    let t = text::text(vm, name);
    all.split(' ').any(|x| t.same(Text::One(x.as_bytes())))
}
pub fn get(vm: Vm, r: R, name: R) -> V {
    let (n, class) = (&vm.s().names, class(vm, r));
    let family = abi::family(class);
    match name {
        _ if name == n.constructor => builtin::class_named(vm, class).unwrap(),
        _ if name == n.tag => if tagged(class) { abi::reference(text::new(vm, class)) } else { UNDEF },
        _ if name == n.name && family == "Error" => builtin::class_named(vm, class).map_or(UNDEF, |f| object::function_name(vm, f as R)),
        _ if name == n.message && family == "Error" => abi::reference(n.empty),
        _ if name == n.length && matches!(class, "Array" | "String") => abi::int(0),
        _ if symbol::is(vm, name) => builtin::member(vm, family, name),
        _ if family == "Typed" && lists(vm, "BYTES_PER_ELEMENT", name) => builtin::class_named(vm, class).and_then(|f| builtin::of_class(vm, f as R, name)).unwrap(),
        // Not a method, but something that instances have there.
        _ if abi::VALUES.into_iter().chain(abi::ABOUT_BYTES).any(|x| text::text(vm, name).same(Text::One(x.as_bytes()))) => {
            let all = abi::OWN.iter().find(|x| x.0 == family).map_or("", |x| x.1);
            if lists(vm, all, name) { fail::missing(vm, name) } else { UNDEF }
        }
        _ => builtin::member(vm, family, name),
    }
}
/// Does an object inherit from the class that takes the place of a built-in one?
pub fn extends(vm: Vm, mut r: R, name: &str) -> bool {
    while vm.kind(r) == Kind::Object {
        r = object::proto(vm, r);
        if r < abi::IMAGE {
            return false;
        }
        if object::native_class(vm, r) == Some(name) {
            return true;
        }
    }
    false
}
/// `Object.getPrototypeOf`.
pub fn above(vm: Vm, v: V) -> Res<V> {
    let up = next(vm, v)?;
    // A class that takes the place of a built-in one isn't to be seen.
    Ok(match object::native_class(vm, up as R).filter(|n| abi::is_base(n)) {
        Some(n) if vm.kind(up as R) == Kind::Function => builtin::class_named(vm, n).unwrap(),
        Some(n) => abi::reference(of(vm, n)),
        None => up,
    })
}
fn next(vm: Vm, v: V) -> Res<V> {
    let r = v as R;
    let class = match if is_ref(v) { vm.kind(r) } else { Kind::Free } {
        Kind::Free => "Number",
        Kind::Oddball if nullish(v) => return fail::to_object(vm),
        Kind::Oddball => "Boolean",
        Kind::Str1 | Kind::Str2 | Kind::Rope => "String",
        Kind::Symbol => "Symbol",
        kind @ (Kind::Object | Kind::Function) => match object::proto(vm, r) {
            0 if kind == Kind::Function => match object::told(vm, r).2 {
                abi::FN_ASYNC | abi::FN_GENERATOR | abi::FN_STREAM => sys::unsupported("the prototype of this kind of function"),
                _ => return Ok(builtin::part_value(vm, "Function", "prototype")),
            },
            0 => match object::error_kind(vm, r).or_else(|| vm.s().classes.iter().find(|c| c.at == r).and_then(|c| (c.error as usize).checked_sub(1))) {
                Some(k) => abi::ERRORS[k],
                None => "Object",
            },
            abi::EMPTY => return Ok(NULL),
            p => return Ok(abi::reference(p)),
        },
        Kind::Builtin => match builtin::name(vm.w(r + 8)) {
            "Function.prototype" => "Object",
            n if abi::TYPED_NAMES.contains(&n) => sys::unsupported("what all classes of typed arrays inherit from"),
            n if n != "Error" && abi::ERRORS.contains(&n) => return Ok(builtin::class_named(vm, "Error").unwrap()),
            _ => return Ok(builtin::part_value(vm, "Function", "prototype")),
        },
        Kind::Standard => match class(vm, r) {
            "Object" => return Ok(NULL),
            n if abi::TYPED_NAMES.contains(&n) => sys::unsupported("what all classes of typed arrays inherit from"),
            n if n != "Error" && abi::ERRORS.contains(&n) => "Error",
            _ => "Object",
        },
        Kind::Typed => abi::TYPED_NAMES[(vm.shape(r) - abi::shape::TYPED) as usize],
        Kind::Buffer => "ArrayBuffer",
        Kind::Arr => "Array",
        Kind::Map => "Map",
        Kind::Set => "Set",
        Kind::WeakMap => "WeakMap",
        Kind::WeakSet => "WeakSet",
        Kind::Promise => "Promise",
        Kind::Regex => "RegExp",
        _ => sys::unsupported("the prototype of this kind of object"),
    };
    Ok(abi::reference(of(vm, class)))
}
/// Does a value inherit from this?
pub fn is_under(vm: Vm, mut v: V, p: R) -> bool {
    loop {
        v = match above(vm, v) {
            Ok(x) if x != NULL => x,
            _ => return false,
        };
        if v == abi::reference(p) {
            return true;
        }
    }
}
/// What it is as text, or as JSON.
pub fn written(vm: Vm, r: R, json: bool) -> &'static str {
    match class(vm, r) {
        "Array" => if json { "[]" } else { "" },
        "String" => if json { "\"\"" } else { "" },
        "Number" => "0",
        "Boolean" => "false",
        _ if json => "{}",
        "Object" => "[object Object]",
        "Map" => "[object Map]",
        "Set" => "[object Set]",
        "WeakMap" => "[object WeakMap]",
        "WeakSet" => "[object WeakSet]",
        "Promise" => "[object Promise]",
        "ArrayBuffer" => "[object ArrayBuffer]",
        "RegExp" => "/(?:)/",
        c if abi::ERRORS.contains(&c) => c,
        _ => sys::unsupported("the text of what instances of this class inherit from"),
    }
}
/// How `console.log` shows it.
pub fn shown(vm: Vm, r: R) -> (&'static str, &'static str, &'static str) {
    match class(vm, r) {
        "Object" => ("[Object: null prototype] {}", "", ""),
        "Array" => ("Object(0) []", "", ""),
        c if tagged(c) => ("Object [", c, "] {}"),
        c if abi::TYPED_NAMES.contains(&c) => ("TypedArray {}", "", ""),
        c if c != "Error" && abi::ERRORS.contains(&c) => ("[Error [", c, "]]"),
        _ => ("{}", "", ""),
    }
}
