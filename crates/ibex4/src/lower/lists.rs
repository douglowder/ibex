//! Methods of arrays that call no function of the program: compiled in place, or as a call of just what they need.
//!
//! @ref LLP 0038#8-built-ins — built-ins that compiled code calls directly

use super::arrays::Elems;
use super::*;
use crate::builtins::Bi;
use abi::Store;

impl Low<'_> {
    /// The value of calling such a method on arrays that all store their elements the same way.
    pub(super) fn lists(&mut self, v: V, m: &str, this: V, e: Elems, a: &[V]) -> Option<V> {
        let Elems::Array { slot, .. } = e else { return None };
        let (rep, used) = (rep_of(self.ty(v)), self.uses[v as usize] > 0);
        let small = |s: &Self, i: usize| a.get(i).is_some_and(|&x| s.ty(x).only(NUM));
        Some(match m {
            "includes" | "indexOf" if a.len() == 1 || a.len() == 2 && small(self, 1) => {
                let from = if a.len() == 2 { self.narrow(a[1]) } else { self.i(0) };
                return self.search(m == "includes", this, e, a[0], from, a.len() == 1);
            }
            // A position below zero counts from the end.
            "at" if a.len() == 1 && small(self, 0) => {
                let r = self.get(this, Rep::Ref);
                let p = self.ptr(r);
                let (n, i) = (self.len(p, e), self.narrow(a[0]));
                let (back, below) = (self.alu(Alu::Add, i, n), self.cmpk(Cc::Lt, i, 0));
                let i = self.sel(below, back, i);
                let ok = self.cmp(Cc::Lo, i, n);
                let read = |s: &mut Self| {
                    let d = s.data(p, e);
                    s.load(e, d, i)
                };
                self.either(ok, rep, read, |s| s.known(Known::Odd(abi::UNDEF), rep))
            }
            "shift" if a.is_empty() => {
                let r = self.get(this, Rep::Ref);
                let p = self.ptr(r);
                let n = self.len(p, e);
                let some = self.cmpk(Cc::Gt, n, 0);
                let rep = if used { rep } else { Rep::None };
                let take = |s: &mut Self| {
                    let x = if used {
                        let (d, zero) = (s.data(p, e), s.i(0));
                        s.load(e, d, zero)
                    } else {
                        NONE
                    };
                    s.rt(Rt::arr_shift, &[r]);
                    x
                };
                self.either(some, rep, take, |s| if used { s.known(Known::Odd(abi::UNDEF), rep) } else { NONE })
            }
            "unshift" => {
                let r = self.get(this, Rep::Ref);
                let zero = self.i(0);
                self.open(r, e, zero, zero, a);
                let p = self.ptr(r);
                self.len(p, e)
            }
            "splice" if !a.is_empty() && small(self, 0) && (a.len() == 1 || small(self, 1)) => {
                let r = self.get(this, Rep::Ref);
                let (at, cut) = (self.narrow(a[0]), if a.len() == 1 { self.i(i32::MAX as i64) } else { self.narrow(a[1]) });
                let gone = match self.a.site(self.f, v, 0) {
                    Some(o) if used => {
                        let s = self.i(self.l.elem(o).array() as i64);
                        self.rt(Rt::arr_cut, &[r, at, cut, s])
                    }
                    _ => NONE,
                };
                self.open(r, e, at, cut, a.get(2..).unwrap_or(&[]));
                return Some(gone);
            }
            "concat" => {
                let to = self.a.site(self.f, v, 0)?;
                let list = |s: &Self, x: V| s.a.only_arrays(s.ty(x)) && matches!(s.elems(x), Some(Elems::Array { .. }));
                let one = |s: &Self, x: V| !s.ty(x).objs.any() && !s.objs(x).iter().any(|&o| matches!(s.a.obj(o).kind, OKind::Array | OKind::Typed(_)));
                if !a.iter().all(|&x| list(self, x) || one(self, x)) {
                    return None;
                }
                let (class, to) = (self.l.class(to), self.l.elem(to));
                let (r, s) = (self.get(this, Rep::Ref), self.i(to.array() as i64));
                let first = a.first().copied().filter(|&x| list(self, x));
                let b = if let Some(x) = first { self.get(x, Rep::Ref) } else { self.k(0, Rep::Ref) };
                let room = self.i(a.iter().filter(|&&x| one(self, x)).count() as i64);
                let out = self.rt(Rt::arr_concat, &[r, b, room, s]);
                let e = Elems::Array { class, slot: to, holes: false };
                for &x in &a[first.is_some() as usize..] {
                    if list(self, x) {
                        let x = self.get(x, Rep::Ref);
                        self.rt(Rt::arr_add, &[out, x]);
                    } else {
                        let y = self.get(x, to.rep());
                        self.push(out, e, y, self.ty(x));
                    }
                }
                out
            }
            "reverse" => {
                let r = self.get(this, Rep::Ref);
                self.rt(Rt::arr_reverse, &[r]);
                r
            }
            "join" if a.is_empty() || a.len() == 1 && self.ty(a[0]).only(STR) => {
                let r = self.get(this, Rep::Ref);
                let by = if a.is_empty() { self.text(",") } else { self.flat_str(a[0]) };
                self.rt(Rt::arr_join, &[r, by])
            }
            "sort" if a.len() == 1 && matches!(slot.store, Store::I32 | Store::F64) => {
                let down = self.difference(a[0])?;
                let library = self.a.library_for(self.f, v, Bi::find("Array#sort").unwrap())?;
                let (r, down) = (self.get(this, Rep::Ref), self.i(down as i64));
                let done = self.rt(Rt::arr_sort, &[r, down]);
                self.either(done, Rep::None, |_| NONE, |s| s.call_fn(library, NONE, Arg::Undef, &[Arg::Src(this), Arg::Src(a[0])]));
                r
            }
            _ => return None,
        })
    }
    /// Takes elements out of an array and puts others in their place.
    fn open(&mut self, r: V, e: Elems, at: V, cut: V, new: &[V]) {
        let Elems::Array { slot, .. } = e else { unreachable!() };
        let vals: Vec<V> = new.iter().map(|&x| self.get(x, slot.rep())).collect();
        let room = self.i(new.len() as i64);
        let at = self.rt(Rt::arr_splice, &[r, at, cut, room]);
        self.out.range.insert(at, (0, abi::MAX_LEN as i64));
        let p = self.ptr(r);
        for (i, (&x, y)) in new.iter().zip(vals).enumerate() {
            let (d, i) = (self.data(p, e), self.aluk(Alu::Add, at, i as i64));
            let t = self.ty(x);
            self.store(e, d, i, y, t);
        }
    }
    /// Does a function subtract one of its parameters from the other, and nothing else? Then whether it orders from the
    /// largest on.
    fn difference(&self, f: V) -> Option<bool> {
        let (&[o], t) = (self.objs(f), self.ty(f)) else { return None };
        let OKind::Function(g) = self.a.obj(o).kind else { return None };
        let g = &self.a.p.fns[g as usize];
        let Term::Ret(Some(x)) = g.b(0).term else { return None };
        let alone = g.b(0).insts.iter().all(|&v| v == x || matches!(g.op(v), Op::Param(_) | Op::Undef));
        if !t.only(OBJ) || t.objs.any() || g.op(x) != &Op::Bin(BinOp::Sub) || !alone {
            return None;
        }
        match (g.op(g.args(x)[0]), g.op(g.args(x)[1])) {
            (Op::Param(0), Op::Param(1)) => Some(false),
            (Op::Param(1), Op::Param(0)) => Some(true),
            _ => None,
        }
    }

    /// `includes` or `indexOf`.
    fn search(&mut self, has: bool, this: V, e: Elems, x: V, from: V, whole: bool) -> Option<V> {
        let Elems::Array { slot, holes, .. } = e else { return None };
        let t = self.ty(x).clone();
        let of = self.objs(this).iter().fold(Ty::none(), |t, &o| t.join(&self.a.obj(o).elem.ty));
        if holes && has && t.may(UNDEF) || (t.k | of.k) & BIG != 0 {
            return None;
        }
        let out = if has { Rep::Bool } else { Rep::I32 };
        let none = |s: &mut Self| if has { s.k(0, Rep::Bool) } else { s.i(-1) };
        // Only what is of the same kind can be the same.
        let both = t.keep(of.k);
        if both.is_none() {
            return Some(none(self));
        }
        if both.k != t.k {
            let can = self.is_kind(x, of.k);
            let look = |s: &mut Self| s.with(x, both, |s| s.search(has, this, e, x, from, whole)).unwrap();
            return Some(self.either(can, out, look, none));
        }
        if let (true, Some(items)) = (whole, self.fixed(this)) {
            if let Some(y) = self.one_of(has, x, &items) {
                return Some(y);
            }
        }
        let r = self.get(this, Rep::Ref);
        let i = if t.only(NUM) && slot.store == Store::I32 {
            if !t.num.fits_i32() {
                let f = self.get(x, Rep::F64);
                let i = self.cv(Conv::JsI32, f, Rep::I32);
                let g = self.conv(i, Rep::F64);
                let same = self.cmp(Cc::Eq, f, g);
                self.either(same, Rep::I32, |s| s.rt(Rt::arr_find_int, &[r, i, from]), |s| s.i(-1))
            } else {
                let x = self.get(x, Rep::I32);
                self.rt(Rt::arr_find_int, &[r, x, from])
            }
        } else if t.only(NUM) && slot.store == Store::F64 {
            let (x, nan) = (self.get(x, Rep::F64), self.i((has && t.num.nan) as i64));
            self.rt(Rt::arr_find_num, &[r, x, from, nan])
        } else if slot.store == Store::Ref && (!t.may(STR) || self.unique(&t)) {
            let x = self.get(x, Rep::Ref);
            self.rt(Rt::arr_find_ref, &[r, x, from])
        } else if slot.store == Store::Ref && t.only(STR) {
            let x = self.flat_str(x);
            self.rt(Rt::arr_find_text, &[r, x, from])
        } else {
            let (x, like) = (self.raw(x), self.i(has as i64));
            self.rt(Rt::arr_find, &[r, x, from, like])
        };
        self.out.range.entry(i).or_insert((-1, abi::MAX_LEN as i64));
        Some(if has { self.cmpk(Cc::Ge, i, 0) } else { i })
    }
    /// The elements of an array that the program never changes, if they are few and all known.
    fn fixed(&self, this: V) -> Option<Vec<Known>> {
        let (&[o], t) = (self.objs(this), self.ty(this)) else { return None };
        let items = self.a.obj(o).tuple.as_ref().filter(|x| !t.objs.any() && x.len() <= 16)?;
        items.iter().map(|c| constant(self.a, &c.ty)).collect()
    }
    /// Is a value one of these, or which? They are all numbers or all strings, and so is the value.
    fn one_of(&mut self, has: bool, x: V, items: &[Known]) -> Option<V> {
        let t = self.ty(x);
        let ints: Option<Vec<i64>> = items.iter().map(|k| if let Known::Num(n) = k { (n.fract() == 0.0 && n.abs() < 1e9).then_some(*n as i64) } else { None }).collect();
        if let (Some(ints), true, true) = (&ints, has, t.only(NUM) && t.num.fits_i32()) {
            let (lo, hi) = (*ints.iter().min()?, *ints.iter().max()?);
            if ints.len() > 2 && hi - lo < 64 {
                // A bit for each number from the lowest to the highest.
                let bits = ints.iter().fold(0u64, |b, n| b | 1 << (n - lo));
                let x = self.get(x, Rep::I32);
                let i = self.aluk(Alu::Sub, x, lo);
                let near = self.cmpk(Cc::Lo, i, 64);
                let (all, wide) = (self.k(bits as i64, Rep::I64), self.cv(Conv::Zext, i, Rep::I64));
                let y = self.alu(Alu::Shr, all, wide);
                let y = self.aluk(Alu::And, y, 1);
                let y = self.cmpk(Cc::Ne, y, 0);
                return Some(self.alu(Alu::And, near, y));
            }
        }
        let texts = t.only(STR) && items.iter().all(|k| matches!(k, Known::Str(_)));
        if !texts && !(t.only(NUM) && ints.is_some()) {
            return None;
        }
        let r = if texts { self.get(x, Rep::Ref) } else if t.num.fits_i32() { self.get(x, Rep::I32) } else { self.get(x, Rep::F64) };
        let mut arms = vec![];
        for (i, k) in items.iter().enumerate() {
            let same = match *k {
                Known::Str(s) => self.is_text(r, s),
                Known::Num(n) if self.out.rep(r) == Rep::F64 => {
                    let n = self.f(n);
                    self.cmp(Cc::Eq, r, n)
                }
                Known::Num(n) => self.cmpk(Cc::Eq, r, n as i64),
                _ => unreachable!(),
            };
            let next = self.unless(same, false);
            let y = if has { self.k(1, Rep::Bool) } else { self.i(i as i64) };
            self.arm(&mut arms, y);
            self.start(next);
        }
        let y = if has { self.k(0, Rep::Bool) } else { self.i(-1) };
        self.arm(&mut arms, y);
        Some(self.meet(arms, if has { Rep::Bool } else { Rep::I32 }))
    }
}
