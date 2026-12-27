//! Which writes fill an array from its start, and which leave positions without an element.

use super::*;

impl Infer {
    /// Does a write behind the end of an array look like one of a series that gives every position its turn? It's a guess:
    /// if it's wrong, the program stops as soon as a method can't tell what to do about a position without an element.
    pub(super) fn fills(&mut self, r: Reader, base: V, index: V) -> bool {
        if let Some(&x) = self.filling.get(&(r.0, r.1)) {
            return x;
        }
        let x = Series { f: &self.p.fns[r.0 as usize], block_of: &self.fns[r.0 as usize].block_of, length: self.p.atoms.find("length") }.is_one(r.1, base, index);
        self.filling.insert((r.0, r.1), x);
        x
    }
}

struct Series<'a> {
    f: &'a Func,
    block_of: &'a [B],
    length: Option<Atom>,
}
impl Series<'_> {
    fn is_one(&self, write: V, base: V, index: V) -> bool {
        let (f, i) = (self.f, self.of(index));
        if self.is_length(i, base) {
            return true;
        }
        if let Some(n) = self.number(i) {
            return self.starts_at(base, n);
        }
        let start = |v: V| if f.op(v) == &Op::Phi { f.args(v).iter().find_map(|&x| self.number(self.of(x))) } else { None };
        if let Some((x, step)) = self.step(i) {
            // `a[++n] = x`, or `a[i + 1] = x`.
            return step == 1.0 && start(self.of(x)).is_some_and(|n| self.starts_at(base, n + 1.0));
        }
        // Whatever moves on to the next position comes after the write, whichever way that goes.
        let dom = Dom::new(f);
        let at = self.block_of[write as usize];
        let next = f.insts.iter().enumerate().any(|(v, _)| {
            let b = self.block_of[v];
            b != NO_BLOCK && self.step(v as V).is_some_and(|(x, n)| n.abs() == 1.0 && self.same(self.of(x), i)) && dom.reachable(b) && dom.dominates(at, b)
        });
        next && start(i).is_none_or(|n| self.starts_at(base, n) || n < 0.0)
    }
    /// The value itself, however often it was renamed.
    fn of(&self, mut v: V) -> V {
        while matches!(self.f.op(v), Op::Copy | Op::Refine(_) | Op::Un(UnOp::ToNumeric)) {
            v = self.f.args(v)[0];
        }
        v
    }
    fn number(&self, v: V) -> Option<f64> {
        if let Op::Num(n) = self.f.op(v) { Some(n.get()) } else { None }
    }
    fn step(&self, v: V) -> Option<(V, f64)> {
        match (self.f.op(v), self.f.args(v)) {
            (Op::Un(UnOp::Inc), &[x]) => Some((x, 1.0)),
            (Op::Un(UnOp::Dec), &[x]) => Some((x, -1.0)),
            (Op::Bin(BinOp::Add), &[x, y]) => Some((x, self.number(self.of(y))?)),
            (Op::Bin(BinOp::Sub), &[x, y]) => Some((x, -self.number(self.of(y))?)),
            _ => None,
        }
    }
    /// The same value, or read from the same place.
    fn same(&self, x: V, y: V) -> bool {
        let f = self.f;
        x == y || f.op(x) == f.op(y) && matches!(f.op(x), Op::GetGlobal(_) | Op::GetCell | Op::GetProp(_) | Op::Capture(_)) && f.args(x).iter().zip(f.args(y)).all(|(&x, &y)| self.same(self.of(x), self.of(y)))
    }
    fn is_length(&self, v: V, base: V) -> bool {
        matches!(self.f.op(v), Op::GetProp(n) if Some(*n) == self.length) && self.same(self.of(self.f.args(v)[0]), self.of(base))
    }
    /// Is the position before this one written too, or part of what the array was made with?
    fn starts_at(&self, base: V, n: f64) -> bool {
        let (f, base) = (self.f, self.of(base));
        n == 0.0
            || matches!(f.op(base), Op::NewArr) && f.args(base).len() as f64 >= n
            || f.insts.iter().any(|x| matches!(x.op, Op::SetElem | Op::DefElem) && self.number(self.of(x.a[1])) == Some(n - 1.0) && self.same(self.of(x.a[0]), base))
    }
}
