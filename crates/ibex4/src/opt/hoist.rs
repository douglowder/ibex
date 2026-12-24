//! Moves work that gives the same result on every turn of a loop to just before the loop.

use super::effect::{Effect, Facts};
use super::loops::before;
use crate::ir::*;
use crate::rtsig::Rt;

pub fn run(f: &mut Func, facts: &Facts) {
    let n = Loops::new(f, &Dom::new(f)).header.len();
    // From the inside out, so that what leaves an inner loop can go on to leave the next.
    for i in (0..n).rev() {
        let d = Dom::new(f);
        let l = Loops::new(f, &d);
        let Some(p) = before(f, &l, i) else { continue };
        let d = Dom::new(f);
        let l = Loops::new(f, &d);
        hoist(f, facts, &d, &l, i, p);
    }
}

fn hoist(f: &mut Func, facts: &Facts, d: &Dom, l: &Loops, i: usize, to: B) {
    let blocks = &l.blocks[i];
    let mut e = Effect::default();
    let mut inside = vec![false; f.insts.len()];
    for &b in blocks {
        for &v in &f.b(b).insts {
            e.add(&facts.of(f, v));
            inside[v as usize] = true;
        }
    }
    // Blocks that run on every visit to the loop: every way on or out passes through them.
    let ends: Vec<B> = blocks.iter().copied().filter(|&b| f.b(b).term.succs().iter().any(|&s| s == l.header[i] || !l.contains(i, s))).collect();
    for &b in blocks {
        if f.b(b).cold && !f.b(l.header[i]).cold {
            continue;
        }
        let always = ends.iter().all(|&x| d.dominates(b, x));
        for v in f.b(b).insts.clone() {
            let ok = match *f.op(v) {
                Op::Phi | Op::Param(_) | Op::Caught | Op::SlotLoad(_) => false,
                ref op if op.constant() => false,
                Op::Ld(_, _, a) | Op::LdX(_, a) => (always || !f.wild(v)) && !e.changes(a),
                // Writing out a rope early is harmless.
                Op::CallRt(Rt::flat) => true,
                Op::Join | Op::Short(_) => always,
                Op::CallRt(r) => always && pure(f.op(v)) && (r.has('p') || !e.changes(Alias::Keys)),
                ref op => pure(op),
            };
            if ok && f.args(v).iter().all(|&x| !inside[x as usize]) {
                inside[v as usize] = false;
                f.bm(b).insts.retain(|&x| x != v);
                if always {
                    f.bm(to).insts.push(v);
                } else {
                    f.early(to, vec![v]);
                }
            }
        }
    }
}
