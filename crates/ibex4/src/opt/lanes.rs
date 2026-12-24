//! Runs several turns of a loop side by side, two doubles to a register.
//!
//! This is for loops whose turns don't affect each other: nothing is carried from one to the next, and nothing that one
//! stores is loaded by another. There can be one loop inside, which then runs once for all the turns together, so
//! `for j { s = 0; for k { s += a[k] * b[k * n + j]; } c[j] = s; }` works on 16 sums at a time. Each turn does the
//! same arithmetic in the same order as before, so every result is the same to the last bit.

use super::loops::before;
use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// How a value differs from one turn to the next.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// By this much. A value that is the same on every turn differs by 0.
    Step(i64),
    /// A double of its own, or the bits of an untyped element, which in calculations are as good as one.
    Each,
}
const SAME: Kind = Kind::Step(0);

struct Plan {
    /// The loop's blocks: either one, or three of which the middle one is a loop itself.
    blocks: Vec<B>,
    out: B,
    /// The number of the turn, which goes up by one, and the test for another turn: the next number is below `limit`.
    turn: V,
    test: V,
    limit: Result<V, i64>,
    /// Which block each value is made in, and how it differs. Other values come from outside.
    home: FxHashMap<V, usize>,
    kinds: FxHashMap<V, Kind>,
    /// Where the elements of two arrays start that must not overlap, which is found out as the program runs.
    apart: Vec<(V, V)>,
}

pub fn run(f: &mut Func) -> bool {
    let mut done: FxHashSet<B> = Default::default();
    let mut room = f.room();
    let mut any = false;
    'again: loop {
        let l = Loops::new(f, &Dom::new(f));
        for i in 0..l.header.len() {
            if done.contains(&l.header[i]) {
                continue;
            }
            let Some(p) = plan(f, &l, i) else { continue };
            let size: usize = p.blocks.iter().map(|&b| f.b(b).insts.len()).sum();
            let Some(entry) = before(f, &l, i) else { continue };
            let k = f.b(p.blocks[0]).preds.iter().position(|&q| q == entry).unwrap();
            let start = f.args(p.turn)[k];
            let turns = if let (Some(a), Err(b)) = (f.int(start), p.limit) { b - a } else { i64::MAX };
            // Enough sums at a time to keep the adders busy, as long as they fit in registers.
            let most = pressure(f, &p);
            let sizes: &[usize] = if p.blocks.len() > 1 { &[8, 4, 2] } else { &[4, 2] };
            done.insert(l.header[i]);
            let n = sizes.iter().copied().find(|&n| most * n <= 26 && 2 * n as i64 <= turns);
            if let Some(n) = n.filter(|n| size <= 60 && size * n <= room) {
                room -= size * n;
                any = true;
                Wide { f, p: &p, n, entry, new: vec![], one: Default::default(), many: Default::default() }.build(start, turns);
                f.cleanup();
                f.trivial_phis();
            }
            continue 'again;
        }
        return any;
    }
}

fn plan(f: &Func, l: &Loops, i: usize) -> Option<Plan> {
    let blocks = l.blocks[i].clone();
    let inside: Vec<usize> = (0..l.header.len()).filter(|&c| l.parent[c] == Some(i)).collect();
    let fits = match (&blocks[..], &inside[..]) {
        ([_], []) => true,
        (&[h, m, t], &[c]) => l.blocks[c] == [m] && f.b(h).term == Term::Jmp(m) && f.b(t).preds[..] == [m] && matches!(f.b(m).term, Term::Br(..)),
        _ => false,
    };
    let (h, last) = (blocks[0], *blocks.last()?);
    if !fits || f.b(h).cold {
        return None;
    }
    let mut home: FxHashMap<V, usize> = Default::default();
    for (n, &b) in blocks.iter().enumerate() {
        home.extend(f.b(b).insts.iter().map(|&v| (v, n)));
    }
    let Term::Br(test, x, y) = f.b(last).term else { return None };
    let out = if x == h { y } else { x };
    if x == y || !home.contains_key(&test) {
        return None;
    }
    let a = f.args(test);
    let (c, next, limit) = match *f.op(test) {
        Op::CmpK(c, Rep::I32, k) => (c, a[0], Err(k)),
        Op::Cmp(c, Rep::I32) if !home.contains_key(&a[1]) => (c, a[0], Ok(a[1])),
        Op::Cmp(c, Rep::I32) if !home.contains_key(&a[0]) => (c.swap(), a[1], Ok(a[0])),
        _ => return None,
    };
    let limit = match (if x == h { c } else { c.negate(false) }, limit) {
        (Cc::Lt, n) => n,
        (Cc::Le, Err(n)) => Err(n + 1),
        _ => return None,
    };
    let turn = *f.args(next).first()?;
    let back = f.b(h).preds.iter().position(|&p| p == last)?;
    let phis: Vec<V> = f.b(h).insts.iter().copied().filter(|&v| f.op(v) == &Op::Phi).collect();
    if f.op(next) != &Op::AK(Alu::Add, 1) || phis != [turn] || f.args(turn)[back] != next || f.rep(turn) != Rep::I32 {
        return None;
    }
    let mut p = Plan { blocks, out, turn, test, limit, home, kinds: Default::default(), apart: vec![] };
    // A sum starts out the same for every turn: only what's added to it shows that it doesn't stay so.
    let mut sums: FxHashSet<V> = Default::default();
    while !classify(f, &mut p, next, &mut sums)? {}
    // Nothing made here may be used afterwards.
    let used = f.rpo().into_iter().filter(|b| !p.blocks.contains(b)).any(|b| {
        let k = f.b(b);
        k.insts.iter().flat_map(|&v| f.args(v)).chain(&k.term.uses()).any(|x| p.home.contains_key(x))
    });
    (!used).then_some(p)
}

/// Works out how each value differs between turns. No answer means that the turns can't run together, and `false`
/// that something was learned about a sum and all of it has to be done again.
fn classify(f: &Func, p: &mut Plan, next: V, sums: &mut FxHashSet<V>) -> Option<bool> {
    use Kind::*;
    p.kinds.clear();
    p.apart.clear();
    let last = p.blocks.len() - 1;
    // Where elements are loaded and stored: class, array, position.
    let mut loads: Vec<(Alias, V, V)> = vec![];
    let mut stores: Vec<(Alias, V, V)> = vec![];
    let mut back: Vec<(V, V)> = vec![];
    for (n, b) in p.blocks.clone().into_iter().enumerate() {
        for &v in &f.b(b).insts {
            let (op, a) = (f.op(v), f.args(v));
            if v == p.turn || v == p.test {
                if v == p.turn {
                    p.kinds.insert(v, Step(1));
                }
                continue;
            }
            if op == &Op::Phi {
                // At the top of the loop inside: what it starts with, and what comes round.
                let round = f.b(b).preds.iter().position(|&q| q == b)?;
                let init = kind(p, a[1 - round])?;
                back.push((v, a[round]));
                let k = if sums.contains(&v) { Each } else { init };
                if k == Each && f.rep(v) != Rep::F64 {
                    return None;
                }
                p.kinds.insert(v, k);
                continue;
            }
            let k: Vec<Kind> = a.iter().map(|&x| kind(p, x)).collect::<Option<_>>()?;
            let same = k.iter().all(|&k| k == SAME);
            let k = match (op, &k[..]) {
                (&Op::StX(m @ (Mt::Raw | Mt::F64 | Mt::D), al), [SAME, Step(1), x]) if n == last && (m != Mt::D || *x == Each) => {
                    // An element can be loaded before the same turn stores it. Anything else has to be another array's.
                    let to = (al, a[0], a[1]);
                    for &x in loads.iter().filter(|&&x| x != to).chain(&stores) {
                        differ(f, p, to, x)?;
                    }
                    stores.push(to);
                    SAME
                }
                (&(Op::LdX(_, al) | Op::Ld(_, _, al)), _) => {
                    let from = (al, a[0], *a.last()?);
                    for &x in &stores {
                        differ(f, p, x, from)?;
                    }
                    loads.push(from);
                    match (op, &k[..]) {
                        _ if same => SAME,
                        (Op::LdX(Mt::Raw | Mt::F64 | Mt::D, _), [SAME, Step(1)]) => Each,
                        _ => return None,
                    }
                }
                (Op::Poll, _) => SAME,
                (op, _) if same && pure(op) => SAME,
                (Op::A(Alu::Add), &[Step(x), Step(y)]) => Step(x.checked_add(y)?),
                (Op::A(Alu::Sub), &[Step(x), Step(y)]) => Step(x.checked_sub(y)?),
                (Op::AK(Alu::Add, _) | Op::Conv(Conv::Low), &[Step(k)]) => Step(k),
                (Op::Conv(Conv::Bits2F | Conv::F2Bits), &[Each]) => Each,
                (Op::Copy, &[k]) => k,
                (Op::AK(Alu::Mul, m), &[Step(x)]) => Step(x.checked_mul(*m)?),
                (Op::AK(Alu::Shl, m), &[Step(x)]) if (0..32).contains(m) => Step(x.checked_mul(1 << m)?),
                // Widening keeps the step only if no turn's number wraps around.
                (Op::Conv(Conv::Zext | Conv::Sext), &[Step(k)]) => {
                    let whole = a[0] == p.turn || a[0] == next || f.range.get(&a[0]).is_some_and(|r| r.0 >= 0 && r.1 < i32::MAX as i64);
                    if !whole {
                        return None;
                    }
                    Step(k)
                }
                (Op::FA(_) | Op::F1(_), _) => Each,
                _ => return None,
            };
            p.kinds.insert(v, k);
        }
    }
    for (v, x) in back {
        match (p.kinds[&v], kind(p, x)?) {
            (a, b) if a == b => {}
            (SAME, Each) => {
                sums.insert(v);
                return Some(false);
            }
            _ => return None,
        }
    }
    (!stores.is_empty()).then_some(true)
}
/// Notes that two places must be in different arrays, unless that's certain. No answer if they aren't.
fn differ(f: &Func, p: &mut Plan, x: (Alias, V, V), y: (Alias, V, V)) -> Option<()> {
    if !x.0.meets(y.0) || p.apart.contains(&(x.1, y.1)) {
        return Some(());
    }
    if x.1 == y.1 || p.home.contains_key(&x.1) || p.home.contains_key(&y.1) {
        return None;
    }
    array(f, x.1)?;
    array(f, y.1)?;
    p.apart.push((x.1, y.1));
    Some(())
}
/// The array whose elements start here, and its class.
fn array(f: &Func, p: V) -> Option<(V, u32)> {
    let r = if f.op(p) == &Op::PtrOf { f.args(p)[0] } else { return None };
    if let Op::Ld(Mt::W, off, Alias::ArrStore(c)) = *f.op(r) { (off == ibex4_abi::ARR_STORE as i32).then_some((f.args(r)[0], c)) } else { None }
}
fn kind(p: &Plan, v: V) -> Option<Kind> {
    if p.home.contains_key(&v) { p.kinds.get(&v).copied() } else { Some(SAME) }
}

/// The most doubles of their own that a turn has in use at a time.
fn pressure(f: &Func, p: &Plan) -> usize {
    let each = |v: V| p.kinds.get(&v) == Some(&Kind::Each);
    let mut worst = 0;
    for (n, &b) in p.blocks.iter().enumerate() {
        // In use at the end: what later blocks need, and what comes round.
        let mut live: FxHashSet<V> = Default::default();
        for (m, &c) in p.blocks.iter().enumerate().skip(n) {
            let round = m == n && f.b(c).preds.contains(&c);
            for &v in f.b(c).insts.iter().filter(|&&v| m > n || round && (f.op(v) == &Op::Phi || p.home.get(&v) == Some(&n))) {
                live.extend(f.args(v).iter().copied().filter(|x| each(*x) && (p.home[x] < n || m > n && p.home[x] == n || f.op(v) == &Op::Phi)));
            }
        }
        worst = worst.max(live.len());
        for &v in f.b(b).insts.iter().rev() {
            live.remove(&v);
            if f.op(v) != &Op::Phi {
                live.extend(f.args(v).iter().copied().filter(|&x| each(x)));
            }
            worst = worst.max(live.len() + each(v) as usize);
        }
    }
    worst
}

struct Wide<'a> {
    f: &'a mut Func,
    p: &'a Plan,
    /// Registers for each double: half as many as the turns that run together.
    n: usize,
    entry: B,
    new: Vec<B>,
    /// The first turn's value for each old one, or the pairs of values for all of them.
    one: FxHashMap<V, V>,
    many: FxHashMap<V, Vec<V>>,
}
impl Wide<'_> {
    fn put(&mut self, b: B, op: Op, a: &[V], rep: Rep) -> V {
        let v = self.f.inst(op, a.into(), rep, 0);
        self.f.bm(b).insts.push(v);
        v
    }
    fn one(&self, v: V) -> V {
        self.one.get(&v).copied().unwrap_or(v)
    }
    fn many(&mut self, v: V) -> Vec<V> {
        if let Some(m) = self.many.get(&v) {
            return m.clone();
        }
        // The same for all: copied once, where it's made.
        let b = self.p.home.get(&v).map_or(self.entry, |&k| self.new[k]);
        let x = self.one(v);
        let m = vec![self.put(b, Op::Dup, &[x], Rep::Vec); self.n];
        self.many.insert(v, m.clone());
        m
    }
    fn address(&mut self, b: B, p: V, i: V) -> V {
        let (p, mut i) = (self.one(p), self.one(i));
        if !self.f.rep(i).wide() {
            i = self.put(b, Op::Conv(Conv::Zext), &[i], Rep::I64);
        }
        let i = self.put(b, Op::AK(Alu::Shl, 3), &[i], Rep::I64);
        self.put(b, Op::A(Alu::Add), &[p, i], Rep::Ptr)
    }
    fn inst(&mut self, b: B, v: V) {
        let i = self.f.insts[v as usize].clone();
        let n = self.n;
        let each = |s: &Self, x: V| s.many.contains_key(&x) && s.p.kinds.get(&x) == Some(&Kind::Each);
        let m: Vec<V> = match i.op {
            Op::StX(_, al) => {
                let x = self.many(i.a[2]);
                let q = self.address(b, i.a[0], i.a[1]);
                (0..n).for_each(|k| { self.put(b, Op::St(Mt::Q, 16 * k as i32, al), &[q, x[k]], Rep::None); });
                return;
            }
            _ if self.p.kinds[&v] != Kind::Each => {
                let a: Args = i.a.iter().map(|&x| self.one(x)).collect();
                let x = self.f.inst(i.op, a, i.rep, i.pos);
                self.f.bm(b).insts.push(x);
                if let Some(&r) = self.f.range.get(&v) {
                    self.f.range.insert(x, r);
                }
                self.one.insert(v, x);
                return;
            }
            Op::LdX(_, al) => {
                let q = self.address(b, i.a[0], i.a[1]);
                (0..n).map(|k| self.put(b, Op::Ld(Mt::Q, 16 * k as i32, al), &[q], Rep::Vec)).collect()
            }
            Op::FA(Fpu::Mul) if each(self, i.a[0]) != each(self, i.a[1]) => {
                let (x, y) = if each(self, i.a[0]) { (i.a[0], i.a[1]) } else { (i.a[1], i.a[0]) };
                let (x, y) = (self.many(x), self.one(y));
                x.iter().map(|&x| self.put(b, Op::VMul, &[x, y], Rep::Vec)).collect()
            }
            Op::FA(op) => {
                let (x, y) = (self.many(i.a[0]), self.many(i.a[1]));
                (0..n).map(|k| self.put(b, Op::VA(op), &[x[k], y[k]], Rep::Vec)).collect()
            }
            Op::F1(op) => {
                let x = self.many(i.a[0]);
                x.iter().map(|&x| self.put(b, Op::V1(op), &[x], Rep::Vec)).collect()
            }
            Op::Copy | Op::Conv(Conv::Bits2F | Conv::F2Bits) => self.many(i.a[0]),
            ref op => unreachable!("{op:?} was let through"),
        };
        self.many.insert(v, m);
    }
    /// Where the elements that start here end.
    fn end(&mut self, p: V) -> V {
        let (a, c) = array(self.f, p).unwrap();
        let n = self.put(self.entry, Op::Ld(Mt::W, ibex4_abi::ARR_LEN as i32, Alias::ArrLen(c)), &[a], Rep::I32);
        self.address(self.entry, p, n)
    }
    /// Is there room for a whole group of turns from this one on?
    fn enough(&mut self, b: B, turn: V) -> V {
        let w = 2 * self.n as i64;
        match self.p.limit {
            Err(k) => self.put(b, Op::CmpK(Cc::Le, Rep::I32, k - w), &[turn], Rep::Bool),
            Ok(v) => {
                let v = self.put(self.entry, Op::Conv(Conv::Sext), &[v], Rep::I64);
                let v = self.put(self.entry, Op::AK(Alu::Add, -w), &[v], Rep::I64);
                let x = self.put(b, Op::Conv(Conv::Sext), &[turn], Rep::I64);
                self.put(b, Op::Cmp(Cc::Le, Rep::I64), &[x, v], Rep::Bool)
            }
        }
    }
    fn build(mut self, start: V, turns: i64) {
        let (p, w) = (self.p, 2 * self.n as i64);
        for &b in &p.blocks {
            let n = self.f.block();
            let old = self.f.b(b);
            let (cold, handler) = (old.cold, old.handler);
            let k = self.f.bm(n);
            (k.cold, k.handler) = (cold, handler);
            self.new.push(n);
        }
        let rest = self.f.block();
        let (head, last) = (self.new[0], *self.new.last().unwrap());
        self.f.bm(rest).handler = self.f.b(last).handler;
        let turn = self.put(head, Op::Phi, &[start], Rep::I32);
        self.one.insert(p.turn, turn);
        let mut round: Vec<(V, V)> = vec![];
        for (n, &b) in p.blocks.iter().enumerate() {
            let to = self.new[n];
            for v in self.f.b(b).insts.clone() {
                if v == p.turn || v == p.test {
                    continue;
                }
                if self.f.op(v) != &Op::Phi {
                    self.inst(to, v);
                    continue;
                }
                let back = self.f.b(b).preds.iter().position(|&q| q == b).unwrap();
                let (init, next, rep) = (self.f.args(v)[1 - back], self.f.args(v)[back], self.f.rep(v));
                round.push((v, next));
                if p.kinds[&v] == Kind::Each {
                    let x = self.many(init);
                    let m = x.iter().map(|&x| self.put(to, Op::Phi, &[x], Rep::Vec)).collect();
                    self.many.insert(v, m);
                } else {
                    let init = self.one(init);
                    let x = self.put(to, Op::Phi, &[init], rep);
                    if let Some(&r) = self.f.range.get(&v) {
                        self.f.range.insert(x, r);
                    }
                    self.one.insert(v, x);
                }
            }
        }
        for (v, next) in round {
            if p.kinds[&v] == Kind::Each {
                for (x, y) in self.many(v).into_iter().zip(self.many(next)) {
                    self.f.insts[x as usize].a.push(y);
                }
            } else {
                let (x, y) = (self.one(v), self.one(next));
                self.f.insts[x as usize].a.push(y);
            }
        }
        if let (&[_, m, t], &[h2, m2, t2]) = (&p.blocks[..], &self.new[..]) {
            let Term::Br(c, x, _) = self.f.b(m).term else { unreachable!() };
            let c = self.one(c);
            self.f.bm(h2).term = Term::Jmp(m2);
            self.f.bm(m2).term = if x == t { Term::Br(c, t2, m2) } else { Term::Br(c, m2, t2) };
            self.f.bm(m2).preds = [h2, m2].as_slice().into();
            self.f.bm(t2).preds = [m2].as_slice().into();
        }
        // The next group of turns, then whatever is left over in the loop as it was.
        let next = self.put(last, Op::AK(Alu::Add, w), &[turn], Rep::I32);
        self.f.insts[turn as usize].a.push(next);
        if let Some(&(lo, hi)) = self.f.range.get(&p.turn) {
            self.f.range.insert(turn, (lo, hi));
            self.f.range.insert(next, (lo + w, hi + 1));
        }
        let more = self.enough(last, next);
        self.f.bm(last).term = Term::Br(more, head, rest);
        self.f.bm(head).preds = [self.entry, last].as_slice().into();
        self.f.bm(rest).preds = [last].as_slice().into();
        let mut any = self.enough(self.entry, start);
        for &(x, y) in &p.apart {
            let (b, x2, y2) = (self.entry, self.end(x), self.end(y));
            let (before, after) = (self.put(b, Op::Cmp(Cc::Ls, Rep::Ptr), &[x2, y], Rep::Bool), self.put(b, Op::Cmp(Cc::Ls, Rep::Ptr), &[y2, x], Rep::Bool));
            let clear = self.put(b, Op::A(Alu::Or), &[before, after], Rep::Bool);
            any = self.put(b, Op::A(Alu::And), &[any, clear], Rep::Bool);
        }
        let old = p.blocks[0];
        self.f.bm(self.entry).term = Term::Br(any, head, old);
        if turns != i64::MAX && turns % w == 0 {
            self.f.bm(rest).term = Term::Jmp(p.out);
        } else {
            let left = match p.limit {
                Err(k) => self.put(rest, Op::CmpK(Cc::Lt, Rep::I32, k), &[next], Rep::Bool),
                Ok(v) => self.put(rest, Op::Cmp(Cc::Lt, Rep::I32), &[next, v], Rep::Bool),
            };
            self.f.bm(rest).term = Term::Br(left, old, p.out);
            self.f.bm(old).preds.push(rest);
            self.f.insts[p.turn as usize].a.push(next);
        }
        let from = *p.blocks.last().unwrap();
        let at = self.f.b(p.out).preds.iter().position(|&q| q == from).unwrap();
        self.f.bm(p.out).preds.push(rest);
        for v in self.f.b(p.out).insts.clone() {
            if self.f.op(v) != &Op::Phi {
                break;
            }
            let x = self.f.args(v)[at];
            self.f.insts[v as usize].a.push(x);
        }
    }
}
