//! Errors that say what went wrong in the same words as V8 where that's possible.

use crate::ops::to_str;
use crate::text::{self, Out};
use crate::vm::*;
use crate::{object, symbol, sys};
use ibex4_abi::{self as abi, Kind};

/// A piece of a message.
#[derive(Clone, Copy)]
pub enum Say {
    Text(&'static str),
    /// A value, or its class if it's an object.
    Value(V),
}
use Say::*;

pub const TYPE: i32 = 1;
pub const RANGE: i32 = 2;
pub const URI: i32 = 6;

pub fn fail<T>(vm: Vm, kind: i32, parts: &[Say]) -> Res<T> {
    let Err(e) = say(vm, kind, parts);
    Err(e)
}
fn say(vm: Vm, kind: i32, parts: &[Say]) -> Res<core::convert::Infallible> {
    let mut o = Out::default();
    for p in parts {
        match *p {
            Text(s) => o.ascii(s.as_bytes()),
            Value(v) => write(vm, &mut o, v),
        }
    }
    let m = o.done(vm);
    let e = object::new_error(vm, kind, abi::reference(m));
    vm.throw(abi::reference(e))
}
/// Writes a value without running any of the program.
fn write(vm: Vm, o: &mut Out, v: V) {
    if is_ref(v) && symbol::is(vm, v as R) {
        return symbol::write(vm, o, v as R);
    }
    if !is_ref(v) || !object::is_object(vm, v as R) {
        return if let Ok(s) = to_str(vm, v) { o.text(text::text(vm, s)) };
    }
    match vm.kind(v as R) {
        Kind::Arr => o.ascii(b"[object Array]"),
        Kind::Standard if crate::standard::class(vm, v as R) == "Array" => o.ascii(b"[object Array]"),
        Kind::Regex => o.ascii(b"[object RegExp]"),
        kind @ (Kind::Iter | Kind::Generator | Kind::Stream | Kind::Typed) => {
            o.ascii(b"[object ");
            o.ascii(if kind == Kind::Typed { abi::TYPED_NAMES[(vm.shape(v as R) - abi::shape::TYPED) as usize] } else { crate::map::tag(vm, v as R) }.as_bytes());
            o.push(b']' as u16);
        }
        Kind::Function | Kind::Builtin => {
            let n = object::function_name(vm, v as R);
            o.ascii(b"function ");
            o.text(text::text(vm, n as R));
        }
        Kind::Object if object::error_kind(vm, v as R).is_some() => {
            let n = &vm.s().names;
            // Anything but text is left out.
            let part = |name: R| object::lookup(vm, v as R, name).filter(|s| s.attrs & object::ACCESSOR == 0).map(|s| s.get(vm)).filter(|&x| is_ref(x) && text::is(vm, x as R)).map_or(n.empty, |x| x as R);
            let (name, message) = (part(n.name), part(n.message));
            o.text(text::text(vm, name));
            if text::len(vm, name) != 0 && text::len(vm, message) != 0 {
                o.ascii(b": ");
            }
            o.text(text::text(vm, message));
        }
        Kind::Object if nameless(vm, v) => o.ascii(b"[object Object]"),
        _ => {
            o.ascii(b"#<");
            made(vm, o, v as R);
            o.push(b'>' as u16);
        }
    }
}
/// Is this an object whose constructor V8 doesn't look for, or doesn't find?
fn nameless(vm: Vm, v: V) -> bool {
    let n = &vm.s().names;
    let made = constructor(vm, v as R);
    crate::proto::rootless(vm, v as R) || object::given(vm, v, n.to_string) || made.is_some_and(|f| !crate::callable(vm, f) || text::len(vm, object::function_name(vm, f as R) as R) == 0)
}
/// The value of an object's own property `constructor`.
fn constructor(vm: Vm, r: R) -> Option<V> {
    object::own(vm, r, vm.s().names.constructor).filter(|s| s.attrs & object::ACCESSOR == 0).map(|s| s.get(vm))
}
fn made(vm: Vm, o: &mut Out, r: R) {
    let own = if vm.kind(r) == Kind::Object { constructor(vm, r) } else { None };
    let class = match own {
        Some(f) if crate::callable(vm, f) => object::function_name(vm, f as R) as R,
        // It can be a prototype.
        _ if vm.kind(r) == Kind::Object => object::class_from(vm, r),
        _ => 0,
    };
    match vm.kind(r) {
        _ if class != 0 => o.text(text::text(vm, class)),
        Kind::Map => o.ascii(b"Map"),
        Kind::Set => o.ascii(b"Set"),
        Kind::WeakMap => o.ascii(b"WeakMap"),
        Kind::WeakSet => o.ascii(b"WeakSet"),
        Kind::Regex => o.ascii(b"RegExp"),
        Kind::Promise => o.ascii(b"Promise"),
        Kind::Buffer => o.ascii(b"ArrayBuffer"),
        Kind::Standard => o.ascii(crate::standard::class(vm, r).as_bytes()),
        Kind::Arr => o.ascii(b"Array"),
        Kind::Typed => o.ascii(abi::TYPED_NAMES[(vm.shape(r) - abi::shape::TYPED) as usize].as_bytes()),
        _ => match object::error_kind(vm, r) {
            Some(k) => o.ascii(abi::ERRORS[k].as_bytes()),
            None => o.ascii(b"Object"),
        },
    }
}
/// What to call a property key, without running any of the program.

/// A property of null or undefined can't be read, or written. The key may not be known.
pub fn nullish<T>(vm: Vm, v: V, name: Option<V>, set: bool) -> Res<T> {
    let (what, how) = if set { ("Cannot set properties of ", " (setting '") } else { ("Cannot read properties of ", " (reading '") };
    // V8 leaves out the keys that would run code to become text.
    let iterator = vm.s().names.iterator;
    if !set && iterator != 0 && name == Some(abi::reference(iterator)) {
        return not_iterable(vm, v, 0);
    }
    match name.filter(|&k| !is_ref(k) || !matches!(vm.kind(k as R), Kind::Arr | Kind::Typed | Kind::Regex)) {
        Some(k) => fail(vm, TYPE, &[Text(what), Value(v), Text(how), Value(k), Text("')")]),
        None => fail(vm, TYPE, &[Text(what), Value(v)]),
    }
}
/// The same for a pattern. `name` is how the program writes the value; it's empty for an argument.
pub fn destructure<T>(vm: Vm, v: V, first: Option<V>, name: R) -> Res<T> {
    let name = match v {
        _ if text::len(vm, name) > 0 => Value(abi::reference(name)),
        UNDEF => Text("undefined"),
        _ => Text("object null"),
    };
    match first {
        Some(k) => fail(vm, TYPE, &[Text("Cannot destructure property '"), Value(k), Text("' of '"), name, Text("' as it is "), Value(v), Text(".")]),
        None => fail(vm, TYPE, &[Text("Cannot destructure '"), name, Text("' as it is "), Value(v), Text(".")]),
    }
}
pub fn to_object<T>(vm: Vm) -> Res<T> {
    vm.type_error("Cannot convert undefined or null to object")
}
/// A value the program has no name for: `number 5`, `string "a"`, `object null`, `object`.
fn described(vm: Vm, v: V) -> [Say; 3] {
    let kind = if is_ref(v) { vm.kind(v as R) } else { Kind::Free };
    match kind {
        _ if v == UNDEF => [Text("undefined"), Text(""), Text("")],
        _ if v == NULL => [Text("object null"), Text(""), Text("")],
        Kind::Free => [Text("number "), Value(v), Text("")],
        Kind::Oddball => [Text("boolean "), Value(v), Text("")],
        Kind::Str1 | Kind::Str2 | Kind::Rope => [Text("string \""), Value(v), Text("\"")],
        Kind::Function | Kind::Builtin => [Text("function"), Text(""), Text("")],
        Kind::Symbol => [Text("symbol"), Text(""), Text("")],
        _ => [Text("object"), Text(""), Text("")],
    }
}
/// `name` is what the program calls it, if that's known.
pub fn not_function<T>(vm: Vm, f: V, name: R) -> Res<T> {
    if name != 0 {
        return fail(vm, TYPE, &[Value(abi::reference(name)), Text(" is not a function")]);
    }
    let [a, b, c] = described(vm, f);
    fail(vm, TYPE, &[a, b, c, Text(" is not a function")])
}
pub fn not_constructor<T>(vm: Vm, f: V, name: R) -> Res<T> {
    fail(vm, TYPE, &[Value(if name != 0 { abi::reference(name) } else { f }), Text(" is not a constructor")])
}
pub fn not_parent<T>(vm: Vm, v: V) -> Res<T> {
    fail(vm, TYPE, &[Text("Class extends value "), Value(v), Text(" is not a constructor or null")])
}
/// A method that needs an object of its own class.
pub fn not_receiver<T>(vm: Vm, v: V, method: R) -> Res<T> {
    // Those of some classes are such objects themselves.
    if is_ref(v) && (vm.kind(v as R) == Kind::Standard || v == crate::builtin::part_value(vm, "Function", "prototype")) {
        crate::sys::unsupported("calling a method of a built-in class on what its instances inherit from");
    }
    // Some say it in a sentence of their own.
    if text::text(vm, method).iter().last() == Some(b'.' as u16) {
        return fail(vm, TYPE, &[Value(abi::reference(method))]);
    }
    fail(vm, TYPE, &[Text("Method "), Value(abi::reference(method)), Text(" called on incompatible receiver "), Value(v)])
}
pub fn no_throw<T>(vm: Vm) -> Res<T> {
    vm.type_error("The iterator does not provide a 'throw' method.")
}
pub fn not_iterable<T>(vm: Vm, v: V, name: R) -> Res<T> {
    if name != 0 {
        return fail(vm, TYPE, &[Value(abi::reference(name)), Text(" is not iterable")]);
    }
    let [a, b, c] = described(vm, v);
    fail(vm, TYPE, &[a, b, c, Text(" is not iterable (cannot read property Symbol(Symbol.iterator))")])
}
/// The same for `...v`, in the arguments of a call or in an array.
pub fn not_spread<T>(vm: Vm, v: V, name: R, call: bool) -> Res<T> {
    match () {
        _ if !call => not_iterable(vm, v, name),
        _ if !crate::vm::nullish(v) => vm.type_error("Spread syntax requires ...iterable[Symbol.iterator] to be a function"),
        _ => {
            let what = if name != 0 { abi::reference(name) } else { v };
            fail(vm, TYPE, &[Value(what), Text(" is not iterable (cannot read property "), Value(v), Text(")")])
        }
    }
}
/// Raises an error unless `f` can be called. `what` is one of `abi::NEED_CALLBACK`...
pub fn need(vm: Vm, f: V, what: u32) -> Res<()> {
    if crate::callable(vm, f) || what & abi::NEED_MAYBE != 0 && f == UNDEF {
        return Ok(());
    }
    match what {
        abi::NEED_RESOLVER => fail(vm, TYPE, &[Text("Promise resolver "), Value(f), Text(" is not a function")]),
        abi::NEED_ORDER => fail(vm, TYPE, &[Text("The comparison function must be either a function or undefined: "), Value(f)]),
        abi::NEED_VALUE => fail(vm, TYPE, &[Value(f), Text(" is not a function")]),
        _ => not_function(vm, f, 0),
    }
}
/// The error Node gives for a timer's or a microtask's function.
pub fn not_callback<T>(vm: Vm, f: V) -> Res<T> {
    let mut o = Out::default();
    let kind = if is_ref(f) { vm.kind(f as R) } else { Kind::Free };
    match kind {
        _ if f == UNDEF || f == NULL => {}
        Kind::Free => o.ascii(b"type number ("),
        Kind::Oddball => o.ascii(b"type boolean ("),
        Kind::Str1 | Kind::Str2 | Kind::Rope => o.ascii(b"type string ("),
        Kind::Symbol => o.ascii(b"type symbol ("),
        _ => {
            o.ascii(b"an instance of ");
            made(vm, &mut o, f as R);
        }
    }
    if !(is_ref(f) && object::is_object(vm, f as R)) {
        crate::show::inspect(vm, &mut o, f)?;
        if f != UNDEF && f != NULL {
            o.ascii(b")");
        }
    }
    let what = o.done(vm);
    fail(vm, TYPE, &[Text("The \"callback\" argument must be of type function. Received "), Value(abi::reference(what))])
}
/// A property that can't be assigned to, because it never changes or has no setter.
pub fn fixed<T>(vm: Vm, v: V, name: R, getter: bool) -> Res<T> {
    let name = abi::reference(name);
    if getter {
        // The object that has the getter, which can be a prototype.
        let mut v = v;
        while is_ref(v) && matches!(vm.kind(v as R), Kind::Object | Kind::Function) && object::held(vm, v as R, name as R).is_none() {
            v = abi::reference(object::proto(vm, v as R));
        }
        let on = if is_ref(v) && matches!(vm.kind(v as R), Kind::Typed | Kind::Regex) { Text("[object Object]") } else { Value(v) };
        return fail(vm, TYPE, &[Text("Cannot set property "), Value(name), Text(" of "), on, Text(" which has only a getter")]);
    }
    let v = if is_ref(v) && vm.kind(v as R) == Kind::Function { Text("function") } else { Value(v) };
    fail(vm, TYPE, &[Text("Cannot assign to read only property '"), Value(name), Text("' of object '"), v, Text("'")])
}
/// Assigning a property of a number, a boolean, a symbol or a string.
pub fn on_primitive<T>(vm: Vm, v: V, name: R) -> Res<T> {
    let kind = match if is_ref(v) { vm.kind(v as R) } else { Kind::Free } {
        Kind::Free => "number",
        Kind::Oddball => "boolean",
        Kind::Symbol => "symbol",
        _ => "string",
    };
    let there = kind == "symbol" && name == vm.s().names.tag || kind == "string" && (name == vm.s().names.length || object::index(vm, name).is_some_and(|i| (i as usize) < text::len(vm, v as R)));
    let (what, on) = if there { ("Cannot assign to read only property '", "' of ") } else { ("Cannot create property '", "' on ") };
    fail(vm, TYPE, &[Text(what), Value(abi::reference(name)), Text(on), Text(kind), Text(" '"), Value(v), Text("'")])
}
/// Something the language has and this runtime doesn't.
pub fn missing(vm: Vm, name: R) -> ! {
    let mut s = b"the standard property `".to_vec();
    let mut o = Out::default();
    if symbol::is(vm, name) { symbol::write(vm, &mut o, name) } else { o.text(text::text(vm, name)) }
    text::text(vm, o.done(vm)).utf8(&mut s);
    s.push(b'`');
    sys::unsupported(&alloc::string::String::from_utf8_lossy(&s));
}
