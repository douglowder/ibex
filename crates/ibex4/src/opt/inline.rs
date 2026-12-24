//! Puts the bodies of functions where they're called: small ones always, larger ones where it's likely to pay, and
//! any that are called from only one place.

use crate::ir::*;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

/// How large a function may be to get a copy of itself.
pub const TWICE: usize = 40;

/// Roughly how many instructions a function has.
pub fn cost(f: &Func) -> usize {
    f.blocks
        .iter()
        .filter(|b| b.term != Term::Dead || !b.insts.is_empty())
        .map(|b| {
            let n: usize = b.insts.iter().map(|&v| match f.op(v) {
                Op::Phi | Op::Param(_) | Op::PtrOf | Op::RefOf | Op::VmPtr(_) => 0,
                op if op.constant() => 0,
                op if op.calls() => 4,
                _ => 1,
            }).sum();
            // Code that rarely runs still takes up space, but not time.
            1 + if b.cold { n / 4 } else { n }
        })
        .sum()
}

/// How many places call each function.
pub fn sites(fns: &[Option<Func>]) -> Vec<u32> {
    let mut n = vec![0; fns.len()];
    for f in fns.iter().flatten() {
        for &v in f.blocks.iter().flat_map(|b| &b.insts) {
            if let Op::CallFn(g) = f.op(v) {
                n[*g as usize] += 1;
            }
        }
    }
    n
}

/// Two places that end by calling the same function and deciding the same thing by its answer become one, so that there
/// is one copy of its body: a loop over a generator asks before the first turn and after each.
pub fn gather(f: &mut Func, which: impl Fn(FnId) -> bool) {
    let last = |f: &Func, b: B| match (f.b(b).insts.last(), &f.b(b).term) {
        (Some(&v), &Term::Br(c, x, y)) if c == v && x != y => if let Op::CallFn(g) = *f.op(v) { Some((g, v, [x, y])).filter(|_| which(g)) } else { None },
        _ => None,
    };
    let order = f.rpo();
    for (i, &p) in order.iter().enumerate() {
        let Some((g, v, to)) = last(f, p) else { continue };
        let mut like: Vec<(B, V)> = vec![(p, v)];
        for &q in &order[i + 1..] {
            if let Some((h, w, t)) = last(f, q) {
                if h == g && t == to && f.b(q).handler == f.b(p).handler {
                    like.push((q, w));
                }
            }
        }
        if like.len() < 2 {
            continue;
        }
        let j = f.block();
        (f.bm(j).handler, f.bm(j).cold) = (f.b(p).handler, like.iter().all(|x| f.b(x.0).cold));
        f.bm(j).preds = like.iter().map(|x| x.0).collect();
        let pos = f.insts[v as usize].pos;
        let choose = |f: &mut Func, a: Args| -> V {
            if a.iter().all(|&x| x == a[0]) {
                return a[0];
            }
            let rep = f.rep(a[0]);
            f.push(j, Op::Phi, &a, rep, pos)
        };
        let args: Vec<V> = (0..f.args(v).len()).map(|k| choose(f, like.iter().map(|x| f.args(x.1)[k]).collect())).collect();
        // What each place told the blocks after it now comes from here.
        let mut told: Vec<(V, V)> = vec![];
        let call = f.inst(Op::CallFn(g), args.as_slice().into(), f.rep(v), pos);
        for t in to {
            let at: Vec<usize> = like.iter().map(|x| f.b(t).preds.iter().position(|&q| q == x.0).unwrap()).collect();
            for w in f.b(t).insts.clone().into_iter().take_while(|&w| f.op(w) == &Op::Phi).collect::<Vec<V>>() {
                let mine: Args = at.iter().zip(&like).map(|(&k, x)| if f.args(w)[k] == x.1 { call } else { f.args(w)[k] }).collect();
                let x = choose(f, mine);
                told.push((w, x));
                let rest = f.args(w).iter().enumerate().filter(|x| !at.contains(&x.0)).map(|x| *x.1).chain([x]).collect();
                f.insts[w as usize].a = rest;
            }
            f.bm(t).preds = f.b(t).preds.iter().enumerate().filter(|x| !at.contains(&x.0)).map(|x| *x.1).chain([j]).collect();
        }
        f.bm(j).insts.push(call);
        f.bm(j).term = Term::Br(call, to[0], to[1]);
        for (b, _) in like {
            f.bm(b).insts.pop();
            f.bm(b).term = Term::Jmp(j);
        }
        f.cleanup();
        f.trivial_phis();
        return gather(f, which);
    }
}

/// `body` gives the function to copy, if this caller may have it, and whether this is the only place that calls it.
/// `resume` gives the function that goes on with a generator, for that one and for the one that makes it.
pub fn run<'a>(f: &mut Func, body: impl Fn(FnId) -> Option<(&'a Func, bool)>, resume: impl Fn(FnId) -> Option<FnId>) -> bool {
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    let mut size = cost(f);
    let limit = (size * 4).clamp(400, 6000);
    let mut calls: Vec<(B, V, FnId)> = vec![];
    for &b in &d.order {
        for &v in &f.b(b).insts {
            if let Op::CallFn(g) = *f.op(v) {
                calls.push((b, v, g));
            }
        }
    }
    let mut map: FxHashMap<V, V> = Default::default();
    // Where the rest of a block went when a call before it was replaced.
    let mut now: FxHashMap<B, B> = Default::default();
    // A generator that is made here needs neither its object nor its states once it's part of the loop.
    let made_here = |f: &Func, x: V, g: FnId| match *f.op(x) {
        Op::RefOf => matches!(f.op(f.args(x)[0]), Op::Alloc(_)),
        Op::CallFn(m) => resume(m) == Some(g),
        _ => false,
    };
    for (b, v, g) in calls {
        let own = resume(g) == Some(g) && f.args(v).first().is_some_and(|&x| made_here(f, x, g));
        let Some((g, only)) = body(g) else { continue };
        let n = cost(g);
        let most = match (f.b(b).cold, l.depth[b as usize]) {
            _ if only => 800,
            (false, 1..) if own => 300,
            (true, _) => 6,
            (_, 0) => 40,
            _ => 90,
        };
        if n > most || size + n > limit && n > 12 {
            continue;
        }
        size += n;
        let at = now.get(&b).copied().unwrap_or(b);
        now.insert(b, splice(f, at, v, g, &mut map));
    }
    if now.is_empty() {
        return false;
    }
    f.replace(&map);
    f.cleanup();
    f.trivial_phis();
    true
}

/// Replaces a call with a copy of the function's body. Returns the block that continues after it.
fn splice(f: &mut Func, b: B, call: V, g: &Func, map: &mut FxHashMap<V, V>) -> B {
    let at = f.b(b).insts.iter().position(|&v| v == call).unwrap();
    let args = f.insts[call as usize].a.clone();
    let (cold, handler) = (f.b(b).cold, f.b(b).handler);
    let next = f.cut(b, at + 1);
    f.bm(b).insts.pop();

    let order = g.rpo();
    let mut blocks: FxHashMap<B, B> = Default::default();
    for &x in &order {
        blocks.insert(x, f.block());
    }
    let mut vals: Vec<V> = vec![V::MAX; g.insts.len()];
    for &x in &order {
        for &v in &g.b(x).insts {
            vals[v as usize] = match *g.op(v) {
                Op::Param(k) => args[k as usize],
                ref op => {
                    let op = match *op {
                        Op::SlotLoad(n) => Op::SlotLoad(n + f.nslots),
                        Op::SlotStore(n) => Op::SlotStore(n + f.nslots),
                        ref op => op.clone(),
                    };
                    let i = &g.insts[v as usize];
                    let w = f.inst(op, i.a.clone(), i.rep, i.pos);
                    if let Some(&r) = g.range.get(&v) {
                        f.range.insert(w, r);
                    }
                    w
                }
            };
        }
    }
    let mut back: Vec<(B, V)> = vec![];
    for &x in &order {
        let (n, k) = (blocks[&x], g.b(x));
        let insts: Vec<V> = k.insts.iter().filter(|&&v| !matches!(g.op(v), Op::Param(_))).map(|&v| vals[v as usize]).collect();
        for &w in &insts {
            f.insts[w as usize].a.iter_mut().for_each(|y| *y = vals[*y as usize]);
        }
        let mut t = k.term.clone();
        t.map_uses(|y| vals[y as usize]);
        t.map_succs(|s| blocks[&s]);
        if let Term::Ret(y) = t {
            back.push((n, y.unwrap_or(V::MAX)));
            t = Term::Jmp(next);
        }
        let m = f.bm(n);
        m.insts = insts;
        m.preds = k.preds.iter().map(|p| blocks[p]).collect();
        m.term = t;
        m.cold = cold || k.cold;
        m.handler = k.handler.map(|h| blocks[&h]).or(handler);
    }
    f.nslots += g.nslots;
    let first = blocks[&0];
    f.bm(b).term = Term::Jmp(first);
    f.bm(first).preds = smallvec![b];
    f.bm(next).preds = back.iter().map(|r| r.0).collect();
    let rep = f.rep(call);
    if rep != Rep::None && !back.is_empty() {
        let w = if back.len() == 1 {
            back[0].1
        } else {
            let phi = f.inst(Op::Phi, back.iter().map(|r| r.1).collect(), rep, f.insts[call as usize].pos);
            f.bm(next).insts.insert(0, phi);
            phi
        };
        map.insert(call, w);
    }
    next
}
