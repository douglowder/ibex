//! Keeps running totals of whole numbers in 64-bit integers.
//!
//! In `total += x` the total is a double, because its type says nothing about how large it gets, and every addition of
//! doubles waits a few cycles for the one before. Doubles and integers agree up to 2^53. When the number of turns and
//! the size of what is added keep a total below that, an integer can hold it. A small loop that only finds out when it
//! starts gets a second version for when it might not.
//!
//! The same goes for variables that are whole numbers but don't fit in 32 bits, as in code that takes 2^31 and more for
//! words of 32 bits. If a loop mostly looks at their lower halves, integers save it converting them back and forth.
//!
//! @ref LLP 0038#72-rules-for-the-optimizer — the same result to the last bit

use super::copy::{copy, mend};
use super::fold::{self, R};
use super::loops::before;
use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::smallvec;

/// Doubles hold every whole number up to here.
const EXACT: i64 = 1 << 53;

pub fn run(f: &mut Func) -> bool {
    let mut room = f.room();
    let mut done: FxHashSet<B> = Default::default();
    let mut any = false;
    'again: loop {
        let d = Dom::new(f);
        let l = Loops::new(f, &d);
        // From the outside in: a whole nest that is sure to stay small needs no test and no second version.
        for i in 0..l.header.len() {
            let h = l.header[i];
            if f.b(h).cold || !done.insert(h) {
                continue;
            }
            let Some(web) = Web::of(f, &l, i) else { continue };
            let count = Count::of(f, &d, &l, i);
            // Certain only if every total is known to start with a whole number.
            let least = web.starts.iter().map(|s| s.1).try_fold(web.set, |a, n| Some(a.max(n?)));
            let most = |turns: u64| Some(least? as u128 + web.grows as u128 * turns as u128);
            if (if web.grows == 0 { most(0) } else { count.most.and_then(most) }).is_some_and(|n| n <= web.cap as u128) {
                convert(f, &web.all, &Default::default());
                any = true;
                continue 'again;
            }
            let size: usize = l.blocks[i].iter().map(|&b| f.b(b).insts.len()).sum();
            let calls = l.blocks[i].iter().flat_map(|&b| &f.b(b).insts).any(|&v| f.op(v).calls() && f.op(v) != &Op::Poll);
            if calls || size > 60 || size > room || count.most.is_some_and(|n| n < 4) {
                continue;
            }
            let turns = (web.cap / 2) as u64 / web.grows.max(1);
            if let Some(slow) = split(f, &l, i, &web, &count, turns) {
                room -= size;
                done.insert(slow);
                any = true;
                continue 'again;
            }
        }
        return any;
    }
}

/// The size of a whole number that a double holds, if that's certain. -0 isn't one, because no integer is -0.
fn whole(f: &Func, v: V) -> Option<i64> {
    let size = |r: R| r.0.unsigned_abs().max(r.1.unsigned_abs()).min(i64::MAX as u64) as i64;
    let n = match f.op(v) {
        Op::Num(x) => {
            let x = x.get();
            if x.fract() != 0.0 || x == 0.0 && x.is_sign_negative() || x.abs() > EXACT as f64 {
                return None;
            }
            x.abs() as i64
        }
        Op::Conv(Conv::I2F | Conv::L2F) => size(range(f, f.args(v)[0], &mut 60)),
        _ if f.rep(v) == Rep::F64 => size(*f.range.get(&v)?),
        _ => return None,
    };
    (n <= EXACT).then_some(n)
}
/// What's known about a value from how it's made. `room` limits how far this looks.
pub fn range(f: &Func, v: V, room: &mut u32) -> R {
    if *room == 0 {
        return f.range.get(&v).copied().unwrap_or(fold::full(f.rep(v)));
    }
    *room -= 1;
    let from = if fold::passes_range(f.op(v)) { f.args(v) } else { &[] };
    let of: Vec<R> = from.iter().map(|&x| range(f, x, room)).collect();
    fold::op_range(f, v, &of)
}

/// Whatever goes around a loop came in as something that isn't a phi. Types round what they know about it up to one of
/// a few numbers, so that they are found in few steps.
pub fn ranges(f: &mut Func) {
    for b in f.rpo() {
        for v in f.b(b).insts.clone() {
            if f.op(v) != &Op::Phi || !matches!(f.rep(v), Rep::I32 | Rep::I64) {
                continue;
            }
            let (mut web, mut i, mut r) = (vec![v], 0, (i64::MAX, i64::MIN));
            while i < web.len() && web.len() <= 32 {
                for &x in f.args(web[i]) {
                    if f.op(x) != &Op::Phi {
                        let q = range(f, x, &mut 24);
                        r = (r.0.min(q.0), r.1.max(q.1));
                    } else if !web.contains(&x) {
                        web.push(x);
                    }
                }
                i += 1;
            }
            let old = f.range.get(&v).copied().unwrap_or(fold::full(f.rep(v)));
            let new = (r.0.max(old.0), r.1.min(old.1));
            if i == web.len() && new != old && new.0 <= new.1 {
                f.range.insert(v, new);
            }
        }
    }
}

/// The totals of a loop: values that come from nothing but each other and whole numbers.
struct Web {
    all: FxHashSet<V>,
    /// What each starts with, and how large that can be if it's certainly whole.
    starts: Vec<(V, Option<i64>)>,
    /// How far they move on each turn at most, and the largest number they are set to.
    grows: u64,
    set: i64,
    /// How large they can be if what is worked out from them on the way is to stay exact as well.
    cap: i64,
}
impl Web {
    fn of(f: &Func, l: &Loops, i: usize) -> Option<Web> {
        let h = l.header[i];
        let mut home: FxHashMap<V, B> = Default::default();
        let mut uses: FxHashMap<V, Vec<V>> = Default::default();
        for &b in &l.blocks[i] {
            for &v in &f.b(b).insts {
                home.insert(v, b);
                f.args(v).iter().for_each(|&x| uses.entry(x).or_default().push(v));
            }
        }
        let adds = |v: V| matches!(f.op(v), Op::FA(Fpu::Add | Fpu::Sub));
        let could = |v: V| f.rep(v) == Rep::F64 && (matches!(f.op(v), Op::Phi | Op::Sel) || adds(v));
        // Whatever the values at the top go into, less what turns out to need something else.
        let mut all: FxHashSet<V> = Default::default();
        let mut work: Vec<V> = f.b(h).insts.iter().copied().filter(|&v| f.op(v) == &Op::Phi && could(v)).collect();
        while let Some(v) = work.pop() {
            if all.insert(v) {
                work.extend(uses.get(&v).into_iter().flatten().copied().filter(|&u| could(u)));
            }
        }
        // Those that lead back to a variable. A sum that doesn't is new on every turn.
        let mut stay: FxHashSet<V> = Default::default();
        let mut work: Vec<V> = all.iter().copied().filter(|&v| f.op(v) == &Op::Phi).collect();
        while let Some(v) = work.pop() {
            if stay.insert(v) {
                work.extend(f.args(v).iter().copied().filter(|x| all.contains(x)));
            }
        }
        let fits = |all: &FxHashSet<V>, v: V| {
            let (a, ok) = (f.args(v), |x: V| all.contains(&x) || whole(f, x).is_some());
            match f.op(v) {
                Op::Phi if home[&v] == h => a.iter().zip(&f.b(h).preds).all(|(&x, &p)| !l.contains(i, p) || ok(x)),
                Op::Phi => a.iter().all(|&x| ok(x)),
                Op::Sel => ok(a[1]) && ok(a[2]),
                Op::FA(_) if !stay.contains(&v) => a.iter().any(|x| all.contains(x)) && a.iter().all(|&x| ok(x)),
                Op::FA(Fpu::Sub) => all.contains(&a[0]) && !all.contains(&a[1]) && ok(a[1]),
                _ => all.contains(&a[0]) != all.contains(&a[1]) && ok(a[0]) && ok(a[1]),
            }
        };
        while let Some(v) = all.iter().copied().find(|&v| !fits(&all, v)) {
            all.remove(&v);
        }
        // A conversion back on every turn would cost what this saves.
        let halves = |u: &&V| matches!(f.op(**u), Op::Conv(Conv::JsI32));
        let (low, others): (Vec<&V>, Vec<&V>) = all.iter().flat_map(|v| uses.get(v).into_iter().flatten()).filter(|u| !all.contains(u)).partition(halves);
        let made = |v: &V| !matches!(f.op(*v), Op::Num(_) | Op::Conv(_)) && home.contains_key(v);
        let sums = all.iter().filter(|&&v| adds(v)).count();
        let news = all.iter().flat_map(|&v| f.args(v)).filter(|x| f.rep(**x) == Rep::F64 && !all.contains(x) && made(x)).count();
        if sums + low.len() == 0 || others.len() + news > sums + low.len() {
            return None;
        }
        let mut cap = EXACT;
        let mut sizes: FxHashMap<V, (i64, i64)> = Default::default();
        for &v in all.iter().filter(|v| !stay.contains(v)) {
            let (n, k) = size_of(f, &all, &stay, &mut sizes, v)?;
            cap = cap.min((EXACT - k) / n.max(1));
        }
        if cap < 1 << 40 {
            return None;
        }
        let mut w = Web { all, starts: vec![], grows: 0, set: 0, cap };
        for &v in &w.all {
            let (b, a) = (home[&v], f.args(v));
            for (k, &x) in a.iter().enumerate() {
                match f.op(v) {
                    _ if w.all.contains(&x) || !stay.contains(&v) || f.op(v) == &Op::Sel && k == 0 => {}
                    Op::FA(_) => {
                        // Inside another loop, it adds this again and again.
                        let mut n = whole(f, x)? as u64;
                        let mut at = l.of[b as usize];
                        while let Some(j) = at.filter(|&j| j != i) {
                            n = n.saturating_mul(counted(f, l, j)?);
                            at = l.parent[j];
                        }
                        w.grows = w.grows.saturating_add(n);
                    }
                    Op::Phi if b == h && !l.contains(i, f.b(h).preds[k]) => w.starts.push((x, whole(f, x))),
                    _ => w.set = w.set.max(whole(f, x)?),
                }
            }
        }
        (!w.starts.is_empty()).then_some(w)
    }
}

/// How large something is that doesn't lead back to a variable: so many times the largest variable, and so much more.
fn size_of(f: &Func, all: &FxHashSet<V>, stay: &FxHashSet<V>, known: &mut FxHashMap<V, (i64, i64)>, v: V) -> Option<(i64, i64)> {
    if !all.contains(&v) {
        return Some((0, whole(f, v)?));
    }
    if stay.contains(&v) {
        return Some((1, 0));
    }
    if let Some(&s) = known.get(&v) {
        return Some(s);
    }
    let a = f.args(v);
    let (x, y) = if f.op(v) == &Op::Sel { (a[1], a[2]) } else { (a[0], a[1]) };
    let (x, y) = (size_of(f, all, stay, known, x)?, size_of(f, all, stay, known, y)?);
    let s = if f.op(v) == &Op::Sel { (x.0.max(y.0), x.1.max(y.1)) } else { (x.0 + y.0, x.1.saturating_add(y.1)) };
    if s.0 > 64 || s.1 > EXACT / 2 {
        return None;
    }
    known.insert(v, s);
    Some(s)
}

/// How often a loop runs at most once it's entered, by a variable that only ever goes up, or only down.
fn counted(f: &Func, l: &Loops, i: usize) -> Option<u64> {
    let h = l.header[i];
    f.b(h).insts.iter().filter_map(|&v| {
        let k = step(f, l, i, v)?;
        let r = *f.range.get(&v)?;
        // It never wraps around.
        let past = if k > 0 { r.1.checked_add(k)? <= i32::MAX as i64 } else { r.0.checked_add(k)? >= i32::MIN as i64 };
        past.then(|| (r.1 - r.0) as u64 / k.unsigned_abs() + 1)
    }).min()
}
/// By how much a 32-bit variable at the top of a loop changes on each turn, if that's always the same.
fn step(f: &Func, l: &Loops, i: usize, v: V) -> Option<i64> {
    if f.op(v) != &Op::Phi || f.rep(v) != Rep::I32 {
        return None;
    }
    let mut out = None;
    for (&x, &p) in f.args(v).iter().zip(&f.b(l.header[i]).preds) {
        if l.contains(i, p) {
            let k = if let Op::AK(Alu::Add, k) = *f.op(x) { if f.args(x)[0] == v { k } else { 0 } } else { 0 };
            if k == 0 || out.is_some_and(|o| o != k) {
                return None;
            }
            out = Some(k);
        }
    }
    out
}
struct Count {
    /// The number of turns, at most.
    most: Option<u64>,
    /// Values from before the loop whose difference is at least the number of turns, less one or two.
    span: Option<(V, Result<V, i64>, bool)>,
}
impl Count {
    fn of(f: &Func, d: &Dom, l: &Loops, i: usize) -> Count {
        let h = l.header[i];
        let mut c = Count { most: counted(f, l, i), span: None };
        let ends: Vec<B> = f.b(h).preds.iter().copied().filter(|&p| l.contains(i, p)).collect();
        for &b in &l.blocks[i] {
            // A test on every turn that leaves the loop when the variable gets to where it's going.
            let Term::Br(t, x, y) = f.b(b).term else { continue };
            if l.of[b as usize] != Some(i) || l.contains(i, x) == l.contains(i, y) || !ends.iter().all(|&e| d.dominates(b, e)) {
                continue;
            }
            let outside = |v: V| !l.blocks[i].iter().any(|&b| f.b(b).insts.contains(&v));
            let (cc, j, end) = match (f.op(t), f.args(t)) {
                (&Op::CmpK(cc, Rep::I32, k), &[j]) => (cc, j, Err(k)),
                (&Op::Cmp(cc, Rep::I32), &[j, n]) if outside(n) => (cc, j, Ok(n)),
                (&Op::Cmp(cc, Rep::I32), &[n, j]) if outside(n) => (cc.swap(), j, Ok(n)),
                _ => continue,
            };
            let stays = if l.contains(i, x) { cc } else { cc.negate(false) };
            // Either the variable itself or what it'll be next.
            let v = if f.op(j) == &Op::Phi { j } else { f.args(j).first().copied().unwrap_or(j) };
            if !f.b(h).insts.contains(&v) {
                continue;
            }
            let Some(k) = step(f, l, i, v) else { continue };
            let next = f.op(j) == &Op::AK(Alu::Add, k);
            if !(j == v || next) || !(k > 0 && matches!(stays, Cc::Lt | Cc::Le) || k < 0 && matches!(stays, Cc::Gt | Cc::Ge)) {
                continue;
            }
            let starts: Vec<V> = f.args(v).iter().zip(&f.b(h).preds).filter(|x| !l.contains(i, *x.1)).map(|x| *x.0).collect();
            let [start] = starts[..] else { continue };
            // It must not wrap around, on the way or on the first turn, which may come before the first test.
            let (from, to) = (range(f, start, &mut 40), match end { Ok(n) => range(f, n, &mut 40), Err(n) => (n, n) });
            let safe = if k > 0 { to.1.max(from.1) + k <= i32::MAX as i64 } else { to.0.min(from.0) + k >= i32::MIN as i64 };
            if !safe {
                continue;
            }
            let most = if k > 0 { to.1 - from.0 } else { from.1 - to.0 };
            let most = most.max(0) as u64 + 2;
            c.most = Some(c.most.map_or(most, |m| m.min(most)));
            c.span = Some((start, end, k > 0));
        }
        c
    }
}

/// Gives a loop a second version that runs unless its totals are sure to stay small. Gives the top of that.
fn split(f: &mut Func, l: &Loops, i: usize, web: &Web, count: &Count, turns: u64) -> Option<B> {
    let known = count.most.is_some_and(|n| n <= turns);
    let half = web.cap / 2;
    if !known && (count.span.is_none() || turns < 16) || web.set > half {
        return None;
    }
    let (h, blocks) = (l.header[i], l.blocks[i].clone());
    let p = before(f, l, i)?;
    let k = f.b(h).preds.iter().position(|&q| q == p).unwrap();
    let mut tests: Vec<V> = vec![];
    // Each total starts with a small whole number. Comparing bits tells 0 from -0.
    let mut ints: FxHashMap<V, V> = Default::default();
    for v in f.b(h).insts.clone().into_iter().filter(|v| web.all.contains(v) && f.op(*v) == &Op::Phi).collect::<Vec<V>>() {
        let x = f.args(v)[k];
        if ints.contains_key(&x) || whole(f, x).is_some_and(|n| n <= half) {
            continue;
        }
        let n = f.push(p, Op::Conv(Conv::F2L), &[x], Rep::I64, 0);
        let y = f.push(p, Op::Conv(Conv::L2F), &[n], Rep::F64, 0);
        let (a, b) = (f.push(p, Op::Conv(Conv::F2Bits), &[x], Rep::I64, 0), f.push(p, Op::Conv(Conv::F2Bits), &[y], Rep::I64, 0));
        tests.push(f.push(p, Op::Cmp(Cc::Eq, Rep::I64), &[a, b], Rep::Bool, 0));
        let m = f.push(p, Op::AK(Alu::Add, half), &[n], Rep::I64, 0);
        tests.push(f.push(p, Op::CmpK(Cc::Ls, Rep::I64, 2 * half), &[m], Rep::Bool, 0));
        ints.insert(x, n);
    }
    if let (false, Some((start, end, up))) = (known, count.span) {
        let a = f.push(p, Op::Conv(Conv::Sext), &[start], Rep::I64, 0);
        let b = match end {
            Ok(n) => f.push(p, Op::Conv(Conv::Sext), &[n], Rep::I64, 0),
            Err(n) => f.push(p, Op::I(n), &[], Rep::I64, 0),
        };
        let n = f.push(p, Op::A(Alu::Sub), &if up { [b, a] } else { [a, b] }, Rep::I64, 0);
        tests.push(f.push(p, Op::CmpK(Cc::Le, Rep::I64, turns as i64 - 2), &[n], Rep::Bool, 0));
    }
    let ok = tests.into_iter().reduce(|x, y| f.push(p, Op::A(Alu::And), &[x, y], Rep::Bool, 0))?;
    let made = copy(f, &blocks);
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
    blocks.iter().for_each(|b| f.bm(made.blocks[b]).cold = true);
    convert(f, &web.all, &ints);
    Some(slow)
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
/// Makes these values integers. `ints` has the ones that totals start with and that had to be tested.
fn convert(f: &mut Func, web: &FxHashSet<V>, ints: &FxHashMap<V, V>) {
    let mut new: FxHashMap<V, V> = Default::default();
    for &v in web {
        let (op, a, pos) = (f.op(v).clone(), f.insts[v as usize].a.clone(), f.insts[v as usize].pos);
        let op = match op {
            Op::FA(Fpu::Add) => Op::A(Alu::Add),
            Op::FA(_) => Op::A(Alu::Sub),
            op => op,
        };
        let n = f.inst(op, a, Rep::I64, pos);
        let r = f.range.get(&v).copied().unwrap_or((-EXACT, EXACT));
        f.range.insert(n, r);
        new.insert(v, n);
    }
    // A number that isn't one of the totals, as an integer.
    let int = |f: &mut Func, x: V, out: &mut Vec<V>| -> V {
        if let Some(&n) = ints.get(&x) {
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
            let mine = new.get(&v).copied();
            let phi = f.op(v) == &Op::Phi;
            for k in (0..f.args(v).len()).filter(|_| !phi) {
                let x = f.args(v)[k];
                let y = match (mine, new.get(&x)) {
                    (Some(_), _) if f.op(v) == &Op::Sel && k == 0 => continue,
                    (Some(_), Some(&n)) => n,
                    (Some(_), None) => int(f, x, &mut out),
                    (None, Some(&n)) => back(f, n, &mut out),
                    (None, None) => continue,
                };
                f.insts[mine.unwrap_or(v) as usize].a[k] = y;
            }
            out.push(mine.unwrap_or(v));
        }
        let made: Vec<(V, V)> = f.b(b).term.uses().iter().filter_map(|&x| Some((x, back(f, *new.get(&x)?, &mut out)))).collect();
        f.bm(b).term.map_uses(|x| made.iter().find(|p| p.0 == x).map_or(x, |p| p.1));
        f.bm(b).insts = out;
    }
}
