//! Keep the word when a merge only sees boxed integers.
use crate::ir::*;
use ibex4_abi as abi;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

pub(super) fn word(f: &Func, v: V) -> Option<V> {
    if f.rep(v) != Rep::AnyI || f.op(v) != &Op::AK(Alu::Or, abi::TAG_INT as i64) { return None; }
    let w = f.args(v)[0];
    if f.op(w) != &Op::Conv(Conv::Zext) { return None; }
    let x = f.args(w)[0];
    (f.rep(x) == Rep::I32).then_some(x)
}

// See LLP 0038.021 §2 — keep a box available to consumers that need one.
pub fn merge(f: &mut Func) -> bool {
    let mut map = FxHashMap::default();
    for b in f.rpo() {
        if f.b(b).cold || f.catches(b) { continue; }
        let phis = f.b(b).insts.iter().take_while(|&&v| f.op(v) == &Op::Phi).count();
        let mut words = vec![];
        let mut boxes = vec![];
        for i in 0..phis {
            let v = f.b(b).insts[i];
            if f.rep(v) != Rep::AnyI || f.args(v).len() < 2 { continue; }
            let Some(a) = f.args(v).iter().map(|&u| word(f, u)).collect::<Option<Args>>() else { continue };
            let pos = f.insts[v as usize].pos;
            let w = f.inst(Op::Phi, a, Rep::I32, pos);
            let z = f.inst(Op::Conv(Conv::Zext), smallvec![w], Rep::I64, pos);
            let boxed = f.inst(Op::AK(Alu::Or, abi::TAG_INT as i64), smallvec![z], Rep::AnyI, pos);
            words.push(w);
            boxes.extend([z, boxed]);
            map.insert(v, boxed);
        }
        if !words.is_empty() {
            f.bm(b).insts.splice(phis..phis, words.into_iter().chain(boxes));
        }
    }
    let changed = !map.is_empty();
    f.replace(&map);
    if changed { sweep(f); }
    changed
}
