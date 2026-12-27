//! An object that gets its properties one after the other, before anything else can see it, is made with all of them.

use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// A block, and how far into it. What a block passes on comes after everything in it.
type At = (B, usize);
const END: usize = usize::MAX;

/// `proto` is the one name that means something else when it's assigned.
pub fn run(f: &mut Func, proto: Option<Atom>) {
    let mut left = 4;
    while left > 0 && once(f, proto) {
        left -= 1;
    }
}

fn once(f: &mut Func, proto: Option<Atom>) -> bool {
    let order = f.rpo();
    let all = || order.iter().flat_map(|&b| f.b(b).insts.iter().enumerate().map(move |(i, &v)| ((b, i), v)));
    if !all().any(|(_, v)| matches!(f.op(v), Op::SetProp(_))) {
        return false;
    }
    let made: Vec<(At, V)> = all().filter(|&(_, v)| matches!(f.op(v), Op::NewObj(_))).collect();
    if made.is_empty() {
        return false;
    }
    let news: FxHashSet<V> = made.iter().map(|m| m.1).collect();
    let mut uses: FxHashMap<V, Vec<(At, V)>> = Default::default();
    for (at, v) in all() {
        for (i, &x) in f.args(v).iter().enumerate().filter(|(_, x)| news.contains(x)) {
            let at = if f.op(v) == &Op::Phi { (f.b(at.0).preds[i], END) } else { at };
            uses.entry(x).or_default().push((at, v));
        }
    }
    for &b in &order {
        f.b(b).term.uses().iter().filter(|x| news.contains(x)).for_each(|&x| uses.entry(x).or_default().push(((b, END), V::MAX)));
    }
    let dom = Dom::new(f);
    let loops = Loops::new(f, &dom);
    let before = |x: At, y: At| if x.0 == y.0 { x.1 <= y.1 } else { dom.dominates(x.0, y.0) };
    // What takes the place of an instruction, and values that are known without looking.
    let mut edits: FxHashMap<At, Vec<V>> = Default::default();
    let mut same: FxHashMap<V, V> = Default::default();
    for (born, v) in made {
        let Op::NewObj(names) = f.op(v) else { continue };
        let (mut names, mut vals) = (names.to_vec(), f.args(v).to_vec());
        let mut rest = uses.remove(&v).unwrap_or_default();
        // The assignments that are part of making it now, and the globals that it's put in on the way.
        let (mut done, mut kept): (Vec<(At, V)>, Vec<(At, V)>) = (vec![], vec![]);
        let mut moved = 0;
        while let Some(i) = (0..rest.len()).find(|&i| rest.iter().all(|r| before(rest[i].0, r.0))) {
            let (at, w) = rest[i];
            // Everything from here on runs at most once for each object.
            let again = loops.of[at.0 as usize].is_some_and(|l| !within(&loops, born.0, l));
            if at.1 == END || again {
                break;
            }
            let quiet = kept.last().is_none_or(|k: &(At, V)| k.0.0 == at.0 && f.b(at.0).insts[k.0.1 + 1..at.1].iter().all(|&x| harmless(f, x, v)));
            match (f.op(w), f.args(w)) {
                (&Op::SetProp(n) | &Op::DefProp(n), &[o, x]) if o == v && x != v && Some(n) != proto && quiet => {
                    match names.iter().position(|&m| m == n) {
                        Some(i) => vals[i] = x,
                        None => {
                            names.push(n);
                            vals.push(x);
                        }
                    }
                    done.push((at, w));
                    moved = kept.len();
                }
                (Op::GetProp(n), _) if quiet => {
                    let Some(i) = names.iter().position(|m| m == n).filter(|&i| !news.contains(&vals[i])) else { break };
                    same.insert(w, vals[i]);
                }
                (Op::InitGlobal(_), _) if quiet => kept.push((at, w)),
                _ => break,
            }
            rest.remove(i);
        }
        let Some(&(last, _)) = done.last() else { continue };
        // Whatever goes into it is needed only now.
        for (_, w) in done.iter().chain([&(born, v)]) {
            for x in f.args(*w) {
                for u in uses.get_mut(x).into_iter().flatten().filter(|u| u.1 == *w) {
                    *u = (last, v);
                }
            }
        }
        f.insts[v as usize].op = Op::NewObj(names.into());
        f.insts[v as usize].a = vals.into();
        edits.insert(born, vec![]);
        done.iter().chain(&kept[..moved]).for_each(|d| drop(edits.insert(d.0, vec![])));
        edits.insert(last, [v].into_iter().chain(kept[..moved].iter().map(|k| k.1)).collect());
    }
    if edits.is_empty() && same.is_empty() {
        return false;
    }
    for &b in &order {
        let old = std::mem::take(&mut f.bm(b).insts);
        f.bm(b).insts = old.into_iter().enumerate().flat_map(|(i, v)| edits.remove(&(b, i)).unwrap_or_else(|| vec![v])).collect();
    }
    f.replace(&same);
    verify(f, "making objects with what they are given");
    true
}
/// Is a block part of a loop?
fn within(l: &Loops, b: B, id: usize) -> bool {
    std::iter::successors(l.of[b as usize], |&l2| l.parent[l2]).any(|x| x == id)
}
/// Can't this run any of the program's code, or look at a global? If it assigns a property of `v`, that's looked at anyway.
fn harmless(f: &Func, x: V, v: V) -> bool {
    matches!(f.op(x), Op::Num(_) | Op::Str(_) | Op::Sym(_) | Op::Undef | Op::Null | Op::Bool(_) | Op::Closure(_) | Op::NewObj(_) | Op::NewArr | Op::Regex(..) | Op::Builtin(_) | Op::NewCell)
        || matches!(f.op(x), Op::SetProp(_) | Op::DefProp(_) | Op::GetProp(_)) && f.args(x)[0] == v
}
