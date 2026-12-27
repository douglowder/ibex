//! Keeps what rarely happens from slowing down what usually does. Where a loop meets something unlikely, such as an
//! element that isn't there or an array that has to grow, what comes after would have to be ready for the outcome in
//! every turn. So a rare path doesn't come back: the rest of the turn is copied for it, and the loop is entered again at
//! its top. What the loop relies on is then found out anew. If the outcome is something that the loop goes on with, such
//! as a total that is no longer a whole number, the rest of the loop runs in a copy of all of it.
//!
//! @ref LLP 0038#72-rules-for-the-optimizer — rare paths don't come back into fast loops

use super::copy::{copy, Copied};
use super::effect::{Effect, Facts};
use super::first::steady;
use super::forms::{from, From};
use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// How much of a loop may be copied, in instructions, and how much more for each variable that rare paths spoil.
const LONGEST: usize = 200;
const EACH: usize = 48;
/// How many instructions may be copied for each load that no longer has to be in the loop.
const WORTH: usize = 32;

pub fn run(f: &mut Func, facts: &Facts) -> bool {
    let mut room = f.room();
    let mut any = false;
    // Tops of loops that have been dealt with.
    let mut done: FxHashSet<B> = Default::default();
    loop {
        let d = Dom::new(f);
        let l = Loops::new(f, &d);
        let Some(i) = (0..l.header.len()).find(|&i| !done.contains(&l.header[i]) && !f.b(l.header[i]).cold) else { return any };
        let h = l.header[i];
        done.insert(h);
        let blocks = l.blocks[i].clone();
        // Handlers in the loop would need theirs copied with whatever they protect. And if going around is what's rare,
        // there's nothing to gain.
        if blocks.iter().any(|&b| f.catches(b) || matches!(f.b(b).term, Term::Try(..))) || !f.b(h).preds.iter().any(|&p| blocks.contains(&p) && !f.b(p).cold) {
            continue;
        }
        let size = |f: &Func, part: &[B]| part.iter().map(|&b| f.b(b).insts.len() + 1).sum::<usize>();
        let mut back: Vec<(B, B)> = blocks
            .iter()
            .filter(|&&c| f.b(c).cold)
            .flat_map(|&c| f.b(c).term.succs().into_iter().map(move |s| (c, s)))
            .filter(|(_, s)| blocks.contains(s) && !f.b(*s).cold)
            .collect();
        let spoiled: Vec<V> = back.iter().flat_map(|&(c, s)| spoils(f, c, s)).collect();
        let stays = !spoiled.is_empty() && carried(f, h, &blocks, &spoiled);
        let mut part = if stays { blocks.clone() } else { follow(f, h, &blocks, &back) };
        let longest = (LONGEST + EACH * spoiled.len()).min(room);
        if spoiled.is_empty() {
            // What a loop around others loads again is a small part of its work.
            if l.parent.contains(&Some(i)) {
                continue;
            }
            let (after, loads) = forgets(f, facts, &blocks);
            back.retain(|x| after.contains(&x.0));
            part = follow(f, h, &blocks, &back);
            if back.is_empty() || size(f, &part) > WORTH * loads {
                continue;
            }
        } else if !stays && size(f, &part) > longest {
            // In a long loop, only what follows the rare paths that spoil something.
            back.retain(|&(c, s)| !spoils(f, c, s).is_empty());
            part = follow(f, h, &blocks, &back);
        }
        let size = size(f, &part);
        if size > longest {
            continue;
        }
        room -= size.max(1);
        any = true;
        apart(f, h, &blocks, back, &part, stays);
    }
}

/// Variables that a rare path gives something of another kind than the usual ways do.
fn spoils(f: &Func, c: B, s: B) -> Vec<V> {
    let k = f.b(s);
    let phis = k.insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi);
    phis.filter(|&v| {
        let (rare, usual): (Vec<_>, Vec<_>) = f.args(v).iter().zip(&k.preds).partition(|x| *x.1 == c || f.b(*x.1).cold);
        let untyped = match f.rep(v) {
            Rep::F64 => false,
            Rep::Any | Rep::AnyI | Rep::Loose => true,
            Rep::Ref => {
                // Texts whose characters are in registers may never have to be strings.
                let there = |x: V| matches!(f.op(x), Op::Short(_) | Op::Char | Op::I(_));
                let short = |x: &(&V, &B)| there(*x.0) || f.op(*x.0) == &Op::Sel && f.args(*x.0)[1..].iter().all(|&y| there(y));
                return usual.iter().any(|x| matches!(f.op(*x.0), Op::Short(_))) && usual.iter().all(short) && !rare.iter().all(short);
            }
            _ => return false,
        };
        let simple = |x: V| from(f, x, untyped);
        usual.iter().all(|x| simple(*x.0).is_some()) && usual.iter().any(|x| matches!(simple(*x.0), Some(From::Value(_)))) && rare.iter().any(|x| simple(*x.0).is_none())
    })
    .collect()
}

/// The rare blocks after which memory is no longer what it was, and how many loads give the same in every turn but for
/// those.
fn forgets(f: &Func, facts: &Facts, blocks: &[B]) -> (Vec<B>, usize) {
    let (mut usual, mut rare) = (Effect::default(), Effect::default());
    let mut after: Vec<B> = vec![];
    for &b in blocks {
        let mut e = Effect::default();
        f.b(b).insts.iter().for_each(|&v| e.add(&facts.of(f, v)));
        if !f.b(b).cold {
            usual.add(&e);
        } else if !e.nothing() {
            rare.add(&e);
            after.push(b);
        }
    }
    let mut i = 0;
    while i < after.len() {
        let next: Vec<B> = f.b(after[i]).term.succs().into_iter().filter(|s| f.b(*s).cold && blocks.contains(s) && !after.contains(s)).collect();
        after.extend(next);
        i += 1;
    }
    let loads = steady(f, blocks, &usual).into_iter().filter(|&v| matches!(*f.op(v), Op::Ld(_, _, a) | Op::LdX(_, a) if rare.changes(a)));
    (after, loads.count())
}

/// The blocks that can follow these edges in the same turn.
fn follow(f: &Func, h: B, blocks: &[B], back: &[(B, B)]) -> Vec<B> {
    let mut part = vec![];
    let mut work: Vec<B> = back.iter().map(|x| x.1).collect();
    while let Some(b) = work.pop() {
        if b != h && blocks.contains(&b) && !part.contains(&b) {
            part.push(b);
            work.extend(f.b(b).term.succs());
        }
    }
    part
}

/// Is one of these what the loop goes on with, at its top?
fn carried(f: &Func, h: B, blocks: &[B], spoiled: &[V]) -> bool {
    let general = |v: V| matches!(f.rep(v), Rep::F64 | Rep::Any | Rep::AnyI | Rep::Loose);
    let here: FxHashSet<V> = blocks.iter().flat_map(|&b| &f.b(b).insts).copied().filter(|&v| general(v)).collect();
    let mut work: Vec<V> = vec![];
    for &v in f.b(h).insts.iter().take_while(|&&v| f.op(v) == &Op::Phi).filter(|&&v| general(v)) {
        work.extend(f.args(v).iter().zip(&f.b(h).preds).filter(|x| blocks.contains(x.1)).map(|x| *x.0));
    }
    let mut seen: FxHashSet<V> = Default::default();
    while let Some(v) = work.pop() {
        if here.contains(&v) && seen.insert(v) {
            if spoiled.contains(&v) {
                return true;
            }
            work.extend(f.args(v));
        }
    }
    false
}

/// Gives the rare paths a copy of `part`, which is the whole loop if they are to stay in it.
fn apart(f: &mut Func, h: B, blocks: &[B], back: Vec<(B, B)>, part: &[B], stays: bool) {
    let made = copy(f, part);
    made.blocks.values().for_each(|&n| f.bm(n).cold = true);
    // The rare paths lead to the copy.
    for &(c, s) in &back {
        if let Some(&n) = made.blocks.get(&s) {
            reroute(f, c, s, n, &made);
        }
    }
    if !stays {
        // The copy leads to the loop's entrance, which is a block of its own now.
        let (cold, handler) = (f.b(h).cold, f.b(h).handler);
        let p = f.block();
        (f.bm(p).cold, f.bm(p).handler) = (cold, handler);
        let preds = f.b(h).preds.clone();
        let usual = |k: &usize| blocks.contains(&preds[*k]) && !f.b(preds[*k]).cold;
        let (stay, go): (Vec<usize>, Vec<usize>) = (0..preds.len()).partition(usual);
        for v in f.b(h).insts.clone() {
            if f.op(v) != &Op::Phi {
                break;
            }
            let a = f.insts[v as usize].a.clone();
            let w = f.push(p, Op::Phi, &go.iter().map(|&k| a[k]).collect::<Vec<V>>(), f.rep(v), 0);
            f.insts[v as usize].a = stay.iter().map(|&k| a[k]).chain([w]).collect();
        }
        for &k in &go {
            f.bm(preds[k]).term.map_succs(|s| if s == h { p } else { s });
        }
        f.bm(p).preds = go.iter().map(|&k| preds[k]).collect();
        f.bm(p).term = Term::Jmp(h);
        f.bm(h).preds = stay.iter().map(|&k| preds[k]).chain([p]).collect();
    }
    f.cleanup();
    repair(f, &made);
    f.trivial_phis();
    f.cleanup();
}

/// Makes the edges from one block to another go to a copy of it.
fn reroute(f: &mut Func, c: B, s: B, n: B, made: &Copied) {
    let preds = f.b(s).preds.clone();
    let (go, stay): (Vec<usize>, Vec<usize>) = (0..preds.len()).partition(|&k| preds[k] == c);
    for v in f.b(s).insts.clone() {
        if f.op(v) != &Op::Phi {
            break;
        }
        let a = f.insts[v as usize].a.clone();
        f.insts[v as usize].a = stay.iter().map(|&k| a[k]).collect();
        f.insts[made.vals[&v] as usize].a.extend(go.iter().map(|&k| a[k]));
    }
    f.bm(s).preds = stay.iter().map(|&k| preds[k]).collect();
    f.bm(n).preds.extend(go.iter().map(|&k| preds[k]));
    f.bm(c).term.map_succs(|x| if x == s { n } else { x });
}

/// Gives every use of a value that was copied the one that arrives there, inside the copies too: they are entered in the
/// middle.
fn repair(f: &mut Func, made: &Copied) {
    let mut home: FxHashMap<V, B> = Default::default();
    for b in f.rpo() {
        f.b(b).insts.iter().for_each(|&v| { home.insert(v, b); });
    }
    let mut names: FxHashMap<V, usize> = Default::default();
    let mut fix: Vec<Repair> = vec![];
    let mut list: Vec<(V, V)> = made.vals.iter().map(|(&v, &w)| (v, w)).filter(|&(v, _)| f.rep(v) != Rep::None).collect();
    list.sort();
    for (v, w) in list {
        let mut r = Repair::new(f.rep(v));
        for x in [v, w] {
            names.insert(x, fix.len());
            if let Some(&b) = home.get(&x) {
                r.ends.insert(b, x);
            }
        }
        fix.push(r);
    }
    for u in f.rpo() {
        for v in f.b(u).insts.clone() {
            let phi = f.op(v) == &Op::Phi;
            for j in 0..f.args(v).len() {
                let x = f.args(v)[j];
                let Some(&r) = names.get(&x) else { continue };
                f.insts[v as usize].a[j] = if phi {
                    fix[r].at_end(f, f.b(u).preds[j])
                } else if fix[r].ends.contains_key(&u) {
                    fix[r].ends[&u]
                } else {
                    fix[r].at_start(f, u)
                };
            }
        }
        let mut new = smallvec::SmallVec::<[V; 4]>::new();
        for x in f.b(u).term.uses() {
            new.push(match names.get(&x) {
                Some(&r) if fix[r].ends.contains_key(&u) => fix[r].ends[&u],
                Some(&r) => fix[r].at_start(f, u),
                None => x,
            });
        }
        let mut it = new.into_iter();
        f.bm(u).term.map_uses(|_| it.next().unwrap());
    }
}
