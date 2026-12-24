//! Keeps one copy where a branch or a switch leads to code that does the same thing in more than one place.
//!
//! That saves more than space. A processor has to guess where a switch will go, and it guesses better among fewer
//! places. This comes last: code that reads different kinds of memory in the same way counts as the same, and no
//! other pass could tell what the copy that is kept may read.

use crate::ir::*;
use crate::rtsig::Rt;
use rustc_hash::FxHashMap;

/// The most blocks that are compared to find out whether two places are the same.
const REACH: usize = 24;

pub fn run(f: &mut Func) {
    narrow(f);
    let mut any = false;
    for b in f.rpo().into_iter().rev() {
        let mut to = f.b(b).term.succs();
        to.sort();
        to.dedup();
        if to.len() < 2 || matches!(f.b(b).term, Term::Try(..)) {
            continue;
        }
        let mut kept: FxHashMap<(usize, Option<Op>), Vec<B>> = Default::default();
        for y in to {
            let first = f.b(y).insts.first().map(|&v| plain(f.op(v)));
            let like = kept.entry((f.b(y).insts.len(), first)).or_default();
            match like.iter().find_map(|&x| Pair::of(f, x, y)) {
                Some(p) => {
                    p.widen(f);
                    lead(f, y, p.root);
                    any = true;
                }
                None => like.push(y),
            }
        }
    }
    if any {
        f.cleanup();
        f.trivial_phis();
    }
}

/// Sends everything that leads to `y` to `x` instead. Neither has phis.
fn lead(f: &mut Func, y: B, x: B) {
    let from = std::mem::take(&mut f.bm(y).preds);
    f.bm(x).preds.extend(from.iter().copied());
    for p in from {
        f.bm(p).term.map_succs(|s| if s == y { x } else { s });
        // With one place left to go, there is nothing to decide.
        if f.b(p).term.succs().iter().all(|&s| s == x) {
            f.bm(p).term = Term::Jmp(x);
            f.bm(x).preds.retain(|q| *q != p);
            f.bm(x).preds.push(p);
        }
    }
}

/// Reads only the half of a value that is wanted, which is how a value whose kind is known at compile time is read.
fn narrow(f: &mut Func) {
    let n = uses(f);
    let mut same: FxHashMap<V, V> = Default::default();
    for b in f.rpo() {
        for v in f.b(b).insts.clone() {
            if f.op(v) != &Op::Conv(Conv::Low) {
                continue;
            }
            let x = f.args(v)[0];
            if let (&Op::Ld(Mt::D, off, al), 1) = (f.op(x), n[x as usize]) {
                f.insts[x as usize].op = Op::Ld(Mt::W, off, al);
                f.insts[x as usize].rep = f.rep(v);
                match f.range.get(&v).copied() {
                    Some(r) => f.range.insert(x, r),
                    None => f.range.remove(&x),
                };
                same.insert(v, x);
            }
        }
    }
    if !same.is_empty() {
        f.replace(&same);
        f.blocks.iter_mut().for_each(|b| b.insts.retain(|v| !same.contains_key(v)));
    }
}

/// An instruction without what only the optimizer cares about.
fn plain(op: &Op) -> Op {
    match *op {
        Op::Ld(m, off, _) => Op::Ld(m, off, Alias::Frozen),
        Op::LdX(m, _) => Op::LdX(m, Alias::Frozen),
        Op::St(m, off, _) => Op::St(m, off, Alias::Frozen),
        Op::StX(m, _) => Op::StX(m, Alias::Frozen),
        ref op => op.clone(),
    }
}
/// A stack trace shows where these are in the source.
fn traced(op: &Op) -> bool {
    match op {
        Op::CallRt(r) => r.has('t') || r.has('x') || *r == Rt::new_error,
        op => op.calls(),
    }
}

/// Two pieces of code that do the same thing, block by block and value by value.
struct Pair {
    root: B,
    /// From the piece that goes to the one that stays.
    blocks: FxHashMap<B, B>,
    vals: FxHashMap<V, V>,
}
impl Pair {
    fn of(f: &Func, x0: B, y0: B) -> Option<Pair> {
        let mut p = Pair { root: x0, blocks: Default::default(), vals: Default::default() };
        let mut work = vec![(x0, y0)];
        // Edges to blocks that both lead to.
        let mut out = vec![];
        p.blocks.insert(y0, x0);
        while let Some((x, y)) = work.pop() {
            let (j, k) = (f.b(x), f.b(y));
            if j.insts.len() != k.insts.len() || j.handler != k.handler || j.cold != k.cold || p.blocks.len() > REACH {
                return None;
            }
            for (&v, &w) in j.insts.iter().zip(&k.insts) {
                let (s, t) = (&f.insts[v as usize], &f.insts[w as usize]);
                if s.rep != t.rep || s.a.len() != t.a.len() || plain(&s.op) != plain(&t.op) || traced(&s.op) && s.pos != t.pos {
                    return None;
                }
                // What a phi chooses from is checked once everything has its counterpart.
                if s.op != Op::Phi && !s.a.iter().zip(&t.a).all(|(&a, &b)| p.val(f, b) == p.val(f, a)) {
                    return None;
                }
                p.vals.insert(w, v);
            }
            let (s, t) = (j.term.succs(), k.term.succs());
            // With its uses and targets replaced, one end has to become the other.
            let mut end = k.term.clone();
            let mut to = s.iter().copied();
            end.map_uses(|w| p.vals.get(&w).copied().unwrap_or(w));
            end.map_succs(|b| to.next().unwrap_or(b));
            if s.len() != t.len() || end != j.term || matches!(end, Term::Try(..)) {
                return None;
            }
            for (&m, &n) in s.iter().zip(&t) {
                match p.blocks.get(&n) {
                    _ if m == n => out.push((m, x, y)),
                    Some(&o) if o == m => {}
                    Some(_) => return None,
                    None => {
                        p.blocks.insert(n, m);
                        work.push((m, n));
                    }
                }
            }
        }
        // Nothing else may lead into the middle, on either side, and phis have to choose alike.
        let edge = |b: B, from: B| {
            let mut at = f.b(b).preds.iter().enumerate().filter(|x| *x.1 == from).map(|x| x.0);
            at.next().filter(|_| at.next().is_none())
        };
        let phis = |b: B| f.b(b).insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi);
        for (&y, &x) in p.blocks.iter().filter(|b| *b.1 != p.root) {
            if f.b(x).preds.len() != f.b(y).preds.len() {
                return None;
            }
            for (j, r) in f.b(y).preds.iter().enumerate() {
                let i = edge(x, *p.blocks.get(r)?)?;
                edge(y, *r)?;
                if !phis(y).all(|w| p.val(f, f.args(w)[j]) == p.val(f, f.args(p.vals[&w])[i])) {
                    return None;
                }
            }
        }
        for (m, x, y) in out {
            let (i, j) = (edge(m, x)?, edge(m, y)?);
            if p.blocks.contains_key(&m) || !phis(m).all(|v| p.val(f, f.args(v)[j]) == p.val(f, f.args(v)[i])) {
                return None;
            }
        }
        // The roots are only entered from outside, and by nothing that chooses values on the way or catches errors.
        let clear = p.blocks.keys().all(|b| !p.blocks.values().any(|x| x == b));
        let inside = |b: &B| p.blocks.iter().any(|x| x.0 == b || x.1 == b);
        let entered = |r: B| f.b(r).preds.iter().all(|b| !inside(b) && !matches!(f.b(*b).term, Term::Try(..)));
        (clear && phis(x0).next().is_none() && entered(x0) && entered(y0)).then_some(p)
    }
    /// A value's counterpart, by its content if it is a constant.
    fn val(&self, f: &Func, v: V) -> Result<V, Op> {
        let v = self.vals.get(&v).copied().unwrap_or(v);
        if f.op(v).constant() { Err(f.op(v).clone()) } else { Ok(v) }
    }
    /// What was known about a value on one side now has to hold for both.
    fn widen(&self, f: &mut Func) {
        for (w, v) in &self.vals {
            match (f.range.get(v).copied(), f.range.get(w).copied()) {
                (Some(a), Some(b)) => drop(f.range.insert(*v, (a.0.min(b.0), a.1.max(b.1)))),
                _ => drop(f.range.remove(v)),
            }
        }
    }
}
