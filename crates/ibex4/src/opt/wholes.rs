//! Keeps variables of loops in integers if all that they can be is whole numbers.
//!
//! Types say how large a number can be anywhere. In a binary search, `min`, `max` and `mid` are worked out from each other,
//! so nothing seems to limit them, and they are doubles, which have to be converted for every look into the list. But only
//! positions that were found in the list become `min` and `max`. So the ranges are worked out once more here, with what
//! the tests on the way to each place say. Where that shows that a number stays whole and no larger than what doubles hold
//! exactly, a 64-bit integer does the same.
//!
//! Often only what a loop starts with is unknown, such as a position that was handed to the function. Then a test before
//! the loop decides, and there's a second version for anything else.
//!
//! @ref LLP 0038#72-rules-for-the-optimizer — the same result to the last bit

use super::copy::{copy, mend};
use super::fold::{END, R};
use super::loops::before;
use super::sums::range;
use crate::ir::*;
use crate::rtsig::Rt;
use How::*;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::{SmallVec, smallvec};
use std::cell::RefCell;

/// Numbers grow to one of these if they grow again and again.
const STEPS: [i64; 9] = [0, 1 << 16, i32::MAX as i64, 1 << 32, 1 << 33, 1 << 40, 1 << 52, END, FAR];
/// Anything that is too large for a double to be exact.
const FAR: i64 = 1 << 60;
/// Larger webs aren't worth the time that this takes, nor are larger loops worth a second version.
const LARGE: usize = 600;
const LONGEST: usize = 1500;
/// How many values are tested before a loop, and how much a turn has to gain by that, in instructions.
const TESTS: usize = 4;
const WORTH: i64 = 6;

/// How a double is made from whole numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// It's one of them.
    One,
    Add,
    Sub,
    Mul,
    Min,
    Max,
    Abs,
    Neg,
    Same,
    /// What is left after dividing by this.
    Rest(i64),
    /// Halved so many times, and rounded down.
    Down(i64),
}
type Of = SmallVec<[V; 4]>;
/// What a number can be, and whether it can be minus zero, which no integer is.
type Is = (R, bool);

/// How a double is made, and from what, if whole numbers give a whole number.
fn how(f: &Func, v: V) -> Option<(How, Of)> {
    if f.rep(v) != Rep::F64 {
        return None;
    }
    let a = f.args(v);
    let number = |x: V| if let Op::Num(n) = f.op(x) { Some(n.get()) } else { None };
    let divisor = |x: V| number(x).filter(|n| n.fract() == 0.0 && (2.0..=i32::MAX as f64).contains(n)).map(|n| n as i64);
    let halved = |x: V| number(x).filter(|n| n.to_bits() << 12 == 0 && (1e-15..1.0).contains(n)).map(|n| -n.log2() as i64);
    Some(match f.op(v) {
        Op::Phi => (One, a.iter().copied().collect()),
        Op::Sel => signed(f, v).unwrap_or((One, smallvec![a[1], a[2]])),
        Op::FA(k) => {
            let k = match k {
                Fpu::Add => Add,
                Fpu::Sub => Sub,
                Fpu::Mul => Mul,
                Fpu::Min => Min,
                Fpu::Max => Max,
                Fpu::Div => return None,
            };
            (k, smallvec![a[0], a[1]])
        }
        Op::F1(Fun::Sqrt) => return None,
        Op::F1(Fun::Abs) => (Abs, smallvec![a[0]]),
        Op::F1(Fun::Neg) => (Neg, smallvec![a[0]]),
        Op::F1(k) => match (k, f.op(a[0]), f.args(a[0])) {
            (Fun::Floor, Op::FA(Fpu::Mul), &[x, y]) if halved(y).is_some() => (Down(halved(y)?), smallvec![x]),
            _ => (Same, smallvec![a[0]]),
        },
        // `x - n * y` with `n` near `x / y`. What that gives is used only if it's in the range of a remainder.
        Op::MSub => {
            let (Op::F1(Fun::Trunc), &[q]) = (f.op(a[0]), f.args(a[0])) else { return None };
            let near = matches!(f.op(q), Op::FA(Fpu::Mul | Fpu::Div)) && f.args(q)[0] == a[2];
            (Rest(divisor(a[1]).filter(|_| near)?), smallvec![a[2]])
        }
        Op::CallRt(Rt::fmod) => (Rest(divisor(a[1])?), smallvec![a[0]]),
        _ => return None,
    })
}
/// A remainder that is worked out without the sign, which is then put back.
fn signed(f: &Func, v: V) -> Option<(How, Of)> {
    let &[c, minus, r] = f.args(v) else { return None };
    if f.op(minus) != &Op::F1(Fun::Neg) || f.args(minus)[0] != r {
        return None;
    }
    let (Rest(k), of) = how(f, r).filter(|_| f.op(r) != &Op::Sel)? else { return None };
    let &[x] = f.args(of[0]) else { return None };
    let sign = f.args(c).first().is_some_and(|&n| f.op(n) == &Op::Conv(Conv::F2Bits) && f.args(n)[0] == x || matches!(f.op(x), Op::Conv(Conv::I2F | Conv::L2F)) && f.args(x)[0] == n);
    (f.op(of[0]) == &Op::F1(Fun::Abs) && sign && matches!(f.op(c), Op::CmpK(Cc::Lt, _, 0))).then(|| (Rest(k), smallvec![x]))
}
/// A number that is certainly whole, or minus zero, from how it's made alone.
fn leaf(f: &Func, x: V) -> Option<Is> {
    let r = match f.op(x) {
        Op::Num(n) => {
            let n = n.get();
            return (n.fract() == 0.0 && n.abs() <= END as f64).then(|| ((n as i64, n as i64), n == 0.0 && n.is_sign_negative()));
        }
        Op::Conv(Conv::I2F | Conv::L2F) => range(f, f.args(x)[0], &mut 60),
        _ if f.rep(x) == Rep::F64 => *f.range.get(&x)?,
        _ => return None,
    };
    (r.0 >= -END && r.1 <= END).then_some((r, false))
}

pub fn run(f: &mut Func) -> bool {
    let mut any = prove(f);
    let (mut done, mut room): (FxHashSet<B>, usize) = (Default::default(), f.room());
    while suppose(f, &mut done, &mut room) {
        prove(f);
        any = true;
    }
    any
}
/// Turns what is certainly whole into integers.
fn prove(f: &mut Func) -> bool {
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    let u = Uses::of(f, &d);
    let mut w = Web::new(f, &d, &u, None);
    w.gather();
    if !w.settle() {
        return false;
    }
    let good: FxHashSet<V> = w.parts().into_iter().filter(|p| w.gain(&l, p) > 0).flatten().collect();
    if good.is_empty() {
        return false;
    }
    let ends = good.iter().copied().filter(|&v| w.past(v)).collect();
    let ranges: Vec<(V, R)> = good.iter().map(|&v| (v, w.now[&v].0)).collect();
    f.range.extend(ranges);
    convert(f, &good, &Default::default(), &ends);
    true
}
/// Finds a loop whose variables would be whole if they started that way, and gives it a second version for when they
/// don't.
fn suppose(f: &mut Func, done: &mut FxHashSet<B>, room: &mut usize) -> bool {
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    let u = Uses::of(f, &d);
    for i in 0..l.header.len() {
        let (h, blocks) = (l.header[i], &l.blocks[i]);
        if f.b(h).cold || !done.insert(h) || blocks.iter().any(|&b| f.catches(b) || matches!(f.b(b).term, Term::Try(..))) {
            continue;
        }
        let size: usize = blocks.iter().map(|&b| f.b(b).insts.len() + 1).sum();
        if size > (*room).min(LONGEST) {
            continue;
        }
        let mut w = Web::new(f, &d, &u, Some(blocks.iter().copied().collect()));
        w.gather();
        let least = WORTH * often(f, &l, h);
        let mut left = 4;
        let fine = loop {
            if !w.settle() {
                break false;
            }
            // Only positions are sure to be whole, unless something is wrong.
            let new = |v: V| w.all[&v].1.iter().any(|x| w.tests.contains(x));
            let parts = w.parts().into_iter().filter(|p| p.iter().any(|&v| new(v)) && p.iter().any(|&v| u.is_index(f, v)) && w.gain(&l, p) >= least);
            let good: FxHashSet<V> = parts.flatten().collect();
            left -= 1;
            if good.is_empty() || left == 0 {
                break false;
            }
            if good.len() == w.all.len() {
                break true;
            }
            w.all.retain(|v, _| good.contains(v));
        };
        if !fine || w.tests.len() > TESTS {
            continue;
        }
        // What the variables start with may come from several places, and is only one value once it's there.
        let start = |x: V| w.all.keys().any(|&v| u.home[v as usize] == h && f.op(v) == &Op::Phi && f.args(v).contains(&x));
        let mut tests: Vec<V> = w.tests.iter().copied().filter(|&x| !start(x) || u.by[&x].iter().any(|&t| u.home[t as usize] != h && w.here(t))).collect();
        tests.sort_unstable();
        let (all, blocks): (FxHashSet<V>, Vec<B>) = (w.all.keys().copied().collect(), blocks.clone());
        let Some(p) = before(f, &l, i) else { continue };
        *room -= size;
        second(f, h, p, &blocks, &all, tests);
        return true;
    }
    false
}
/// Runs a loop only if these values, and what its variables start with, are whole numbers of 32 bits, and a copy of it if
/// they aren't.
fn second(f: &mut Func, h: B, p: B, blocks: &[B], web: &FxHashSet<V>, mut tests: Vec<V>) {
    let k = f.b(h).preds.iter().position(|&q| q == p).unwrap();
    // Several ways into the loop have become one.
    tests.extend(f.b(h).insts.iter().filter(|v| web.contains(v) && f.op(**v) == &Op::Phi).map(|&v| f.args(v)[k]));
    let (mut same, mut ok): (FxHashMap<V, V>, Vec<V>) = Default::default();
    for x in tests {
        if same.contains_key(&x) || leaf(f, x).is_some() || blocks.iter().any(|&b| f.b(b).insts.contains(&x)) {
            continue;
        }
        let n = f.push(p, Op::Conv(Conv::JsI32), &[x], Rep::I32, 0);
        let y = f.push(p, Op::Conv(Conv::I2F), &[n], Rep::F64, 0);
        // Comparing bits tells 0 from -0.
        let (a, b) = (f.push(p, Op::Conv(Conv::F2Bits), &[x], Rep::I64, 0), f.push(p, Op::Conv(Conv::F2Bits), &[y], Rep::I64, 0));
        ok.push(f.push(p, Op::Cmp(Cc::Eq, Rep::I64), &[a, b], Rep::Bool, 0));
        same.insert(x, y);
    }
    let Some(ok) = ok.into_iter().reduce(|x, y| f.push(p, Op::A(Alu::And), &[x, y], Rep::Bool, 0)) else { return };
    let made = copy(f, blocks);
    let slow = made.blocks[&h];
    f.bm(p).term = Term::Br(ok, h, slow);
    f.bm(slow).preds.push(p);
    for v in f.b(h).insts.clone() {
        if f.op(v) != &Op::Phi {
            break;
        }
        let x = f.args(v)[k];
        f.insts[made.vals[&v] as usize].a.push(x);
    }
    mend(f, made.repairs(f), |b| made.has(b));
    made.blocks.values().for_each(|&b| f.bm(b).cold = true);
    for &b in blocks {
        for v in f.b(b).insts.clone() {
            for x in f.insts[v as usize].a.iter_mut() {
                *x = same.get(x).copied().unwrap_or(*x);
            }
        }
        f.bm(b).term.map_uses(|x| same.get(&x).copied().unwrap_or(x));
    }
}

/// How often a block runs, roughly.
fn often(f: &Func, l: &Loops, b: B) -> i64 {
    if f.b(b).cold { 0 } else { 8i64.pow(l.depth[b as usize].min(4)) }
}

/// Where the doubles of a function are made and used.
struct Uses {
    home: Vec<B>,
    by: FxHashMap<V, Vec<V>>,
    /// Those that a block ends with.
    last: FxHashSet<V>,
}
impl Uses {
    fn of(f: &Func, d: &Dom) -> Uses {
        let mut u = Uses { home: vec![NO_BLOCK; f.insts.len()], by: Default::default(), last: Default::default() };
        for &b in &d.order {
            for &v in &f.b(b).insts {
                u.home[v as usize] = b;
                for &x in f.args(v).iter().filter(|&&x| f.rep(x) == Rep::F64) {
                    let by = u.by.entry(x).or_default();
                    if by.last() != Some(&v) {
                        by.push(v);
                    }
                }
            }
            u.last.extend(f.b(b).term.uses());
        }
        u
    }
    /// Is this used as a position in a list? That asks whether it equals its own lower half.
    fn is_index(&self, f: &Func, v: V) -> bool {
        let own = |x: V| f.op(x) == &Op::Conv(Conv::I2F) && f.op(f.args(x)[0]) == &Op::Conv(Conv::JsI32) && f.args(f.args(x)[0])[0] == v;
        self.by.get(&v).into_iter().flatten().any(|&t| f.op(t) == &Op::Cmp(Cc::Eq, Rep::F64) && f.args(t).iter().any(|&x| own(x)))
    }
}

struct Web<'a> {
    f: &'a Func,
    d: &'a Dom,
    u: &'a Uses,
    /// The values that are taken to be whole numbers, as long as nothing speaks against it.
    all: FxHashMap<V, (How, Of)>,
    /// What each of them can be, as far as that's known. Those that nothing has reached aren't there.
    now: FxHashMap<V, Is>,
    grown: FxHashMap<V, u8>,
    /// The loop that this is about, and what is supposed to be a whole number of 32 bits when it starts.
    inside: Option<FxHashSet<B>>,
    tests: FxHashSet<V>,
    leaves: RefCell<FxHashMap<V, Option<Is>>>,
}
impl<'a> Web<'a> {
    fn new(f: &'a Func, d: &'a Dom, u: &'a Uses, inside: Option<FxHashSet<B>>) -> Web<'a> {
        Web { f, d, u, all: Default::default(), now: Default::default(), grown: Default::default(), inside, tests: Default::default(), leaves: Default::default() }
    }
    /// Is this made where we look?
    fn here(&self, v: V) -> bool {
        let b = self.u.home[v as usize];
        b != NO_BLOCK && self.inside.as_ref().is_none_or(|x| x.contains(&b))
    }
    fn leaf(&self, x: V) -> Option<Is> {
        *self.leaves.borrow_mut().entry(x).or_insert_with(|| leaf(self.f, x))
    }
    /// Is this something unknown that comes from outside the loop, so that it can be tested?
    fn unknown(&self, x: V) -> bool {
        self.inside.is_some() && !self.here(x) && self.f.rep(x) == Rep::F64 && !self.f.op(x).constant() && self.leaf(x).is_none()
    }
    /// Is this a whole number, for all that is supposed?
    fn known(&self, x: V) -> bool {
        self.all.contains_key(&x) || self.tests.contains(&x) || self.leaf(x).is_some()
    }
    /// Finds what has to be tested: whatever the web is made from, and what it's compared with if that's a position too.
    fn suppose(&mut self) {
        let mut tests: FxHashSet<V> = Default::default();
        if self.inside.is_some() {
            for (v, (_, of)) in &self.all {
                tests.extend(of.iter().copied().filter(|&x| self.unknown(x)));
                for &t in self.u.by.get(v).into_iter().flatten().filter(|&&t| matches!(self.f.op(t), Op::Cmp(_, Rep::F64)) && self.here(t)) {
                    tests.extend(self.f.args(t).iter().copied().filter(|&x| self.unknown(x) && self.u.is_index(self.f, x)));
                }
            }
        }
        self.tests = tests;
    }
    /// Everything that is made only from whole numbers.
    fn gather(&mut self) {
        let f = self.f;
        for &v in self.d.order.iter().flat_map(|&b| &f.b(b).insts) {
            if let Some(h) = how(f, v).filter(|_| self.here(v)) {
                self.all.insert(v, h);
            }
        }
        self.narrow();
        if self.all.len() > LARGE {
            self.all.clear();
        }
    }
    /// Leaves out what depends on anything that may not be whole.
    fn narrow(&mut self) {
        loop {
            let fine = |x: V| self.all.contains_key(&x) || self.unknown(x) || self.leaf(x).is_some();
            let bad: Vec<V> = self.all.iter().filter(|x| x.1.1.iter().any(|&x| !fine(x))).map(|x| *x.0).collect();
            if bad.is_empty() {
                return;
            }
            bad.iter().for_each(|v| drop(self.all.remove(v)));
        }
    }
    /// Works out all ranges. Whatever gets too large is left out, and so is what can be minus zero if someone could tell,
    /// with all that depends on it.
    fn settle(&mut self) -> bool {
        let order: Vec<V> = self.d.order.iter().flat_map(|&b| &self.f.b(b).insts).copied().filter(|v| self.all.contains_key(v)).collect();
        for _ in 0..12 {
            self.suppose();
            self.now.clear();
            self.grown.clear();
            let mut bad = vec![];
            loop {
                let mut same = true;
                for &v in order.iter().filter(|v| self.all.contains_key(v)) {
                    let Some((r, minus)) = self.eval(v) else { continue };
                    let old = self.now.get(&v).copied();
                    let mut new = old.map_or((r, minus), |((lo, hi), m)| ((lo.min(r.0), hi.max(r.1)), m | minus));
                    if old == Some(new) {
                        continue;
                    }
                    let n = self.grown.entry(v).or_default();
                    *n = n.saturating_add(1);
                    if let Some((o, _)) = old.filter(|_| *n > 3) {
                        let up = |n: i64| STEPS.iter().copied().find(|&s| s >= n).unwrap_or(FAR);
                        let (lo, hi) = new.0;
                        new.0 = (if lo < o.0 { -up(-lo) } else { lo }, if hi > o.1 { up(hi) } else { hi });
                    }
                    if new.0.0 < -END || new.0.1 > END {
                        bad.push(v);
                    }
                    self.now.insert(v, new);
                    same = false;
                }
                if same || !bad.is_empty() {
                    break;
                }
            }
            if bad.is_empty() {
                // What nothing reaches never runs.
                for &v in self.all.keys() {
                    self.now.entry(v).or_insert(((-END, END), false));
                }
                bad = self.all.keys().copied().filter(|&v| self.now[&v].1 && self.told(v)).collect();
            }
            if bad.is_empty() {
                return !self.all.is_empty();
            }
            bad.iter().for_each(|v| drop(self.all.remove(v)));
            self.narrow();
        }
        false
    }
    /// Could anyone tell whether this is zero or minus zero?
    fn told(&self, v: V) -> bool {
        self.u.last.contains(&v) || self.u.by.get(&v).into_iter().flatten().any(|&u| {
            let same = matches!(self.f.op(u), Op::Cmp(_, Rep::F64) | Op::Conv(Conv::JsI32 | Conv::F2I | Conv::F2L));
            !same && !self.all.contains_key(&u) && !self.passes(u, 2)
        })
    }
    /// Is this only a step on the way to a value of the web that is made in another way then?
    fn passes(&self, u: V, depth: u32) -> bool {
        let by = self.u.by.get(&u);
        depth > 0 && !self.all.contains_key(&u) && by.is_some() && !self.u.last.contains(&u) && by.into_iter().flatten().all(|&w| match self.all.get(&w) {
            Some(x) => !x.1.contains(&u),
            None => self.passes(w, depth - 1),
        })
    }
    /// What a number can be, as far as that's known.
    fn of(&self, x: V) -> Option<Is> {
        if self.all.contains_key(&x) {
            return self.now.get(&x).copied();
        }
        self.leaf(x).or(Some(((i32::MIN as i64, i32::MAX as i64), false)))
    }
    /// The same at the end of a block, where the tests on the way there have gone one way. None if it's never reached.
    fn at(&self, x: V, b: B) -> Option<Is> {
        let ((mut r, minus), mut b) = (self.of(x)?, b);
        for _ in 0..60 {
            // What is tested before a loop is a value of its own, that earlier tests don't know.
            if self.tests.contains(&x) && self.inside.as_ref().is_some_and(|x| !x.contains(&b)) {
                break;
            }
            if let &[p] = &self.f.b(b).preds[..] {
                r = self.over(x, p, b, r)?;
            }
            if b == 0 {
                break;
            }
            b = self.d.idom[b as usize];
        }
        Some((r, minus && r.0 <= 0 && r.1 >= 0))
    }
    /// What's known on the way from one block to another.
    fn over(&self, x: V, p: B, b: B, r: R) -> Option<R> {
        let Term::Br(c, t, e) = self.f.b(p).term else { return Some(r) };
        if t == e || self.tests.contains(&x) && self.inside.as_ref().is_some_and(|x| !x.contains(&p)) { Some(r) } else { self.learn(c, t == b, x, r) }
    }
    /// What a test says about a number. None if it can't have gone this way.
    fn learn(&self, c: V, yes: bool, x: V, r: R) -> Option<R> {
        let (f, a) = (self.f, self.f.args(c));
        let r = match *f.op(c) {
            Op::A(Alu::And) if yes => self.learn(a[1], yes, x, self.learn(a[0], yes, x, r)?)?,
            Op::A(Alu::Or) if !yes => self.learn(a[1], yes, x, self.learn(a[0], yes, x, r)?)?,
            Op::Not => self.learn(a[0], !yes, x, r)?,
            Op::Cmp(cc, Rep::F64) => {
                // Neither is NaN, so not being less is being at least as large.
                let cc = if yes { cc } else { cc.negate(true) };
                let r = self.beside(a[0], cc, a[1], x, r);
                self.beside(a[1], cc.swap(), a[0], x, r)
            }
            Op::Cmp(cc, Rep::I32) => {
                let cc = if yes { cc } else { cc.negate(false) };
                let r = self.below(a[0], cc, range(f, a[1], &mut 24), x, r);
                self.below(a[1], cc.swap(), range(f, a[0], &mut 24), x, r)
            }
            Op::CmpK(cc, Rep::I32, n) => self.below(a[0], if yes { cc } else { cc.negate(false) }, (n, n), x, r),
            _ => r,
        };
        (r.0 <= r.1).then_some(r)
    }
    /// `u` compares like this with `v`. Then what is `x`?
    fn beside(&self, u: V, cc: Cc, v: V, x: V, r: R) -> R {
        if !self.known(u) || !self.known(v) {
            return r;
        }
        let Some((k, _)) = self.of(v) else { return r };
        let up = match cc {
            Cc::Eq => k,
            Cc::Lt | Cc::NotGe => (i64::MIN, k.1 - 1),
            Cc::Le | Cc::NotGt => (i64::MIN, k.1),
            Cc::Gt | Cc::NotLe => (k.0 + 1, i64::MAX),
            Cc::Ge | Cc::NotLt => (k.0, i64::MAX),
            _ => return r,
        };
        self.back(u, up, x, 3).map_or(r, |n| meet(r, n))
    }
    /// The same for the lower half of a number. That is the number itself if it's known to fit.
    fn below(&self, j: V, cc: Cc, k: R, x: V, r: R) -> R {
        let (Op::Conv(Conv::JsI32), &[u]) = (self.f.op(j), self.f.args(j)) else { return r };
        if !self.known(u) {
            return r;
        }
        // Whether it fits may be known only because of what is known about `x`.
        let fits = self.with(u, x, r).is_some_and(|r| r.0 >= i32::MIN as i64 && r.1 <= i32::MAX as i64);
        if !fits {
            return r;
        }
        let up = match cc {
            Cc::Eq => k,
            Cc::Lt => (i64::MIN, k.1 - 1),
            Cc::Le => (i64::MIN, k.1),
            Cc::Gt => (k.0 + 1, i64::MAX),
            Cc::Ge => (k.0, i64::MAX),
            Cc::Lo if k.0 >= 0 => (0, k.1 - 1),
            Cc::Ls if k.0 >= 0 => (0, k.1),
            _ => return r,
        };
        self.back(u, up, x, 3).map_or(r, |n| meet(r, n))
    }
    /// If `u` is in this range, and it's made from `x`, what is `x`?
    fn back(&self, u: V, r: R, x: V, depth: u32) -> Option<R> {
        // A number that went past the end was brought back to it.
        let r = (if r.0 <= -END { i64::MIN } else { r.0 }, if r.1 >= END { i64::MAX } else { r.1 });
        if u == x {
            return Some(r);
        }
        let (how, of) = self.all.get(&u).filter(|_| depth > 0)?;
        let less = |r: R, k: R| (if r.0 == i64::MIN { r.0 } else { r.0 - k.1 }, if r.1 == i64::MAX { r.1 } else { r.1 - k.0 });
        let part = |r: R, n: i64| (if r.0 == i64::MIN { r.0 } else { r.0.div_euclid(n) + (r.0.rem_euclid(n) != 0) as i64 }, if r.1 == i64::MAX { r.1 } else { r.1.div_euclid(n) });
        let of_ = |v: V| Some(self.of(v)?.0);
        match (how, &of[..]) {
            (Same, &[p]) => self.back(p, r, x, depth - 1),
            (Add, &[p, q]) if p == q => self.back(p, part(r, 2), x, depth - 1),
            (Add, &[p, q]) => {
                let one = of_(q).and_then(|k| self.back(p, less(r, k), x, depth - 1));
                one.or_else(|| of_(p).and_then(|k| self.back(q, less(r, k), x, depth - 1)))
            }
            (Sub, &[p, q]) => of_(q).and_then(|k| self.back(p, less(r, (-k.1, -k.0)), x, depth - 1)),
            (Mul, &[p, q]) => match of_(q) {
                Some((n, m)) if n == m && n > 0 => self.back(p, part(r, n), x, depth - 1),
                _ => None,
            },
            _ => None,
        }
    }
    /// What `u` can be, with `x` in this range if it's made from that.
    fn with(&self, u: V, x: V, r: R) -> Option<R> {
        if u == x {
            return Some(r);
        }
        let all = self.of(u)?.0;
        let Some((how, of)) = self.all.get(&u).filter(|x| x.0 != One) else { return Some(all) };
        let is = |v: V| if v == x { Some((r, true)) } else { self.of(v) };
        let of: Option<SmallVec<[Is; 2]>> = of.iter().map(|&v| is(v)).collect();
        Some(meet(all, reckon(*how, &of?).0))
    }
    /// What an instruction can give. None if it's never reached, as far as is known so far.
    fn eval(&self, v: V) -> Option<Is> {
        let (f, b, (how, of)) = (self.f, self.u.home[v as usize], &self.all[&v]);
        let join = |x: Option<Is>, y: Option<Is>| match (x, y) {
            (Some((x, m)), Some((y, n))) => Some(((x.0.min(y.0), x.1.max(y.1)), m | n)),
            (x, y) => x.or(y),
        };
        match f.op(v) {
            Op::Phi => {
                let from = |(&x, &p): (&V, &B)| self.at(x, p).and_then(|(r, m)| Some((self.over(x, p, b, r)?, m)));
                of.iter().zip(&f.b(b).preds).map(from).fold(None, join)
            }
            Op::Sel if *how == One => {
                let side = |x: V, yes: bool| self.at(x, b).and_then(|(r, m)| Some((self.learn(f.args(v)[0], yes, x, r)?, m)));
                join(side(of[0], true), side(of[1], false))
            }
            _ => {
                let of: Option<SmallVec<[Is; 2]>> = of.iter().map(|&x| self.at(x, b)).collect();
                let (r, m) = reckon(*how, &of?);
                Some((if self.step(v).is_some() { (r.0.max(-END), r.1.min(END)) } else { r }, m))
            }
        }
    }
    /// Does this only add or take away one? Then a number that goes past the end is brought back to it, as with doubles.
    fn step(&self, v: V) -> Option<bool> {
        let (how, of) = &self.all[&v];
        let one = |x: V| if let Op::Num(n) = self.f.op(x) { (n.get().abs() == 1.0).then_some(n.get() > 0.0) } else { None };
        match how {
            Add => one(of[1]).or(one(of[0])),
            Sub => one(of[1]).map(|up| !up),
            _ => None,
        }
    }
    /// Can this get past the end, so that it has to be brought back?
    fn past(&self, v: V) -> bool {
        let r = self.now[&v].0;
        self.step(v).is_some_and(|up| if up { r.1 == END } else { r.0 == -END })
    }
    /// The values that depend on each other.
    fn parts(&self) -> Vec<FxHashSet<V>> {
        let mut near: FxHashMap<V, Vec<V>> = Default::default();
        for (&v, (_, of)) in &self.all {
            for &x in of.iter().filter(|x| self.all.contains_key(x)) {
                near.entry(v).or_default().push(x);
                near.entry(x).or_default().push(v);
            }
        }
        let mut left: Vec<V> = self.all.keys().copied().collect();
        left.sort_unstable();
        let (mut seen, mut out): (FxHashSet<V>, Vec<FxHashSet<V>>) = Default::default();
        for v in left {
            let (mut part, mut work): (FxHashSet<V>, Vec<V>) = (Default::default(), vec![v]);
            while let Some(v) = work.pop() {
                if seen.insert(v) {
                    part.insert(v);
                    work.extend(near.get(&v).into_iter().flatten());
                }
            }
            if !part.is_empty() {
                out.push(part);
            }
        }
        out
    }
    /// How many instructions integers save for these, with all the conversions that takes.
    fn gain(&self, l: &Loops, part: &FxHashSet<V>) -> i64 {
        let f = self.f;
        let sign = |v: V| f.op(v) == &Op::Conv(Conv::F2Bits);
        // The way from one block to another is as rare as the rarer of the two.
        let way = |b: B, k: usize| often(f, l, b).min(often(f, l, f.b(b).preds[k]));
        let mut sum = 0;
        for &b in self.d.order.iter().filter(|&b| self.inside.as_ref().is_none_or(|x| x.contains(b))) {
            // A value that is needed as a double in some block is converted there once.
            let mut back: FxHashSet<V> = Default::default();
            for &w in &f.b(b).insts {
                let (op, a) = (f.op(w), f.args(w));
                if part.contains(&w) {
                    let (how, of) = &self.all[&w];
                    sum += often(f, l, b) * match how { One | Same => 0, Rest(_) => 5, Down(_) => 2, _ => !self.past(w) as i64 };
                    for (k, &x) in of.iter().enumerate().filter(|x| !part.contains(x.1)) {
                        let n = if op == &Op::Phi { way(b, k) } else { often(f, l, b) };
                        sum += n * match f.op(x) { Op::Num(_) => 0, Op::Conv(_) => 2, _ if self.tests.contains(&x) => 0, _ => -3 };
                    }
                    continue;
                }
                for (k, &x) in a.iter().enumerate().filter(|x| part.contains(x.1)) {
                    match op {
                        Op::Conv(Conv::JsI32 | Conv::F2I | Conv::F2L) => sum += 3 * often(f, l, b),
                        Op::Cmp(_, Rep::F64) if self.known(a[1 - k]) => sum += often(f, l, b),
                        Op::Phi if !self.all.contains_key(&w) => sum -= 3 * way(b, k),
                        _ if sign(w) || self.all.contains_key(&w) || self.passes(w, 2) => {}
                        _ => drop(back.insert(x)),
                    }
                }
            }
            back.extend(f.b(b).term.uses().iter().filter(|x| part.contains(x)));
            sum -= 3 * back.len() as i64 * often(f, l, b);
        }
        sum
    }
}
fn meet(a: R, b: R) -> R {
    (a.0.max(b.0), a.1.min(b.1))
}
/// What a calculation with whole numbers can give, and whether doubles can give minus zero for zero.
fn reckon(how: How, of: &[Is]) -> Is {
    let ((lo, hi), minus) = exactly(how, of);
    ((lo.clamp(-FAR, FAR), hi.clamp(-FAR, FAR)), minus)
}
fn exactly(how: How, of: &[Is]) -> Is {
    let (a, m) = of[0];
    let (b, n) = of.get(1).copied().unwrap_or(of[0]);
    let zero = |r: R| r.0 <= 0 && r.1 >= 0;
    match how {
        One => ((a.0.min(b.0), a.1.max(b.1)), m | n),
        Same => (a, m),
        Add => ((a.0.saturating_add(b.0), a.1.saturating_add(b.1)), m & n),
        Sub => ((a.0.saturating_sub(b.1), a.1.saturating_sub(b.0)), m && zero(b)),
        Mul => {
            let all = [a.0.saturating_mul(b.0), a.0.saturating_mul(b.1), a.1.saturating_mul(b.0), a.1.saturating_mul(b.1)];
            ((all.into_iter().min().unwrap(), all.into_iter().max().unwrap()), m || n || zero(a) && b.0 < 0 || zero(b) && a.0 < 0)
        }
        Min => ((a.0.min(b.0), a.1.min(b.1)), m | n),
        Max => ((a.0.max(b.0), a.1.max(b.1)), m | n),
        Abs => (if a.0 >= 0 { a } else { (if zero(a) { 0 } else { -a.1 }, a.1.max(-a.0)) }, false),
        Neg => ((-a.1, -a.0), zero(a)),
        // The remainder of something negative is never zero, only minus zero.
        Rest(k) => ((if a.0 >= 0 { 0 } else { a.0.max(1 - k) }, if a.1 <= 0 { 0 } else { a.1.min(k - 1) }), m || a.0 < 0),
        Down(k) => ((a.0 >> k, a.1 >> k), m),
    }
}

/// The block at whose end to make something that a phi needs from one of its edges.
fn edge(f: &mut Func, b: B, k: usize) -> B {
    let p = f.b(b).preds[k];
    let s = f.b(p).term.succs();
    // Nothing runs on the way to a handler, but what's made for one can be made before the `try`.
    if s.len() == 1 || matches!(f.b(p).term, Term::Try(..)) {
        return p;
    }
    let nth = f.b(b).preds[..k].iter().filter(|&&q| q == p).count();
    let at = s.iter().enumerate().filter(|x| *x.1 == b).nth(nth).unwrap().0;
    f.split_edge(p, at)
}
/// Makes these values integers, which have the same range. `ints` has other numbers that already exist as integers, and
/// `ends` those values that can go past the last whole number that doubles hold, by one.
pub fn convert(f: &mut Func, web: &FxHashSet<V>, ints: &FxHashMap<V, V>, ends: &FxHashSet<V>) {
    let ways: FxHashMap<V, (How, Of)> = web.iter().map(|&v| (v, how(f, v).unwrap())).collect();
    let mut new: FxHashMap<V, V> = Default::default();
    for &v in web {
        let phi = f.op(v) == &Op::Phi;
        let (op, a) = if phi { (Op::Phi, f.insts[v as usize].a.clone()) } else { (Op::Copy, smallvec![]) };
        let n = f.inst(op, a, Rep::I64, f.insts[v as usize].pos);
        let r = f.range.get(&v).copied().unwrap_or((-END, END));
        f.range.insert(n, r);
        new.insert(v, n);
    }
    // A number from elsewhere as an integer.
    let int = |f: &mut Func, x: V, out: &mut Vec<V>| -> V {
        if let Some(&n) = new.get(&x).or(ints.get(&x)) {
            return n;
        }
        let n = match (f.op(x).clone(), f.args(x).first().copied()) {
            (Op::Num(n), _) => f.inst(Op::I(n.get() as i64), smallvec![], Rep::I64, 0),
            (Op::Conv(Conv::I2F), Some(y)) => f.inst(Op::Conv(Conv::Sext), smallvec![y], Rep::I64, 0),
            (Op::Conv(Conv::L2F), Some(y)) => return y,
            _ => {
                let n = f.inst(Op::Conv(Conv::F2L), smallvec![x], Rep::I64, 0);
                let r = f.range[&x];
                f.range.insert(n, r);
                n
            }
        };
        out.push(n);
        n
    };
    let blocks = f.rpo();
    // What a phi needs from an edge is made at the end of that edge.
    for &b in &blocks {
        for v in f.b(b).insts.clone() {
            if f.op(v) != &Op::Phi {
                break;
            }
            let mine = new.get(&v).copied();
            for k in 0..f.args(v).len() {
                let x = f.args(v)[k];
                let y = match (mine, new.get(&x)) {
                    (Some(_), Some(&n)) => n,
                    (Some(_), None) => {
                        let (p, mut made) = (edge(f, b, k), vec![]);
                        let n = int(f, x, &mut made);
                        f.bm(p).insts.extend(made);
                        n
                    }
                    (None, Some(&n)) => {
                        let p = edge(f, b, k);
                        f.push(p, Op::Conv(Conv::L2F), &[n], Rep::F64, 0)
                    }
                    (None, None) => continue,
                };
                f.insts[mine.unwrap_or(v) as usize].a[k] = y;
            }
        }
    }
    for b in blocks {
        let mut out: Vec<V> = vec![];
        // A use that needs a double gets one right there. Later passes merge those they can.
        let back = |f: &mut Func, n: V, out: &mut Vec<V>| {
            out.push(f.inst(Op::Conv(Conv::L2F), smallvec![n], Rep::F64, 0));
            out[out.len() - 1]
        };
        for v in f.b(b).insts.clone() {
            let phi = f.op(v) == &Op::Phi;
            if let Some(&n) = new.get(&v) {
                if !phi {
                    let (how, of) = &ways[&v];
                    let of: Vec<V> = of.iter().map(|&x| int(f, x, &mut out)).collect();
                    let c = if *how == One { Some(f.args(v)[0]) } else { None };
                    let made = make(f, *how, c, &of, ends.contains(&v), &mut out);
                    (f.insts[n as usize].op, f.insts[n as usize].a) = made;
                }
                out.push(n);
                continue;
            }
            for k in (0..f.args(v).len()).filter(|_| !phi) {
                if let Some(&n) = new.get(&f.args(v)[k]) {
                    let y = back(f, n, &mut out);
                    f.insts[v as usize].a[k] = y;
                }
            }
            out.push(v);
        }
        let made: Vec<(V, V)> = f.b(b).term.uses().iter().filter_map(|&x| Some((x, back(f, *new.get(&x)?, &mut out)))).collect();
        f.bm(b).term.map_uses(|x| made.iter().find(|p| p.0 == x).map_or(x, |p| p.1));
        f.bm(b).insts = out;
    }
}
/// The last instruction that makes such a number from integers. Those before it go into `out`.
fn make(f: &mut Func, how: How, c: Option<V>, of: &[V], past: bool, out: &mut Vec<V>) -> (Op, Args) {
    let mut e = |op: Op, a: &[V], rep: Rep| {
        out.push(f.inst(op, a.iter().copied().collect(), rep, 0));
        out[out.len() - 1]
    };
    let (op, a): (Op, Args) = match how {
        One => (Op::Sel, smallvec![c.unwrap(), of[0], of[1]]),
        Same => (Op::Copy, smallvec![of[0]]),
        Add => (Op::A(Alu::Add), smallvec![of[0], of[1]]),
        Sub => (Op::A(Alu::Sub), smallvec![of[0], of[1]]),
        Mul => (Op::A(Alu::Mul), smallvec![of[0], of[1]]),
        Min | Max => {
            let less = e(Op::Cmp(Cc::Lt, Rep::I64), &[of[0], of[1]], Rep::Bool);
            (Op::Sel, if how == Min { smallvec![less, of[0], of[1]] } else { smallvec![less, of[1], of[0]] })
        }
        Abs | Neg => {
            let zero = e(Op::I(0), &[], Rep::I64);
            if how == Neg {
                (Op::A(Alu::Sub), smallvec![zero, of[0]])
            } else {
                let (less, minus) = (e(Op::CmpK(Cc::Lt, Rep::I64, 0), &[of[0]], Rep::Bool), e(Op::A(Alu::Sub), &[zero, of[0]], Rep::I64));
                (Op::Sel, smallvec![less, minus, of[0]])
            }
        }
        Rest(k) => (Op::AK(Alu::Rem, k), smallvec![of[0]]),
        Down(k) => (Op::AK(Alu::Sar, k), smallvec![of[0]]),
    };
    if !past {
        return (op, a);
    }
    let n = e(op, &a, Rep::I64);
    // Only one of the two can be true.
    let (up, high) = (e(Op::CmpK(Cc::Gt, Rep::I64, END), &[n], Rep::Bool), e(Op::I(END), &[], Rep::I64));
    let n = e(Op::Sel, &[up, high, n], Rep::I64);
    let (down, low) = (e(Op::CmpK(Cc::Lt, Rep::I64, -END), &[n], Rep::Bool), e(Op::I(-END), &[], Rep::I64));
    (Op::Sel, smallvec![down, low, n])
}
