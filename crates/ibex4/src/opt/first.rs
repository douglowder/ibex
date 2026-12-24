//! What a loop asks in every turn although the answer can't change, such as whether a row of a table is there and where
//! its elements are, has to be asked only once. So the first turn gets a copy of its own in front of the loop. What it
//! has found out holds for the others, and the pass that finds values which are known already drops the rest.
//!
//! @ref LLP 0038#72-rules-for-the-optimizer — the first turn asks for all of them

use super::copy::{copy, mend};
use super::effect::{Effect, Facts};
use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// The longest loop this is done for, in instructions, and how many there may be for each thing that is saved.
const LONGEST: usize = 160;
const WORTH: usize = 40;

pub fn run(f: &mut Func, facts: &Facts) -> bool {
    let mut room = f.room();
    let mut any = false;
    // Tops of loops that have been dealt with.
    let mut done: FxHashSet<B> = Default::default();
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
        let mut e = Effect::default();
        blocks.iter().flat_map(|&b| &f.b(b).insts).for_each(|&v| e.add(&facts.of(f, v)));
        let same = steady(f, &blocks, &e);
        let moving: FxHashSet<V> = blocks.iter().flat_map(|&b| &f.b(b).insts).copied().filter(|v| !same.contains(v)).collect();
        // Only what every turn comes past is known after the first.
        let ends: Vec<B> = f.b(h).preds.iter().copied().filter(|p| blocks.contains(p)).collect();
        let saved: usize = blocks
            .iter()
            .filter(|&&b| !f.b(b).cold && ends.iter().all(|&x| d.dominates(b, x)))
            .map(|&b| {
                let loads = f.b(b).insts.iter().filter(|v| same.contains(v) && matches!(f.op(**v), Op::LdX(..))).count();
                let asks = matches!(f.b(b).term, Term::Br(c, x, y) if !moving.contains(&c) && !f.op(c).constant() && blocks.contains(&x) != blocks.contains(&y));
                loads + asks as usize
            })
            .sum();
        if saved == 0 || size > WORTH * saved {
            continue;
        }
        room -= size;
        any = true;
        apart(f, h, &blocks);
    }
}

/// What gives the same in every turn of a loop, if this is what the turns can change.
pub fn steady(f: &Func, blocks: &[B], e: &Effect) -> FxHashSet<V> {
    let mut moving: FxHashSet<V> = blocks.iter().flat_map(|&b| &f.b(b).insts).copied().collect();
    let mut same: FxHashSet<V> = Default::default();
    for &b in blocks.iter().filter(|&&b| !f.b(b).cold) {
        for &v in &f.b(b).insts {
            let stays = match *f.op(v) {
                Op::Ld(_, _, a) | Op::LdX(_, a) => !e.changes(a),
                Op::Phi | Op::Param(_) | Op::Caught | Op::SlotLoad(_) => false,
                ref op => pure(op),
            };
            if stays && f.args(v).iter().all(|x| !moving.contains(x)) {
                moving.remove(&v);
                same.insert(v);
            }
        }
    }
    same
}

fn apart(f: &mut Func, h: B, blocks: &[B]) {
    let made = copy(f, blocks);
    let n = made.blocks[&h];
    let copies: FxHashSet<B> = made.blocks.values().copied().collect();
    let back: FxHashMap<V, V> = made.vals.iter().map(|(&v, &w)| (w, v)).collect();
    // Whoever comes to the loop finds the first turn, and that one goes on with the second.
    lead(f, h, n, |p| !blocks.contains(&p) && !copies.contains(&p), &made.vals);
    lead(f, n, h, |p| copies.contains(&p), &back);
    mend(f, made.repairs(f), |b| made.has(b));
    f.cleanup();
    f.trivial_phis();
}
/// Makes some of the edges to one block lead to another that has the same phis under other names.
fn lead(f: &mut Func, from: B, to: B, which: impl Fn(B) -> bool, names: &FxHashMap<V, V>) {
    let preds = f.b(from).preds.clone();
    let (go, stay): (Vec<usize>, Vec<usize>) = (0..preds.len()).partition(|&k| which(preds[k]));
    for v in f.b(from).insts.clone() {
        if f.op(v) != &Op::Phi {
            break;
        }
        let a = f.insts[v as usize].a.clone();
        f.insts[v as usize].a = stay.iter().map(|&k| a[k]).collect();
        f.insts[names[&v] as usize].a.extend(go.iter().map(|&k| a[k]));
    }
    f.bm(from).preds = stay.iter().map(|&k| preds[k]).collect();
    let mut sent: FxHashSet<B> = Default::default();
    for &k in &go {
        f.bm(to).preds.push(preds[k]);
        if sent.insert(preds[k]) {
            f.bm(preds[k]).term.map_succs(|x| if x == from { to } else { x });
        }
    }
}
