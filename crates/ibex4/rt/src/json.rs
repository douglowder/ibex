//! `JSON.stringify`. The names of a shape's properties are made ready once, with their quotes and commas, and kept
//! for the next call.
//!
//! Every function here takes the position to write at and gives the one after it, so that the position stays in a
//! register. A value that JSON leaves out is one that doesn't move it.

use crate::array;
use crate::dict;
use crate::map;
use crate::num;
use crate::object::{self, Place};
use crate::ops;
use crate::text::{self, Out, Text};
use crate::vm::*;
use alloc::vec::Vec;
use ibex4_abi::{self as abi, ARR_STORE, Kind, Store, shape};

/// How many shapes are remembered.
const FORMS: usize = 256;
/// Text is copied this many bytes at a time, so there must be room for as many after it.
const STEP: usize = 16;
/// There's always this much room before a value is written.
const SPARE: usize = 64;
const _: () = assert!(SPARE >= num::ROOM + STEP);

/// How to write the objects of one shape: a range of `fields`.
#[derive(Clone, Copy, Default)]
struct Form {
    shape: u32,
    /// The last time it was made sure that such objects have no `toJSON`.
    sure: u32,
    from: u32,
    to: u32,
    /// Bytes for all the names, and as many small values.
    need: u32,
    /// The shape doesn't say how to write them.
    odd: bool,
    slow: bool,
}
#[derive(Clone, Copy)]
struct Field {
    place: Place,
    len: u32,
    /// Where the name's text is, with a comma, quotes and a colon.
    key: u32,
    name: R,
}
/// What is kept from one call to the next.
#[derive(Default)]
pub struct Memory {
    forms: Vec<Form>,
    /// Places in the list of forms, plus one, by the shape's last digits.
    spots: Vec<u16>,
    fields: Vec<Field>,
    keys: Vec<u8>,
    /// Goes up with every call, and whenever code of the program has run.
    now: u32,
    /// Only its memory is used.
    text: Vec<u8>,
}
struct Writer {
    vm: Vm,
    m: Memory,
    to: *mut u8,
    room: usize,
    /// Text that needs two bytes per character, and where it belongs: after so many bytes of the rest, up to there.
    wide: Vec<u16>,
    cuts: Vec<(usize, usize)>,
    /// No line breaks, and every property.
    simple: bool,
    gap: Vec<u8>,
    /// Objects being written, to catch one that contains itself.
    path: Vec<R>,
    /// The only names to write, when the caller gives a list.
    only: Option<Vec<R>>,
    /// The name or the position of the value that comes next, for its `toJSON`.
    key: V,
}

/// What V8 says about an object that contains itself.
pub const CIRCULAR: &str = "Converting circular structure to JSON";
pub fn stringify(vm: Vm, v: V, replacer: V, space: V) -> Res<V> {
    let mut gap = Vec::new();
    if !is_ref(space) {
        let n = number(space).clamp(0.0, 10.0);
        gap.resize(if n.is_nan() { 0 } else { n as usize }, b' ');
    } else if ops::is_str(vm, space) {
        gap = ops::utf8(vm, space as R);
        gap.truncate(10);
    }
    let mut only = None;
    if is_ref(replacer) && !nullish(replacer) {
        if vm.kind(replacer as R) != Kind::Arr {
            crate::sys::unsupported("`JSON.stringify` with a function, called as a value");
        }
        let mut names = Vec::new();
        for i in 0..array::len(vm, replacer as R) {
            names.push(object::key(vm, array::at(vm, replacer as R, i))?);
        }
        only = Some(names);
    }
    let mut m = core::mem::take(&mut vm.s().printing);
    m.now += 1;
    let (to, room) = (m.text.as_mut_ptr(), m.text.capacity());
    let simple = gap.is_empty() && only.is_none();
    let mut w = Writer { vm, m, to, room, wide: Vec::new(), cuts: Vec::new(), simple, gap, path: Vec::new(), only, key: abi::reference(vm.s().names.empty) };
    let r = w.value(v, 0).map(|n| if n > 0 { abi::reference(w.done(n)) } else { UNDEF });
    if w.m.text.capacity() > 1 << 20 {
        w.m.text = Vec::new();
    }
    vm.s().printing = w.m;
    r
}
/// The way to write a character that can't be in a string as it is.
fn escape(c: u16, out: &mut Vec<u8>) {
    let hex = |d: u16| b"0123456789abcdef"[d as usize & 15];
    match c {
        0x22 => out.extend(b"\\\""),
        0x5C => out.extend(b"\\\\"),
        8 => out.extend(b"\\b"),
        9 => out.extend(b"\\t"),
        10 => out.extend(b"\\n"),
        12 => out.extend(b"\\f"),
        13 => out.extend(b"\\r"),
        _ => out.extend([b'\\', b'u', hex(c >> 12), hex(c >> 8), hex(c >> 4), hex(c)]),
    }
}
/// Copies text in steps.
#[inline(always)]
unsafe fn paste(from: *const u8, n: usize, to: *mut u8) {
    let mut k = 0;
    loop {
        unsafe { (to.add(k) as *mut u128).write_unaligned((from.add(k) as *const u128).read_unaligned()) };
        k += STEP;
        if k >= n {
            return;
        }
        rarely();
    }
}
/// Writes a number or a short string, which is what most values are, and gives its length. For anything else that's 0.
#[inline(always)]
unsafe fn small(vm: Vm, v: V, to: *mut u8) -> usize {
    unsafe {
        if !is_ref(v) {
            if v >= abi::TAG_INT {
                return num::int(v as i32 as i64, to);
            }
            let x = f64::from_bits(v);
            if x.is_finite() {
                return num::put(x, to);
            }
            (to as *mut [u8; 4]).write(*b"null");
            return 4;
        }
        let r = v as R;
        if vm.shape(r) == shape::STR1 {
            let n = text::len(vm, r);
            if n + STEP <= SPARE && quote(vm, r, n, to) {
                return n + 2;
            }
        }
        0
    }
}
/// Writes properties until the value of one isn't small. Gives which one that is, and how much was written.
#[inline(always)]
unsafe fn flat(vm: Vm, r: R, fields: *const Field, mut i: usize, end: usize, keys: *const u8, to: *mut u8) -> (usize, usize) {
    let mut at = 0;
    while i < end {
        unsafe {
            let p = &*fields.add(i);
            paste(keys.add(p.key as usize), p.len as usize, to.add(at));
            let here = to.add(at + p.len as usize);
            let k = if p.place.store == Store::I32 { num::int(p.place.get(vm, r) as i32 as i64, here) } else { small(vm, p.place.get(vm, r), here) };
            if k == 0 {
                break;
            }
            at += p.len as usize + k;
        }
        i += 1;
    }
    (i, at)
}
/// Writes a string of one-byte characters between quotes, unless there's something in it that can't be there as it is.
#[inline(always)]
unsafe fn quote(vm: Vm, r: R, n: usize, to: *mut u8) -> bool {
    unsafe {
        *to = b'"';
        let (mut i, mut bad, from) = (0, 0, text::first(vm, r));
        loop {
            // There are zeros after the contents.
            let w = vm.eight(from + i as u32);
            (to.add(1 + i) as *mut u64).write_unaligned(w);
            let left = n - i;
            if left < 8 {
                bad |= text::special(w | u64::MAX << (8 * left));
                *to.add(1 + n) = b'"';
                return bad == 0;
            }
            bad |= text::special(w);
            i += 8;
            rarely();
        }
    }
}
impl Writer {
    /// Where to write at a position, with room for so many bytes.
    #[inline(always)]
    fn room(&mut self, at: usize, n: usize) -> *mut u8 {
        if self.room - at < n {
            self.grow(at, n);
        }
        self.to.wrapping_add(at)
    }
    #[cold]
    #[inline(never)]
    fn grow(&mut self, at: usize, n: usize) {
        let t = &mut self.m.text;
        unsafe { t.set_len(at) };
        t.reserve(n.max(1024));
        unsafe { t.set_len(0) };
        (self.to, self.room) = (t.as_mut_ptr(), t.capacity());
    }
    fn done(&self, n: usize) -> R {
        let one: &[u8] = if n == 0 { &[] } else { unsafe { core::slice::from_raw_parts(self.to, n) } };
        if self.cuts.is_empty() {
            return text::new1(self.vm, one);
        }
        let mut o = Out::default();
        let (mut a, mut b) = (0, 0);
        for &(c, d) in &self.cuts {
            o.ascii(&one[a..c]);
            o.units(&self.wide[b..d]);
            (a, b) = (c, d);
        }
        o.ascii(&one[a..]);
        o.done(self.vm)
    }
    #[inline(always)]
    fn byte(&mut self, c: u8, at: usize) -> usize {
        unsafe { *self.room(at, 1) = c };
        at + 1
    }
    fn bytes(&mut self, s: &[u8], at: usize) -> usize {
        unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), self.room(at, s.len()), s.len()) };
        at + s.len()
    }
    fn line(&mut self, mut at: usize) -> usize {
        if !self.gap.is_empty() {
            at = self.byte(b'\n', at);
            for _ in 0..self.path.len() {
                let gap = core::mem::take(&mut self.gap);
                at = self.bytes(&gap, at);
                self.gap = gap;
            }
        }
        at
    }
    /// Writes a value.
    #[inline(always)]
    fn value(&mut self, v: V, at: usize) -> Res<usize> {
        let to = self.room(at, SPARE);
        match unsafe { small(self.vm, v, to) } {
            0 => self.asked(v, at),
            n => Ok(at + n),
        }
    }
    /// Writes a string of one-byte characters between quotes.
    fn string(&mut self, r: R, at: usize) -> usize {
        let n = text::len(self.vm, r);
        let to = self.room(at, n + STEP);
        if unsafe { quote(self.vm, r, n, to) } { at + n + 2 } else { self.escaped(r, at) }
    }
    #[inline(never)]
    fn escaped(&mut self, r: R, mut at: usize) -> usize {
        let mut out = Vec::new();
        match text::text(self.vm, r) {
            Text::One(s) => {
                out.reserve(s.len() + 16);
                out.push(b'"');
                let mut from = 0;
                loop {
                    let i = text::clean(s, from);
                    out.extend_from_slice(&s[from..i]);
                    if i == s.len() {
                        break;
                    }
                    escape(s[i] as u16, &mut out);
                    from = i + 1;
                }
                out.push(b'"');
                self.bytes(&out, at)
            }
            Text::Two(s) => {
                at = self.byte(b'"', at);
                let mut from = 0;
                loop {
                    let i = text::clean2(s, from);
                    self.wide.extend_from_slice(&s[from..i]);
                    if i == s.len() {
                        break;
                    }
                    // Only half a pair has to be written in another way.
                    let n = Text::Two(s).point(i).1;
                    if n == 1 {
                        out.clear();
                        escape(s[i], &mut out);
                        self.wide.extend(out.iter().map(|&c| c as u16));
                    } else {
                        self.wide.extend_from_slice(&s[i..i + n]);
                    }
                    from = i + n;
                }
                self.cuts.push((at, self.wide.len()));
                self.byte(b'"', at)
            }
        }
    }
    /// Lets an object say what to write in its place.
    #[inline(never)]
    fn asked(&mut self, v: V, at: usize) -> Res<usize> {
        let vm = self.vm;
        let r = v as R;
        let k = vm.kind(r);
        if k == Kind::Object && self.simple {
            let f = self.form(vm.shape(r));
            if !f.slow {
                return self.quick(r, f, at);
            }
        }
        if object::is_object(vm, r) && (k != Kind::Arr || vm.extra(r) != 0) {
            let f = object::get(vm, v, vm.s().names.to_json)?;
            if is_ref(f) && matches!(vm.kind(f as R), Kind::Function | Kind::Builtin) {
                let key = ops::to_str(vm, self.key)?;
                let x = crate::call(vm, f, v, &[abi::reference(key)])?;
                self.m.now += 1;
                return self.other(x, at);
            }
        }
        self.other(v, at)
    }
    fn other(&mut self, v: V, at: usize) -> Res<usize> {
        let vm = self.vm;
        let r = v as R;
        if !is_ref(v) {
            return self.value(v, at);
        }
        match vm.kind(r) {
            Kind::Oddball => Ok(match v {
                UNDEF => at,
                TRUE => self.bytes(b"true", at),
                FALSE => self.bytes(b"false", at),
                _ => self.bytes(b"null", at),
            }),
            Kind::Str1 => Ok(self.string(r, at)),
            Kind::Str2 | Kind::Rope => Ok(self.escaped(r, at)),
            Kind::Function | Kind::Builtin | Kind::Symbol => Ok(at),
            Kind::BigInt => vm.type_error("Do not know how to serialize a BigInt"),
            Kind::Arr => self.array(r, at),
            Kind::Standard => Ok(self.bytes(crate::standard::written(vm, r, true).as_bytes(), at)),
            Kind::Object if object::is_text(vm, r) => {
                let s = ops::to_str(vm, v)?;
                self.m.now += 1;
                self.other(abi::reference(s), at)
            }
            _ => self.object(v, at),
        }
    }
    fn array(&mut self, r: R, from: usize) -> Res<usize> {
        let vm = self.vm;
        self.enter(r)?;
        let n = array::len(vm, r);
        let mut f = Form::default();
        // The comma before the first element makes way for the bracket.
        let (mut at, mut i) = (from, 0);
        while i < n {
            // Code of the program can change the array, and writing can move the buffer.
            let (to, room, left, p, s) = (self.to, self.room, array::len(vm, r).min(n), vm.w(r + ARR_STORE), vm.shape(r));
            let (fields, keys) = (self.m.fields.as_ptr(), self.m.keys.as_ptr());
            let need = if self.simple { 1 + SPARE.max(f.need as usize) } else { usize::MAX };
            let mut x = UNDEF;
            while i < left {
                x = match s {
                    shape::ARR_REF => abi::reference(vm.w(p + 4 * i)),
                    shape::ARR_I32 => abi::int(vm.get(p + 4 * i)),
                    _ => vm.d(p + 8 * i),
                };
                if room - at < need {
                    break;
                }
                let k = unsafe {
                    *to.add(at) = b',';
                    let to = to.add(at + 1);
                    if is_ref(x) && vm.shape(x as R) == f.shape {
                        let (i, k) = flat(vm, x as R, fields, f.from as usize, f.to as usize, keys, to);
                        *to = b'{';
                        *to.add(k) = b'}';
                        if i == f.to as usize { k + 1 } else { 0 }
                    } else {
                        small(vm, x, to)
                    }
                };
                if k == 0 {
                    break;
                }
                at += 1 + k;
                i += 1;
                x = UNDEF;
            }
            if i < n {
                at = self.byte(b',', at);
                at = self.line(at);
                self.key = abi::int(i as i32);
                let next = self.value(x, at)?;
                at = if next == at { self.bytes(b"null", at) } else { next };
                i += 1;
                if is_ref(x) && vm.kind(x as R) == Kind::Object && self.simple {
                    // The next one may well be like it.
                    f = self.form(vm.shape(x as R));
                    if f.slow {
                        f = Form::default();
                    }
                } else if f.sure != self.m.now {
                    f = Form::default();
                }
            }
        }
        Ok(self.leave(b"[]", from, at))
    }
    fn object(&mut self, v: V, at: usize) -> Res<usize> {
        self.enter(v as R)?;
        let list = match &self.only {
            Some(l) => l.clone(),
            None => {
                if dict::is(self.vm, v as R) {
                    if let Some(at) = self.table(v as R, at)? {
                        return Ok(at);
                    }
                }
                object::key_list(self.vm, v)?
            }
        };
        self.named(v, &list, at, at)
    }
    /// Writes a table's entries as they are, unless whole numbers are among the names, which have an order of their own.
    fn table(&mut self, r: R, from: usize) -> Res<Option<usize>> {
        let vm = self.vm;
        let (t, mut all, mut texts, some) = (vm.extra(r), array::Held::new(vm), !vm.s().large, vm.s().symbolic);
        map::each(vm, t, |e| {
            if some && dict::symbolic(vm, e) {
                return;
            }
            texts &= is_ref(vm.d(e));
            all.push(vm.d(e));
            all.push(abi::int(e as i32));
        });
        if !texts {
            return Ok(None);
        }
        let mut at = from;
        for i in (0..all.len()).step_by(2) {
            let (k, e) = (all.at(i), all.at(i + 1) as u32);
            // Code of the program may have changed the object since.
            let same = dict::is(vm, r) && vm.extra(r) == t && vm.d(e) == k;
            let x = if same { vm.d(e + map::VALUE) } else { object::get(vm, abi::reference(r), text::atom(vm, k as R))? };
            at = self.property(k as R, x, at)?;
        }
        Ok(Some(self.leave(b"{}", from, at)))
    }
    /// Writes the properties with these names, and the end of the object that began at `from`.
    fn named(&mut self, v: V, list: &[R], from: usize, mut at: usize) -> Res<usize> {
        for &name in list {
            let x = object::get(self.vm, v, name)?;
            // That can have been a getter.
            self.m.now += 1;
            at = self.property(name, x, at)?;
        }
        Ok(self.leave(b"{}", from, at))
    }
    /// Writes one property, unless its value is something that JSON leaves out.
    fn property(&mut self, name: R, x: V, at: usize) -> Res<usize> {
        let marks = (self.wide.len(), self.cuts.len());
        let mut to = self.byte(b',', at);
        to = self.line(to);
        to = self.other(abi::reference(name), to)?;
        to = self.bytes(if self.gap.is_empty() { b":" } else { b": " }, to);
        self.key = abi::reference(name);
        let next = self.value(x, to)?;
        if next != to {
            return Ok(next);
        }
        self.wide.truncate(marks.0);
        self.cuts.truncate(marks.1);
        Ok(at)
    }
    /// Writes an object whose shape is known.
    fn quick(&mut self, r: R, f: Form, from: usize) -> Res<usize> {
        let vm = self.vm;
        let (mut at, mut i, end, mut inside) = (from, f.from as usize, f.to as usize, false);
        loop {
            let to = self.room(at, f.need as usize);
            let k;
            (i, k) = unsafe { flat(vm, r, self.m.fields.as_ptr(), i, end, self.m.keys.as_ptr(), to) };
            at += k;
            if i == end {
                break;
            }
            // An object that has nothing but small values can't contain itself, and needs no stack.
            if !inside {
                inside = true;
                self.enter(r)?;
            }
            let p = self.m.fields[i];
            let to = self.room(at, f.need as usize);
            unsafe { paste(self.m.keys.as_ptr().add(p.key as usize), p.len as usize, to) };
            let from_here = at + p.len as usize;
            self.key = abi::reference(p.name);
            let next = self.asked(p.place.get(vm, r), from_here)?;
            at = if next == from_here { at } else { next };
            i += 1;
            if vm.shape(r) != f.shape {
                // Code of the program has changed the object.
                let list: Vec<R> = self.m.fields[i..end].iter().map(|p| p.name).collect();
                return self.named(abi::reference(r), &list, from, at);
            }
        }
        if !inside {
            self.path.push(r);
        }
        Ok(self.leave(b"{}", from, at))
    }
    #[inline(always)]
    fn form(&mut self, shape: u32) -> Form {
        let i = self.m.spots.get(shape as usize % FORMS).map_or(0, |&i| i as usize);
        match self.m.forms.get(i.wrapping_sub(1)) {
            Some(&f) if f.shape == shape => if f.sure == self.m.now { f } else { self.check(i - 1) },
            _ => self.find(shape),
        }
    }
    /// A prototype can have been given a `toJSON` since the last time.
    fn check(&mut self, i: usize) -> Form {
        let f = &mut self.m.forms[i];
        f.sure = self.m.now;
        f.slow = f.odd || object::finds(self.vm, f.shape, self.vm.s().names.to_json);
        *f
    }
    #[inline(never)]
    fn find(&mut self, shape: u32) -> Form {
        let old = self.m.forms.iter().position(|f| f.shape == shape);
        if old.is_none() && self.m.forms.len() >= FORMS {
            // An object that is being written may still need its fields.
            if !self.path.is_empty() {
                return Form { odd: true, slow: true, ..Default::default() };
            }
            let text = core::mem::take(&mut self.m.text);
            self.m = Memory { now: self.m.now, text, ..Default::default() };
        }
        let i = old.unwrap_or_else(|| {
            let from = self.m.fields.len() as u32;
            let list = object::places(self.vm, shape);
            for &(name, place) in list.iter().flatten() {
                let m = &mut self.m;
                let key = m.keys.len();
                m.keys.extend(b",\"");
                for c in text::view(self.vm, name).iter() {
                    if c < 0x20 || c == 0x22 || c == 0x5C { escape(c, &mut m.keys) } else { m.keys.push(c as u8) }
                }
                m.keys.extend(b"\":");
                m.fields.push(Field { place, len: (m.keys.len() - key) as u32, key: key as u32, name });
            }
            // Keys are read in steps too.
            self.m.keys.reserve(STEP);
            let odd = list.is_none_or(|l| l.is_empty());
            let need = self.m.fields[from as usize..].iter().map(|f| f.len + SPARE as u32).sum::<u32>() + STEP as u32;
            self.m.forms.push(Form { shape, sure: 0, from, to: self.m.fields.len() as u32, need, odd, slow: true });
            self.m.forms.len() - 1
        });
        self.m.spots.resize(FORMS, 0);
        self.m.spots[shape as usize % FORMS] = i as u16 + 1;
        self.check(i)
    }
    #[inline(always)]
    fn enter(&mut self, r: R) -> Res<()> {
        for &x in &self.path {
            if x == r {
                return self.vm.type_error(CIRCULAR);
            }
            rarely();
        }
        self.path.push(r);
        self.vm.room()
    }
    /// Writes the brackets around what's between two positions, the first of which has a comma unless that's nothing.
    #[inline(always)]
    fn leave(&mut self, ends: &[u8; 2], from: usize, mut at: usize) -> usize {
        self.path.pop();
        if from == at {
            return self.bytes(ends, at);
        }
        if !self.simple {
            at = self.line(at);
        }
        unsafe { *self.to.add(from) = ends[0] };
        self.byte(ends[1], at)
    }
}
