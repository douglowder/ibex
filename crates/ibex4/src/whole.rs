//! Objects made in one go. While an object literal with spreads is being evaluated, nothing else can see the object.
//! When the properties of everything it copies from are known, it needs no memory until all its values are there, and
//! then it's made with its final shape. The same goes for what destructuring leaves in `...rest`.

use crate::infer::{Infer, OKind, Obj};
use crate::ir::*;
use crate::layout::Layout;
use crate::ty::*;
use rustc_hash::FxHashMap;

/// A step of making an object.
enum Part {
    Names(Vec<Atom>),
    /// Copies the properties of one of these, except some.
    From(Vec<Obj>, Vec<Atom>),
}

/// The names of the properties of each such object, in order.
pub fn find(a: &Infer, l: &Layout) -> FxHashMap<Obj, Vec<Atom>> {
    let all = candidates(a);
    let mut out: FxHashMap<Obj, Option<Vec<Atom>>> = Default::default();
    // Objects can be copied from others like them, even in a circle, so this starts by hoping for the best.
    loop {
        let mut same = true;
        for (&o, parts) in &all {
            if out.get(&o) == Some(&None) {
                continue;
            }
            let Some(names) = order(a, l, &out, &all, parts) else { continue };
            let names = names.filter(|n| n.iter().all(|&n| l.fixed(a, o, n).is_some_and(|h| crate::lower::admits(h.slot, &a.obj(o).props[&n].cell.ty))));
            let new = match out.get(&o) {
                Some(Some(old)) if names.as_ref() != Some(old) => None,
                _ => names,
            };
            if out.get(&o) != Some(&new) {
                out.insert(o, new);
                same = false;
            }
        }
        if same {
            return out.into_iter().filter_map(|(o, n)| Some((o, n?))).collect();
        }
    }
}

/// The names that these steps give an object. The outer `None` says that it's too early to tell, the inner that they
/// can't be known.
fn order(a: &Infer, l: &Layout, known: &FxHashMap<Obj, Option<Vec<Atom>>>, all: &FxHashMap<Obj, Vec<Part>>, parts: &[Part]) -> Option<Option<Vec<Atom>>> {
    let mut out: Vec<Atom> = vec![];
    for p in parts {
        let (list, skip): (Vec<Atom>, &[Atom]) = match p {
            Part::Names(n) => (n.clone(), &[]),
            Part::From(objs, skip) => {
                let mut one: Option<Vec<Atom>> = None;
                for &s in objs {
                    let names = match (known.get(&s), all.contains_key(&s)) {
                        (Some(n), _) => n.clone(),
                        (None, true) => continue,
                        _ => written(a, s),
                    };
                    // Every property is one of these, and at home.
                    let names = names.filter(|names| !a.obj(s).table() && a.obj(s).props.iter().filter(|(_, p)| p.exists).all(|(n, p)| p.plain() && names.contains(n) && l.fixed(a, s, *n).is_some()));
                    match (names, &one) {
                        (None, _) => return Some(None),
                        (Some(n), Some(m)) if n != *m => return Some(None),
                        (n, _) => one = n,
                    }
                }
                (one?, skip)
            }
        };
        for n in list {
            if !skip.contains(&n) && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    Some(Some(out))
}
/// The properties an object is made with, in order.
fn written(a: &Infer, o: Obj) -> Option<Vec<Atom>> {
    let x = a.obj(o);
    match x.kind {
        OKind::Literal => match a.p.fns[x.site.0 as usize].op(x.site.1) {
            Op::NewObj(n) => {
                let mut out: Vec<Atom> = vec![];
                n.iter().for_each(|n| if !out.contains(n) { out.push(*n) });
                Some(out)
            }
            _ => None,
        },
        OKind::Instance(_) => Some(x.props.iter().filter(|(_, p)| p.exists).map(|p| *p.0).collect()),
        _ => None,
    }
}

/// Every object that is made in steps, if nothing but those steps uses it.
fn candidates(a: &Infer) -> FxHashMap<Obj, Vec<Part>> {
    let mut out: FxHashMap<Obj, Vec<Part>> = Default::default();
    for (i, x) in a.fns.iter().enumerate().filter(|(_, x)| x.reached) {
        let f = &a.p.fns[i];
        let from = |v: V, skip: &[Atom]| {
            let t = &x.vals[v as usize];
            (t.only(OBJ) && !t.objs.any() && !t.objs.list().is_empty()).then(|| Part::From(t.objs.list().to_vec(), skip.to_vec()))
        };
        // The steps so far, or `None` once something else has the object.
        let mut open: FxHashMap<V, Option<Vec<Part>>> = Default::default();
        for b in f.rpo().into_iter().filter(|&b| x.live[b as usize]) {
            for &v in &f.b(b).insts {
                let (op, args) = (f.op(v), f.args(v));
                for (k, y) in args.iter().enumerate() {
                    if let Some(e) = open.get_mut(y) {
                        if k > 0 || args[1..].contains(y) || !matches!(op, Op::CopyProps | Op::DefProp(_) | Op::Made) {
                            *e = None;
                        }
                    }
                }
                let part = match op {
                    Op::NewObj(n) => {
                        open.insert(v, Some(vec![Part::Names(n.to_vec())]));
                        continue;
                    }
                    Op::DefProp(n) => Some(Part::Names(vec![*n])),
                    Op::CopyProps => from(args[1], &[]),
                    Op::ObjRest(skip) => {
                        if let (Some(p), Some(o)) = (from(args[0], skip), a.site(i as FnId, v, None, 0)) {
                            out.insert(o, vec![p]);
                        }
                        continue;
                    }
                    Op::Made => {
                        if let (Some(Some(p)), Some(o)) = (open.remove(&args[0]), a.site(i as FnId, args[0], None, 0)) {
                            out.insert(o, p);
                        }
                        continue;
                    }
                    _ => continue,
                };
                if let Some(e) = open.get_mut(&args[0]) {
                    match (e.as_mut(), part) {
                        (Some(e), Some(p)) => e.push(p),
                        _ => *e = None,
                    }
                }
            }
            f.b(b).term.uses().iter().for_each(|v| drop(open.remove(v)));
        }
    }
    out
}
