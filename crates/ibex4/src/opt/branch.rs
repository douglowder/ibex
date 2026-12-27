//! Fewer branches: blocks that only pass control on disappear, conditions tested one after the other become one, and
//! branches that only choose a value become a choice.

use super::copy::mend;
use super::fold::{END, asks_end, brought_back};
use super::sums::range;
use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::smallvec;

/// Joins what can be joined, so that other passes find each branch in the same block as what it depends on.
pub fn tidy(f: &mut Func) {
    while flatten(f) {}
    join(f);
}

/// Joins each block to the only one that leads to it.
pub fn join(f: &mut Func) {
    for b in f.rpo() {
        while let Term::Jmp(s) = f.b(b).term {
            let k = f.b(s);
            if s == b || s == 0 || k.preds.len() != 1 || k.handler != f.b(b).handler || k.cold != f.b(b).cold || k.insts.first().is_some_and(|&v| f.op(v) == &Op::Phi) {
                break;
            }
            let mut insts = std::mem::take(&mut f.bm(s).insts);
            f.bm(b).insts.append(&mut insts);
            let t = std::mem::replace(&mut f.bm(s).term, Term::Dead);
            for x in t.succs() {
                f.bm(x).preds.iter_mut().filter(|p| **p == s).for_each(|p| *p = b);
            }
            f.bm(b).term = t;
            f.bm(s).preds.clear();
        }
    }
}

fn phis(f: &Func, b: B) -> Vec<V> {
    f.b(b).insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi).collect()
}

/// Sends whatever leads to a block that does nothing but choose values straight to the block after it.
fn flatten(f: &mut Func) -> bool {
    let d = Dom::new(f);
    let n = uses(f);
    let mut any = false;
    for &e in &d.order {
        let Term::Jmp(s) = f.b(e).term else { continue };
        let mine = phis(f, e);
        let k = f.b(e);
        if e == 0 || s == e || k.insts.len() != mine.len() || k.cold && !f.b(s).cold || k.preds.is_empty() {
            continue;
        }
        // The top of a loop stays, and so does a block that keeps two edges between the same blocks apart.
        let bad = |&p: &B| d.pos[p as usize] >= d.pos[e as usize] || matches!(f.b(p).term, Term::Try(..)) || f.b(p).term.succs().contains(&s) || k.preds.iter().filter(|&&q| q == p).count() > 1;
        if k.preds.iter().any(bad) {
            continue;
        }
        let at = f.b(s).preds.iter().position(|&p| p == e).unwrap();
        let theirs = phis(f, s);
        // Its values may only be used by the choice that comes next.
        if mine.iter().any(|&v| n[v as usize] as usize != theirs.iter().filter(|&&w| f.args(w)[at] == v).count()) {
            continue;
        }
        let preds = k.preds.clone();
        for &w in &theirs {
            let x = f.insts[w as usize].a.remove(at);
            for i in 0..preds.len() {
                let y = if mine.contains(&x) { f.args(x)[i] } else { x };
                f.insts[w as usize].a.push(y);
            }
        }
        f.bm(s).preds.remove(at);
        f.bm(s).preds.extend(preds.iter().copied());
        for &p in &preds {
            f.bm(p).term.map_succs(|x| if x == e { s } else { x });
        }
        let k = f.bm(e);
        k.preds.clear();
        k.insts.clear();
        k.term = Term::Dead;
        any = true;
    }
    if any {
        f.cleanup();
        f.trivial_phis();
    }
    any
}

/// What it costs to do something whether or not it's needed. `None` if it can't be done early.
fn price(op: &Op) -> Option<u32> {
    Some(match op {
        op if op.constant() => 0,
        Op::PtrOf | Op::RefOf | Op::VmPtr(_) | Op::Copy | Op::Not => 0,
        Op::A(Alu::Div | Alu::Rem) | Op::AK(Alu::Div | Alu::Rem, _) => return None,
        Op::A(Alu::Mul) | Op::AK(Alu::Mul, _) | Op::Ld(..) => 2,
        Op::A(_) | Op::AK(..) | Op::Cmp(..) | Op::CmpK(..) | Op::Tag(_) | Op::Sel => 1,
        Op::Conv(Conv::JsI32) => return None,
        Op::Conv(_) => 1,
        Op::FA(Fpu::Div) | Op::F1(Fun::Sqrt) => return None,
        Op::FA(_) | Op::F1(_) | Op::Char | Op::Code => 2,
        _ => return None,
    })
}

/// Where two tests in a row share a way out, tests both at once.
pub fn fold(f: &mut Func) -> bool {
    let mut any = false;
    for p in f.rpo() {
        // What has been added to this block so far.
        let mut spent = 0;
        while let Term::Br(c, x, y) = f.b(p).term {
            let Some((b, new)) = [(x, y, true), (y, x, false)].into_iter().find_map(|(b, o, when)| {
                let k = f.b(b);
                let Term::Br(d, t, e) = k.term else { return None };
                if k.preds.len() != 1 || k.cold || k.handler != f.b(p).handler || b == p || t == e || x == y || (o != t && o != e) || o == b {
                    return None;
                }
                let cost: u32 = k.insts.iter().map(|&v| price(f.op(v))).sum::<Option<u32>>()?;
                if cost > 7 || spent + cost > 24 {
                    return None;
                }
                // Whatever the shared block is given must not depend on which test led there.
                let at = |q: B| f.b(o).preds.iter().position(|&r| r == q).unwrap();
                let (i, j) = (at(p), at(b));
                if phis(f, o).iter().any(|&v| f.args(v)[i] != f.args(v)[j]) {
                    return None;
                }
                Some((b, (d, t, e, o, when, cost)))
            }) else { break };
            let (d, t, e, o, when, cost) = new;
            spent += cost;
            let insts = std::mem::take(&mut f.bm(b).insts);
            f.early(p, insts);
            // The second test happens when the first gives `when`, and otherwise the shared way out is taken.
            let first = if when == (o == e) { c } else { f.push(p, Op::Not, &[c], Rep::Bool, 0) };
            let both = f.push(p, Op::A(if o == e { Alu::And } else { Alu::Or }), &[first, d], Rep::Bool, 0);
            let k = f.bm(b);
            k.term = Term::Dead;
            k.preds.clear();
            f.bm(p).term = Term::Br(both, t, e);
            // The edge from the first test goes, and the one from the second takes its place.
            let i = f.b(o).preds.iter().position(|&r| r == p).unwrap();
            f.bm(o).preds.remove(i);
            for v in phis(f, o) {
                f.insts[v as usize].a.remove(i);
            }
            for s in [t, e] {
                f.bm(s).preds.iter_mut().filter(|r| **r == b).for_each(|r| *r = p);
            }
            any = true;
        }
    }
    if any {
        f.cleanup();
        f.trivial_phis();
    }
    any
}

/// Text is mostly letters, and most characters that programs look for come before them. So where a character is
/// compared with one constant after another, a test comes first that skips them all if it's above the highest.
pub fn ladders(f: &mut Func) -> bool {
    // A test for one constant: what's tested, the constant, and where to go on if it's something else.
    let rung = |f: &Func, b: B| {
        let Term::Br(c, t, e) = f.b(b).term else { return None };
        match *f.op(c) {
            Op::CmpK(Cc::Eq, Rep::I32, k) if t != e => Some((f.args(c)[0], k, e, c)),
            Op::CmpK(Cc::Ne, Rep::I32, k) if t != e => Some((f.args(c)[0], k, t, c)),
            _ => None,
        }
    };
    fn text(f: &Func, x: V, depth: u32) -> bool {
        match f.op(x) {
            Op::LdX(Mt::U8 | Mt::U16, _) | Op::Ld(Mt::U8 | Mt::U16, ..) => true,
            Op::Phi if depth < 2 => f.args(x).iter().all(|&y| text(f, y, depth + 1)),
            _ => false,
        }
    }
    let (mut done, used) = (vec![false; f.blocks.len()], uses(f));
    let mut any = false;
    for b in f.rpo() {
        let Some((x, k, mut on, _)) = rung(f, b).filter(|r| !done[b as usize] && !f.b(b).cold && text(f, r.0, 0)) else { continue };
        let (mut last, mut high, mut n) = (b, k, 1);
        while let Some((y, k, next, c)) = rung(f, on) {
            // The new way skips these tests, so nothing else can ask how they went.
            if y != x || used[c as usize] != 1 || f.b(on).preds.len() != 1 || f.b(on).insts.iter().any(|&v| v != c) || f.b(on).handler != f.b(b).handler {
                break;
            }
            done[on as usize] = true;
            (last, high, n, on) = (on, high.max(k), n + 1, next);
        }
        if n < 2 || on == b {
            continue;
        }
        let first = f.block();
        let old = f.b(b).clone();
        let above = f.push(b, Op::CmpK(Cc::Hi, Rep::I32, high), &[x], Rep::Bool, 0);
        for s in old.term.succs() {
            f.bm(s).preds.iter_mut().filter(|p| **p == b).for_each(|p| *p = first);
        }
        let k = f.bm(first);
        (k.term, k.handler, k.preds) = (old.term, old.handler, [b].as_slice().into());
        f.bm(b).term = Term::Br(above, on, first);
        // The new way there brings what the last of the tests would have.
        let at = f.b(on).preds.iter().position(|&p| p == last).unwrap();
        f.bm(on).preds.push(b);
        for v in phis(f, on) {
            let x = f.args(v)[at];
            f.insts[v as usize].a.push(x);
        }
        any = true;
    }
    any
}

/// Gives each block that jumps to a short test a copy of the test, so that it can go straight on from there.
pub fn tails(f: &mut Func) -> bool {
    let mut any = false;
    let mut room = 200;
    for s in f.rpo() {
        let d = Dom::new(f);
        let k = f.b(s).clone();
        let n = k.insts.iter().filter(|&&v| f.op(v) != &Op::Phi && !f.op(v).constant()).count();
        let short = n <= 3 && k.insts.iter().all(|&v| f.op(v) == &Op::Phi || pure(f.op(v)) && !f.op(v).calls());
        if !d.reachable(s) || k.cold || k.preds.len() < 2 || !matches!(k.term, Term::Br(..)) || !short || n * k.preds.len() > room {
            continue;
        }
        // The top of a loop stays in one piece.
        if k.preds.iter().any(|&p| d.pos[p as usize] >= d.pos[s as usize]) {
            continue;
        }
        let from: Vec<B> = k.preds.iter().copied().filter(|&p| f.b(p).term == Term::Jmp(s) && !f.b(p).cold && f.b(p).handler == k.handler).collect();
        if from.is_empty() || from.len() < k.preds.len() && from.len() < 2 {
            continue;
        }
        room -= n * from.len();
        let mut fix: FxHashMap<V, Repair> = k.insts.iter().filter(|&&v| f.rep(v) != Rep::None).map(|&v| (v, Repair::new(f.rep(v)))).collect();
        for &p in &from {
            let at = f.b(s).preds.iter().position(|&q| q == p).unwrap();
            let mut map: FxHashMap<V, V> = Default::default();
            for &v in &k.insts {
                let w = if f.op(v) == &Op::Phi {
                    f.args(v)[at]
                } else {
                    let i = f.insts[v as usize].clone();
                    let w = f.inst(i.op, i.a.iter().map(|x| map.get(x).copied().unwrap_or(*x)).collect(), i.rep, i.pos);
                    if let Some(&r) = f.range.get(&v) {
                        f.range.insert(w, r);
                    }
                    f.bm(p).insts.push(w);
                    w
                };
                map.insert(v, w);
                if let Some(r) = fix.get_mut(&v) {
                    r.ends.insert(p, w);
                }
            }
            let mut t = k.term.clone();
            t.map_uses(|v| map.get(&v).copied().unwrap_or(v));
            for (i, to) in t.succs().into_iter().enumerate() {
                let nth = t.succs()[..i].iter().filter(|&&x| x == to).count();
                let e = f.b(to).preds.iter().enumerate().filter(|x| *x.1 == s).nth(nth).unwrap().0;
                f.bm(to).preds.push(p);
                for w in phis(f, to) {
                    let x = f.args(w)[e];
                    f.insts[w as usize].a.push(map.get(&x).copied().unwrap_or(x));
                }
            }
            f.bm(p).term = t;
            f.bm(s).preds.remove(at);
            for v in phis(f, s) {
                f.insts[v as usize].a.remove(at);
            }
        }
        if f.b(s).preds.is_empty() {
            // Nothing arrives there any more.
            for to in k.term.succs() {
                if let Some(e) = f.b(to).preds.iter().position(|&q| q == s) {
                    f.bm(to).preds.remove(e);
                    for w in phis(f, to) {
                        f.insts[w as usize].a.remove(e);
                    }
                }
            }
            let k = f.bm(s);
            k.insts.clear();
            k.term = Term::Dead;
        } else {
            for (&v, r) in fix.iter_mut() {
                r.ends.insert(s, v);
            }
        }
        mend(f, fix, |b| b == s || from.contains(&b));
        f.cleanup();
        f.trivial_phis();
        any = true;
    }
    any
}

/// For how many cycles a condition waits for one of these values, if it depends on any.
fn waits(f: &Func, c: V, on: &[V], room: &mut u32) -> Option<u32> {
    if on.contains(&c) {
        return Some(0);
    }
    let op = f.op(c);
    if op.constant() || op == &Op::Phi || *room == 0 {
        return None;
    }
    *room -= 1;
    let own = match op {
        Op::Ld(..) | Op::LdX(..) | Op::Conv(Conv::I2F | Conv::L2F | Conv::F2I | Conv::F2L) => 4,
        Op::Cmp(_, r) | Op::CmpK(_, r, _) if r.float() => 3,
        Op::FA(_) | Op::F1(_) | Op::A(Alu::Mul) | Op::AK(Alu::Mul, _) => 3,
        Op::PtrOf | Op::RefOf | Op::Copy => 0,
        _ => 1,
    };
    f.args(c).to_vec().into_iter().filter_map(|x| waits(f, x, on, room)).max().map(|n| n + own)
}
/// Is this a loop's search for something better, with what it has found so far? Then what it finds rarely replaces that,
/// so a jump is nearly always foreseen, where a choice would make every turn wait for the one before. Each choice is a
/// phi with its values on either side; `next` holds the phis that use a value. If the loop follows links, every turn waits
/// for the one before as it is.
fn search(f: &Func, c: V, choices: &[(V, V, V)], next: &FxHashMap<V, Vec<V>>) -> bool {
    let mut on: Vec<V> = choices.iter().map(|x| x.0).collect();
    let mut i = 0;
    while i < on.len() && on.len() < 12 {
        for &w in next.get(&on[i]).into_iter().flatten() {
            if !on.contains(&w) {
                on.push(w);
            }
        }
        i += 1;
    }
    let same = |side: fn(&(V, V, V)) -> V| choices.iter().all(|x| on.contains(&side(x)));
    (same(|x| x.1) || same(|x| x.2)) && waits(f, c, &on, &mut 40).is_some_and(|n| n >= 3) && !linked(f, c, &on)
}
/// Does a condition depend, apart from these values, on where a loop has got to by reading that from memory?
fn linked(f: &Func, c: V, on: &[V]) -> bool {
    let (mut seen, mut work, mut at): (FxHashSet<V>, Vec<V>, Vec<V>) = (on.iter().copied().collect(), vec![c], vec![]);
    while let Some(v) = work.pop().filter(|_| seen.len() < 80) {
        if seen.insert(v) {
            if f.op(v) == &Op::Phi { at.push(v) } else { work.extend(f.args(v)) }
        }
    }
    // Is what the variable gets next read from a place that depends on what it was?
    at.into_iter().any(|p| {
        let (mut seen, mut work): (FxHashSet<(V, bool)>, Vec<(V, bool)>) = (Default::default(), f.args(p).iter().map(|&x| (x, false)).collect());
        while let Some((v, read)) = work.pop().filter(|_| seen.len() < 80) {
            if v == p && read {
                return true;
            }
            if v != p && seen.insert((v, read)) {
                let read = read || matches!(f.op(v), Op::Ld(..) | Op::LdX(..));
                work.extend(f.args(v).iter().map(|&x| (x, read)));
            }
        }
        false
    })
}

/// Turns branches that only choose between values that are cheap to have both of into choices. A test with a rare way
/// around it, as one of a character that may be any text, can `wait`: without that way it may join with the next test.
pub fn select(f: &mut Func, wait: bool) -> bool {
    let mut any = false;
    let mut next: FxHashMap<V, Vec<V>> = Default::default();
    for b in f.rpo() {
        for v in phis(f, b) {
            f.args(v).iter().for_each(|&x| next.entry(x).or_default().push(v));
        }
    }
    for b in f.rpo().into_iter().rev() {
        let Term::Br(c, t, e) = f.b(b).term else { continue };
        if t == e || wait && f.op(c) == &Op::Phi && f.b(b).insts.contains(&c) && f.b(b).preds.iter().any(|&p| f.b(p).cold) {
            continue;
        }
        let arm = |f: &Func, x: B| -> Option<B> {
            let k = f.b(x);
            match k.term {
                Term::Jmp(m) if k.preds.len() == 1 && !k.cold && k.handler == f.b(b).handler && m != x => {
                    // What is almost never true becomes a jump in the end, see `rare`.
                    let free = |v: V| asks_end(f.op(v)) || brought_back(f, v).is_some();
                    let cost = k.insts.iter().filter(|&&v| !free(v)).map(|&v| if cheap(f.op(v)) { price(f.op(v)) } else { None }).sum::<Option<u32>>()?;
                    (cost <= 2).then_some(m)
                }
                _ => None,
            }
        };
        let m = match (arm(f, t), arm(f, e)) {
            (Some(x), Some(y)) if x == y => x,
            (Some(x), _) if x == e => x,
            (_, Some(y)) if y == t => y,
            _ => continue,
        };
        if f.b(m).cold || m == b {
            continue;
        }
        let side = |f: &Func, x: B| f.b(m).preds.iter().position(|&p| p == if x == m { b } else { x }).unwrap();
        let (i, j) = (side(f, t), side(f, e));
        let choices: Vec<V> = phis(f, m).into_iter().filter(|&v| f.args(v)[i] != f.args(v)[j]).collect();
        if choices.len() > 2 || choices.iter().any(|&v| f.rep(v) == Rep::Vec) {
            continue;
        }
        if search(f, c, &choices.iter().map(|&v| (v, f.args(v)[i], f.args(v)[j])).collect::<Vec<_>>(), &next) {
            continue;
        }
        // Of two values the chosen one is as it was known to be.
        let known = |f: &Func, v: V| range(f, v, &mut 24);
        let ranges: Vec<_> = choices.iter().map(|&v| (known(f, f.args(v)[i]), known(f, f.args(v)[j]))).collect();
        for x in [t, e] {
            if x != m {
                let k = std::mem::take(&mut f.bm(x).insts);
                f.early(b, k);
            }
        }
        let mut made: FxHashMap<(V, V), V> = Default::default();
        for v in phis(f, m) {
            let (x, y) = (f.args(v)[i], f.args(v)[j]);
            let s = if x == y {
                x
            } else {
                *made.entry((x, y)).or_insert_with(|| {
                    let (rep, pos) = (f.rep(v), f.insts[v as usize].pos);
                    let s = f.push(b, Op::Sel, &[c, x, y], rep, pos);
                    if let Some(n) = choices.iter().position(|&w| w == v).filter(|_| matches!(rep, Rep::I32 | Rep::I64 | Rep::Ref)) {
                        let (p, q) = ranges[n];
                        f.range.insert(s, (p.0.min(q.0), p.1.max(q.1)));
                    }
                    s
                })
            };
            f.insts[v as usize].a[i] = s;
            f.insts[v as usize].a.remove(j);
        }
        f.bm(m).preds[i] = b;
        f.bm(m).preds.remove(j);
        f.bm(b).term = Term::Jmp(m);
        for x in [t, e] {
            if x != m {
                let k = f.bm(x);
                k.term = Term::Dead;
                k.preds = smallvec![];
            }
        }
        any = true;
    }
    if any {
        f.cleanup();
        f.trivial_phis();
        join(f);
    }
    any
}
/// Makes a jump of the test whether a whole number has gone past the last one that doubles hold. No counter gets there
/// in practice, and the next turn of a loop doesn't have to wait for a jump that is never taken.
pub fn rare(f: &mut Func) {
    for mut b in f.rpo() {
        let mut i = 0;
        while let Some(&v) = f.b(b).insts.get(i) {
            i += 1;
            let Some((mut c, n, x)) = brought_back(f, v) else { continue };
            let next = f.cut(b, i - 1);
            // If the number is never negative, a single bit says it.
            if f.int(n) == Some(END) && range(f, x, &mut 8).0 >= 0 {
                let bit = f.push(b, Op::AK(Alu::And, END), &[x], Rep::I64, 0);
                c = f.push(b, Op::CmpK(Cc::Ne, Rep::I64, 0), &[bit], Rep::Bool, 0);
            }
            let past = f.block();
            let handler = f.b(b).handler;
            let k = f.bm(past);
            (k.cold, k.handler, k.term, k.preds) = (true, handler, Term::Jmp(next), smallvec![b]);
            f.bm(b).term = Term::Br(c, past, next);
            f.bm(next).preds = smallvec![b, past];
            f.insts[v as usize].op = Op::Phi;
            f.insts[v as usize].a = smallvec![x, n];
            (b, i) = (next, 1);
        }
    }
}
fn cheap(op: &Op) -> bool {
    match op {
        Op::A(k) | Op::AK(k, _) | Op::AShl(k, _) => !matches!(k, Alu::Div | Alu::Rem | Alu::Mul),
        Op::Conv(c) => matches!(c, Conv::Sext | Conv::Zext | Conv::Low),
        Op::Cmp(_, r) | Op::CmpK(_, r, _) => !r.float(),
        op => op.constant() || matches!(op, Op::Copy | Op::Not | Op::PtrOf | Op::RefOf | Op::Tag(_) | Op::Sel),
    }
}
