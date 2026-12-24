//! Phis of one block that always hold the same. Two that go round a loop refer to themselves, so comparing what they're
//! made of can't tell: this starts by taking all of them for equal, and separates those that turn out not to be.

use crate::ir::*;
use rustc_hash::FxHashMap;

/// Returns whether there were any.
pub fn run(f: &mut Func) -> bool {
    let mut phis: Vec<V> = vec![];
    // Which phi each is equal to, as far as is known.
    let mut like: FxHashMap<V, V> = Default::default();
    for k in &f.blocks {
        let mine: Vec<V> = k.insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi).collect();
        for (n, &v) in mine.iter().enumerate() {
            like.insert(v, mine[..n].iter().copied().find(|&w| f.rep(w) == f.rep(v)).unwrap_or(v));
        }
        phis.extend(mine);
    }
    if phis.iter().all(|v| like[v] == *v) {
        return false;
    }
    loop {
        let mut first: FxHashMap<(V, Args), V> = Default::default();
        let mut next = like.clone();
        for &v in &phis {
            let a: Args = f.args(v).iter().map(|x| like.get(x).copied().unwrap_or(*x)).collect();
            next.insert(v, *first.entry((like[&v], a)).or_insert(v));
        }
        if next == like {
            break;
        }
        like = next;
    }
    like.retain(|v, w| v != w);
    if like.is_empty() {
        return false;
    }
    for k in &mut f.blocks {
        k.insts.retain(|v| !like.contains_key(v));
    }
    f.replace(&like);
    true
}
