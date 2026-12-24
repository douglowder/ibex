//! Copying parts of a function, and giving every use of a value that then exists more than once the right one.

use crate::ir::*;
use rustc_hash::FxHashMap;

/// Copies of blocks and of the values made in them.
pub struct Copied {
    pub blocks: FxHashMap<B, B>,
    pub vals: FxHashMap<V, V>,
}
impl Copied {
    pub fn val(&self, v: V) -> V {
        self.vals.get(&v).copied().unwrap_or(v)
    }
    /// Is this one of the blocks that were copied, or a copy?
    pub fn has(&self, b: B) -> bool {
        self.blocks.iter().any(|x| *x.0 == b || *x.1 == b)
    }
    /// Where each value and its copy are made.
    pub fn repairs(&self, f: &Func) -> FxHashMap<V, Repair> {
        let mut fix: FxHashMap<V, Repair> = Default::default();
        for (&b, &n) in &self.blocks {
            for &v in f.b(b).insts.iter().filter(|&&v| f.rep(v) != Rep::None) {
                let mut r = Repair::new(f.rep(v));
                r.ends.insert(b, v);
                r.ends.insert(n, self.vals[&v]);
                fix.insert(v, r);
            }
        }
        fix
    }
}
/// Makes a second copy of some blocks. Edges out of them lead where they did, and edges into them from elsewhere are
/// left for the caller to add.
pub fn copy(f: &mut Func, blocks: &[B]) -> Copied {
    let mut c = Copied { blocks: Default::default(), vals: Default::default() };
    for &b in blocks {
        c.blocks.insert(b, f.block());
        for v in f.b(b).insts.clone() {
            let i = f.insts[v as usize].clone();
            let w = f.inst(i.op, i.a, i.rep, i.pos);
            if let Some(&r) = f.range.get(&v) {
                f.range.insert(w, r);
            }
            c.vals.insert(v, w);
        }
    }
    for &b in blocks {
        let old = f.b(b).clone();
        let n = c.blocks[&b];
        let mine: Vec<usize> = (0..old.preds.len()).filter(|&k| blocks.contains(&old.preds[k])).collect();
        for &v in &old.insts {
            let w = c.vals[&v];
            let a = f.insts[w as usize].a.clone();
            let phi = f.op(w) == &Op::Phi;
            f.insts[w as usize].a = a.iter().enumerate().filter(|x| !phi || mine.contains(&x.0)).map(|x| c.val(*x.1)).collect();
        }
        let mut t = old.term.clone();
        t.map_uses(|v| c.val(v));
        t.map_succs(|s| c.blocks.get(&s).copied().unwrap_or(s));
        for (k, s) in old.term.succs().into_iter().enumerate() {
            if blocks.contains(&s) {
                continue;
            }
            // The same way out as the original's, counting from the same place among edges between the same blocks.
            let nth = old.term.succs()[..k].iter().filter(|&&x| x == s).count();
            let at = f.b(s).preds.iter().enumerate().filter(|x| *x.1 == b).nth(nth).unwrap().0;
            f.bm(s).preds.push(n);
            for v in f.b(s).insts.clone() {
                if f.op(v) != &Op::Phi {
                    break;
                }
                let x = c.val(f.args(v)[at]);
                f.insts[v as usize].a.push(x);
            }
        }
        let k = f.bm(n);
        (k.cold, k.term) = (old.cold, t);
        k.handler = old.handler.map(|h| c.blocks.get(&h).copied().unwrap_or(h));
        k.preds = mine.iter().map(|&i| c.blocks[&old.preds[i]]).collect();
        k.insts = old.insts.iter().map(|v| c.vals[v]).collect();
    }
    c
}

/// Gives each use of these values whichever definition arrives there. The blocks inside the copied part see their own
/// already, and so does whatever they pass on as they leave.
pub fn mend(f: &mut Func, mut fix: FxHashMap<V, Repair>, inside: impl Fn(B) -> bool) {
    for u in f.rpo() {
        let mine = inside(u);
        for v in f.b(u).insts.clone() {
            let phi = f.op(v) == &Op::Phi;
            if mine && !phi {
                break;
            }
            for j in 0..f.args(v).len() {
                let x = f.args(v)[j];
                let Some(r) = fix.get_mut(&x) else { continue };
                f.insts[v as usize].a[j] = if !phi {
                    r.at_start(f, u)
                } else {
                    let p = f.b(u).preds[j];
                    if inside(p) {
                        continue;
                    }
                    r.at_end(f, p)
                };
            }
        }
        let uses = f.b(u).term.uses();
        if !mine && uses.iter().any(|x| fix.contains_key(x)) {
            let mut new = vec![];
            for x in uses {
                new.push(match fix.get_mut(&x) {
                    Some(r) => r.at_start(f, u),
                    None => x,
                });
            }
            let mut it = new.into_iter();
            f.bm(u).term.map_uses(|_| it.next().unwrap());
        }
    }
}
