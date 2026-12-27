//! `JSON.parse`. Objects that follow each other mostly have the same names in the same order. So where there has been
//! an object before, the next one is made with that one's shape at once, and its values go straight to their places.
//! When the text turns out to be different, the object is put together again one name at a time.
//!
//! Every function here takes a place in the text and gives the one after what it read, so that the place stays in a
//! register. A zero follows the text, and stops whatever would run past its end.

use crate::array;
use crate::decimal;
use crate::num;
use crate::object::{self, Place, Recipe};
use crate::table::Pairs;
use crate::text::{self, Out, Text};
use crate::vm::*;
use alloc::vec::Vec;
use core::ptr::NonNull;
use ibex4_abi as abi;

/// Past this many names, an object is more like a table, and what comes next can't be foreseen.
const MANY: u32 = 64;

/// A character of the text, in one byte or two.
trait Unit: Copy + 'static {
    fn code(self) -> u32;
    fn text(s: &'static [Self]) -> Text;
    /// Finds the first quote, backslash or control character.
    fn special(p: At<Self>) -> At<Self>;
    /// A string with these characters, none of which is special.
    fn copy(vm: Vm, s: &'static [Self]) -> R;
    /// Reads a short string and the quote after it.
    fn short(_: Vm, _: At<Self>) -> Option<(R, At<Self>)> {
        None
    }
    /// The first eight characters.
    fn eight(_: At<Self>) -> u64 {
        0
    }
}
impl Unit for u8 {
    #[inline(always)]
    fn code(self) -> u32 {
        self as u32
    }
    fn text(s: &'static [u8]) -> Text {
        Text::One(s)
    }
    #[inline(always)]
    fn special(mut p: At<u8>) -> At<u8> {
        loop {
            let m = text::special(p.word());
            if m != 0 {
                return p.skip(m.trailing_zeros() as usize / 8);
            }
            p = p.skip(8);
        }
    }
    #[inline(always)]
    fn copy(vm: Vm, s: &'static [u8]) -> R {
        if s.len() < 2 { text::new1(vm, s) } else { unsafe { text::bytes(vm, s.as_ptr(), s.len()) } }
    }
    #[inline(always)]
    fn short(vm: Vm, p: At<u8>) -> Option<(R, At<u8>)> {
        let w = p.word();
        let m = text::special(w);
        let n = m.trailing_zeros() as usize / 8;
        (m != 0 && n > 1 && w >> (8 * n) & 0xFF == 0x22).then(|| (text::short(vm, w, n), p.skip(n + 1)))
    }
    #[inline(always)]
    fn eight(p: At<u8>) -> u64 {
        p.word()
    }
}
impl Unit for u16 {
    fn code(self) -> u32 {
        self as u32
    }
    fn text(s: &'static [u16]) -> Text {
        Text::Two(s)
    }
    fn special(mut p: At<u16>) -> At<u16> {
        while p.peek() >= 0x20 && p.peek() != 0x22 && p.peek() != 0x5C {
            p = p.skip(1);
        }
        p
    }
    fn copy(vm: Vm, s: &'static [u16]) -> R {
        if s.len() == 1 { text::one(vm, s[0]) } else { text::new2(vm, s) }
    }
}
/// A place in the text.
#[derive(Clone, Copy)]
struct At<U>(NonNull<U>);
impl<U: Unit> At<U> {
    /// The next character, or zero at the end.
    #[inline(always)]
    fn peek(self) -> u32 {
        unsafe { self.0.read() }.code()
    }
    #[inline(always)]
    fn word(self) -> u64 {
        unsafe { self.0.cast().read_unaligned() }
    }
    /// Does the text go on with this, of which there are `n` characters, and the first 16 of them in a number? The
    /// text can't end in the middle, because nothing in here is zero.
    #[inline(always)]
    fn has(self, first: u128, mask: u128, n: usize, all: *const u8) -> bool {
        if size_of::<U>() != 1 {
            return (0..n).all(|i| self.skip(i).peek() == unsafe { *all.add(i) } as u32);
        }
        let w: u128 = unsafe { self.0.cast().read_unaligned() };
        (w ^ first) & mask == 0 && (n <= 16 || (16..n).all(|i| self.skip(i).peek() == unsafe { *all.add(i) } as u32))
    }
    #[inline(always)]
    fn skip(self, n: usize) -> At<U> {
        At(unsafe { self.0.add(n) })
    }
    #[inline(always)]
    fn space(mut self) -> At<U> {
        while self.peek() <= 32 && matches!(self.peek(), 9 | 10 | 13 | 32) {
            self = self.skip(1);
        }
        self
    }
    /// What's between here and there.
    #[inline(always)]
    fn to(self, end: At<U>) -> &'static [U] {
        unsafe { core::slice::from_raw_parts(self.0.as_ptr(), end.0.offset_from(self.0) as usize) }
    }
}

/// The names that an object has so far, in order.
struct State {
    /// The last of them, and what it looks like in the text: its first eight bytes, with the closing quote if there is
    /// room for that. There's no mask if it takes wide characters or a backslash to write it.
    name: R,
    len: u32,
    word: u64,
    mask: u64,
    before: u32,
    count: u32,
    /// The names after one more, the last time there were these.
    next: u32,
    /// The names after the first one of an object that is the last name's value.
    inner: u32,
    /// The form of the last object there, plus one.
    last: u32,
    form: How,
}
#[derive(Clone, Copy)]
enum How {
    /// No object has ended with these names.
    New,
    /// Its place in the list of forms.
    Known(u32),
    /// One property at a time.
    Slow,
}
/// Objects with certain names in a certain order, all of which can be written as they are.
#[derive(Clone, Copy)]
struct Form {
    how: Recipe,
    /// A range of fields.
    from: u32,
    to: u32,
}
#[derive(Clone, Copy)]
struct Field {
    /// The name as the text has it, with quotes and a colon: where that is, and the first 16 bytes.
    first: u128,
    mask: u128,
    text: u32,
    len: u32,
    place: Place,
    /// The names up to this one.
    state: u32,
}
/// What is kept from one text to the next. The first state is that of an object without names.
#[derive(Default)]
pub struct Memory {
    states: Vec<State>,
    steps: Pairs,
    forms: Vec<Form>,
    fields: Vec<Field>,
    texts: Vec<u8>,
}
struct Parser<U: 'static> {
    vm: Vm,
    end: At<U>,
    m: Memory,
}

pub fn parse(vm: Vm, s: R) -> Res<V> {
    let s = text::flat(vm, s);
    let base = vm.s().temps.len();
    let r = match text::view(vm, s) {
        Text::One(t) => Parser::whole(vm, t),
        Text::Two(t) => Parser::whole(vm, t),
    };
    vm.s().temps.truncate(base);
    // The text has to outlive the parser, which only has pointers into it.
    core::hint::black_box(s);
    r
}
impl<U: Unit> Parser<U> {
    fn whole(vm: Vm, t: &'static [U]) -> Res<V> {
        let mut m = core::mem::take(&mut vm.s().parsing);
        if m.states.is_empty() || m.states.len() > 10_000 {
            m = Memory::default();
            m.states.push(State { name: 0, len: 0, word: 0, mask: 0, before: 0, count: 0, next: 0, inner: 0, last: 0, form: How::Slow });
        }
        let start: At<U> = At(NonNull::from(t).cast());
        let mut p = Parser { vm, end: start.skip(t.len()), m };
        let r = p.value(start, 0).and_then(|(v, at)| if at.space().0 < p.end.0 { p.error(at.space()) } else { Ok(v) });
        vm.s().parsing = p.m;
        r
    }
    #[cold]
    #[inline(never)]
    fn error<T>(&self, at: At<U>) -> Res<T> {
        let mut o = Out::default();
        o.ascii(b"JSON Parse error: ");
        if at.0 >= self.end.0 {
            o.ascii(b"Unexpected EOF");
        } else {
            o.ascii(b"Unexpected token '");
            o.push(at.peek() as u16);
            o.ascii(b"'");
        }
        let m = o.done(self.vm);
        object::syntax_error(self.vm, m)
    }
    /// Reads a value. If it's an object, or a list of them, `outer` is the state it's a value in.
    #[inline(always)]
    fn value(&mut self, at: At<U>, outer: u32) -> Res<(V, At<U>)> {
        let at = at.space();
        let c = at.peek();
        if c == 0x22 {
            let (s, at) = self.string(at.skip(1))?;
            return Ok((abi::reference(s), at));
        }
        if c.wrapping_sub(48) <= 9 || c == 0x2D {
            return self.number(at);
        }
        self.other(at, outer)
    }
    #[inline(never)]
    fn other(&mut self, at: At<U>, outer: u32) -> Res<(V, At<U>)> {
        match at.peek() {
            0x7B => self.object(at.skip(1), outer),
            0x5B => self.array(at.skip(1), outer),
            0x74 => self.word(at, b"true", TRUE),
            0x66 => self.word(at.skip(1), b"alse", FALSE),
            0x6E => self.word(at, b"null", NULL),
            _ => self.error(at),
        }
    }
    #[inline(always)]
    fn word(&mut self, mut at: At<U>, w: &[u8; 4], v: V) -> Res<(V, At<U>)> {
        if U::eight(at) as u32 == u32::from_le_bytes(*w) {
            return Ok((v, at.skip(4)));
        }
        for &c in w {
            if at.peek() != c as u32 {
                return self.error(at);
            }
            at = at.skip(1);
        }
        Ok((v, at))
    }
    /// After a value: is there another one? Otherwise the list or object must end.
    #[inline(always)]
    fn more(&mut self, at: At<U>, end: u8) -> Res<(bool, At<U>)> {
        let at = at.space();
        let c = at.peek();
        if c == b',' as u32 || c == end as u32 { Ok((c == b',' as u32, at.skip(1))) } else { self.error(at) }
    }
    fn array(&mut self, mut at: At<U>, outer: u32) -> Res<(V, At<U>)> {
        let vm = self.vm;
        vm.room()?;
        let base = vm.s().temps.len();
        at = at.space();
        let mut more = at.peek() != b']' as u32;
        if !more {
            at = at.skip(1);
        }
        while more {
            let v;
            (v, at) = self.value(at, outer)?;
            vm.s().temps.push(v);
            (more, at) = self.more(at, b']')?;
        }
        let a = array::any(vm, base);
        vm.s().temps.truncate(base);
        Ok((abi::reference(a), at))
    }
    #[inline(always)]
    fn number(&mut self, from: At<U>) -> Res<(V, At<U>)> {
        let neg = (from.peek() == 0x2D) as usize;
        let from = from.skip(neg);
        let (mut at, mut w) = (from, 0u64);
        loop {
            let d = at.peek().wrapping_sub(48);
            if d > 9 {
                break;
            }
            w = w.wrapping_mul(10).wrapping_add(d as u64);
            at = at.skip(1);
        }
        let n = from.to(at).len();
        if n == 0 || n > 1 && from.peek() == 48 {
            return self.error(at);
        }
        let mut x = w as i64 as f64;
        if at.peek() == 0x2E || at.peek() | 32 == 0x65 || n > 18 {
            (x, at) = self.real(from, at, w)?;
        }
        Ok((x.to_bits() | (neg as u64) << 63, at))
    }
    /// A number that isn't a short integer. The digits before its point end at `at`, and make `w`.
    fn real(&mut self, from: At<U>, at: At<U>, w: u64) -> Res<(f64, At<U>)> {
        if at.peek() == 0x2E && !(48..58).contains(&at.skip(1).peek()) {
            return self.error(at.skip(1));
        }
        let r = match U::text(from.to(self.end)) {
            Text::One(s) => decimal::go_on(num::tens(), s, from.to(at).len(), w),
            Text::Two(s) => {
                let s = s.iter().map(|&c| c as u8 * (c < 128) as u8).take_while(|c| matches!(c, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'));
                decimal::read(num::tens(), &s.collect::<Vec<u8>>())
            }
        };
        let (x, n) = r.unwrap();
        let at = from.skip(n);
        if at.peek() | 32 == 0x65 { self.error(at) } else { Ok((x, at)) }
    }
    /// The rest of a string, after its first quote.
    #[inline(always)]
    fn string(&mut self, from: At<U>) -> Res<(R, At<U>)> {
        if let Some(r) = U::short(self.vm, from) {
            return Ok(r);
        }
        self.long(from)
    }
    #[inline(never)]
    fn long(&mut self, from: At<U>) -> Res<(R, At<U>)> {
        let at = U::special(from);
        if at.peek() != 0x22 {
            return self.escaped(from, at);
        }
        Ok((U::copy(self.vm, from.to(at)), at.skip(1)))
    }
    /// The same when something in it is written with a backslash. The first special character is at `at`.
    #[inline(never)]
    fn escaped(&mut self, mut from: At<U>, mut at: At<U>) -> Res<(R, At<U>)> {
        let mut o = Out::default();
        loop {
            o.text(U::text(from.to(at)));
            match at.peek() {
                0x22 => return Ok((o.done(self.vm), at.skip(1))),
                0x5C => at = at.skip(1),
                _ => return self.error(at),
            }
            let c = at.peek();
            o.push(match c {
                0x22 | 0x5C | 0x2F => c as u16,
                0x62 => 8,
                0x66 => 12,
                0x6E => 10,
                0x72 => 13,
                0x74 => 9,
                0x75 => {
                    let mut x = 0;
                    for _ in 0..4 {
                        at = at.skip(1);
                        let Some(d) = char::from_u32(at.peek()).and_then(|c| c.to_digit(16)) else { return self.error(at) };
                        x = x * 16 + d as u16;
                    }
                    x
                }
                _ => return self.error(at),
            });
            from = at.skip(1);
            at = U::special(from);
        }
    }
    fn object(&mut self, start: At<U>, outer: u32) -> Res<(V, At<U>)> {
        let vm = self.vm;
        vm.room()?;
        let last = self.m.states[outer as usize].last;
        if last == 0 {
            let at = start.space();
            if at.peek() == b'}' as u32 {
                return Ok((abi::reference(object::parsed(vm)), at.skip(1)));
            }
            return self.names_from(at, 0, vm.s().temps.len(), outer, true);
        }
        let f = self.m.forms[last as usize - 1];
        let r = f.how.blank(vm);
        let (mut at, mut i) = (start, f.from);
        loop {
            // Reading a value can add fields.
            let p = unsafe { &*self.m.fields.as_ptr().add(i as usize) };
            let text = self.m.texts.as_ptr().wrapping_add(p.text as usize);
            let (place, state) = (p.place, p.state);
            if at.has(p.first, p.mask, p.len as usize, text) {
                at = at.skip(p.len as usize);
            } else if let Some(p) = Self::spaced(at, text, p.len as usize) {
                at = p;
            } else {
                let at = at.space();
                if i == f.from && at.peek() == b'}' as u32 {
                    return Ok((abi::reference(object::parsed(vm)), at.skip(1)));
                }
                return self.again(r, f, i, None, at, outer);
            }
            let v;
            (v, at) = self.value(at, state)?;
            if !place.put(vm, r, v) {
                return self.again(r, f, i, Some(v), at, outer);
            }
            if at.peek() <= 32 {
                at = at.space();
            }
            i += 1;
            let c = at.peek();
            if c == b',' as u32 && i < f.to {
                at = at.skip(1);
            } else if c == b'}' as u32 && i == f.to {
                return Ok((abi::reference(r), at.skip(1)));
            } else {
                return self.again(r, f, i - 1, Some(place.get(vm, r)), at, outer);
            }
        }
    }
    /// The same name with white space around it.
    #[inline(never)]
    fn spaced(at: At<U>, text: *const u8, n: usize) -> Option<At<U>> {
        let at = at.space();
        let name = n - 1;
        if (0..name).any(|i| at.skip(i).peek() != unsafe { *text.add(i) } as u32) {
            return None;
        }
        let at = at.skip(name).space();
        (at.peek() == b':' as u32).then_some(at.skip(1))
    }
    /// Goes on with an object that is different from the last: only the fields before `i` are as expected, and perhaps
    /// the name of that one, but then not its value.
    #[inline(never)]
    fn again(&mut self, r: R, f: Form, i: u32, v: Option<V>, at: At<U>, outer: u32) -> Res<(V, At<U>)> {
        let vm = self.vm;
        let base = vm.s().temps.len();
        let plain = |v: V| if abi::is_int(v) { num(number(v)) } else { v };
        for k in f.from..i {
            vm.s().temps.push(plain(self.m.fields[k as usize].place.get(vm, r)));
        }
        let fresh = v.is_none();
        vm.s().temps.extend(v.map(plain));
        let state = if fresh && i == f.from { 0 } else { self.m.fields[(i - fresh as u32) as usize].state };
        self.names_from(at, state, base, outer, fresh)
    }
    /// Reads the rest of an object one name at a time. Its values so far were put aside from `base` on, and next comes
    /// a name, or what follows a value.
    fn names_from(&mut self, mut at: At<U>, mut state: u32, base: usize, outer: u32, fresh: bool) -> Res<(V, At<U>)> {
        let vm = self.vm;
        // Once there are many names, just a list of them.
        let mut list: Vec<R> = Vec::new();
        let mut more = true;
        if !fresh {
            (more, at) = self.more(at, b'}')?;
        }
        while more {
            at = at.space();
            if at.peek() != 0x22 {
                return self.error(at);
            }
            at = at.skip(1);
            let s = &self.m.states[if state == 0 { outer } else { state } as usize];
            let guess = if state == 0 { s.inner } else { s.next };
            match self.goes_on(guess, at) {
                Some(p) if list.is_empty() => (state, at) = (guess, p),
                _ => {
                    let name;
                    (name, at) = self.name(at)?;
                    if list.is_empty() && self.m.states[state as usize].count < MANY {
                        state = self.step(state, name, outer);
                    } else {
                        if list.is_empty() {
                            list = self.names(state);
                        }
                        list.push(name);
                    }
                }
            }
            at = at.space();
            if at.peek() != 0x3A {
                return self.error(at);
            }
            let v;
            (v, at) = self.value(at.skip(1), state)?;
            vm.s().temps.push(v);
            (more, at) = self.more(at, b'}')?;
        }
        let r = if list.is_empty() { self.finish(state, base, outer) } else { object::build(vm, &list, base, vm.s().p.adopts != 0) };
        vm.s().temps.truncate(base);
        Ok((abi::reference(r), at))
    }
    /// Does the text have the last name of this state, and a quote? Then it goes on after them.
    #[inline(always)]
    fn goes_on(&self, state: u32, at: At<U>) -> Option<At<U>> {
        let s = &self.m.states[state as usize];
        let n = s.len as usize;
        if size_of::<U>() == 1 {
            if (at.word() ^ s.word) & s.mask != 0 || s.mask == 0 {
                return None;
            }
            if n >= 8 {
                // The name has no zeros, so this stops before the end of the text.
                let name = self.vm.at(s.name + abi::STR_DATA);
                if (8..n).any(|i| at.skip(i).peek() != unsafe { *name.add(i) } as u32) || at.skip(n).peek() != 0x22 {
                    return None;
                }
            }
        } else if s.name == 0 || at.to(self.end).len() <= n || at.skip(n).peek() != 0x22 || !U::text(at.to(at.skip(n))).same(text::view(self.vm, s.name)) {
            return None;
        }
        Some(at.skip(n + 1))
    }
    fn name(&mut self, from: At<U>) -> Res<(R, At<U>)> {
        let at = U::special(from);
        if at.peek() != 0x22 {
            let (r, at) = self.escaped(from, at)?;
            return Ok((text::atom(self.vm, r), at));
        }
        Ok((text::atom_of(self.vm, U::text(from.to(at))), at.skip(1)))
    }
    /// The state after one more name, which is what to expect next time.
    fn step(&mut self, from: u32, name: R, outer: u32) -> u32 {
        let key = Pairs::key(from, name);
        let m = &mut self.m;
        let to = m.steps.get(key).unwrap_or_else(|| {
            let t = text::view(self.vm, name);
            let plain = t.iter().all(|c| c >= 0x20 && c != 0x22 && c != 0x5C);
            let (mut word, mut mask) = (0, 0);
            if let (Text::One(s), true) = (t, plain) {
                for (i, &c) in s.iter().chain(b"\"").take(8).enumerate() {
                    word |= (c as u64) << (8 * i);
                    mask |= 0xFF << (8 * i);
                }
            }
            // Longer than any text, if it's never written as it is.
            let len = if plain { t.len() as u32 } else { u32::MAX };
            m.states.push(State { name, len, word, mask, before: from, count: m.states[from as usize].count + 1, next: 0, inner: 0, last: 0, form: How::New });
            m.steps.set(key, m.states.len() as u32 - 1);
            m.states.len() as u32 - 1
        });
        if from == 0 { m.states[outer as usize].inner = to } else { m.states[from as usize].next = to }
        to
    }
    fn names(&self, mut state: u32) -> Vec<R> {
        let mut out = Vec::new();
        while state != 0 {
            out.push(self.m.states[state as usize].name);
            state = self.m.states[state as usize].before;
        }
        out.reverse();
        out
    }
    /// Makes an object with the names of this state and the values that were put aside.
    fn finish(&mut self, state: u32, base: usize, outer: u32) -> R {
        let vm = self.vm;
        if let How::Known(i) = self.m.states[state as usize].form {
            self.m.states[outer as usize].last = i + 1;
            let f = self.m.forms[i as usize];
            let r = f.how.blank(vm);
            let fields = &self.m.fields[f.from as usize..f.to as usize];
            if vm.s().temps[base..].iter().zip(fields).all(|(&v, p)| p.place.put(vm, r, v)) {
                return r;
            }
        }
        let names = self.names(state);
        let r = object::build(vm, &names, base, vm.s().p.adopts != 0);
        if let How::New = self.m.states[state as usize].form {
            self.m.states[state as usize].form = How::Slow;
            let plain = names.iter().all(|&n| text::view(vm, n).iter().all(|c| (0x20..0x100).contains(&c) && c != 0x22 && c != 0x5C));
            if let (true, Some((how, places))) = (plain, Recipe::of(vm, r, names.len())) {
                let m = &mut self.m;
                let from = m.fields.len() as u32;
                let mut at = state;
                for (&name, &place) in names.iter().zip(&places).rev() {
                    let text = m.texts.len();
                    m.texts.push(b'"');
                    m.texts.extend(text::view(vm, name).iter().map(|c| c as u8));
                    m.texts.extend(b"\":");
                    let (mut first, mut mask) = (0, 0);
                    for (i, &c) in m.texts[text..].iter().take(16).enumerate() {
                        first |= (c as u128) << (8 * i);
                        mask |= 0xFF << (8 * i);
                    }
                    m.fields.push(Field { first, mask, text: text as u32, len: (m.texts.len() - text) as u32, place, state: at });
                    at = m.states[at as usize].before;
                }
                m.fields[from as usize..].reverse();
                m.forms.push(Form { how, from, to: m.fields.len() as u32 });
                m.states[state as usize].form = How::Known(m.forms.len() as u32 - 1);
                m.states[outer as usize].last = m.forms.len() as u32;
            }
        }
        r
    }
}
