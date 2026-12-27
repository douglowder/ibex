//! Hands on what one turn of a loop has worked out to the next one.
//!
//! The end of a turn often computes or loads what the top of the next one is about to: a test uses `x * x` and so does
//! the body after it, or a turn writes `a[i]` and the next reads `a[i - 1]`. Then the value can stay in its register.

use super::effect::{Effect, Facts};
use super::fold;
use super::loops::before;
use super::value::{NONE, Values, walk};
use crate::ir::*;
use smallvec::smallvec;

/// How many values of each kind of register a loop may hand on. Each takes one for the whole loop.
const MOST: usize = 8;

/// One of the two ways to the top of a loop: the block it comes from, and its place among the operands of phis.
type Way = (B, usize);

pub fn run(f: &mut Func, facts: &Facts) -> bool {
    for i in 0..Loops::new(f, &Dom::new(f)).header.len() {
        let l = Loops::new(f, &Dom::new(f));
        before(f, &l, i);
    }
    let (mut s, l) = walk(f, facts);
    let any = s.carry(&l);
    s.finish();
    f.cleanup();
    f.trivial_phis();
    sweep(f);
    any
}

/// Would it take longer than handing on the result? What the processor does in one step wouldn't.
fn slow(op: &Op) -> bool {
    match op {
        Op::FA(_) | Op::F1(Fun::Sqrt) | Op::A(Alu::Mul | Alu::Div | Alu::Rem) | Op::AK(Alu::Mul | Alu::Div | Alu::Rem, _) => true,
        Op::Conv(Conv::I2F | Conv::L2F | Conv::F2I | Conv::F2L | Conv::JsI32) => true,
        Op::CallRt(r) => r.has('p') && !r.has('g') && !r.has('t'),
        _ => false,
    }
}

impl Values<'_> {
    fn carry(&mut self, l: &Loops) -> bool {
        let mut any = false;
        for (i, &h) in l.header.iter().enumerate() {
            let preds = self.f.b(h).preds.clone();
            let back: Vec<usize> = (0..preds.len()).filter(|&k| l.contains(i, preds[k])).collect();
            if l.parent.contains(&Some(i)) || preds.len() != 2 || back.len() != 1 || self.f.catches(h) {
                continue;
            }
            let (end, start) = ((preds[back[0]], back[0]), (preds[1 - back[0]], 1 - back[0]));
            let runs = |b: B, to: B| self.done[b as usize] && self.f.b(b).term.succs().contains(&to);
            if !runs(end.0, h) || !runs(start.0, h) || self.f.b(start.0).term != Term::Jmp(h) {
                continue;
            }
            let mut blocks = l.blocks[i].clone();
            blocks.sort_by_key(|&b| self.d.pos[b as usize]);
            // What this turn can have changed by the time it gets to an instruction.
            let mut changed = Effect::default();
            let mut room = [MOST; 2];
            for b in blocks {
                let always = self.d.dominates(b, end.0);
                for v in self.f.b(b).insts.clone() {
                    let kept = match *self.f.op(v) {
                        Op::Ld(_, _, a) | Op::LdX(_, a) => !changed.changes(a),
                        ref op => slow(op),
                    };
                    let left = room[self.f.rep(v).float() as usize];
                    if always && kept && left > 0 && self.f.rep(v) != Rep::Vec {
                        if let Some(r) = self.handed(v, h, b == h, end, start) {
                            self.to[v as usize] = r;
                            room[self.f.rep(v).float() as usize] -= 1;
                            any = true;
                        }
                    }
                    let e = self.facts.of(self.f, v);
                    changed.add(&e);
                }
            }
        }
        if any {
            self.changed = true;
            for b in 0..self.f.blocks.len() {
                for v in self.f.blocks[b].insts.clone() {
                    let a: Args = self.f.args(v).iter().map(|&x| self.find(x)).collect();
                    self.f.insts[v as usize].a = a;
                }
                let mut t = std::mem::replace(&mut self.f.blocks[b].term, Term::None);
                t.map_uses(|x| self.find(x));
                self.f.blocks[b].term = t;
            }
        }
        any
    }
    /// The phi that has an instruction's value, if the turn before knows it. `sure` if it runs in every turn.
    fn handed(&mut self, v: V, h: B, sure: bool, end: Way, start: Way) -> Option<V> {
        let i = self.f.insts[v as usize].clone();
        let a: Args = i.a.iter().map(|&x| self.find(x)).collect();
        let then: Args = a.iter().map(|&x| self.there(x, h, end, false)).collect::<Option<_>>()?;
        let load = matches!(i.op, Op::Ld(..) | Op::LdX(..));
        if then == a && !load {
            return None;
        }
        let last = if load { self.held(&i.op, &then, i.rep, end.0)? } else { self.undone(&i.op, &then, i.rep).or_else(|| self.known_at(&i.op, &then, i.rep, end.0))? };
        if last == v {
            return None;
        }
        // Before the loop there's no turn that could know it.
        self.b = start.0;
        let first: Option<V> = (|| {
            let then: Args = a.iter().map(|&x| self.there(x, h, start, true)).collect::<Option<_>>()?;
            if !load {
                return Some(self.make(i.op.clone(), then, i.rep, None));
            }
            if let Some(x) = self.held(&i.op, &then, i.rep, start.0) {
                return Some(x);
            }
            (sure || !self.f.wild(v)).then(|| self.settle(i.op.clone(), then, i.rep, None))
        })();
        let (new, phis) = (std::mem::take(&mut self.out), std::mem::take(&mut self.phis));
        let list = &mut self.f.bm(start.0).insts;
        list.splice(0..0, phis);
        list.extend(new);
        let mut a: Args = smallvec![last; 2];
        a[start.1] = first?;
        let r = self.fresh(Op::Phi, a, i.rep);
        self.home[r as usize] = h;
        self.f.bm(h).insts.insert(0, r);
        if matches!(i.rep, Rep::I32 | Rep::I64 | Rep::Ref) {
            let (p, q) = (self.base_range(last, 0), self.base_range(self.f.args(r)[start.1], 0));
            self.f.range.insert(r, (p.0.min(q.0), p.1.max(q.1)));
        }
        Some(r)
    }
    /// What a value at the top of a loop was for the turn that came this way. Makes what isn't there if `new` is set.
    fn there(&mut self, x: V, h: B, way: Way, new: bool) -> Option<V> {
        let x = self.find(x);
        if self.f.op(x).constant() {
            return Some(x);
        }
        let b = self.home[x as usize];
        if b == NO_BLOCK {
            return None;
        }
        if self.f.op(x) == &Op::Phi && b == h {
            return Some(self.find(self.f.args(x)[way.1]));
        }
        if b != h && !self.d.dominates(h, b) {
            return self.d.dominates(b, h).then_some(x);
        }
        let op = self.f.op(x).clone();
        if !pure(&op) || op == Op::Phi || matches!(op, Op::Ld(..) | Op::LdX(..) | Op::CallRt(_) | Op::Join | Op::Short(_)) {
            return None;
        }
        let a: Args = self.f.args(x).to_vec().into_iter().map(|y| self.there(y, h, way, new)).collect::<Option<_>>()?;
        let rep = self.f.rep(x);
        if new {
            return Some(self.make(op, a, rep, None));
        }
        if let Op::AK(Alu::Add, n) = op {
            let (y, m) = if let Op::AK(Alu::Add, m) = *self.f.op(a[0]) { (self.find(self.f.args(a[0])[0]), m) } else { (a[0], 0) };
            return match fold::norm(rep, n.wrapping_add(m)) {
                0 => Some(y),
                n => self.known_at(&Op::AK(Alu::Add, n), &smallvec![y], rep, way.0),
            };
        }
        self.undone(&op, &a, rep).or_else(|| self.known_at(&op, &a, rep, way.0))
    }
    /// What a conversion gives that takes back another.
    fn undone(&self, op: &Op, a: &Args, rep: Rep) -> Option<V> {
        let Op::Conv(c) = op else { return None };
        let Op::Conv(d) = self.f.op(a[0]) else { return None };
        let y = self.find(self.f.args(a[0])[0]);
        let back = match (c, d) {
            (Conv::Bits2F, Conv::F2Bits) | (Conv::F2Bits, Conv::Bits2F) => true,
            (Conv::JsI32 | Conv::F2I, Conv::I2F) | (Conv::Low, Conv::Sext | Conv::Zext) => true,
            _ => false,
        };
        (back && self.f.rep(y) == rep).then_some(y)
    }
    /// A value equal to a computation that exists at the end of a block.
    fn known_at(&self, op: &Op, a: &Args, rep: Rep, b: B) -> Option<V> {
        let either = matches!(op, Op::FA(Fpu::Add | Fpu::Mul) | Op::A(Alu::Add | Alu::Mul | Alu::And | Alu::Or | Alu::Xor));
        let back: Args = a.iter().rev().copied().collect();
        let all = [Some(a), Some(&back).filter(|_| either)].into_iter().flatten().filter_map(|a| self.table.get(&(op.clone(), a.clone(), rep))).flatten();
        let v = all.copied().find(|&v| self.home[v as usize] != NO_BLOCK && self.d.dominates(self.home[v as usize], b))?;
        Some(self.find(v))
    }
    /// What is known to be in memory at the end of a block.
    fn held(&self, op: &Op, a: &Args, rep: Rep, b: B) -> Option<V> {
        let loc = match *op {
            Op::Ld(m, off, al) => {
                let (p, off) = self.address(a[0], off);
                (al, m, p, NONE, off)
            }
            Op::LdX(m, al) => match self.f.int(a[1]) {
                Some(i) if (0..1 << 24).contains(&i) => {
                    let (p, off) = self.address(a[0], i as i32 * m.size() as i32);
                    (al, m, p, NONE, off)
                }
                _ => (al, m, a[0], a[1], 0),
            },
            _ => return None,
        };
        let x = self.find(*self.ends[b as usize].as_ref()?.at.get(&loc)?);
        (self.f.rep(x) == rep).then_some(x)
    }
}
