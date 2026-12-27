//! JavaScript's conversions and operators on values of unknown type.

use crate::date;
use crate::dict;
use crate::fail::{self, Say};
use crate::object;
use crate::symbol;
use crate::text;
use crate::vm::*;
use alloc::vec::Vec;
use core::cmp::Ordering;
use ibex4_abi::{self as abi, Kind, shape};

pub fn is_str(vm: Vm, v: V) -> bool {
    is_ref(v) && text::is(vm, v as R)
}
/// An object's value for arithmetic, or with `text` its value as text.
pub fn primitive(vm: Vm, v: V, as_text: bool) -> Res<V> {
    if !is_ref(v) || !object::is_object(vm, v as R) {
        return Ok(v);
    }
    let r = v as R;
    let n = &vm.s().names;
    let plain = object::is_plain(vm, r);
    if !plain && vm.extra(r) == 0 {
        return standard_text(vm, r);
    }
    let order = if as_text { [n.to_string, n.value_of] } else { [n.value_of, n.to_string] };
    // Every object that inherits something has both. The standard `valueOf` gives the object itself, which is no answer.
    for name in order {
        if !object::given(vm, v, name) {
            if name == n.to_string && (!plain || !crate::proto::rootless(vm, r)) {
                return standard_text(vm, r);
            }
            continue;
        }
        let f = object::get(vm, v, name)?;
        if crate::callable(vm, f) {
            let x = crate::call(vm, f, v, &[])?;
            if !is_ref(x) || !object::is_object(vm, x as R) {
                return Ok(x);
            }
        }
    }
    vm.type_error("Cannot convert object to primitive value")
}
/// An object's value where nothing says whether it should be text. It's text only for a date.
pub fn usual(vm: Vm, v: V) -> Res<V> {
    primitive(vm, v, date::is_date(vm, v))
}
/// Is this a function that nobody gave another way to become a number?
fn as_usual(vm: Vm, r: R) -> bool {
    let n = &vm.s().names;
    matches!(vm.kind(r), Kind::Function | Kind::Builtin) && !object::given(vm, abi::reference(r), n.value_of) && !object::given(vm, abi::reference(r), n.to_string)
}
/// Is this a function next to something that is neither text nor an object? Then they are neither equal nor in order.
fn beside(vm: Vm, a: V, b: V) -> bool {
    let simple = |v: V| !is_ref(v) || vm.kind(v as R) == Kind::Oddball;
    is_ref(a) && simple(b) && as_usual(vm, a as R) || is_ref(b) && simple(a) && as_usual(vm, b as R)
}
/// What `toString` gives for an object of a class that doesn't define its own.
pub fn standard_text(vm: Vm, r: R) -> Res<V> {
    let n = &vm.s().names;
    match vm.kind(r) {
        Kind::Object if object::error_kind(vm, r).is_some() => {}
        Kind::Arr | Kind::Typed if object::given(vm, abi::reference(r), n.join) => crate::sys::unsupported("the text of an array with a `join` of its own"),
        Kind::Arr | Kind::Typed => return Ok(abi::reference(join(vm, r, n.comma)?)),
        Kind::Regex => return Ok(abi::reference(crate::regex::written(vm, r).done(vm))),
        Kind::Builtin => {
            let name = object::function_name(vm, r);
            let parts = [text::Text::One(b"function "), text::text(vm, name as R), text::Text::One(b"() { [native code] }")];
            return Ok(abi::reference(text::joined(vm, &parts)));
        }
        Kind::Function => crate::sys::unsupported("turning a function into text"),
        Kind::Standard => return Ok(abi::reference(text::new(vm, crate::standard::written(vm, r, false)))),
        _ => {
            let tag = if n.tag != 0 { object::get(vm, abi::reference(r), n.tag)? } else { object::standard_tag(vm, abi::reference(r)).map_or(UNDEF, abi::reference) };
            return Ok(abi::reference(if is_str(vm, tag) { tagged(vm, tag as R) } else { n.object_text }));
        }
    }
    let part = |name: R, other: R| match object::get(vm, abi::reference(r), name)? {
        UNDEF => Ok(other),
        x => to_str(vm, x),
    };
    let (s, m) = (part(n.name, n.error)?, part(n.message, n.empty)?);
    if text::len(vm, m) == 0 || text::len(vm, s) == 0 {
        return Ok(abi::reference(if text::len(vm, m) == 0 { s } else { m }));
    }
    let mut o = text::Out::default();
    o.text(text::text(vm, s));
    o.ascii(b": ");
    o.text(text::text(vm, m));
    Ok(abi::reference(o.done(vm)))
}
/// What `Object.prototype.toString` gives for any value.
pub fn class_text(vm: Vm, v: V) -> Res<R> {
    let n = &vm.s().names;
    let class = match if is_ref(v) { vm.kind(v as R) } else { Kind::Free } {
        Kind::Oddball if v == UNDEF => "Undefined",
        Kind::Oddball if v == NULL => "Null",
        Kind::Oddball => "Boolean",
        Kind::Free => "Number",
        Kind::Str1 | Kind::Str2 | Kind::Rope => "String",
        Kind::Arr => "Array",
        Kind::Function | Kind::Builtin => "Function",
        Kind::Regex => "RegExp",
        Kind::Object if object::error_kind(vm, v as R).is_some() => "Error",
        Kind::Standard => Some(crate::standard::class(vm, v as R)).filter(|c| matches!(*c, "Array" | "String" | "Number" | "Boolean")).unwrap_or("Object"),
        Kind::Object if date::is(vm, v as R) => "Date",
        Kind::Object if object::is_text(vm, v as R) => "String",
        _ => "Object",
    };
    let tag = match object::standard_tag(vm, v) {
        _ if is_ref(v) && nullish(v) => UNDEF,
        _ if n.tag != 0 => object::get(vm, v, n.tag)?,
        t => t.map_or(UNDEF, abi::reference),
    };
    let tag = if is_str(vm, tag) { tag as R } else { text::new(vm, class) };
    Ok(tagged(vm, tag))
}
fn tagged(vm: Vm, tag: R) -> R {
    text::joined(vm, &[text::Text::One(b"[object "), text::text(vm, tag), text::Text::One(b"]")])
}
/// An array's elements as text. An array inside itself counts as nothing.
pub fn join(vm: Vm, a: R, by: R) -> Res<R> {
    if vm.s().joining.contains(&a) {
        return Ok(vm.s().names.empty);
    }
    vm.room()?;
    vm.s().joining.push(a);
    let r = joined(vm, a, by);
    vm.s().joining.pop();
    r
}
fn joined(vm: Vm, a: R, by: R) -> Res<R> {
    if let Some(r) = crate::join::list(vm, a, by) {
        return Ok(r);
    }
    let mut o = text::Out::default();
    let mut i = 0;
    while i < crate::array::len(vm, a) {
        if i > 0 {
            o.text(text::text(vm, by));
        }
        let x = crate::array::at(vm, a, i);
        if !nullish(x) {
            // See LLP 0038.032 §2 — keep the conversion frames off plain nested arrays.
            let r = x as R;
            let s = if is_ref(x) && vm.kind(r) == Kind::Arr && vm.extra(r) == 0 {
                join(vm, r, vm.s().names.comma)?
            } else {
                to_str(vm, x)?
            };
            o.text(text::text(vm, s));
        }
        i += 1;
    }
    Ok(o.done(vm))
}
pub fn to_number(vm: Vm, v: V) -> Res<f64> {
    if !is_ref(v) {
        return Ok(number(v));
    }
    Ok(match v {
        UNDEF => f64::NAN,
        NULL | FALSE => 0.0,
        TRUE => 1.0,
        _ if text::is(vm, v as R) => crate::letters::number_of(text::text(vm, v as R)),
        _ if symbol::is(vm, v as R) => return vm.type_error("Cannot convert a Symbol value to a number"),
        // Its text is never that of a number.
        _ if as_usual(vm, v as R) => f64::NAN,
        _ => {
            let x = primitive(vm, v, false)?;
            return to_number(vm, x);
        }
    })
}
pub fn to_str(vm: Vm, v: V) -> Res<R> {
    if !is_ref(v) {
        return Ok(crate::num::to_text(vm, number(v)));
    }
    let n = &vm.s().names;
    Ok(match v {
        UNDEF => n.undefined,
        NULL => n.null,
        TRUE => n.true_,
        FALSE => n.false_,
        _ if text::is(vm, v as R) => v as R,
        _ if symbol::is(vm, v as R) => return vm.type_error("Cannot convert a Symbol value to a string"),
        _ => {
            let x = primitive(vm, v, true)?;
            return to_str(vm, x);
        }
    })
}
pub fn truthy(vm: Vm, v: V) -> bool {
    if !is_ref(v) {
        let x = number(v);
        return x != 0.0 && !x.is_nan();
    }
    match v {
        UNDEF | NULL | FALSE | EMPTY => false,
        _ => !text::is(vm, v as R) || text::len(vm, v as R) > 0,
    }
}
/// What `typeof` says of something of this shape, or, for shape 0, of numbers.
pub fn type_name(vm: Vm, s: u32) -> R {
    let n = &vm.s().names;
    match vm.kind_of(s) {
        Kind::Free => n.number,
        Kind::Oddball if s == shape::UNDEF => n.undefined,
        Kind::Oddball if s == shape::NULL => n.object,
        Kind::Oddball => n.boolean,
        Kind::Str1 | Kind::Str2 | Kind::Rope => n.string,
        Kind::Function | Kind::Builtin => n.function,
        Kind::Symbol => n.symbol,
        Kind::BigInt => n.bigint,
        _ => n.object,
    }
}
/// The text of an operand of `+`, where an object's `valueOf` goes first.
pub fn plus_str(vm: Vm, v: V) -> Res<R> {
    let v = usual(vm, v)?;
    to_str(vm, v)
}
pub fn add(vm: Vm, a: V, b: V) -> Res<V> {
    if !is_ref(a) && !is_ref(b) {
        return Ok(num(number(a) + number(b)));
    }
    let (a, b) = (usual(vm, a)?, usual(vm, b)?);
    if is_str(vm, a) || is_str(vm, b) {
        let (a, b) = (to_str(vm, a)?, to_str(vm, b)?);
        return Ok(abi::reference(crate::join::concat(vm, a, b)?));
    }
    Ok(num(to_number(vm, a)? + to_number(vm, b)?))
}
/// `a < b` and the rest, by number: 0 less, 1 at most, 2 greater, 3 at least.
pub fn compare(vm: Vm, a: V, b: V, k: i32) -> Res<bool> {
    if beside(vm, a, b) {
        return Ok(false);
    }
    let (a, b) = (primitive(vm, a, false)?, primitive(vm, b, false)?);
    let o = if is_str(vm, a) && is_str(vm, b) {
        Some(text::compare(vm, a as R, b as R))
    } else {
        to_number(vm, a)?.partial_cmp(&to_number(vm, b)?)
    };
    Ok(match k {
        0 => o == Some(Ordering::Less),
        1 => matches!(o, Some(Ordering::Less | Ordering::Equal)),
        2 => o == Some(Ordering::Greater),
        _ => matches!(o, Some(Ordering::Greater | Ordering::Equal)),
    })
}
pub fn strict_eq(vm: Vm, a: V, b: V) -> bool {
    match (is_ref(a), is_ref(b)) {
        (false, false) => number(a) == number(b),
        (true, true) => a == b || (text::is(vm, a as R) && text::is(vm, b as R) && text::eq(vm, a as R, b as R)),
        _ => false,
    }
}
pub fn loose_eq(vm: Vm, a: V, b: V) -> Res<bool> {
    if strict_eq(vm, a, b) || nullish(a) && nullish(b) {
        return Ok(true);
    }
    if nullish(a) || nullish(b) || beside(vm, a, b) {
        return Ok(false);
    }
    let object = |v: V| is_ref(v) && object::is_object(vm, v as R);
    match (object(a), object(b)) {
        (true, true) => return Ok(false),
        (true, false) => {
            let a = usual(vm, a)?;
            return loose_eq(vm, a, b);
        }
        (false, true) => {
            let b = usual(vm, b)?;
            return loose_eq(vm, a, b);
        }
        _ => {}
    }
    let symbol = |v: V| is_ref(v) && symbol::is(vm, v as R);
    if is_str(vm, a) && is_str(vm, b) || symbol(a) || symbol(b) {
        return Ok(false);
    }
    Ok(to_number(vm, a)? == to_number(vm, b)?)
}
/// `Object.is`, except that zeros are the same.
pub fn same_value_zero(vm: Vm, a: V, b: V) -> bool {
    strict_eq(vm, a, b) || !is_ref(a) && !is_ref(b) && number(a).is_nan() && number(b).is_nan()
}
pub fn instance_of(vm: Vm, v: V, class: V) -> Res<bool> {
    if !is_ref(class) || !matches!(vm.kind(class as R), Kind::Function | Kind::Builtin) {
        let object = is_ref(class) && object::is_object(vm, class as R);
        return vm.type_error(if object { "Right-hand side of 'instanceof' is not callable" } else { "Right-hand side of 'instanceof' is not an object" });
    }
    if !is_ref(v) || !object::is_object(vm, v as R) {
        return Ok(false);
    }
    let r = v as R;
    let bare = "Function has non-object prototype 'undefined' in instanceof check";
    if vm.kind(class as R) == Kind::Builtin {
        let name = crate::builtin::name(vm.w(class as R + 8));
        // Methods and plain functions have no prototype.
        if name.contains(['.', '#']) || !name.as_bytes()[0].is_ascii_uppercase() {
            return vm.type_error(bare);
        }
        // What takes the place of a built-in class for others to extend.
        if abi::is_base(name) && crate::standard::extends(vm, r, name) {
            return Ok(true);
        }
        return Ok(match (name, vm.kind(r)) {
            ("Object", Kind::Object) => !crate::proto::rootless(vm, r),
            ("Object", Kind::Standard) => crate::standard::class(vm, r) != "Object",
            ("Error", Kind::Standard) => crate::standard::class(vm, r) != "Error" && abi::ERRORS.contains(&crate::standard::class(vm, r)),
            ("Object", _) => true,
            ("Function", k) => matches!(k, Kind::Function | Kind::Builtin) && abi::reference(r) != crate::builtin::part_value(vm, "Function", "prototype"),
            ("Array", k) => k == Kind::Arr,
            ("Map", k) => k == Kind::Map,
            ("Set", k) => k == Kind::Set,
            ("WeakMap", k) => k == Kind::WeakMap,
            ("WeakSet", k) => k == Kind::WeakSet,
            ("Promise", k) => k == Kind::Promise,
            ("ArrayBuffer", k) => k == Kind::Buffer,
            ("RegExp", k) => k == Kind::Regex,
            (n, Kind::Typed) => abi::TYPED_NAMES[(vm.shape(r) - abi::shape::TYPED) as usize] == n,
            _ => object::error_kind(vm, r).is_some_and(|k| name == "Error" || abi::ERRORS[k] == name),
        });
    }
    if object::told(vm, class as R).2 == abi::FN_BOUND {
        crate::sys::unsupported("`instanceof` with a function that `bind` gave");
    }
    match crate::proto::of(vm, class as R) {
        None => Ok(false),
        Some(p) if is_ref(p) && object::is_object(vm, p as R) => Ok(crate::proto::is_under(vm, r, p as R)),
        Some(p) => fail::fail(vm, fail::TYPE, &[Say::Text("Function has non-object prototype '"), Say::Value(p), Say::Text("' in instanceof check")]),
    }
}

/// Is this no text, or one that can be a number written out?
pub fn is_numeral(vm: Vm, x: V) -> bool {
    if !is_str(vm, x) {
        return true;
    }
    let s = text::view(vm, x as R);
    let word = |w: &str| s.len() == w.len() && w.bytes().enumerate().all(|(i, c)| s.at(i) == c as u16);
    s.len() > 0 && (s.at(0) == b'-' as u16 || (b'0' as u16..=b'9' as u16).contains(&s.at(0))) || word("NaN") || word("Infinity")
}
pub const TEXT: u32 = 5;
pub const OBJECT: u32 = 8;
/// The kind of a value as the compiler's types number them.
pub fn kind(vm: Vm, x: V) -> u32 {
    if !is_ref(x) {
        return 4;
    }
    match x as R {
        abi::UNDEF => 0,
        abi::NULL => 1,
        abi::TRUE => 2,
        abi::FALSE => 3,
        abi::EMPTY => 9,
        _ if is_str(vm, x) => TEXT,
        r if symbol::is(vm, r) => 6,
        r if vm.shape(r) == shape::BIGINT => 7,
        _ => OBJECT,
    }
}
/// Stops a program that was built to check itself when a value isn't what the compiler worked out.
pub fn check_type(vm: Vm, x: V, what: u32, (lo, hi): (f64, f64), (shaped, named): (bool, bool), (f, v): (i32, i32)) {
    let has = |bit: u32| what >> bit & 1 != 0;
    let kind = kind(vm, x);
    let ok = if !is_ref(x) {
        let n = number(x);
        let fits = if n.is_nan() {
            has(17)
        } else if n == 0.0 && n.is_sign_negative() {
            has(18)
        } else {
            lo <= n && n <= hi && (!has(16) || n.is_infinite() || crate::num::trunc(n) == n)
        };
        has(4) && fits
    } else {
        has(kind) && (kind != TEXT || named) && (kind != OBJECT || shaped)
    };
    if !ok {
        let list = [f, v, what as i32].map(|n| n as f64).into_iter().chain([lo, hi]).map(num);
        let x = if x == abi::reference(abi::EMPTY) { abi::reference(text::new(vm, "no value")) } else { x };
        let _ = crate::show::log(vm, 2, &list.chain([x]).collect::<Vec<V>>(), 0);
        crate::sys::die("the last of these isn't what the compiler worked out (function, value, type, range)");
    }
}

// ----- elements by any key -----
/// The array index that a key is, if it's a number that is one.
#[inline]
pub fn spot(k: V) -> Option<u32> {
    if is_ref(k) { None } else { int32(k).filter(|&i| i >= 0).map(|i| i as u32) }
}
pub fn get_elem(vm: Vm, v: V, k: V) -> Res<V> {
    if is_ref(v) {
        let r = v as R;
        if let Some(x) = object::quick_get(vm, r, k).or_else(|| object::plain_get(vm, r, k)) {
            return Ok(x);
        }
        if let Some(i) = spot(k) {
            match vm.kind(r) {
                Kind::Arr | Kind::Typed => return Ok(crate::array::at(vm, r, i)),
                Kind::Str1 | Kind::Str2 | Kind::Rope => {
                    let t = text::text(vm, r);
                    return Ok(if (i as usize) < t.len() { abi::reference(text::one(vm, t.at(i as usize))) } else { UNDEF });
                }
                _ => {}
            }
        }
        if nullish(v) {
            return fail::nullish(vm, v, Some(k), false);
        }
    }
    let k = primitive(vm, k, true)?;
    if is_ref(v) && dict::is(vm, v as R) {
        return Ok(dict::get(vm, v as R, dict::key(vm, k)?));
    }
    let name = object::key(vm, k)?;
    object::get(vm, v, name)
}
/// The same, under a name that the compiler knows nothing about, so that its types leave out most built-in methods.
pub fn get_any(vm: Vm, v: V, k: V) -> Res<V> {
    let x = get_elem(vm, v, k)?;
    if is_ref(x) && vm.kind(x as R) == Kind::Builtin {
        let name = object::key(vm, k)?;
        let n = &vm.s().names;
        let usual = is_ref(v) && object::is_plain(vm, v as R) && (name == n.to_string || name == n.has_own);
        if !usual && !object::given(vm, v, name) {
            crate::sys::unsupported("reading a built-in method under a name computed at run time");
        }
    }
    Ok(x)
}
pub fn set_elem(vm: Vm, v: V, k: V, x: V, define: bool) -> Res<()> {
    if is_ref(v) {
        if object::quick_set(vm, v as R, k, x) || object::is_name(vm, k) && object::again(vm, v as R, k as R, x, define) {
            return Ok(());
        }
        if let (Some(i), Kind::Arr | Kind::Typed) = (spot(k), vm.kind(v as R)) {
            return crate::array::set_at(vm, v as R, i, x);
        }
        if nullish(v) {
            return fail::nullish(vm, v, Some(k), true);
        }
    }
    let k = primitive(vm, k, true)?;
    if is_ref(v) && dict::is(vm, v as R) {
        let k = dict::key(vm, k)?;
        if define { dict::put(vm, v as R, k, x) } else { dict::assign(vm, v as R, k, x) }
        return Ok(());
    }
    let name = object::key(vm, k)?;
    object::set(vm, v, name, x, define)
}
pub fn delete(vm: Vm, v: V, k: V) -> Res<bool> {
    if nullish(v) {
        return fail::to_object(vm);
    }
    let k = primitive(vm, k, true)?;
    if !is_ref(v) || !object::is_object(vm, v as R) {
        let name = object::key(vm, k)?;
        let its = is_str(vm, v) && (name == vm.s().names.length || object::index(vm, name).is_some_and(|i| (i as usize) < text::len(vm, v as R)));
        return if its { fail::fail(vm, fail::TYPE, &[Say::Text("Cannot delete property '"), Say::Value(abi::reference(name)), Say::Text("' of [object String]")]) } else { Ok(true) };
    }
    if dict::is(vm, v as R) {
        dict::delete(vm, v as R, dict::key(vm, k)?);
        return Ok(true);
    }
    let (r, name) = (v as R, object::key(vm, k)?);
    if vm.kind(r) == Kind::Arr {
        if let Some(i) = object::index(vm, name) {
            crate::frozen::remove(vm, r, i)?;
            if i < crate::array::len(vm, r) {
                crate::array::put(vm, r, i, EMPTY);
            }
            return Ok(true);
        }
        if name == vm.s().names.length {
            return vm.type_error("Cannot delete property 'length' of [object Array]");
        }
    }
    if object::is_plain(vm, r) {
        if let Some(s) = object::own(vm, r, name) {
            if s.attrs & object::FIXED != 0 {
                return fail::fail(vm, fail::TYPE, &[Say::Text("Cannot delete property '"), Say::Value(abi::reference(name)), Say::Text("' of "), Say::Value(v)]);
            }
            object::remove(vm, r, name);
        } else if object::has_own(vm, r, name) && name == vm.s().names.prototype {
            return fail::fail(vm, fail::TYPE, &[Say::Text("Cannot delete property 'prototype' of "), Say::Value(v)]);
        }
    } else {
        if vm.kind(r) == Kind::Standard && object::has_own(vm, r, name) {
            crate::sys::unsupported("changing what a built-in class has for its instances");
        }
        object::remove_added(vm, r, name);
    }
    Ok(true)
}
/// Text as UTF-8, for output.
pub fn utf8(vm: Vm, r: R) -> Vec<u8> {
    let mut o = Vec::new();
    text::text(vm, r).utf8(&mut o);
    o
}
