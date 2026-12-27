//! What a condition proves whose value was kept, as in `const list = Array.isArray(x)` with `if (list)` further down.
//! It holds as long as the variable it's about has the same value.

use super::cond::Fact;
use super::*;

/// How many values one question may look at.
const FUEL: u32 = 200;

/// What a value being true proves, and what its being false does.
#[derive(Clone, Default)]
pub(crate) struct Proof {
    pub yes: Vec<Fact>,
    pub no: Vec<Fact>,
}

impl<'a> Front<'a> {
    pub(crate) fn proves(&mut self, c: V, yes: &[Fact], no: &[Fact]) {
        if !yes.is_empty() || !no.is_empty() {
            self.cx.proofs.insert(c, Proof { yes: yes.to_vec(), no: no.to_vec() });
        }
    }
    /// The facts for both sides of a branch on a value, as far as they are about what variables have now.
    pub(crate) fn proof(&mut self, c: V) -> Proof {
        let mut all = Proof::default();
        self.collect(c, false, &mut Default::default(), &mut all);
        let mut out = Proof { yes: vec![(c, Rk::Truthy, None)], no: vec![(c, Rk::Falsy, None)] };
        for (way, facts, to) in [(true, all.yes, &mut out.yes), (false, all.no, &mut out.no)] {
            let mut seen: Vec<(Path, Rk, Option<V>)> = vec![];
            for (x, k, other) in facts {
                let Some(&p) = self.cx.came_by.get(&x) else { continue };
                if seen.iter().any(|s| s.0 == p && s.1 == k && s.2 == other) {
                    continue;
                }
                if let Some(now) = self.current(p) {
                    if self.holds(c, now, &k, other, way, &mut FUEL.clone()) {
                        self.cx.came_by.insert(now, p);
                        to.push((now, k.clone(), other));
                    }
                }
                seen.push((p, k, other));
            }
        }
        out
    }
    /// `Array.isArray(x)`, which changes nothing.
    pub(super) fn array_test(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        if self.builtin_callee(&c.callee) != Some("Array.isArray") || c.arguments.len() != 1 || c.arguments[0].is_spread() {
            return None;
        }
        let pos = c.span.start;
        let v = self.expr(c.arguments[0].to_expression());
        let g = self.emit(Op::Builtin(Bi::find("Array.isArray").unwrap()), &[], pos);
        let u = self.undef();
        let r = self.emit(Op::Call, &[g, u, v], pos);
        self.proves(r, &[(v, Rk::IsArray, None)], &[(v, Rk::NotArray, None)]);
        Some(r)
    }
    /// All that the conditions could prove which a value may come from. What some of them compare with is only known
    /// where they were made (`far` says that this is somewhere else).
    fn collect(&self, c: V, far: bool, seen: &mut FxHashSet<V>, all: &mut Proof) {
        if seen.len() as u32 == FUEL || !seen.insert(c) {
            return;
        }
        if let Some(p) = self.cx.proofs.get(&c) {
            for (from, to) in [(&p.yes, &mut all.yes), (&p.no, &mut all.no)] {
                to.extend(from.iter().filter(|f| !far || f.2.is_none()).cloned());
            }
        }
        match self.cx.f.op(c) {
            Op::Un(UnOp::Not) => {
                std::mem::swap(&mut all.yes, &mut all.no);
                self.collect(self.cx.f.args(c)[0], far, seen, all);
                std::mem::swap(&mut all.yes, &mut all.no);
            }
            Op::Phi => self.cx.f.args(c).iter().for_each(|&x| self.collect(x, true, seen, all)),
            _ => {
                all.yes.push((c, Rk::Truthy, None));
                all.no.push((c, Rk::Falsy, None));
                if let Op::Refine(_) = self.cx.f.op(c) {
                    self.collect(self.cx.f.args(c)[0], far, seen, all);
                }
            }
        }
    }
    /// Does a rule hold for a value whenever another one is true, or whenever it's false?
    fn holds(&self, c: V, mut x: V, k: &Rk, other: Option<V>, way: bool, fuel: &mut u32) -> bool {
        if *fuel == 0 {
            return false;
        }
        *fuel -= 1;
        let truth = if way { Rk::Truthy } else { Rk::Falsy };
        if let Some(p) = self.cx.proofs.get(&c) {
            if if way { &p.yes } else { &p.no }.iter().any(|(y, j, o)| j == k && *o == other && self.same(*y, fuel) == self.same(x, fuel)) {
                return true;
            }
        }
        if *k == truth && self.same(c, fuel) == self.same(x, fuel) {
            return true;
        }
        while let Op::Refine(j) = self.cx.f.op(x) {
            if j == k && self.cx.f.args(x).get(1).copied() == other {
                return true;
            }
            x = self.cx.f.args(x)[0];
        }
        let (op, args) = (self.cx.f.op(c), self.cx.f.args(c));
        match op {
            Op::Bool(b) => *b != way,
            // This way isn't taken with such a value.
            Op::Refine(j) if matches!(j, Rk::Truthy | Rk::Falsy) && *j != truth => true,
            Op::Refine(_) => self.holds(args[0], x, k, other, way, fuel),
            Op::Un(UnOp::Not) => self.holds(args[0], x, k, other, !way, fuel),
            Op::Phi => {
                let Some(b) = self.met(c) else { return false };
                // Where the two come together, each way there has its own values of both.
                let sides = if self.met(x) == Some(b) { Some(self.cx.f.args(x)) } else { None };
                (0..args.len()).all(|i| self.holds(args[i], sides.map_or(x, |s| s[i]), k, other, way, fuel))
            }
            _ => false,
        }
    }
    /// The block where branches meet that a value comes from, if all of them are known.
    fn met(&self, v: V) -> Option<B> {
        if self.cx.f.op(v) != &Op::Phi {
            return None;
        }
        let b = *self.cx.meets.get(&v)?;
        (self.cx.sealed[b as usize] && self.cx.f.args(v).len() == self.cx.f.b(b).preds.len()).then_some(b)
    }
    /// A value without what has been proved about it.
    pub(super) fn plain(&self, mut v: V) -> V {
        while let Op::Refine(_) = self.cx.f.op(v) {
            v = self.cx.f.args(v)[0];
        }
        v
    }
    /// The value that something is a copy of, on whatever way it got here.
    fn same(&self, v: V, fuel: &mut u32) -> V {
        let v = self.plain(v);
        if *fuel == 0 || self.met(v).is_none() {
            return v;
        }
        *fuel -= 1;
        let mut one = None;
        for &x in self.cx.f.args(v) {
            let x = self.same(x, fuel);
            if x != v && *one.get_or_insert(x) != x {
                return v;
            }
        }
        one.unwrap_or(v)
    }
}
