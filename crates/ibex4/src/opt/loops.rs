//! Changes to the shape of loops: a block before each, a version of a loop for each answer to a question that doesn't
//! change while it runs, and no checks for interruption where none are needed.

use super::copy::{copy, mend};
use crate::ir::*;
use ibex4_abi::shape;

/// A loop without calls that counts toward an end it can't miss doesn't have to look for interruptions, others once per
/// turn, and what isn't in a loop not at all.
pub fn polls(f: &mut Func) {
    let polls = |f: &Func, b: B| f.b(b).insts.iter().any(|&v| f.op(v) == &Op::Poll);
    let order = f.rpo();
    let looped: Vec<B> = super::entries::rings(f, &order).concat();
    for &b in order.iter().rev() {
        let next = f.b(b).term.succs();
        if polls(f, b) && (!looped.contains(&b) || next.iter().all(|&s| s != b && polls(f, s))) {
            let insts = f.b(b).insts.iter().copied().filter(|&v| f.op(v) != &Op::Poll).collect();
            f.bm(b).insts = insts;
        }
    }
    let l = Loops::new(f, &Dom::new(f));
    for (i, blocks) in l.blocks.iter().enumerate() {
        let calls = blocks.iter().flat_map(|&b| &f.b(b).insts).any(|&v| f.op(v).calls() && !pure(f.op(v)));
        if calls || l.parent.contains(&Some(i)) {
            continue;
        }
        let h = l.header[i];
        let back: Vec<usize> = f.b(h).preds.iter().enumerate().filter(|p| l.contains(i, *p.1)).map(|p| p.0).collect();
        let counts = |v: V| {
            // The range below is that of the number itself, whichever register it's in.
            let bare = |mut x: V| {
                while let (Op::Copy | Op::Conv(Conv::Low | Conv::Zext | Conv::Sext), false) = (f.op(x), f.rep(x).float()) {
                    x = f.args(x)[0];
                }
                x
            };
            let steps = || back.iter().map(|&k| bare(f.args(v)[k])).map(|x| if let Op::AK(Alu::Add, k) = *f.op(x) { if bare(f.args(x)[0]) == v { k } else { 0 } } else { 0 });
            f.op(v) == &Op::Phi && f.range.get(&v).is_some_and(|r| r.1 as i128 - (r.0 as i128) < 1 << 30) && (steps().all(|k| k > 0) || steps().all(|k| k < 0))
        };
        if f.b(h).insts.iter().any(|&v| counts(v)) {
            for &b in blocks {
                let keep = |v: &V| f.op(*v) != &Op::Poll;
                let insts: Vec<V> = f.b(b).insts.iter().copied().filter(keep).collect();
                f.bm(b).insts = insts;
            }
        }
    }
}

/// The block that leads to a loop and nowhere else. There can't be one when a loop starts by catching something.
pub fn before(f: &mut Func, l: &Loops, i: usize) -> Option<B> {
    let h = l.header[i];
    if f.catches(h) {
        return None;
    }
    let out: Vec<usize> = f.b(h).preds.iter().enumerate().filter(|x| !l.contains(i, *x.1)).map(|x| x.0).collect();
    if let [k] = out[..] {
        let p = f.b(h).preds[k];
        if matches!(f.b(p).term, Term::Jmp(_)) {
            return Some(p);
        }
    }
    let n = f.block();
    let from: Vec<B> = out.iter().map(|&k| f.b(h).preds[k]).collect();
    for &p in &from {
        f.bm(p).term.map_succs(|s| if s == h { n } else { s });
    }
    for v in f.b(h).insts.clone() {
        if f.op(v) != &Op::Phi {
            break;
        }
        let a = f.insts[v as usize].a.clone();
        let mine: Args = out.iter().map(|&k| a[k]).collect();
        let x = if mine.iter().all(|&x| x == mine[0]) {
            mine[0]
        } else {
            let (rep, pos) = (f.rep(v), f.insts[v as usize].pos);
            let x = f.inst(Op::Phi, mine, rep, pos);
            f.bm(n).insts.push(x);
            x
        };
        f.insts[v as usize].a = a.iter().enumerate().filter(|x| !out.contains(&x.0)).map(|x| *x.1).chain([x]).collect();
    }
    let k = f.bm(h);
    k.preds = k.preds.iter().enumerate().filter(|x| !out.contains(&x.0)).map(|x| *x.1).chain([n]).collect();
    let (cold, handler) = (f.b(h).cold, f.b(h).handler);
    let m = f.bm(n);
    (m.term, m.preds, m.handler, m.cold) = (Term::Jmp(h), from.into_iter().collect(), handler, cold);
    Some(n)
}

/// Where a small loop keeps asking something whose answer can't change, asks once and has a loop for each answer.
/// `text` means only questions about how wide a string's characters are.
pub fn unswitch(f: &mut Func, text: bool) -> bool {
    let mut room = f.room();
    let mut any = false;
    'again: loop {
        let d = Dom::new(f);
        let l = Loops::new(f, &d);
        for i in 0..l.header.len() {
            let size: usize = l.blocks[i].iter().map(|&b| f.b(b).insts.len()).sum();
            if l.parent.contains(&Some(i)) || f.b(l.header[i]).cold || size > 120 || size > room {
                continue;
            }
            let asked = |v: V| !text || matches!(f.op(v), Op::CmpK(Cc::Eq, Rep::I32, k) if *k == shape::STR1 as i64);
            let fixed = |v: V| asked(v) && !l.blocks[i].iter().any(|&b| f.b(b).insts.contains(&v));
            let Some(c) = l.blocks[i].iter().filter(|&&b| !f.b(b).cold).find_map(|&b| match f.b(b).term {
                Term::Br(c, x, y) if x != y && fixed(c) && !f.op(c).constant() => Some(c),
                _ => None,
            }) else { continue };
            let (h, blocks) = (l.header[i], l.blocks[i].clone());
            let Some(p) = before(f, &l, i) else { continue };
            room -= size;
            let k = f.b(h).preds.iter().position(|&q| q == p).unwrap();
            let made = copy(f, &blocks);
            let n = made.blocks[&h];
            f.bm(p).term = Term::Br(c, h, n);
            f.bm(n).preds.push(p);
            for v in f.b(h).insts.clone() {
                if f.op(v) != &Op::Phi {
                    break;
                }
                let x = f.args(v)[k];
                f.insts[made.vals[&v] as usize].a.push(x);
            }
            mend(f, made.repairs(f), |b| made.has(b));
            // Each loop knows the answer now.
            for (b, yes) in blocks.iter().map(|&b| (b, true)).chain(blocks.iter().map(|b| (made.blocks[b], false))) {
                if let Term::Br(x, t, e) = f.b(b).term {
                    if x == c {
                        f.bm(b).term = Term::Jmp(if yes { t } else { e });
                    }
                }
            }
            f.cleanup();
            f.trivial_phis();
            any = true;
            continue 'again;
        }
        return any;
    }
}
