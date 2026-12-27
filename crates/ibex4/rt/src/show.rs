//! `console.log`: values as text for people.

use crate::num::Buf;
use crate::object;
use crate::symbol;
use crate::text::{self, Out, Text};
use crate::vm::*;
use crate::{array, json, letters, map, ops, sys};
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind};

pub fn log(vm: Vm, fd: i32, a: &[V], indent: usize) -> Res<()> {
    let mut o = Out::default();
    let done = if a.len() > 1 && ops::is_str(vm, a[0]) { fill(vm, &mut o, a)? } else { 0 };
    for (i, &v) in a.iter().enumerate().skip(done) {
        if i > 0 {
            o.ascii(b" ");
        }
        if ops::is_str(vm, v) {
            o.text(text::text(vm, v as R));
        } else {
            inspect(vm, &mut o, v)?;
        }
    }
    let mut bytes = Vec::new();
    let r = o.done(vm);
    text::text(vm, r).utf8(&mut bytes);
    print(fd, bytes, indent);
    Ok(())
}
/// Prints some lines, each this far to the right.
pub fn print(fd: i32, mut bytes: Vec<u8>, indent: usize) {
    if indent > 0 {
        let mut out = Vec::new();
        for (i, line) in bytes.split(|&c| c == b'\n').enumerate() {
            out.extend((i > 0).then_some(b'\n'));
            out.extend(core::iter::repeat_n(b' ', indent));
            out.extend_from_slice(line);
        }
        bytes = out;
    }
    bytes.push(b'\n');
    sys::print(fd, &bytes);
}
/// Writes a text with the values after it wherever `%s` or the like asks for one. Gives how many of all of them it used.
fn fill(vm: Vm, o: &mut Out, a: &[V]) -> Res<usize> {
    let t = text::text(vm, a[0] as R);
    let (mut used, mut from, mut i) = (1, 0, 0);
    while let Some(p) = t.find(Text::One(b"%"), i).filter(|p| p + 1 < t.len()) {
        let c = t.at(p + 1);
        i = p + 2;
        let known = c < 128 && b"sdifjoOc".contains(&(c as u8));
        if c != 37 && (used == a.len() || !known) {
            continue;
        }
        o.text(t.part(from, p + (c == 37) as usize));
        from = i;
        if c == 37 {
            continue;
        }
        let x = a[used];
        used += 1;
        let is_symbol = is_ref(x) && symbol::is(vm, x as R);
        match c as u8 {
            b's' if !is_ref(x) || object::is_object(vm, x as R) && !crate::callable(vm, x) && !has_text(vm, x)? => show(vm, o, x, 0)?,
            b's' if is_symbol => symbol::write(vm, o, x as R),
            b's' => o.text(text::text(vm, ops::to_str(vm, x)?)),
            b'd' | b'i' | b'f' if is_symbol => o.ascii(b"NaN"),
            b'd' => show(vm, o, num(ops::to_number(vm, x)?), 0)?,
            k @ (b'i' | b'f') => {
                let s = text::text(vm, ops::to_str(vm, x)?);
                show(vm, o, num(if k == b'i' { letters::parse_int(s, 0) } else { letters::parse_float(s) }), 0)?;
            }
            b'j' => match json::stringify(vm, x, UNDEF, UNDEF) {
                Err(Thrown) if is_circular(vm)? => o.ascii(b"[Circular]"),
                r => o.text(text::text(vm, ops::to_str(vm, r?)?)),
            },
            b'O' => inspect(vm, o, x)?,
            b'o' => sys::unsupported("`%o` in what `console.log` prints"),
            _ => {}
        }
    }
    o.text(t.part(from, t.len()));
    Ok(used)
}
/// Did the program say how an object turns into text?
fn has_text(vm: Vm, v: V) -> Res<bool> {
    let name = vm.s().names.to_string;
    Ok(object::given(vm, v, name) && crate::callable(vm, object::get(vm, v, name)?))
}
/// Was the last exception about an object that contains itself?
fn is_circular(vm: Vm) -> Res<bool> {
    let e = vm.d(abi::vm::EXC);
    if !is_ref(e) || nullish(e) || !object::is_object(vm, e as R) || object::error_kind(vm, e as R).is_none() {
        return Ok(false);
    }
    let m = object::get(vm, e, vm.s().names.message)?;
    Ok(ops::is_str(vm, m) && text::text(vm, m as R).same(Text::One(json::CIRCULAR.as_bytes())))
}
fn is_name(t: Text) -> bool {
    t.len() > 0 && t.iter().enumerate().all(|(i, c)| c < 128 && ((c as u8).is_ascii_alphabetic() || c == 36 || c == 95 || i > 0 && (c as u8).is_ascii_digit()))
}
fn quote(o: &mut Out, t: Text) {
    let has = |c: u16| t.iter().any(|x| x == c);
    let q = if !has(39) { 39 } else if !has(34) { 34 } else if !has(96) { 96 } else { 39 };
    let code = |o: &mut Out, kind: u8, c: u16, digits: &[u8; 16]| {
        o.ascii(&[92, kind]);
        let n = if kind == b'x' { 2 } else { 4 };
        (0..n).rev().for_each(|i| o.push(digits[c as usize >> (4 * i) & 15] as u16));
    };
    o.push(q);
    let mut i = 0;
    while i < t.len() {
        let (c, (p, n)) = (t.at(i), t.point(i));
        i += n;
        match c {
            10 => o.ascii(b"\\n"),
            9 => o.ascii(b"\\t"),
            13 => o.ascii(b"\\r"),
            8 => o.ascii(b"\\b"),
            12 => o.ascii(b"\\f"),
            92 => o.ascii(b"\\\\"),
            0..32 | 127..160 => code(o, b'x', c, b"0123456789ABCDEF"),
            0xD800..0xE000 if n == 1 => code(o, b'u', c, b"0123456789abcdef"),
            c if c == q => {
                o.push(92);
                o.push(c);
            }
            _ => o.point(p),
        }
    }
    o.push(q);
}
/// The longest line an object is put on.
const LINE: usize = 80;

/// Writes a value the way it prints inside an object.
pub fn inspect(vm: Vm, o: &mut Out, v: V) -> Res<()> {
    show(vm, o, v, 2)
}
fn show(vm: Vm, o: &mut Out, v: V, depth: usize) -> Res<()> {
    Show { vm, depth, path: Vec::new(), indent: 0, last: 0, circular: Vec::new() }.value(o, v)
}
struct Show {
    vm: Vm,
    /// Objects in more objects than this are only named.
    depth: usize,
    /// The objects being printed, from the outside in.
    path: Vec<R>,
    indent: usize,
    /// How deep the last object to be opened was.
    last: usize,
    /// Objects that contain themselves.
    circular: Vec<R>,
}
impl Show {
    fn value(&mut self, o: &mut Out, v: V) -> Res<()> {
        let vm = self.vm;
        if !is_ref(v) {
            let x = number(v);
            if x == 0.0 && x.is_sign_negative() {
                o.ascii(b"-");
            }
            o.ascii(Buf::of(x).get());
            return Ok(());
        }
        // Nobody sees that it's a proxy.
        let r = crate::proxy::target(vm, v as R);
        let v = abi::reference(r);
        let kind = vm.kind(self.held(r));
        match kind {
            Kind::Str1 | Kind::Str2 | Kind::Rope => quote(o, text::text(vm, r)),
            Kind::Symbol => symbol::write(vm, o, r),
            Kind::Oddball => {
                let s = ops::to_str(vm, v)?;
                o.text(text::text(vm, s));
            }
            Kind::Standard => {
                let (a, b, c) = crate::standard::shown(vm, r);
                [a, b, c].iter().for_each(|x| o.ascii(x.as_bytes()));
            }
            Kind::Builtin | Kind::Function if self.shown(r).is_empty() => self.function(o, r),
            Kind::Iter | Kind::Generator | Kind::Stream if map::over_table(vm, r).is_none() => {
                o.ascii(b"Object [");
                o.ascii(map::tag(vm, r).as_bytes());
                o.ascii(b"] {}");
            }
            Kind::Regex if object::added_names(vm, r).is_empty() => o.join(crate::regex::written(vm, r)),
            Kind::Object if crate::date::is(vm, r) && self.shown(r).is_empty() => self.date(o, r),
            Kind::Object if object::is_text(vm, r) && self.shown(r).is_empty() => self.boxed(o, r),
            _ if self.path.contains(&r) => {
                let i = self.circular.iter().position(|&x| x == r).unwrap_or(self.circular.len());
                if i == self.circular.len() {
                    self.circular.push(r);
                }
                o.ascii(b"[Circular *");
                int(o, i as u32 + 1);
                o.ascii(b"]");
            }
            Kind::Object if self.is_error(r) && self.shown(r).is_empty() => o.join(self.error(v)?),
            // Too deep to say more, unless there's nothing more to say.
            Kind::Object if self.path.len() > self.depth && !self.is_empty(r, kind) && self.is_orphan(r) => self.orphan(o, r),
            _ if self.path.len() > self.depth && !self.is_empty(r, kind) => {
                let class = crate::proto::maker(vm, r);
                let name = match kind {
                    _ if class != 0 && self.held(r) != r => text::text(vm, class),
                    Kind::Arr => Text::One(b"Array"),
                    Kind::Map => Text::One(b"Map"),
                    Kind::Set => Text::One(b"Set"),
                    Kind::WeakMap => Text::One(b"WeakMap"),
                    Kind::WeakSet => Text::One(b"WeakSet"),
                    Kind::Promise => Text::One(b"Promise"),
                    Kind::Buffer => Text::One(b"ArrayBuffer"),
                    Kind::Function => Text::One(b"Function"),
                    Kind::Typed => Text::One(abi::TYPED_NAMES[(vm.shape(r) - abi::shape::TYPED) as usize].as_bytes()),
                    _ if class != 0 => text::text(vm, class),
                    Kind::Object => Text::One(object::error_kind(vm, r).map_or("Object", |k| abi::ERRORS[k]).as_bytes()),
                    _ => Text::One(b"Object"),
                };
                o.ascii(b"[");
                o.text(name);
                if kind == Kind::Iter {
                    o.ascii(b" [");
                    o.ascii(map::tag(vm, r).as_bytes());
                    o.ascii(b"]");
                }
                self.tagged(o, r, name);
                o.ascii(b"]");
            }
            _ => {
                self.path.push(r);
                if !self.is_empty(r, kind) {
                    self.last = self.path.len();
                }
                let done = self.object(o, v, r, kind);
                self.path.pop();
                return done;
            }
        }
        Ok(())
    }
    /// The object itself, or the collection in one of a class that extends a built-in class of collections.
    fn held(&self, r: R) -> R {
        if object::native(self.vm, r).is_some_and(abi::is_base) && !object::is_text(self.vm, r) { object::inner(self.vm, r) as R } else { r }
    }
    /// What an object's class calls itself, or what it's called otherwise.
    fn class(&self, r: R, or: &'static str) -> Text {
        let class = crate::proto::maker(self.vm, r);
        if self.held(r) != r && class != 0 { text::text(self.vm, class) } else { Text::One(or.as_bytes()) }
    }
    fn is_empty(&self, r: R, kind: Kind) -> bool {
        let none = match kind {
            Kind::Arr | Kind::Typed => array::len(self.vm, r) == 0,
            Kind::Map | Kind::Set => self.vm.w(self.held(r) + abi::MAP_SIZE) == 0,
            k => k == Kind::Object && object::native(self.vm, r).is_none(),
        };
        none && self.shown(r).is_empty()
    }
    /// A date, with the name of its class if that's another one.
    fn date(&self, o: &mut Out, r: R) {
        let (vm, class) = (self.vm, crate::proto::maker(self.vm, r));
        let name = if class != 0 { text::text(vm, class) } else { Text::One(b"Date") };
        if !name.same(Text::One(b"Date")) || self.tag(r).is_some() {
            o.text(name);
            self.tagged(o, r, name);
            o.ascii(b" ");
        }
        crate::date::write(vm, o, crate::date::time_of(vm, r), 4);
    }
    /// What `new String` made.
    fn boxed(&self, o: &mut Out, r: R) {
        let vm = self.vm;
        if !text::text(vm, crate::proto::maker(vm, r)).same(Text::One(b"String")) || self.tag(r).is_some() {
            sys::unsupported("printing an object of a class that extends `String`");
        }
        o.ascii(b"[String: ");
        quote(o, text::text(vm, object::inner(vm, r) as R));
        o.ascii(b"]");
    }
    /// What an object of one of the language's own classes written in JavaScript has to say.
    fn native(&mut self, r: R) -> Res<Vec<Out>> {
        let vm = self.vm;
        if object::native(vm, r) != Some("DataView") {
            return Ok(Vec::new());
        }
        let b = object::inner(vm, r) as R;
        let about = [("[byteLength]: ", array::len(vm, b) as f64), ("[byteOffset]: ", crate::typed::offset(vm, b) as f64)];
        let mut all: Vec<(&str, V)> = about.map(|(name, n)| (name, num(n))).to_vec();
        all.push(("[buffer]: ", abi::reference(crate::typed::buffer(vm, b))));
        let mut out = Vec::new();
        for (name, x) in all {
            let mut p = Out::default();
            p.ascii(name.as_bytes());
            let x = self.item(x)?;
            p.join(x);
            out.push(p);
        }
        Ok(out)
    }
    fn is_error(&self, r: R) -> bool {
        self.vm.kind(r) == Kind::Object && object::error_kind(self.vm, r).is_some()
    }
    /// The properties to print: those that a program sees, and what caused an error.
    fn shown(&self, r: R) -> Vec<object::Prop> {
        let vm = self.vm;
        let n = &vm.s().names;
        let error = self.is_error(r);
        let mut all = if object::is_plain(vm, r) { object::names(vm, r) } else { object::added_names(vm, r) };
        let cause = |p: &object::Prop| error && p.attrs() & object::HIDDEN != 0 && p.name == n.cause;
        let cause = all.iter().position(cause).map(|i| all.remove(i));
        all.retain(|p| object::given_as(vm, p.name, p.attrs()) & object::HIDDEN == 0 && !(error && [n.name, n.message, n.stack].contains(&p.name)));
        // Symbols come last.
        all.sort_by_key(|p| symbol::is(vm, p.name));
        all.extend(cause);
        all
    }
    /// An error's name, message and stack, as they are now.
    fn error(&mut self, v: V) -> Res<Out> {
        let vm = self.vm;
        let n = &vm.s().names;
        if self.tag(v as R).is_some() {
            sys::unsupported("printing an error with a `Symbol.toStringTag`");
        }
        let get = |k: R| object::get(vm, v, k).and_then(|x| ops::to_str(vm, x)).map(|s| text::flat(vm, s));
        let (stack, name, message) = (get(n.stack)?, get(n.name)?, get(n.message)?);
        let (stack, name) = (text::text(vm, stack), text::text(vm, name));
        let mut out = Out::default();
        let Some(at) = (0..stack.len()).find(|&i| stack.len() - i > 8 && stack.part(i, i + 8).same(Text::One(b"\n    at "))) else {
            out.push(b'[' as u16);
            out.text(stack);
            out.push(b']' as u16);
            return Ok(out);
        };
        // A class whose name says more than the error's own.
        let class = crate::proto::maker(vm, v as R);
        let ends = |t: Text, end: &'static [u8]| t.len() >= end.len() && t.part(t.len() - end.len(), t.len()).same(Text::One(end));
        let mut plain = true;
        if class != 0 && ends(name, b"Error") && !text::text(vm, class).same(name) {
            let c = text::text(vm, class);
            out.text(c);
            plain = false;
            if c.find(name, 0).is_none() {
                out.ascii(b" [");
                out.text(name);
                out.push(b']' as u16);
            }
        }
        if plain {
            out.text(name);
        }
        if text::len(vm, message) > 0 {
            out.ascii(b": ");
            out.text(text::text(vm, message));
        }
        out.text(stack.part(at, stack.len()));
        let mut lines = Out::default();
        let whole = out.done(vm);
        for c in text::text(vm, whole).iter() {
            lines.push(c);
            if c == 10 {
                (0..self.indent).for_each(|_| lines.push(32));
            }
        }
        Ok(lines)
    }
    /// What `Symbol.toStringTag` gives, unless it's listed with the other properties.
    fn tag(&self, r: R) -> Option<R> {
        let (vm, n) = (self.vm, self.vm.s().names.tag);
        if n == 0 || !object::given(vm, abi::reference(r), n) {
            // What the language's own classes give, one of which can be above this.
            let own = matches!(vm.kind(r), Kind::Object);
            return if own { object::standard_tag(vm, abi::reference(r)) } else { None };
        }
        if self.shown(r).iter().any(|p| p.name == n) {
            return None;
        }
        // A getter that throws gives none.
        let x = object::get(vm, abi::reference(r), n).unwrap_or(UNDEF);
        (ops::is_str(vm, x) && text::len(vm, x as R) > 0).then(|| text::flat(vm, x as R))
    }
    /// Adds an object's tag to what was just written, unless the name of the object's class says the same.
    fn tagged(&self, o: &mut Out, r: R, name: Text) {
        // `Map` in `MyMap` or `MapOfAll` says it, `Map` in `Mapper` doesn't.
        let ends = |i: usize| i == name.len() || name.at(i) < 128 && (name.at(i) as u8).is_ascii_uppercase();
        let said = |t: &Text| name.find(*t, 0).is_some_and(|i| ends(i + t.len()));
        if let Some(t) = self.tag(r).map(|t| text::text(self.vm, t)).filter(|t| !said(t)) {
            o.ascii(b" [");
            o.text(t);
            o.ascii(b"]");
        }
    }
    /// The name and size of a collection, and its tag.
    fn sized(&self, o: &mut Out, r: R, name: &'static str, n: u32) {
        o.text(self.class(r, name));
        o.ascii(b"(");
        int(o, n);
        o.ascii(b")");
        self.tagged(o, r, self.class(r, name));
        o.ascii(b" ");
    }
    fn is_orphan(&self, r: R) -> bool {
        !self.is_error(r) && object::proto(self.vm, r) == abi::EMPTY
    }
    /// The name of an object without a prototype. V8 takes it from the tag, if that's simply a text.
    fn orphan(&self, o: &mut Out, r: R) {
        let (vm, n) = (self.vm, self.vm.s().names.tag);
        let own = Some(n).filter(|&n| n != 0).and_then(|n| object::own(vm, r, n));
        let own = own.filter(|s| s.attrs & object::ACCESSOR == 0 && self.tag(r).is_none()).map(|s| s.get(vm)).filter(|&x| ops::is_str(vm, x));
        let name = own.map_or(Text::One(b"Object"), |x| text::text(vm, x as R));
        o.ascii(b"[");
        o.text(name);
        o.ascii(b": null prototype]");
        self.tagged(o, r, name);
    }
    fn function(&self, o: &mut Out, r: R) {
        let vm = self.vm;
        let kind = if vm.kind(r) == Kind::Function && object::native_class(vm, r).is_none() { object::told(vm, r).2 } else { abi::FN_PLAIN };
        o.ascii(match kind {
            abi::FN_ASYNC => b"[AsyncFunction",
            abi::FN_GENERATOR => b"[GeneratorFunction",
            abi::FN_STREAM => b"[AsyncGeneratorFunction",
            abi::FN_CLASS => b"[class",
            _ => b"[Function",
        });
        let name = text::text(vm, object::function_name(vm, r) as R);
        if name.len() == 0 {
            o.ascii(b" (anonymous)");
        } else {
            o.ascii(if kind == abi::FN_CLASS { b" " } else { b": " });
            o.text(name);
        }
        if kind == abi::FN_CLASS {
            self.tagged(o, r, Text::One(b"Function"));
            let above = object::proto(vm, r);
            if above != 0 {
                o.ascii(b" extends ");
                o.text(text::text(vm, object::function_name(vm, above) as R));
            }
        }
        o.ascii(b"]");
        if vm.kind(r) == Kind::Builtin && name.len() == 0 {
            // `Function.prototype` is an object like all others otherwise.
            o.ascii(b" Object");
        }
        if kind != abi::FN_CLASS {
            let class: &[u8] = match kind {
                abi::FN_ASYNC => b"AsyncFunction",
                abi::FN_GENERATOR => b"GeneratorFunction",
                abi::FN_STREAM => b"AsyncGeneratorFunction",
                _ => b"Function",
            };
            self.tagged(o, r, Text::One(class));
        }
    }
    fn item(&mut self, v: V) -> Res<Out> {
        let mut p = Out::default();
        self.indent += 2;
        let done = self.value(&mut p, v);
        self.indent -= 2;
        done.map(|()| p)
    }
    fn object(&mut self, o: &mut Out, v: V, r: R, kind: Kind) -> Res<()> {
        let vm = self.vm;
        let mut parts: Vec<Out> = Vec::new();
        let (mut open, mut close) = (Out::default(), b'}');
        // Whether short items may share lines, and whether they line up on the right.
        let (mut list, mut right) = (false, true);
        let mut more = 0;
        match kind {
            Kind::Arr | Kind::Typed => {
                list = true;
                close = b']';
                let n = array::len(vm, r);
                if kind == Kind::Typed {
                    self.sized(&mut open, r, abi::TYPED_NAMES[(vm.shape(r) - abi::shape::TYPED) as usize], n);
                } else if self.tag(r).is_some() {
                    self.sized(&mut open, r, "Array", n);
                }
                open.ascii(b"[");
                let mut i = 0;
                while i < n && parts.len() < 100 {
                    let from = i;
                    while i < n && array::raw(vm, r, i) == EMPTY {
                        i += 1;
                    }
                    if i > from {
                        let mut p = Out::default();
                        p.ascii(b"<");
                        int(&mut p, i - from);
                        p.ascii(if i - from == 1 { b" empty item>" } else { b" empty items>" });
                        parts.push(p);
                        continue;
                    }
                    parts.push(self.item(array::at(vm, r, i))?);
                    i += 1;
                }
                more = n - i;
                right = (0..n.min(parts.len() as u32 + (more > 0) as u32)).all(|i| {
                    let x = array::raw(vm, r, i);
                    !is_ref(x)
                });
            }
            Kind::Map | Kind::Set => {
                let is_map = kind == Kind::Map;
                let v = abi::reference(self.held(r));
                let n = vm.w(v as R + abi::MAP_SIZE);
                self.sized(&mut open, r, if is_map { "Map" } else { "Set" }, n);
                open.ascii(b"{");
                let it = map::iterate(vm, v, 0, 0)?;
                let keys = map::iterate(vm, v, 1, 0)?;
                while parts.len() < 100 && !map::step(vm, it)? {
                    map::step(vm, keys)?;
                    let mut p = self.item(map::item(vm, keys))?;
                    if is_map {
                        p.ascii(b" => ");
                        let x = self.item(map::item(vm, it))?;
                        p.join(x);
                    }
                    parts.push(p);
                }
                more = n - parts.len() as u32;
            }
            Kind::WeakMap | Kind::WeakSet => {
                let name = self.class(r, if kind == Kind::WeakMap { "WeakMap" } else { "WeakSet" });
                open.text(name);
                self.tagged(&mut open, r, name);
                open.ascii(b" {");
                let mut p = Out::default();
                p.ascii(b"<items unknown>");
                parts.push(p);
            }
            Kind::Iter => {
                let (_, pairs) = map::over_table(vm, r).unwrap();
                open.ascii(b"[");
                open.ascii(&map::tag(vm, r).as_bytes()[..3]);
                open.ascii(if pairs { b" Entries] {" } else { b" Iterator] {" });
                let it = map::fork(vm, r);
                while !map::step(vm, it)? {
                    if parts.len() == 100 {
                        more += 1;
                        continue;
                    }
                    let x = map::item(vm, it);
                    if !pairs {
                        parts.push(self.item(x)?);
                        continue;
                    }
                    // The pair isn't an object of the program's, so what's in it is no deeper.
                    self.indent += 2;
                    let mut both: Vec<Out> = (0..2).map(|_| Out::default()).collect();
                    for (i, p) in both.iter_mut().enumerate() {
                        self.value(p, array::at(vm, x as R, i as u32))?;
                    }
                    let (mut p, mut open) = (Out::default(), Out::default());
                    open.ascii(b"[");
                    self.close(&mut p, 0, open, both, b']', None);
                    self.indent -= 2;
                    parts.push(p);
                }
                if parts.is_empty() {
                    open.ascii(b"  ");
                }
            }
            Kind::Promise => {
                open.ascii(b"Promise {");
                let mut p = Out::default();
                match crate::promise::outcome(vm, r) {
                    (_, None) => p.ascii(b"<pending>"),
                    (true, Some(x)) => p = self.item(x)?,
                    (false, Some(x)) => {
                        p.ascii(b"<rejected> ");
                        let x = self.item(x)?;
                        p.join(x);
                    }
                }
                parts.push(p);
            }
            Kind::Buffer => {
                open.ascii(b"ArrayBuffer {");
                let (n, mut p) = (array::len(vm, r), Out::default());
                p.ascii(b"[Uint8Contents]: <");
                for i in 0..n.min(100) {
                    let x: u8 = vm.get(vm.w(r + abi::ARR_STORE) + i);
                    if i > 0 {
                        p.ascii(b" ");
                    }
                    p.ascii(&[x >> 4, x & 15].map(|d| b"0123456789abcdef"[d as usize]));
                }
                if n > 100 {
                    p.ascii(b" ... ");
                    int(&mut p, n - 100);
                    p.ascii(if n == 101 { b" more byte" } else { b" more bytes" });
                }
                p.ascii(b">");
                let mut size = Out::default();
                size.ascii(b"[byteLength]: ");
                int(&mut size, n);
                parts.extend([p, size]);
            }
            _ => {
                let class = if kind == Kind::Object { crate::proto::maker(vm, r) } else { 0 };
                let tag = if kind == Kind::Object && !self.is_error(r) { self.tag(r) } else { None };
                match kind {
                    _ if self.is_error(r) => open.join(self.error(v)?),
                    Kind::Function | Kind::Builtin => self.function(&mut open, r),
                    Kind::Regex => open.join(crate::regex::written(vm, r)),
                    _ if crate::date::is(vm, r) => self.date(&mut open, r),
                    _ if object::is_text(vm, r) => self.boxed(&mut open, r),
                    _ if class != 0 => open.text(text::text(vm, class)),
                    _ if self.is_orphan(r) => self.orphan(&mut open, r),
                    _ if tag.is_some() => open.ascii(b"Object"),
                    _ => {}
                }
                if tag.is_some() && !self.is_orphan(r) && !crate::date::is(vm, r) {
                    self.tagged(&mut open, r, text::text(vm, if class != 0 { class } else { vm.s().names.object_name }));
                }
                if open.len() > 0 {
                    open.ascii(b" ");
                }
                open.ascii(b"{");
                parts = self.native(r)?;
            }
        }
        if more > 0 {
            let mut p = Out::default();
            p.ascii(b"... ");
            int(&mut p, more);
            p.ascii(if more == 1 { b" more item" } else { b" more items" });
            parts.push(p);
        }
        for p in self.shown(r) {
            let mut t = Out::default();
            let n = if symbol::is(vm, p.name) { Text::One(b"") } else { text::view(vm, p.name) };
            if symbol::is(vm, p.name) {
                symbol::write(vm, &mut t, p.name);
            } else if p.attrs() & object::HIDDEN != 0 {
                t.push(b'[' as u16);
                t.text(n);
                t.push(b']' as u16);
            } else if n.same(Text::One(b"__proto__")) {
                t.ascii(b"['__proto__']");
            } else if is_name(n) {
                t.text(n);
            } else {
                quote(&mut t, n);
            }
            t.ascii(b": ");
            if p.attrs() & object::ACCESSOR != 0 {
                let pair = object::own(vm, r, p.name).map_or(0, |s| s.get(vm) as R);
                t.ascii(match (vm.d(pair + 16), vm.d(pair + 24)) {
                    (UNDEF, _) => b"[Setter]",
                    (_, UNDEF) => b"[Getter]",
                    _ => b"[Getter/Setter]",
                });
            } else {
                let x = self.item(object::get(vm, v, p.name)?)?;
                t.join(x);
            }
            parts.push(t);
        }
        self.close(o, r, open, parts, close, list.then_some((more > 0, right)));
        Ok(())
    }
    /// Puts together what an object's text begins with, its parts, and its end. In a `list` short items may share lines:
    /// is the last part one that says how many more there are, and do they line up on the right?
    fn close(&self, o: &mut Out, r: R, open: Out, mut parts: Vec<Out>, close: u8, list: Option<(bool, bool)>) {
        let level = self.path.len();
        let (mut start, broken) = (open.len(), open.has(10));
        if parts.is_empty() {
            o.join(open);
            o.push(close as u16);
            return;
        }
        if let Some(i) = self.circular.iter().position(|&x| x == r) {
            let at = o.len();
            o.ascii(b"<ref *");
            int(o, i as u32 + 1);
            o.ascii(b"> ");
            start += o.len() - at - 1;
        }
        o.join(open);
        let n = parts.len();
        if let Some((more, right)) = list.filter(|_| n > 6) {
            parts = group(parts, more, right, self.indent);
        }
        let len: usize = parts.iter().map(|p| p.len() + 1).sum();
        let one = self.last - level < 3 && parts.len() == n && len + n + self.indent + start + 10 <= LINE && !parts.iter().any(|p| p.has(10)) && !broken;
        let gap = |o: &mut Out, n: usize| {
            if one {
                return o.ascii(b" ");
            }
            o.ascii(b"\n");
            (0..n).for_each(|_| o.ascii(b" "));
        };
        for (i, p) in parts.into_iter().enumerate() {
            if i > 0 {
                o.ascii(b",");
            }
            gap(o, self.indent + 2);
            o.join(p);
        }
        gap(o, self.indent);
        o.push(close as u16);
    }
}
/// Puts short items of a long array on shared lines, in columns.
fn group(parts: Vec<Out>, more: bool, right: bool, indent: usize) -> Vec<Out> {
    let n = parts.len() - more as usize;
    let sizes: Vec<usize> = parts[..n].iter().map(|p| p.columns()).collect();
    let total: usize = sizes.iter().map(|p| p + 2).sum();
    let longest = sizes.iter().copied().max().unwrap_or(0);
    let wide = longest + 2;
    if wide * 3 + indent >= LINE || total as f64 / wide as f64 <= 5.0 && longest > 6 {
        return parts;
    }
    let bias = crate::builtin::round_to(wide as f64 - total as f64 / parts.len() as f64, 2);
    let biased = (wide as f64 - 3.0 - bias).max(1.0);
    let square = crate::builtin::round_to(2.5 * biased * n as f64, 2) / biased + 0.5;
    let columns = (square as usize).min((LINE - indent) / wide).min(12);
    if columns <= 1 {
        return parts;
    }
    let widths: Vec<usize> = (0..columns).map(|c| sizes.iter().skip(c).step_by(columns).copied().max().unwrap_or(0) + 2).collect();
    let mut out: Vec<Out> = Vec::new();
    for (i, p) in parts.into_iter().enumerate() {
        if i == n {
            out.push(p);
            break;
        }
        let c = i % columns;
        if c == 0 {
            out.push(Out::default());
        }
        let line = out.last_mut().unwrap();
        let ends = c + 1 == columns || i + 1 == n;
        let pad = widths[c] - sizes[i] - 2;
        if right {
            (0..pad).for_each(|_| line.ascii(b" "));
        }
        line.join(p);
        if !ends {
            line.ascii(b", ");
            if !right {
                (0..pad).for_each(|_| line.ascii(b" "));
            }
        }
    }
    out
}
fn int(o: &mut Out, n: u32) {
    o.ascii(Buf::of(n as f64).get());
}
