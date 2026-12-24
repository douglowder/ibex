//! Checks before a loop that every position it will use lies inside its arrays, and has a loop without checks for when
//! they do. The loop as it was stays, for when they don't.
//!
//! @ref LLP 0038#72-rules-for-the-optimizer — one test in front of a loop takes the place of one in every turn

use super::copy::{copy, mend};
use super::loops::before;
use super::sums::range;
use crate::ir::*;
use rustc_hash::FxHashSet;
use smallvec::smallvec;

/// The longest loop this is done for, in instructions, and how many arrays it may ask about.
const LONGEST: usize = 120;
const MOST: usize = 5;

/// A variable that goes up or down by the same amount in every turn, until a test at the end of one stops it.
struct Counter {
    var: V,
    step: i64,
    test: V,
    /// The last value it can have at the top of a turn, unless that's the first one.
    last: Result<V, i64>,
    /// How far `last` is from the number it's given as.
    off: i64,
    /// What it starts with, and where a turn ends.
    first: V,
    end: B,
}
/// `first + low` up to `last + high`, plus or minus a value that stays the same, has to be below `len`.
struct Span {
    with: Option<(V, bool)>,
    len: Result<V, i64>,
    low: i64,
    high: i64,
    checks: Vec<(V, bool)>,
}

pub fn run(f: &mut Func) -> bool {
    let mut room = f.room();
    let mut done: FxHashSet<B> = Default::default();
    let mut any = false;
    for i in 0..Loops::new(f, &Dom::new(f)).header.len() {
        let l = Loops::new(f, &Dom::new(f));
        before(f, &l, i);
    }
    loop {
        let d = Dom::new(f);
        let l = Loops::new(f, &d);
        let Some(i) = (0..l.header.len()).find(|&i| !done.contains(&l.header[i]) && !l.parent.contains(&Some(i)) && !f.b(l.header[i]).cold) else { return any };
        let (h, blocks) = (l.header[i], l.blocks[i].clone());
        done.insert(h);
        let size: usize = blocks.iter().map(|&b| f.b(b).insts.len() + 1).sum();
        if size > LONGEST.min(room) || blocks.iter().any(|&b| f.catches(b) || matches!(f.b(b).term, Term::Try(..))) {
            continue;
        }
        let Some(c) = counter(f, &d, h, &blocks) else { continue };
        let spans = spans(f, &d, &blocks, &c);
        if spans.is_empty() || spans.len() > MOST {
            continue;
        }
        let Some(p) = before(f, &l, i) else { continue };
        room -= size;
        any = true;
        apart(f, h, p, &blocks, &c, &spans);
    }
}

/// What a value outside a loop is, or what it is itself if it's a constant.
fn fixed(f: &Func, inside: &FxHashSet<V>, v: V) -> Option<Result<V, i64>> {
    if let Some(n) = f.int(v) { Some(Err(n)) } else { (!inside.contains(&v)).then_some(Ok(v)) }
}
fn made(f: &Func, blocks: &[B]) -> FxHashSet<V> {
    blocks.iter().flat_map(|&b| &f.b(b).insts).copied().collect()
}

fn counter(f: &Func, d: &Dom, h: B, blocks: &[B]) -> Option<Counter> {
    let back: Vec<usize> = (0..f.b(h).preds.len()).filter(|&k| blocks.contains(&f.b(h).preds[k])).collect();
    let ([k], 2) = (&back[..], f.b(h).preds.len()) else { return None };
    let (k, end) = (*k, f.b(h).preds[*k]);
    let inside = made(f, blocks);
    for &b in blocks.iter().filter(|&&b| d.dominates(b, end)) {
        let Term::Br(test, x, y) = f.b(b).term else { continue };
        // One way goes on, the other leaves.
        if blocks.contains(&x) == blocks.contains(&y) || !inside.contains(&test) {
            continue;
        }
        let (c, next, limit) = match (f.op(test), f.args(test)) {
            (&Op::CmpK(c, Rep::I32, n), &[a]) => (c, a, Err(n)),
            (&Op::Cmp(c, Rep::I32), &[a, n]) if !inside.contains(&n) => (c, a, fixed(f, &inside, n)?),
            (&Op::Cmp(c, Rep::I32), &[n, a]) if !inside.contains(&n) => (c.swap(), a, fixed(f, &inside, n)?),
            _ => continue,
        };
        let &Op::AK(Alu::Add, step) = f.op(next) else { continue };
        let var = f.args(next)[0];
        if f.rep(next) != Rep::I32 || f.op(var) != &Op::Phi || !f.b(h).insts.contains(&var) || f.args(var)[k] != next {
            continue;
        }
        let c = if blocks.contains(&x) { c } else { c.negate(false) };
        let off = match c {
            Cc::Lt if step > 0 => -1,
            Cc::Gt if step < 0 => 1,
            Cc::Le if step > 0 => 0,
            Cc::Ge if step < 0 => 0,
            _ => continue,
        };
        return Some(Counter { var, step, test, last: limit, off, first: f.args(var)[1 - k], end });
    }
    None
}

/// The checks that ask whether something that goes along with the counter is below something that stays the same.
fn spans(f: &Func, d: &Dom, blocks: &[B], c: &Counter) -> Vec<Span> {
    let inside = made(f, blocks);
    let mut all = vec![];
    for &b in blocks.iter().filter(|&&b| !f.b(b).cold) {
        for &v in &f.b(b).insts {
            let (k, at, len) = match (f.op(v), f.args(v)) {
                (&Op::CmpK(k, Rep::I32, n), &[a]) => (k, a, Err(n)),
                (&Op::Cmp(k, Rep::I32), &[a, n]) if !inside.contains(&n) => (k, a, Ok(n)),
                (&Op::Cmp(k, Rep::I32), &[n, a]) if !inside.contains(&n) => (k.swap(), a, Ok(n)),
                _ => continue,
            };
            let yes = matches!(k, Cc::Lo | Cc::Lt);
            let some = match len {
                Ok(n) => range(f, n, &mut 24).0 >= 0,
                Err(n) => n > 0,
            };
            if !yes && !matches!(k, Cc::Hs | Cc::Ge) || !some || v == c.test {
                continue;
            }
            if let Some((with, n)) = along(f, &inside, at, c.var) {
                // Checks that lie inside arrays compare without signs. The program's own conditions may well not hold.
                let array = matches!(k, Cc::Lo | Cc::Hs);
                all.push((v, yes, with, len, n, array && (d.dominates(b, c.end) || with.is_none() && n == 0)));
            }
        }
    }
    let mut out: Vec<Span> = vec![];
    for &(_, _, with, len, n, _) in all.iter().filter(|x| x.5) {
        match out.iter_mut().find(|s| s.with == with && s.len == len) {
            Some(s) => (s.low, s.high) = (s.low.min(n), s.high.max(n)),
            None => out.push(Span { with, len, low: n, high: n, checks: vec![] }),
        }
    }
    out.retain(|s| !hopeless(f, c, s));
    for (v, yes, with, len, n, _) in all {
        if let Some(s) = out.iter_mut().find(|s| s.with == with && s.len == len && s.low <= n && n <= s.high) {
            s.checks.push((v, yes));
        }
    }
    out
}
/// Will some turn certainly use a position outside?
fn hopeless(f: &Func, c: &Counter, s: &Span) -> bool {
    let of = |x: Result<V, i64>| x.map_or_else(|n| (n, n), |v| range(f, v, &mut 24));
    let (first, last, len) = (of(Ok(c.first)), of(c.last), of(s.len));
    let last = (last.0.saturating_add(c.off), last.1.saturating_add(c.off));
    let (low, high) = if c.step > 0 { (first, last) } else { (last, first) };
    let with = match s.with {
        None => (0, 0),
        Some((w, minus)) => {
            let w = of(Ok(w));
            if minus { (-w.1, -w.0) } else { w }
        }
    };
    low.1 + s.low + with.1 < 0 || high.0 + s.high + with.0 >= len.1
}
/// If a value is the counter plus a constant, and plus or minus at most one value that stays the same: those two.
fn along(f: &Func, inside: &FxHashSet<V>, v: V, var: V) -> Option<(Option<(V, bool)>, i64)> {
    if v == var {
        return Some((None, 0));
    }
    if f.rep(v) != Rep::I32 || !inside.contains(&v) {
        return None;
    }
    let a = f.args(v);
    match *f.op(v) {
        Op::AK(Alu::Add, k) => along(f, inside, a[0], var).map(|(w, n)| (w, n + k)),
        Op::A(k @ (Alu::Add | Alu::Sub)) => {
            let (x, w) = if inside.contains(&a[0]) || k == Alu::Sub { (a[0], a[1]) } else { (a[1], a[0]) };
            match along(f, inside, x, var)? {
                (None, n) if !inside.contains(&w) => Some((Some((w, k == Alu::Sub)), n)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn apart(f: &mut Func, h: B, p: B, blocks: &[B], c: &Counter, spans: &[Span]) {
    let k = f.b(h).preds.iter().position(|&q| q == p).unwrap();
    let made = copy(f, blocks);
    // All of this in 64 bits, where nothing can get too big.
    let wide = |f: &mut Func, v: Result<V, i64>, how: Conv| match v {
        Ok(v) => f.push(p, Op::Conv(how), &[v], Rep::I64, 0),
        Err(n) => f.push(p, Op::I(n), &[], Rep::I64, 0),
    };
    let plus = |f: &mut Func, v: V, n: i64| if n == 0 { v } else { f.push(p, Op::AK(Alu::Add, n), &[v], Rep::I64, 0) };
    let first = wide(f, Ok(c.first), Conv::Sext);
    let last = wide(f, c.last, Conv::Sext);
    let mut last = plus(f, last, c.off);
    let step = c.step.abs();
    if step > 1 && step & (step - 1) == 0 {
        // Where it gets to in whole steps.
        let way = f.push(p, Op::A(Alu::Sub), &[last, first], Rep::I64, 0);
        let way = if c.step > 0 {
            f.push(p, Op::AK(Alu::And, -step), &[way], Rep::I64, 0)
        } else {
            let up = plus(f, way, step - 1);
            f.push(p, Op::AK(Alu::And, -step), &[up], Rep::I64, 0)
        };
        last = f.push(p, Op::A(Alu::Add), &[first, way], Rep::I64, 0);
    }
    let (low, high) = if c.step > 0 { (first, last) } else { (last, first) };
    let mut all = f.push(p, Op::Cmp(Cc::Le, Rep::I64), &[low, high], Rep::Bool, 0);
    let also = |f: &mut Func, all: &mut V, x: V| *all = f.push(p, Op::A(Alu::And), &[*all, x], Rep::Bool, 0);
    // A step past the last turn must not lead back to the other end of the numbers, where the loop would go on.
    if c.step.abs() != 1 || c.off == 0 {
        let next = plus(f, last, c.step);
        let op = if c.step > 0 { Op::CmpK(Cc::Le, Rep::I64, i32::MAX as i64) } else { Op::CmpK(Cc::Ge, Rep::I64, i32::MIN as i64) };
        let x = f.push(p, op, &[next], Rep::Bool, 0);
        also(f, &mut all, x);
    }
    for s in spans {
        let with = |f: &mut Func, v: V| match s.with {
            None => v,
            Some((w, minus)) => {
                let w = wide(f, Ok(w), Conv::Sext);
                f.push(p, Op::A(if minus { Alu::Sub } else { Alu::Add }), &[v, w], Rep::I64, 0)
            }
        };
        let (x, y) = (plus(f, low, s.low), plus(f, high, s.high));
        let (x, y) = (with(f, x), with(f, y));
        let len = wide(f, s.len, Conv::Zext);
        let x = f.push(p, Op::CmpK(Cc::Ge, Rep::I64, 0), &[x], Rep::Bool, 0);
        also(f, &mut all, x);
        let y = f.push(p, Op::Cmp(Cc::Lt, Rep::I64), &[y, len], Rep::Bool, 0);
        also(f, &mut all, y);
    }
    let n = made.blocks[&h];
    f.bm(p).term = Term::Br(all, h, n);
    f.bm(n).preds.push(p);
    for v in f.b(h).insts.clone() {
        if f.op(v) != &Op::Phi {
            break;
        }
        let x = f.args(v)[k];
        f.insts[made.vals[&v] as usize].a.push(x);
    }
    mend(f, made.repairs(f), |b| made.has(b));
    made.blocks.values().for_each(|&b| f.bm(b).cold = true);
    for &(v, yes) in spans.iter().flat_map(|s| &s.checks) {
        (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::I(yes as i64), smallvec![]);
    }
    f.cleanup();
    f.trivial_phis();
}
