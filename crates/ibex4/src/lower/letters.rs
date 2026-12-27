//! Methods of strings, and conversions between text and numbers, that need no general call: a few instructions do, or a
//! function of the runtime that takes just what it needs. Whatever could run the program's own code or throw is left to
//! the general versions.
//!
//! @ref LLP 0038#8-built-ins — built-ins that compiled code calls directly

use super::*;
use crate::infer::Root;

impl Low<'_> {
    pub(super) fn letters(&mut self, v: V, name: &str, this: V, a: &[V]) -> Option<V> {
        let rep = rep_of(self.ty(v));
        let plain = |s: &Self, i: usize| a.get(i).is_some_and(|&x| !s.ty(x).may(OBJ | SYM | BIG));
        let num = |s: &Self, i: usize| a.get(i).is_some_and(|&x| s.ty(x).only(NUM));
        let small = |s: &Self, i: usize| num(s, i) && s.ty(a[i]).num.fits_i32();
        if name.starts_with("String#") && !self.ty(this).only(STR) {
            return None;
        }
        let undefined = |s: &mut Self| s.missing(rep);
        Some(match name {
            "String#charCodeAt" | "String#codePointAt" if a.len() == 1 && num(self, 0) => {
                let points = name == "String#codePointAt";
                if self.is_first(a[0]) {
                    if let Some(c) = self.code_of(this, points) {
                        return Some(c);
                    }
                }
                let r = self.get(this, Rep::Ref);
                let read = |s: &mut Self, i: V| if points { s.point_at(r, i) } else { s.char_at(r, i) };
                if small(self, 0) && !self.ty(v).may(UNDEF) && self.ty(v).num.fits_i32() {
                    let i = self.get(a[0], Rep::I32);
                    return Some(read(self, i));
                }
                let (i, ok) = self.in_string(r, a[0]);
                self.either(ok, rep, |s| read(s, i), |s| if points { undefined(s) } else { s.f(f64::NAN) })
            }
            // From one position to the next there's one character, or none.
            "String#charAt" | "String#slice" | "String#substring" if num(self, 0) && if name == "String#charAt" { a.len() == 1 } else { a.len() == 2 && self.is_next(a[0], a[1]) } => {
                let r = self.get(this, Rep::Ref);
                let (i, ok) = self.in_string(r, a[0]);
                let read = |s: &mut Self| {
                    let c = s.char_at(r, i);
                    s.char_text(c)
                };
                self.either(ok, Rep::Ref, read, |s| s.text(""))
            }
            // A position below zero counts from the end.
            "String#at" if num(self, 0) => {
                let (r, k) = (self.get(this, Rep::Ref), self.below_zero(a[0]));
                let (n, i) = (self.length(r), self.narrow(a[0]));
                let (back, below) = (self.alu(Alu::Add, i, n), self.cmpk(Cc::Lt, i, 0));
                let i = if let Some(k) = k { self.aluk(Alu::Add, n, k) } else { self.sel(below, back, i) };
                let ok = self.cmp(Cc::Lo, i, n);
                let read = |s: &mut Self| {
                    let c = s.char_at(r, i);
                    s.char_text(c)
                };
                self.either(ok, rep, read, undefined)
            }
            "String.fromCharCode" if (1..=8).contains(&a.len()) && (0..a.len()).all(|i| plain(self, i)) => {
                let text = |s: &mut Self, &x: &V| {
                    let n = s.ty(x).num;
                    let c = s.to_i32(x);
                    let c = if n.lo >= 0.0 && n.hi <= 65535.0 && !n.nan { c } else { s.aluk(Alu::And, c, 0xFFFF) };
                    s.char_text(c)
                };
                let all: Vec<V> = a.iter().map(|x| text(self, x)).collect();
                if let [x] = all[..] { x } else { self.e(Op::Join, &all, Rep::Ref) }
            }
            "String#concat" if (0..a.len()).all(|i| plain(self, i)) => {
                let first = self.get(this, Rep::Ref);
                a.iter().fold(first, |s, &x| {
                    let x = self.to_str(x);
                    self.concat(s, x)
                })
            }
            "String#slice" if (0..a.len().min(2)).all(|i| num(self, i)) => {
                let r = self.get(this, Rep::Ref);
                let (from, mut to) = self.span(a);
                if a.len() == 1 && self.below_zero(a[0]).is_some() {
                    return Some(self.rt(Rt::str_slice, &[r, from, to]));
                }
                let f = self.flat(r);
                if let Some(k) = a.get(1).and_then(|&x| self.below_zero(x)) {
                    let n = self.length(f);
                    let i = self.aluk(Alu::Add, n, k.max(i32::MIN as i64));
                    to = self.not_below_zero(i);
                }
                self.slice(f, from, to)
            }
            // The same, except that a negative position is zero and the smaller position comes first.
            "String#substring" if !a.is_empty() && (0..a.len().min(2)).all(|i| num(self, i)) => {
                let r = self.get(this, Rep::Ref);
                let (mut from, mut to) = self.span(a);
                for (k, x) in [&mut from, &mut to].into_iter().enumerate() {
                    if a.get(k).is_some_and(|&v| self.ty(v).num.lo < 0.0 || self.ty(v).num.nan) {
                        *x = self.not_below_zero(*x);
                    }
                }
                let back = self.cmp(Cc::Gt, from, to);
                let (lo, hi) = (self.sel(back, to, from), self.sel(back, from, to));
                let f = self.flat(r);
                self.slice(f, lo, hi)
            }
            // A position and a length. Below zero the position counts from the end.
            "String#substr" if !a.is_empty() && (0..a.len().min(2)).all(|i| num(self, i)) => {
                let r = self.flat_str(this);
                let (len, (i, n)) = (self.length(r), self.span(a));
                let (back, below) = (self.alu(Alu::Add, i, len), self.cmpk(Cc::Lt, i, 0));
                let i = self.sel(below, back, i);
                let i = self.not_below_zero(i);
                let from = self.least(i, len);
                let rest = self.alu(Alu::Sub, len, from);
                let n = self.least(n, rest);
                let n = self.not_below_zero(n);
                let to = self.alu(Alu::Add, from, n);
                self.slice(r, from, to)
            }
            "String#repeat" if a.len() == 1 && small(self, 0) => {
                let (r, n) = (self.flat_str(this), self.get(a[0], Rep::I32));
                self.rt(Rt::str_repeat, &[r, n])
            }
            "String#padStart" | "String#padEnd" if small(self, 0) && a.get(1).is_none_or(|&x| self.ty(x).only(STR)) => {
                let (r, n) = (self.flat_str(this), self.get(a[0], Rep::I32));
                let by = match a.get(1) {
                    Some(&x) => self.flat_str(x),
                    None => self.text(" "),
                };
                let before = self.i((name == "String#padStart") as i64);
                self.rt(Rt::str_pad, &[r, n, by, before])
            }
            "String#toUpperCase" | "String#toLowerCase" => {
                let (r, up) = (self.flat_str(this), self.i((name == "String#toUpperCase") as i64));
                self.rt(Rt::str_case, &[r, up])
            }
            "String#trim" | "String#trimStart" | "String#trimEnd" => {
                let (r, start, end) = (self.flat_str(this), self.i((name != "String#trimEnd") as i64), self.i((name != "String#trimStart") as i64));
                self.rt(Rt::str_trim, &[r, start, end])
            }
            "String#indexOf" | "String#includes" if a.len() == 1 && self.ty(a[0]).only(STR) && self.places(this).is_some() => {
                let (table, x) = (self.places(this).unwrap(), self.get(a[0], Rep::Ref));
                let c = self.e(Op::Code, &[x], Rep::I32);
                let one = self.cmpk(Cc::Lo, c, 256);
                let known = |s: &mut Self| {
                    let table = s.k(table as i64, Rep::Ref);
                    let table = s.ptr(table);
                    let i = s.e(Op::LdX(Mt::U8, Alias::Frozen), &[table, c], Rep::I32);
                    s.out.range.insert(i, (0, 255));
                    if name == "String#includes" {
                        return s.cmpk(Cc::Ne, i, 255);
                    }
                    let (none, no) = (s.cmpk(Cc::Eq, i, 255), s.i(-1));
                    s.sel(none, no, i)
                };
                let slow = |s: &mut Self| {
                    let (r, x, from) = (s.get(this, Rep::Ref), s.flat(x), s.i(0));
                    let i = s.rt(Rt::str_find, &[r, x, from]);
                    if name == "String#includes" { s.cmpk(Cc::Ge, i, 0) } else { i }
                };
                self.either(one, if name == "String#includes" { Rep::Bool } else { Rep::I32 }, known, slow)
            }
            "String#indexOf" | "String#includes" if matches!(a.len(), 1 | 2) && plain(self, 0) && (a.len() == 1 || num(self, 1)) => {
                let (r, x) = (self.flat_str(this), self.flat_str(a[0]));
                let from = match a.get(1) {
                    Some(&i) => self.narrow(i),
                    None => self.i(0),
                };
                let slow = |s: &mut Self| {
                    let i = s.rt(Rt::str_find, &[r, x, from]);
                    if name == "String#includes" { s.cmpk(Cc::Ge, i, 0) } else { i }
                };
                if name == "String#indexOf" || a.len() == 2 || constant(self.a, self.ty(a[0])).is_some() {
                    return Some(slow(self));
                }
                self.has_char(r, x, slow)
            }
            "String#lastIndexOf" if a.len() == 1 && plain(self, 0) => {
                let (r, x) = (self.flat_str(this), self.flat_str(a[0]));
                self.rt(Rt::str_last, &[r, x])
            }
            "String#startsWith" | "String#endsWith" if a.len() == 1 && plain(self, 0) => {
                let end = name == "String#endsWith";
                let (r, x) = (if end { self.get(this, Rep::Ref) } else { self.flat_str(this) }, self.flat_str(a[0]));
                match self.begins(r, self.ty(a[0]), end) {
                    Some(c) => c,
                    None if !end => self.begins_with(r, x),
                    None => {
                        let end = self.i(1);
                        self.rt(Rt::str_has, &[r, x, end])
                    }
                }
            }
            // From a position on, as programs that take text apart ask.
            "String#startsWith" if a.len() == 2 && plain(self, 0) && num(self, 1) => {
                let (r, x, i) = (self.flat_str(this), self.flat_str(a[0]), self.narrow(a[1]));
                let i = self.not_below_zero(i);
                let (t, one) = (self.ty(a[0]), if let &[s] = self.ty(a[0]).strs.list() { Some(s) } else { None });
                let known = one.filter(|_| t.only(STR) && !t.strs.any()).map(|s| crate::image::encode(self.a.p.atoms.bytes(s)));
                let slow = |s: &mut Self| s.rt(Rt::str_at, &[r, i, x]);
                let Some((bytes, _, n)) = known.filter(|t| !t.1 && (1..=16).contains(&t.2)) else { return Some(slow(self)) };
                let p = self.ptr(r);
                let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
                let ok = self.cmpk(Cc::Eq, shape, shape::STR1 as i64);
                let fast = |s: &mut Self| {
                    let len = s.length(r);
                    let last = s.aluk(Alu::Sub, len, n as i64);
                    let room = s.cmp(Cc::Le, i, last);
                    let is = |s: &mut Self| {
                        let d = s.chars(p);
                        s.part_is(d, i, &bytes)
                    };
                    s.either(room, Rep::Bool, is, |s| s.k(0, Rep::Bool))
                };
                self.either(ok, Rep::Bool, fast, slow)
            }
            "String#replace" | "String#replaceAll" if a.len() == 2 && plain(self, 0) && plain(self, 1) => {
                let (r, x, by) = (self.flat_str(this), self.flat_str(a[0]), self.flat_str(a[1]));
                let all = self.i((name == "String#replaceAll") as i64);
                self.rt(Rt::str_put, &[r, x, by, all])
            }
            "String#localeCompare" if a.len() <= 3 && plain(self, 0) && a[1..].iter().enumerate().all(|(i, &x)| self.ty(x).only(UNDEF) || i == 0 && self.is_english(x)) => {
                let (r, x) = (self.flat_str(this), self.flat_str(a[0]));
                self.rt(Rt::str_order, &[r, x])
            }
            "String#search" if a.len() == 1 && self.a.only_regexes(self.ty(a[0])) => {
                let (s, r) = (self.flat_str(this), self.get(a[0], Rep::Ref));
                // `lastIndex` plays no part in a search.
                if self.ty(a[0]).objs.list().iter().any(|&o| self.a.known_pattern(o).is_none_or(|p| p.1.global || p.1.sticky)) {
                    return Some(self.rt(Rt::regex_first, &[r, s]));
                }
                let ok = self.look(a[0], r, s, 1);
                let first = |s: &mut Self| {
                    let vm = s.vm();
                    s.ld(Mt::W, vm, abi::vm::ARGS, Alias::Vm, Rep::I32)
                };
                self.either(ok, Rep::I32, first, |s| s.i(-1))
            }
            "parseInt" if plain(self, 0) && (a.len() == 1 || plain(self, 1)) => {
                let base = if a.len() > 1 { self.to_i32(a[1]) } else { self.i(0) };
                let text = |s: &mut Self| {
                    let r = s.flat_str(a[0]);
                    s.rt(Rt::parse_int, &[r, base])
                };
                if !matches!(self.out.int(base), Some(0 | 10)) || !num(self, 0) {
                    return Some(text(self));
                }
                // The digits before the point are the number without what comes after it, unless it's written with an
                // exponent. Minus zero is written as zero.
                let (x, zero) = (self.to_f64(a[0]), self.f(0.0));
                let x = self.fpu(Fpu::Add, x, zero);
                if small(self, 0) {
                    return Some(x);
                }
                let (size, most, least) = (self.e(Op::F1(Fun::Abs), &[x], Rep::F64), self.f(1e21), self.f(1e-6));
                let (below, above, none) = (self.cmp(Cc::Lt, size, most), self.cmp(Cc::Ge, size, least), self.cmp(Cc::Eq, x, zero));
                let some = self.alu(Alu::Or, above, none);
                let ok = self.alu(Alu::And, below, some);
                self.either(ok, Rep::F64, |s| s.e(Op::F1(Fun::Trunc), &[x], Rep::F64), text)
            }
            "parseFloat" if a.len() == 1 && plain(self, 0) => {
                if num(self, 0) {
                    let (x, zero) = (self.to_f64(a[0]), self.f(0.0));
                    return Some(self.fpu(Fpu::Add, x, zero));
                }
                let r = self.flat_str(a[0]);
                self.rt(Rt::parse_float, &[r])
            }
            "Number#toString" if self.ty(this).only(NUM) && a.len() < 2 => {
                let base = match a.first().map(|&x| constant(self.a, self.ty(x))) {
                    None | Some(Some(Known::Odd(abi::UNDEF))) => 10.0,
                    Some(Some(Known::Num(n))) => n,
                    _ => return None,
                };
                if base == 10.0 {
                    return Some(self.to_str(this));
                }
                if base.fract() != 0.0 || !(2.0..=36.0).contains(&base) {
                    return None;
                }
                let (x, base) = (self.to_f64(this), self.i(base as i64));
                self.rt(Rt::num_based, &[x, base])
            }
            _ => return None,
        })
    }
    /// Calls a method that takes positions in a text, if some of these are numbers that may be missing, as when they were
    /// found earlier or not at all.
    pub(super) fn unsure(&mut self, v: V, b: Bi, this: V, a: &[V]) -> bool {
        let places = match b.name() {
            "String#charCodeAt" | "String#codePointAt" | "String#charAt" | "String#at" => 0..1,
            "String#slice" | "String#substring" | "String#substr" => 0..2,
            "String#indexOf" | "String#includes" | "String#startsWith" if a.first().is_some_and(|&x| !self.ty(x).may(OBJ | SYM | BIG)) => 1..2,
            _ => return false,
        };
        let places = a.get(places.start..places.end.min(a.len())).unwrap_or(&[]);
        let open: Vec<V> = places.iter().copied().filter(|&x| !self.ty(x).only(NUM)).collect();
        if open.is_empty() || !self.ty(this).only(STR) || !places.iter().all(|&x| self.ty(x).may(NUM)) {
            return false;
        }
        let all: Vec<V> = open.iter().map(|&x| self.is_kind(x, NUM)).collect();
        let ok = all[1..].iter().fold(all[0], |x, &y| self.e(Op::A(Alu::And), &[x, y], Rep::Bool));
        let rep = rep_of(self.ty(v));
        let sure = |s: &mut Self| {
            s.numbers(&open, &mut |s| s.call_builtin(v, b, this, a));
            let x = s.get(v, rep);
            s.val[v as usize] = NONE;
            x
        };
        let other = |s: &mut Self| {
            let args: Vec<Arg> = a.iter().map(|&x| Arg::Src(x)).collect();
            s.builtin_call(b, Arg::Src(this), &args, 0)
        };
        let x = self.either(ok, rep, sure, other);
        self.set(v, x);
        true
    }
    /// Does something where these values are known to be numbers.
    fn numbers(&mut self, list: &[V], run: &mut dyn FnMut(&mut Self)) {
        match list {
            [] => run(self),
            &[x, ref more @ ..] => {
                let t = self.ty(x).keep(NUM);
                self.with(x, t, |s| s.numbers(more, run));
            }
        }
    }
    /// If a value is a certain text, such as an alphabet: a table with the first place of each one-byte character in it.
    fn places(&mut self, v: V) -> Option<u32> {
        let Some(Known::Str(s)) = constant(self.a, self.ty(v)) else { return None };
        let (bytes, wide, n) = crate::image::encode(self.a.p.atoms.bytes(s));
        if wide || !(3..=254).contains(&n) {
            return None;
        }
        let mut table = vec![255; 256];
        bytes.iter().enumerate().rev().for_each(|(i, &c)| table[c as usize] = i as u8);
        Some(self.im.raw(table))
    }
    /// Is one character among the few of a short text, as in `stops.includes(c)`? All eight are compared at once.
    fn has_char(&mut self, r: V, x: V, slow: impl FnOnce(&mut Self) -> V) -> V {
        let (p, c) = (self.ptr(r), self.e(Op::Code, &[x], Rep::I32));
        let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
        let (n, k) = (self.length(r), self.aluk(Alu::Add, c, -1));
        // Zeros follow the last character, so zero itself can't be told from them.
        let (one, short, narrow) = (self.cmpk(Cc::Lo, k, 255), self.cmpk(Cc::Ls, n, 8), self.cmpk(Cc::Eq, shape, shape::STR1 as i64));
        let ok = self.alu(Alu::And, one, short);
        let ok = self.alu(Alu::And, ok, narrow);
        let fast = |s: &mut Self| {
            const ONES: i64 = 0x0101_0101_0101_0101;
            let (all, c) = (s.ld(Mt::D, p, abi::STR_DATA, Alias::Frozen, Rep::I64), s.cv(Conv::Zext, c, Rep::I64));
            let same = s.aluk(Alu::Mul, c, ONES);
            // A byte is zero where the two are the same, and only then does taking one from it borrow.
            let zero = s.alu(Alu::Xor, all, same);
            let less = s.aluk(Alu::Add, zero, -ONES);
            let borrow = s.alu(Alu::AndNot, less, zero);
            let some = s.aluk(Alu::And, borrow, ONES << 7);
            s.cmpk(Cc::Ne, some, 0)
        };
        self.either(ok, Rep::Bool, fast, slow)
    }
    fn not_below_zero(&mut self, x: V) -> V {
        let (below, z) = (self.cmpk(Cc::Lt, x, 0), self.i(0));
        self.sel(below, z, x)
    }
    fn least(&mut self, x: V, y: V) -> V {
        let less = self.cmp(Cc::Lt, x, y);
        self.sel(less, x, y)
    }
    /// A known position that counts from the end.
    fn below_zero(&self, i: V) -> Option<i64> {
        if let Some(Known::Num(n)) = constant(self.a, self.ty(i)) { Some(n as i64).filter(|&k| k < 0 && k as f64 == n) } else { None }
    }
    /// Is one position, which isn't below zero, followed by the other?
    fn is_next(&self, i: V, j: V) -> bool {
        let n = self.ty(i).num;
        let one = |x: V| matches!(constant(self.a, self.ty(x)), Some(Known::Num(n)) if n == 1.0);
        let next = matches!((self.src.op(j), self.src.args(j)), (Op::Bin(BinOp::Add), &[x, y]) if x == i && one(y) || y == i && one(x));
        next && n.int && !n.nan && n.lo >= 0.0 && n.hi < I32_MAX && self.ty(j).only(NUM)
    }
    fn is_first(&self, i: V) -> bool {
        matches!(constant(self.a, self.ty(i)), Some(Known::Num(n)) if n == 0.0)
    }
    /// The character that starts at a position in bounds. It takes two code units if it's not in the first plane.
    fn point_at(&mut self, r: V, i: V) -> V {
        let r = self.flat(r);
        let p = self.ptr(r);
        let (d, k) = (self.chars(p), self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32));
        let one = self.cmpk(Cc::Eq, k, shape::STR1 as i64);
        let c = self.either(one, Rep::I32, |s| s.e(Op::LdX(Mt::U8, Alias::Frozen), &[d, i], Rep::I32), |s| {
            let c = s.e(Op::LdX(Mt::U16, Alias::Frozen), &[d, i], Rep::I32);
            let kind = s.aluk(Alu::And, c, 0xFC00);
            let whole = s.cmpk(Cc::Ne, kind, 0xD800);
            s.either(whole, Rep::I32, |_| c, |s| s.rt(Rt::str_code, &[r, i]))
        });
        self.out.range.insert(c, (0, 0x10FFFF));
        c
    }
    /// What a character that a loop over a string gives begins with. It's read from that string, so that nobody may need
    /// the character as a string of its own.
    fn code_of(&mut self, x: V, points: bool) -> Option<V> {
        let Root::Value(x) = self.a.root(self.f, x) else { return None };
        let (Op::IterValue, &[it, at, ..]) = (self.src.op(x), self.src.args(x)) else { return None };
        if !self.texts.contains(&it) {
            return None;
        }
        let (r, i) = (self.get(it, Rep::Ref), self.get(at, Rep::I32));
        let p = self.ptr(r);
        let (d, k) = (self.chars(p), self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32));
        let (one, two) = (self.cmpk(Cc::Eq, k, shape::STR1 as i64), self.cmpk(Cc::Eq, k, shape::STR2 as i64));
        let c = self.either(one, Rep::I32, |s| s.e(Op::LdX(Mt::U8, Alias::Frozen), &[d, i], Rep::I32), |s| {
            s.either(two, Rep::I32, |s| s.e(Op::LdX(Mt::U16, Alias::Frozen), &[d, i], Rep::I32), |s| {
                // If some characters are pairs of code units, it's a list of numbers.
                let store = s.ld(Mt::W, p, abi::ARR_STORE, Alias::Frozen, Rep::Ref);
                let store = s.ptr(store);
                let c = s.e(Op::LdX(Mt::W, Alias::Frozen), &[store, i], Rep::I32);
                if points {
                    return c;
                }
                let one = s.cmpk(Cc::Lt, c, 0x10000);
                let high = s.aluk(Alu::Shr, c, 10);
                let high = s.aluk(Alu::Add, high, 0xD800 - 0x40);
                s.sel(one, c, high)
            })
        });
        self.out.range.insert(c, (0, if points { 0x10FFFF } else { 0xFFFF }));
        Some(c)
    }
    /// Does a string in one piece begin with another that's only known at run time?
    fn begins_with(&mut self, r: V, x: V) -> V {
        let (p, q) = (self.ptr(r), self.ptr(x));
        let [(k, v), (l, w)] = [p, q].map(|p| {
            let (k, d) = (self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32), self.chars(p));
            (self.cmpk(Cc::Eq, k, shape::STR1 as i64), self.ld(Mt::D, d, 0, Alias::Frozen, Rep::I64))
        });
        // Up to eight characters are in the first words. If there are fewer in the longer text, zeros follow them.
        let n = self.length(x);
        let over = self.aluk(Alu::Sub, n, 1);
        let few = self.cmpk(Cc::Lo, over, 8);
        let ok = [l, few].into_iter().fold(k, |x, y| self.alu(Alu::And, x, y));
        let fast = |s: &mut Self| {
            let (n, len) = (s.cv(Conv::Zext, n, Rep::I64), s.length(r));
            let up = s.aluk(Alu::Mul, n, -8);
            let differ = s.alu(Alu::Xor, v, w);
            let differ = s.alu(Alu::Shl, differ, up);
            let (same, n) = (s.cmpk(Cc::Eq, differ, 0), s.cv(Conv::Low, n, Rep::I32));
            let long = s.cmp(Cc::Le, n, len);
            s.alu(Alu::And, same, long)
        };
        self.either(ok, Rep::Bool, fast, |s| {
            let end = s.i(0);
            s.rt(Rt::str_has, &[r, x, end])
        })
    }
    /// Is this the name of a language whose texts are compared as usual?
    fn is_english(&self, v: V) -> bool {
        let (t, usual) = (self.ty(v), |n: &str| n == "en" || n.strip_prefix("en-").is_some_and(|x| x.len() == 2 && x.bytes().all(|c| c.is_ascii_alphabetic())));
        t.only(STR) && !t.strs.any() && t.strs.list().iter().all(|&n| usual(&self.a.p.atoms.get(n)))
    }
}
