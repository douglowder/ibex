//! Text: comparing strings, looking inside them, and choosing by them.
//!
//! The empty string and those of one one-byte character exist once each, at fixed addresses, so that a comparison with
//! one of them is one of addresses and never looks inside a string.
//!
//! @ref LLP 0038#4-values-and-objects — strings of one byte or none are made once

use super::*;
use crate::image::code;

impl Low<'_> {
    /// The text of a value that isn't an object, in one piece. It nearly always is a string already.
    pub(super) fn flat_str(&mut self, v: V) -> V {
        let x = match self.ty(v) {
            t if t.only(STR) => self.get(v, Rep::Ref),
            t if t.may(STR) => self.unless_text(v, Self::to_str),
            _ => self.to_str(v),
        };
        self.flat(x)
    }
    /// One string after another.
    pub(super) fn concat(&mut self, p: V, q: V) -> V {
        let empty = self.text("");
        match (self.out.int(p), self.out.int(q)) {
            (x, _) if x == self.out.int(empty) => q,
            (_, x) if x == self.out.int(empty) => p,
            _ => self.e(Op::Join, &[p, q], Rep::Ref),
        }
    }
    /// The string for a character.
    pub(super) fn char_text(&mut self, c: V) -> V {
        self.e(Op::Char, &[c], Rep::Ref)
    }
    /// The code unit at a position that is in bounds. Loops can be made for strings of either width.
    pub(super) fn char_at(&mut self, r: V, i: V) -> V {
        if self.from_end(r, i) {
            // The text may still be growing, and is better not written out for this.
            let p = self.ptr(r);
            let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
            let one = self.cmpk(Cc::Eq, shape, shape::STR1 as i64);
            let read = |s: &mut Self| {
                let d = s.chars(p);
                s.e(Op::LdX(Mt::U8, Alias::Frozen), &[d, i], Rep::I32)
            };
            let c = self.either(one, Rep::I32, read, |s| s.rt(Rt::str_unit, &[r, i]));
            self.out.range.insert(c, (0, 0xFFFF));
            return c;
        }
        let f = self.flat(r);
        let p = self.ptr(f);
        let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
        let d = self.chars(p);
        let one = self.cmpk(Cc::Eq, shape, shape::STR1 as i64);
        let mut arms = vec![];
        let wide = self.unless(one, true);
        for m in [Mt::U8, Mt::U16] {
            let c = self.e(Op::LdX(m, Alias::Frozen), &[d, i], Rep::I32);
            self.arm(&mut arms, c);
            if m == Mt::U8 {
                self.start(wide);
            }
        }
        let c = self.meet(arms, Rep::I32);
        self.out.range.insert(c, (0, 0xFFFF));
        c
    }
    /// Is this a position a little before the end of a string?
    fn from_end(&self, r: V, i: V) -> bool {
        let a = self.out.args(i);
        let k = match *self.out.op(i) {
            Op::AK(Alu::Add, k) => k,
            Op::AK(Alu::Sub, k) => -k,
            _ => return false,
        };
        let is = |op: &dyn Fn(&Op) -> bool, v: V| Some(v).filter(|&v| op(self.out.op(v))).map(|v| self.out.args(v)[0]);
        let of = is(&|x| matches!(x, Op::Ld(Mt::W, n, _) if *n == abi::STR_LEN as i32), a[0]).and_then(|p| is(&|x| x == &Op::PtrOf, p));
        (-16..0).contains(&k) && of == Some(r) && !self.is_flat(r, 8)
    }
    /// Where the characters of a string are that isn't a rope. Those of a short one follow its header.
    pub(super) fn chars(&mut self, p: V) -> V {
        let r = self.ld(Mt::W, p, abi::STR_FROM, Alias::Frozen, Rep::Ref);
        self.ptr(r)
    }
    /// A string that isn't a rope.
    pub(super) fn flat(&mut self, r: V) -> V {
        if self.is_flat(r, 8) {
            return r;
        }
        self.rt(Rt::flat, &[r])
    }
    fn is_flat(&self, r: V, depth: u32) -> bool {
        match self.out.op(r) {
            // Compiled code itself only makes flat ones.
            Op::I(_) | Op::RefOf | Op::Char | Op::Short(_) => true,
            Op::Join => matches!(self.out.args(r), [x] if self.out.rep(*x) != Rep::Loose),
            Op::CallRt(f) => matches!(f, Rt::flat | Rt::str_slice | Rt::str_case | Rt::str_trim | Rt::str_repeat | Rt::str_pad | Rt::num_based),
            Op::Sel => self.out.args(r)[1..].iter().all(|&x| self.is_flat(x, depth.saturating_sub(1))),
            Op::Phi if depth > 0 => !self.out.args(r).is_empty() && self.out.args(r).iter().all(|&x| self.is_flat(x, depth - 1)),
            _ => false,
        }
    }
    pub(super) fn length(&mut self, r: V) -> V {
        let p = self.ptr(r);
        self.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32)
    }
    fn is_short(&self, s: Atom) -> bool {
        let b = self.a.p.atoms.bytes(s);
        b.len() < 2 || b.len() == 2 && b[0] < 0xC4 && b[0] >= 0xC2
    }
    /// Does the same text always mean the same string, whatever it's compared with?
    pub(super) fn unique(&self, t: &Ty) -> bool {
        !t.strs.any() && t.strs.list().iter().all(|&s| self.is_short(s))
    }

    /// A text that can only be one of a few (`infer/texts.rs`). Everything else takes it for the name itself, of which
    /// there's just one. So it's picked by what it's made from, or else looked up once it's made.
    pub(super) fn few_texts(&mut self, v: V) {
        if let Some((x, all)) = self.a.text_for(self.f, v).filter(|(x, _)| self.ty(*x).only(STR)) {
            let mut to: Vec<(Atom, B)> = vec![];
            let mut cases = vec![];
            for (from, name) in all {
                let b = match to.iter().find(|x| x.0 == name) {
                    Some(x) => x.1,
                    None => self.block(false),
                };
                if !to.iter().any(|x| x.0 == name) {
                    to.push((name, b));
                }
                cases.push((Const::Str(from), b));
            }
            self.name_switch(x, &cases);
            let mut arms = vec![];
            for (name, b) in to {
                self.start(b);
                let x = self.known(Known::Str(name), Rep::Ref);
                self.arm(&mut arms, x);
            }
            let x = self.meet(arms, Rep::Ref);
            return self.set(v, x);
        }
        self.usual(v);
        if self.dead {
            return;
        }
        let (x, t) = (self.raw(v), self.ty(v));
        self.val[v as usize] = NONE;
        let name = |s: &mut Self| {
            let r = s.conv(x, Rep::Ref);
            s.rt(Rt::name, &[r])
        };
        let x = if t.only(STR) { name(self) } else {
            let (is, rep) = (self.is_kind_of(x, t, STR), self.out.rep(x));
            self.either(is, rep, |s| { let y = name(s); s.conv(y, rep) }, |_| x)
        };
        self.set(v, x);
    }

    // ----- comparing -----
    pub(super) fn same_text(&mut self, a: V, b: V) -> V {
        let (x, y) = (self.ty(a), self.ty(b));
        let (p, q) = (self.get(a, Rep::Ref), self.get(b, Rep::Ref));
        self.same_refs(p, q, x, y)
    }
    /// Do two strings of these types have the same text?
    fn same_refs(&mut self, p: V, q: V, x: &Ty, y: &Ty) -> V {
        for (p, q, t) in [(p, q, y), (q, p, x)] {
            let text = if let (&[s], false) = (t.strs.list(), t.strs.any()) { Some(s) } else { None };
            if let Some(x) = self.same_part(p, q, text) {
                return x;
            }
        }
        // Constant strings exist once each.
        if !x.strs.any() && !y.strs.any() || self.unique(x) || self.unique(y) {
            return self.cmp(Cc::Eq, p, q);
        }
        for (p, t) in [(p, y), (q, x)] {
            if let (&[s], false) = (t.strs.list(), t.strs.any()) {
                return self.is_text(p, s);
            }
        }
        let same = self.cmp(Cc::Eq, p, q);
        let differ = self.unless(same, false);
        let mut arms = vec![];
        let one = self.k(1, Rep::Bool);
        self.arm(&mut arms, one);
        self.start(differ);
        let (m, n) = (self.length(p), self.length(q));
        let len = self.cmp(Cc::Eq, m, n);
        let no = self.unless(len, false);
        // The first characters nearly always tell. Shorter strings have zeros after their last.
        let (p, q) = (self.flat(p), self.flat(q));
        let [v, w] = [p, q].map(|r| {
            let r = self.ptr(r);
            let d = self.chars(r);
            self.ld(Mt::D, d, 0, Alias::Frozen, Rep::I64)
        });
        let first = self.cmp(Cc::Eq, v, w);
        let next = self.block(false);
        self.end(Term::Br(first, next, no));
        self.start(next);
        let e = self.rt(Rt::str_eq, &[p, q]);
        self.arm(&mut arms, e);
        self.start(no);
        let z = self.k(0, Rep::Bool);
        self.arm(&mut arms, z);
        self.meet(arms, Rep::Bool)
    }
    /// Is a part of a string the same as another string, whose text may be known? It's compared where it is, so that
    /// the part need not become a string of its own.
    fn same_part(&mut self, part: V, q: V, text: Option<Atom>) -> Option<V> {
        let &(r, from, to) = self.cuts.get(&part)?;
        let slow = |s: &mut Self| s.rt(Rt::str_same, &[r, from, to, q]);
        let known = text.map(|s| crate::image::encode(self.a.p.atoms.bytes(s))).filter(|t| !t.1 && (1..=16).contains(&t.2));
        if known.is_none() && text.is_some_and(|s| self.is_short(s)) {
            return None;
        }
        let Some((bytes, _, n)) = known else {
            let q = self.flat(q);
            return Some(self.rt(Rt::str_same, &[r, from, to, q]));
        };
        let p = self.ptr(r);
        let (shape, len) = (self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32), self.length(r));
        let end = if self.out.int(to) == Some(i32::MAX as i64) { len } else { to };
        let tests = [self.cmpk(Cc::Eq, shape, shape::STR1 as i64), self.cmpk(Cc::Ge, from, 0), self.cmp(Cc::Ls, end, len)];
        let ok = tests.into_iter().reduce(|x, y| self.alu(Alu::And, x, y)).unwrap();
        let fast = |s: &mut Self| {
            let m = s.alu(Alu::Sub, end, from);
            let long = s.cmpk(Cc::Eq, m, n as i64);
            let is = |s: &mut Self| {
                let d = s.chars(p);
                s.part_is(d, from, &bytes)
            };
            s.either(long, Rep::Bool, is, |s| s.k(0, Rep::Bool))
        };
        Some(self.either(ok, Rep::Bool, fast, slow))
    }
    /// Are there these one to sixteen characters at a position of a string of one-byte characters that has as many? `d`
    /// is where its first one is.
    pub(super) fn part_is(&mut self, d: V, from: V, bytes: &[u8]) -> V {
        let n = bytes.len();
        let i = self.cv(Conv::Zext, from, Rep::I64);
        let at = self.alu(Alu::Add, d, i);
        let word = |b: &[u8]| b.iter().rev().fold(0u64, |w, &b| w << 8 | b as u64) as i64;
        if n < 8 {
            let w = self.ld(Mt::D, at, 0, Alias::Frozen, Rep::I64);
            let w = self.aluk(Alu::And, w, (1 << (8 * n)) - 1);
            return self.cmpk(Cc::Eq, w, word(bytes));
        }
        // The first eight and the last eight, which may overlap.
        let same = [0, n - 8].map(|k| {
            let w = self.ld(Mt::D, at, k as u32, Alias::Frozen, Rep::I64);
            self.cmpk(Cc::Eq, w, word(&bytes[k..k + 8]))
        });
        self.alu(Alu::And, same[0], same[1])
    }
    /// Does a string built at run time have exactly this text?
    pub(super) fn is_text(&mut self, r: V, s: Atom) -> V {
        if self.cuts.contains_key(&r) {
            let q = self.atom(s);
            if let Some(x) = self.same_part(r, q, Some(s)) {
                return x;
            }
        }
        if self.is_short(s) {
            let k = self.im.atom(&self.a.p.atoms, self.l, s);
            return self.cmpk(Cc::Eq, r, k as i64);
        }
        let (bytes, wide, n) = crate::image::encode(self.a.p.atoms.bytes(s));
        let p = self.ptr(r);
        let len = self.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32);
        let ok = self.cmpk(Cc::Eq, len, n as i64);
        let no = self.unless(ok, false);
        let mut arms = vec![];
        if wide || n > 16 {
            let (f, q) = (self.flat(r), self.atom(s));
            let e = self.rt(Rt::str_eq, &[f, q]);
            self.arm(&mut arms, e);
        } else {
            // Strings are padded with zeros, so whole words can be compared. One this short has its own characters.
            let f = self.flat(r);
            let p = self.ptr(f);
            let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
            let mut e = self.cmpk(Cc::Eq, shape, shape::STR1 as i64);
            for (i, w) in bytes.chunks(8).enumerate() {
                let mut b = [0u8; 8];
                b[..w.len()].copy_from_slice(w);
                let have = self.ld(Mt::D, p, abi::STR_DATA + 8 * i as u32, Alias::Frozen, Rep::I64);
                let c = self.cmpk(Cc::Eq, have, i64::from_le_bytes(b));
                e = self.e(Op::A(Alu::And), &[e, c], Rep::Bool);
            }
            self.arm(&mut arms, e);
        }
        self.start(no);
        let z = self.k(0, Rep::Bool);
        self.arm(&mut arms, z);
        self.meet(arms, Rep::Bool)
    }
    /// Does a string in one piece begin or end with this one? None if that takes more than comparing one word.
    pub(super) fn begins(&mut self, r: V, with: &Ty, end: bool) -> Option<V> {
        let (&[text], false) = (with.strs.list(), with.strs.any()) else { return None };
        let (bytes, wide, n) = crate::image::encode(self.a.p.atoms.bytes(text));
        if wide || !with.only(STR) || !(1..=8).contains(&n) {
            return None;
        }
        let word = bytes.iter().rev().fold(0, |w, &b| w << 8 | b as u64);
        let p = self.ptr(r);
        let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
        let one = self.cmpk(Cc::Eq, shape, shape::STR1 as i64);
        let fast = |s: &mut Self| {
            let len = s.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32);
            let long = s.cmpk(Cc::Ge, len, n as i64);
            let rest = 64 - 8 * n as i64;
            // A short string has its own header before its first character, and zeros after its last.
            let d = s.chars(p);
            let have = if end {
                let q = s.e(Op::A(Alu::Add), &[d, len], Rep::Ptr);
                let w = s.e(Op::Ld(Mt::D, -8, Alias::Frozen), &[q], Rep::I64);
                if rest > 0 { s.aluk(Alu::Shr, w, rest) } else { w }
            } else {
                let w = s.ld(Mt::D, d, 0, Alias::Frozen, Rep::I64);
                if rest > 0 { s.aluk(Alu::And, w, (1 << (8 * n)) - 1) } else { w }
            };
            let same = s.cmpk(Cc::Eq, have, word as i64);
            s.e(Op::A(Alu::And), &[long, same], Rep::Bool)
        };
        Some(self.either(one, Rep::Bool, fast, |s| {
            let (x, end) = (s.atom(text), s.i(end as i64));
            s.rt(Rt::str_has, &[r, x, end])
        }))
    }
    /// `===` for values that may be of several kinds.
    pub(super) fn identical(&mut self, a: V, b: V) -> V {
        let (x, y) = (self.ty(a), self.ty(b));
        let both = x.k & y.k;
        let (p, q) = (self.raw(a), self.raw(b));
        if both & BIG != 0 {
            return self.rt(Rt::strict_eq, &[p, q]);
        }
        if both & STR == 0 || !x.strs.any() && !y.strs.any() || self.unique(x) || self.unique(y) {
            return self.same_bits(p, q, x, y);
        }
        let other = self.block(false);
        for v in [a, b] {
            if !self.ty(v).only(STR) {
                let is = self.is_kind(v, STR);
                let next = self.block(false);
                self.end(Term::Br(is, next, other));
                self.start(next);
            }
        }
        let (r, s) = (self.conv(p, Rep::Ref), self.conv(q, Rep::Ref));
        let mut arms = vec![];
        let e = self.same_refs(r, s, x, y);
        self.arm(&mut arms, e);
        self.start(other);
        let e = self.same_bits(p, q, x, y);
        self.arm(&mut arms, e);
        self.meet(arms, Rep::Bool)
    }
    /// Are two values the same that aren't strings, or strings that exist only once?
    fn same_bits(&mut self, p: V, q: V, x: &Ty, y: &Ty) -> V {
        let (r, s) = (self.out.rep(p), self.out.rep(q));
        if !x.may(NUM) || !y.may(NUM) {
            // One of them is a reference, which looks the same in every untyped form.
            let to = if r.untyped() { r } else if s.untyped() { s } else if x.may(NUM) || y.may(NUM) { Rep::Any } else { Rep::Ref };
            let [p, q] = [p, q].map(|v| if self.out.rep(v).untyped() { self.e(Op::Copy, &[v], to) } else { self.conv(v, to) });
            return self.cmp(Cc::Eq, p, q);
        }
        let whole = |r: Rep| matches!(r, Rep::I32 | Rep::Bool | Rep::Ref | Rep::AnyI);
        if whole(r) && whole(s) {
            // Without doubles, every value has only one form.
            let (p, q) = (self.conv(p, Rep::AnyI), self.conv(q, Rep::AnyI));
            return self.cmp(Cc::Eq, p, q);
        }
        // As doubles, references aren't equal to anything.
        let [f, g] = [(p, x), (q, y)].map(|(v, t)| {
            if t.only(NUM) {
                return self.conv(v, Rep::F64);
            }
            let v = self.conv(v, Rep::Any);
            self.cv(Conv::Bits2F, v, Rep::F64)
        });
        let e = self.cmp(Cc::Eq, f, g);
        if x.only(NUM) || y.only(NUM) {
            return e;
        }
        let (p, q) = (self.conv(p, Rep::Any), self.conv(q, Rep::Any));
        let (same, r) = (self.cmp(Cc::Eq, p, q), self.e(Op::Tag(Tag::Ref), &[p], Rep::Bool));
        let same = self.alu(Alu::And, same, r);
        self.alu(Alu::Or, e, same)
    }
    /// `<` and its like for two strings.
    pub(super) fn order(&mut self, c: Cc, p: V, q: V) -> V {
        let known = |s: &Self, r: V| s.out.int(r).and_then(code);
        let text = |s: &mut Self| {
            let (p, q) = (s.flat(p), s.flat(q));
            // Behind a text are zeros, so of two different words the smaller one belongs to the text that comes first.
            let (x, y) = (s.ptr(p), s.ptr(q));
            let [(k, m), (l, n)] = [x, y].map(|x| {
                let (k, d) = (s.shape_of(x), s.chars(x));
                let w = s.ld(Mt::D, d, 0, Alias::Frozen, Rep::I64);
                (s.cmpk(Cc::Eq, k, shape::STR1 as i64), s.cv(Conv::Rev, w, Rep::I64))
            });
            let (both, differ) = (s.e(Op::A(Alu::And), &[k, l], Rep::Bool), s.cmp(Cc::Ne, m, n));
            let ok = s.e(Op::A(Alu::And), &[both, differ], Rep::Bool);
            let less = matches!(c, Cc::Lt | Cc::Le);
            let all = |s: &mut Self| {
                let n = s.rt(Rt::str_cmp, &[p, q]);
                s.cmpk(c, n, 0)
            };
            s.either(ok, Rep::Bool, |s| s.cmp(if less { Cc::Lo } else { Cc::Hi }, m, n), all)
        };
        let (r, k, c) = match (known(self, p), known(self, q)) {
            (_, Some(k)) => (p, k, c),
            (Some(k), _) => (q, k, c.swap()),
            _ => return text(self),
        };
        // One character against another is nearly always what this is.
        let x = self.e(Op::Code, &[r], Rep::I32);
        let ok = self.cmpk(Cc::Lo, x, 256);
        self.either(ok, Rep::Bool, |s| s.cmpk(c, x, k), text)
    }

    // ----- choosing -----
    /// Chooses among the cases that are single characters with one test. Returns whether it did, after which the cases
    /// that are left still have to be tried.
    pub(super) fn char_switch(&mut self, v: V, cases: &mut Vec<(Const, B)>, default: Option<B>) -> bool {
        let one = |s: &Self, c: &Const| if let Const::Str(a) = *c { s.is_short(a).then(|| s.a.p.atoms.get(a).chars().next()).flatten() } else { None };
        let mut k: Vec<(i64, B)> = vec![];
        for (c, b) in cases.iter() {
            if let Some(n) = one(self, c) {
                if !k.iter().any(|x| x.0 == n as i64) {
                    k.push((n as i64, *b));
                }
            }
        }
        let x = self.raw(v);
        if k.len() < 3 || self.out.rep(x) != Rep::Ref {
            return false;
        }
        cases.retain(|c| one(self, &c.0).is_none());
        let x = self.e(Op::Code, &[x], Rep::I32);
        let other = if cases.is_empty() { default } else { Some(self.block(false)) };
        self.int_switch(x, k, other, (i32::MIN as i64, i32::MAX as i64));
        if let (false, Some(b)) = (cases.is_empty(), other) {
            self.start(b);
        }
        true
    }
}
