//! A function that ends by calling itself starts again instead. The language asks for this in modules: such calls need
//! no more stack, however many there are.

use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::smallvec;

pub fn run(f: &mut Func) {
    let order = f.rpo();
    let mut given: Vec<V> = vec![];
    for &v in order.iter().flat_map(|&b| &f.b(b).insts) {
        match f.op(v) {
            // The next call would have an array or a `this` of its own.
            Op::Rest(_) | Op::This => return,
            Op::Param(_) | Op::Capture(_) | Op::SelfFn => given.push(v),
            _ => {}
        }
    }
    let calls: Vec<(B, Args)> = order.iter().filter_map(|&b| {
        let &v = f.b(b).insts.last()?;
        let own = f.op(v) == &Op::Call && f.op(f.args(v)[0]) == &Op::SelfFn;
        (own && returned(f, b, v)).then(|| (b, f.args(v)[2..].into()))
    }).collect();
    if calls.is_empty() {
        return;
    }
    // What comes with the call is made once, in a block that only leads to the rest.
    let once: FxHashSet<V> = given.iter().copied().collect();
    order.iter().for_each(|&b| f.bm(b).insts.retain(|v| !once.contains(v)));
    let start = f.cut(0, 0);
    let none = f.inst(Op::Undef, smallvec![], Rep::None, f.pos);
    f.bm(0).insts = given.iter().copied().chain([none]).collect();
    f.bm(0).term = Term::Jmp(start);
    f.bm(start).preds = smallvec![0];
    let params: Vec<(V, usize)> = given.iter().filter_map(|&p| if let Op::Param(i) = *f.op(p) { Some((p, i as usize)) } else { None }).collect();
    let now: FxHashMap<V, V> = params.iter().map(|&(p, _)| (p, f.inst(Op::Phi, smallvec![], Rep::None, f.insts[p as usize].pos))).collect();
    let is = |v: V| now.get(&v).copied().unwrap_or(v);
    f.insts.iter_mut().flat_map(|i| &mut i.a).for_each(|x| *x = is(*x));
    for b in &mut f.blocks {
        b.term.map_uses(is);
    }
    for (b, _) in &calls {
        f.bm(*b).insts.pop();
        f.bm(*b).term = Term::Jmp(start);
        f.bm(start).preds.push(*b);
    }
    for &(p, i) in &params {
        f.insts[now[&p] as usize].a = [p].into_iter().chain(calls.iter().map(|c| c.1.get(i).map_or(none, |&x| is(x)))).collect();
    }
    f.bm(start).insts.splice(0..0, params.iter().map(|p| now[&p.0]));
    f.cleanup();
    f.trivial_phis();
    verify(f, "starting a function again");
}

/// Does a function give back this value right after its block, doing nothing else?
fn returned(f: &Func, b: B, v: V) -> bool {
    if f.b(b).handler.is_some() {
        return false;
    }
    match f.b(b).term {
        Term::Ret(x) => x == Some(v),
        Term::Jmp(j) => {
            let at: Vec<usize> = (0..f.b(j).preds.len()).filter(|&k| f.b(j).preds[k] == b).collect();
            let phis = &f.b(j).insts;
            let next = phis.iter().find(|&&p| f.op(p) == &Op::Phi && at.iter().all(|&k| f.args(p)[k] == v));
            phis.iter().all(|&p| f.op(p) == &Op::Phi) && next.is_some_and(|&p| returned(f, j, p))
        }
        _ => false,
    }
}
