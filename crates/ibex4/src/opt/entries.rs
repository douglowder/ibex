//! Gives every loop a single way in. A generator that pauses inside a loop goes on from there, in the middle of the
//! loop, and then no block comes before all of it: nothing can be moved out, and nothing is known in it from the
//! start. So the stretch from there to the loop's top is copied, and the loop itself is entered only at the top.

use super::copy::{copy, mend};
use crate::ir::*;
use rustc_hash::FxHashMap;

/// The longest stretch that is worth copying, in instructions.
const LONGEST: usize = 300;

pub fn run(f: &mut Func) -> bool {
    let mut room = f.room();
    let mut left: Vec<B> = vec![];
    let mut any = false;
    while let Some((ring, ways)) = tangle(f, &left) {
        // From which of them is the least to be copied? One that an exception leads to can't have a block before it, and
        // one under a handler that is part of the loop would have to share it with the copy.
        let best = ways
            .iter()
            .filter(|&&w| !f.catches(w) && f.b(w).handler.is_none_or(|h| !ring.contains(&h)))
            .map(|&w| {
                let blocks = between(f, &ring, &ways, w);
                (blocks.iter().map(|&b| f.b(b).insts.len() + 1).sum::<usize>(), w, blocks)
            })
            .min_by_key(|x| x.0);
        let Some((size, _, blocks)) = best.filter(|x| x.0 <= LONGEST.min(room)) else {
            left.push(ways[0]);
            continue;
        };
        room -= size;
        let made = copy(f, &blocks);
        for &w in ways.iter().filter(|w| blocks.contains(w)) {
            let n = made.blocks[&w];
            let (out, mine): (Vec<usize>, Vec<usize>) = (0..f.b(w).preds.len()).partition(|&k| !ring.contains(&f.b(w).preds[k]) && !made.has(f.b(w).preds[k]));
            let preds = f.b(w).preds.clone();
            for v in f.b(w).insts.clone() {
                if f.op(v) != &Op::Phi {
                    break;
                }
                let a = f.insts[v as usize].a.clone();
                f.insts[v as usize].a = mine.iter().map(|&k| a[k]).collect();
                f.insts[made.vals[&v] as usize].a.extend(out.iter().map(|&k| a[k]));
            }
            f.bm(w).preds = mine.iter().map(|&k| preds[k]).collect();
            for (i, &k) in out.iter().enumerate() {
                if !out[..i].iter().any(|&j| preds[j] == preds[k]) {
                    f.bm(preds[k]).term.map_succs(|s| if s == w { n } else { s });
                }
                f.bm(n).preds.push(preds[k]);
            }
            for b in 0..f.blocks.len() as B {
                if f.b(b).handler == Some(w) && !ring.contains(&b) && !made.has(b) {
                    f.bm(b).handler = Some(n);
                }
            }
        }
        mend(f, made.repairs(f), |b| made.has(b));
        f.cleanup();
        f.trivial_phis();
        any = true;
    }
    any
}

/// The blocks of a loop that can be reached from its other ways in without coming by `top`.
fn between(f: &Func, ring: &[B], ways: &[B], top: B) -> Vec<B> {
    let mut out: Vec<B> = ways.iter().copied().filter(|&w| w != top).collect();
    let mut i = 0;
    while let Some(&b) = out.get(i) {
        i += 1;
        for s in next(f, b) {
            if s != top && ring.contains(&s) && !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out.sort_by_key(|b| ring.iter().position(|x| x == b));
    out
}

/// A loop with several ways in, and those. Loops that are entered at one of `left` stay as they are.
fn tangle(f: &Func, left: &[B]) -> Option<(Vec<B>, Vec<B>)> {
    let order = f.rpo();
    let mut work = vec![order.clone()];
    while let Some(blocks) = work.pop() {
        for ring in rings(f, &blocks) {
            let ways: Vec<B> = ring.iter().copied().filter(|&b| f.b(b).preds.iter().any(|p| !ring.contains(p) && order.contains(p))).collect();
            let leave = ways.iter().any(|w| left.contains(w));
            if ways.len() > 1 && !leave {
                return Some((ring, ways));
            }
            // Then the loops in it.
            work.push(ring.into_iter().filter(|b| !ways.contains(b)).collect());
        }
    }
    None
}

/// Where control can go from a block, exceptions included.
fn next(f: &Func, b: B) -> impl Iterator<Item = B> {
    f.b(b).term.succs().into_iter().chain(f.b(b).handler)
}

/// The parts of a graph in which every block leads to every other, each in the order given.
pub fn rings(f: &Func, blocks: &[B]) -> Vec<Vec<B>> {
    let place: FxHashMap<B, usize> = blocks.iter().enumerate().map(|(i, &b)| (b, i)).collect();
    let to: Vec<Vec<usize>> = blocks.iter().map(|&b| next(f, b).filter_map(|s| place.get(&s).copied()).collect()).collect();
    // Tarjan's algorithm: `low` is the earliest block seen that one can still get back to.
    let (mut seen, mut low, mut held) = (vec![usize::MAX; to.len()], vec![0; to.len()], vec![false; to.len()]);
    let (mut stack, mut n, mut out) = (vec![], 0, vec![]);
    for start in 0..to.len() {
        if seen[start] != usize::MAX {
            continue;
        }
        let mut path = vec![(start, 0)];
        while let Some(&mut (b, ref mut k)) = path.last_mut() {
            if *k == 0 {
                (seen[b], low[b], held[b]) = (n, n, true);
                n += 1;
                stack.push(b);
            }
            if let Some(&s) = to[b].get(*k) {
                *k += 1;
                if seen[s] == usize::MAX {
                    path.push((s, 0));
                } else if held[s] {
                    low[b] = low[b].min(seen[s]);
                }
                continue;
            }
            path.pop();
            if let Some(&(p, _)) = path.last() {
                low[p] = low[p].min(low[b]);
            }
            if low[b] == seen[b] {
                let at = stack.iter().rposition(|&x| x == b).unwrap();
                let mut ring = stack.split_off(at);
                ring.iter().for_each(|&x| held[x] = false);
                if ring.len() > 1 || to[b].contains(&b) {
                    ring.sort();
                    out.push(ring.into_iter().map(|i| blocks[i]).collect());
                }
            }
        }
    }
    out
}
