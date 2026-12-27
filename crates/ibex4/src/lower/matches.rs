//! Matches that are kept as positions (`crate::records`): a piece of storage with the text first, and then where each
//! group starts and ends, as two 32-bit numbers. A group that isn't there starts at -1.

use super::objects::Key;
use super::*;
use crate::ir::*;
use crate::layout::constant;
use crate::ty::*;
use ibex4_abi::{self as abi, shape};
use ibex4_regex::Flags;

impl Low<'_> {
    /// Is this such a match or its `groups`, or nothing?
    pub(super) fn is_record(&self, base: V) -> bool {
        !self.l.records.all.is_empty() && self.objs(base).iter().any(|&o| self.l.records.of(o).is_some())
    }
    /// Calls `exec`, or `match` with a pattern that isn't global, if its result is kept this way.
    pub(super) fn matched(&mut self, v: V, re: V, s: V) -> bool {
        let Some(&n) = self.site(v, 0).and_then(|o| self.l.records.all.get(&o)) else { return false };
        let (r, s) = (self.get(re, Rep::Ref), self.get(s, Rep::Ref));
        let s = self.flat(s);
        let ok = self.look(re, r, s, n);
        let x = self.either(
            ok,
            Rep::Ref,
            |l| {
                let p = l.alloc(abi::ELEM_DATA + 8 * (n + 1), shape::ELEM_ANY);
                let (cap, text, vm) = (l.k(n as i64 + 1, Rep::I64), l.conv(s, Rep::Loose), l.vm());
                l.st(Mt::D, p, abi::ELEM_CAP, Alias::Frozen, cap);
                l.st(Mt::D, p, abi::ELEM_DATA, Alias::Frozen, text);
                for i in 0..n {
                    let w = l.ld(Mt::D, vm, abi::vm::ARGS + 8 * i, Alias::Vm, Rep::I64);
                    l.st(Mt::D, p, abi::ELEM_DATA + 8 + 8 * i, Alias::Frozen, w);
                }
                p
            },
            |l| l.k(0, Rep::Ref),
        );
        self.set(v, x);
        true
    }
    /// The machine code for a regular expression, if it can only be a certain one that has any and as many groups.
    fn native(&self, re: V, groups: u32) -> Option<([Option<FnId>; 2], Flags)> {
        let t = self.ty(re);
        let &[o] = t.objs.list() else { return None };
        let (source, flags) = self.a.known_pattern(o).filter(|_| t.only(OBJ) && !t.objs.any())?;
        self.im.patterns.iter().find(|p| p.source == source && p.flags == flags && p.groups >= groups as usize).map(|p| ([Some(p.f), p.wide], flags))
    }
    /// Uses the machine code for the kind of string it is, if `ok`.
    fn by_width(&mut self, shape: V, ok: Option<V>, code: [Option<FnId>; 2], fast: impl Fn(&mut Self, FnId) -> V, slow: impl FnOnce(&mut Self) -> V) -> V {
        let test = |l: &mut Self, s: u32| {
            let x = l.cmpk(Cc::Eq, shape, s as i64);
            ok.map_or(x, |y| l.alu(Alu::And, x, y))
        };
        let one = test(self, shape::STR1);
        self.either(
            one,
            Rep::Bool,
            |l| fast(l, code[0].unwrap()),
            |l| {
                let Some(g) = code[1] else { return slow(l) };
                let two = test(l, shape::STR2);
                l.either(two, Rep::Bool, |l| fast(l, g), slow)
            },
        )
    }
    /// Is there a match in a string, which isn't a rope if `n` isn't 0? Leaves where its first `n` groups are in the
    /// list of arguments.
    pub(super) fn look(&mut self, re: V, r: V, s: V, n: u32) -> V {
        let slow = |l: &mut Self, s: V| {
            if n == 0 {
                return l.rt(Rt::regex_test, &[r, s]);
            }
            let k = l.i(n as i64);
            l.rt(Rt::regex_spots, &[r, s, k])
        };
        let Some((g, flags)) = self.native(re, n) else { return slow(self, s) };
        let s = self.flat(s);
        let (p, q) = (self.ptr(s), self.ptr(r));
        let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
        let last = self.ld(Mt::D, q, abi::REGEX_LAST, Alias::Last, Rep::Loose);
        if !flags.global && !flags.sticky {
            // `lastIndex` plays no part unless it's something strange. Nothing can change that of an object in the image.
            let ok = self.out.int(r).is_none().then(|| self.cmpk(Cc::Eq, last, abi::int(0) as i64));
            let fast = |l: &mut Self, g| {
                let from = l.i(0);
                l.e(Op::CallFn(g), &[s, from], Rep::Bool)
            };
            return self.by_width(shape, ok, g, fast, |l| slow(l, s));
        }
        let (int, from) = (self.e(Op::Tag(Tag::Int), &[last], Rep::Bool), self.cv(Conv::Low, last, Rep::I32));
        let len = self.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32);
        let inside = self.cmp(Cc::Ls, from, len);
        let ok = self.alu(Alu::And, int, inside);
        self.by_width(
            shape,
            Some(ok),
            g,
            |l, g| {
                let yes = l.e(Op::CallFn(g), &[s, from], Rep::Bool);
                let (vm, zero) = (l.vm(), l.k(0, Rep::I64));
                let all = l.ld(Mt::D, vm, abi::vm::ARGS, Alias::Vm, Rep::I64);
                let to = l.aluk(Alu::Shr, all, 32);
                let to = l.sel(yes, to, zero);
                let x = l.e(Op::AK(Alu::Or, abi::TAG_INT as i64), &[to], Rep::Loose);
                l.st(Mt::D, q, abi::REGEX_LAST, Alias::Last, x);
                yes
            },
            |l| slow(l, s),
        )
    }
    /// Is this where regular expressions go on? Each has it at the same place.
    fn is_last(&self, base: V, name: Atom) -> bool {
        let t = self.ty(base).drop(NULLISH);
        self.a.p.atoms.bytes(name) == b"lastIndex" && !t.objs.any() && !t.objs.list().is_empty() && self.a.only_regexes(&t)
    }
    pub(super) fn get_last(&mut self, v: V, base: V, name: Atom) -> bool {
        if !self.is_last(base, name) || constant(self.a, self.ty(v)).is_some() {
            return false;
        }
        self.check_nullish(base, Key::Name(name), false);
        if !self.dead {
            let r = self.get(base, Rep::Ref);
            let p = self.ptr(r);
            let x = self.ld(Mt::D, p, abi::REGEX_LAST, Alias::Last, Rep::Loose);
            let x = self.conv(x, rep_of(self.ty(v)));
            self.set(v, x);
        }
        true
    }
    pub(super) fn set_last(&mut self, base: V, name: Atom, val: V) -> bool {
        if !self.is_last(base, name) || self.objs(base).iter().any(|&o| self.a.obj(o).frozen) {
            return false;
        }
        self.check_nullish(base, Key::Name(name), true);
        if self.dead {
            return true;
        }
        let (r, x, t) = (self.get(base, Rep::Ref), self.raw(val), self.ty(val));
        let y = self.conv(x, Rep::Loose);
        // Matching is quicker from an integer. Minus zero isn't one.
        let y = if self.out.rep(x) == Rep::F64 {
            let i = self.cv(Conv::JsI32, x, Rep::I32);
            let back = self.cv(Conv::I2F, i, Rep::F64);
            let (back, bits) = (self.cv(Conv::F2Bits, back, Rep::I64), self.cv(Conv::F2Bits, x, Rep::I64));
            let same = self.cmp(Cc::Eq, back, bits);
            let i = self.conv(i, Rep::Loose);
            self.sel(same, i, y)
        } else {
            y
        };
        let p = self.ptr(r);
        self.st(Mt::D, p, abi::REGEX_LAST, Alias::Last, y);
        self.barrier(p, 0, t);
        true
    }
    /// Looks for a match from a position in a text on, for the library. The position is known to be in the text.
    pub(super) fn find_next(&mut self, b: Bi, a: &[V]) -> V {
        let (Some(Known::Num(n)), t) = (constant(self.a, self.ty(a[3])), self.ty(a[2])) else { unreachable!() };
        let slow = |l: &mut Self| {
            let x = l.builtin_call(b, Arg::Undef, &a.iter().map(|&x| Arg::Src(x)).collect::<Vec<_>>(), 0);
            l.conv(x, Rep::Bool)
        };
        let Some((g, _)) = self.native(a[0], n as u32).filter(|_| t.num.fits_i32() && t.num.lo >= 0.0) else { return slow(self) };
        let (s, at) = (self.flat_str(a[1]), self.get(a[2], Rep::I32));
        let p = self.ptr(s);
        let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
        self.by_width(shape, None, g, |l, g| l.e(Op::CallFn(g), &[s, at], Rep::Bool), slow)
    }
    /// Where a group of that match starts or ends.
    pub(super) fn found(&mut self, end: bool, a: &[V]) -> V {
        let Some(Known::Num(i)) = constant(self.a, self.ty(a[1])) else { unreachable!() };
        if let (Some(n), Some(&start)) = (self.a.width(self.ty(a[0])).filter(|_| end), a.get(2)) {
            let x = self.get(start, Rep::I32);
            return self.aluk(Alu::Add, x, n as i64);
        }
        let vm = self.vm();
        self.ld(Mt::W, vm, abi::vm::ARGS + 8 * i as u32 + 4 * end as u32, Alias::Vm, Rep::I32)
    }
    /// The text it was found in, and where a group starts and ends.
    fn spot(&mut self, base: V, i: u32) -> (V, V, V) {
        let r = self.get(base, Rep::Ref);
        let p = self.ptr(r);
        let (s, w) = (self.ld(Mt::W, p, abi::ELEM_DATA, Alias::Frozen, Rep::Ref), self.ld(Mt::D, p, abi::ELEM_DATA + 8 + 8 * i, Alias::Frozen, Rep::I64));
        let to = self.aluk(Alu::Shr, w, 32);
        (s, self.cv(Conv::Low, w, Rep::I32), self.cv(Conv::Low, to, Rep::I32))
    }
    pub(super) fn group(&mut self, v: V, base: V, i: V) -> V {
        let Op::Num(i) = *self.src.op(i) else { unreachable!() };
        self.nth_group(v, base, i.get() as u32)
    }
    fn nth_group(&mut self, v: V, base: V, i: u32) -> V {
        let (t, rep) = (self.ty(v), rep_of(self.ty(v)));
        if let Some(k) = constant(self.a, t) {
            return self.known(k, rep);
        }
        let (s, from, to) = self.spot(base, i);
        if !t.may(UNDEF) {
            return self.slice(s, from, to);
        }
        let there = self.cmpk(Cc::Ge, from, 0);
        self.either(there, rep, |l| l.slice(s, from, to), |l| l.missing(rep))
    }
    pub(super) fn match_prop(&mut self, v: V, base: V, name: Atom) {
        if let Some(i) = self.l.records.position(self.objs(base), name) {
            let x = self.nth_group(v, base, i);
            return self.set(v, x);
        }
        if self.a.p.atoms.bytes(name) == b"groups" {
            // They're read from the match.
            let r = self.get(base, Rep::Ref);
            return self.set(v, r);
        }
        let (s, from, _) = self.spot(base, 0);
        let x = if self.a.p.atoms.bytes(name) == b"input" { s } else { from };
        self.set(v, x);
    }
    /// Takes one apart by a pattern such as `[, a, b]`.
    pub(super) fn match_items(&mut self, v: V, op: &Op, a: &[V]) {
        match op {
            Op::IterInit => {
                if self.ty(a[0]).may(NULLISH) {
                    let x = self.raw(a[0]);
                    let ok = self.is_kind(a[0], OBJ);
                    let bad = self.unless(ok, true);
                    let good = self.cur;
                    self.start(bad);
                    let said = self.said();
                    let x = self.conv(x, Rep::Loose);
                    self.rt(Rt::throw_not_iterable, &[x, said]);
                    self.start(good);
                }
                let r = self.get(a[0], Rep::Ref);
                self.set(v, r);
            }
            Op::IterTake => {
                let x = self.group(v, a[0], a[1]);
                self.set(v, x);
            }
            _ => {}
        }
    }
}
