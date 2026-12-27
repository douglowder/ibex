//! What a pattern matched, kept as positions. Often a program only asks whether `exec` or `match` found something and
//! then reads some of the groups. No array is made for such a result, and no text for a group until something reads it.
//!
//! A value that can be such a result has it in its type, so going through every instruction once finds all its uses.

use crate::infer::{Infer, Obj};
use crate::ir::*;
use crate::layout::{Known, constant};
use crate::ty::*;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub struct Records {
    /// How many groups the program reads from each of these results.
    pub all: FxHashMap<Obj, u32>,
    /// The `groups` of these results, which are never made either: whose each is, and which group has which name.
    pub named: FxHashMap<Obj, (Obj, FxHashMap<Atom, u32>)>,
}

impl Records {
    /// The result that an object is, or whose `groups` it would be.
    pub fn of(&self, o: Obj) -> Option<Obj> {
        let r = self.named.get(&o).map_or(o, |n| n.0);
        self.all.contains_key(&r).then_some(r)
    }
    /// Which group a name stands for in all of these objects.
    pub fn position(&self, objs: &[Obj], name: Atom) -> Option<u32> {
        let mut all = objs.iter().map(|o| self.named.get(o).and_then(|n| n.1.get(&name).copied()));
        let first = all.next()??;
        all.all(|p| p == Some(first)).then_some(first)
    }
}

pub fn find(a: &Infer) -> Records {
    let mut out = made(a);
    // Results that can take each other's place are either all kept this way or none of them.
    while !out.all.is_empty() {
        let n = out.all.len();
        uses(a, &mut out);
        if out.all.len() == n {
            break;
        }
    }
    out
}

fn each(a: &Infer, mut f: impl FnMut(FnId, &Func, V)) {
    for (i, x) in a.fns.iter().enumerate().filter(|(_, x)| x.reached) {
        let g = &a.p.fns[i];
        for b in g.rpo().into_iter().filter(|&b| x.live[b as usize]) {
            g.b(b).insts.iter().for_each(|&v| f(i as FnId, g, v));
        }
    }
}

/// The results of plain calls of `exec`, and of `match` with patterns that aren't global.
fn made(a: &Infer) -> Records {
    let mut out = Records::default();
    each(a, |f, g, v| {
        let (Op::Call, &[c, this, x]) = (g.op(v), g.args(v)) else { return };
        let (Some(Known::Builtin(b)), t, x) = (constant(a, a.ty(f, c)), a.ty(f, this), a.ty(f, x)) else { return };
        let fine = match b.name() {
            "RegExp#exec" => a.only_regexes(t) && x.only(STR),
            "String#match" => t.only(STR) && a.only_regexes(x) && x.objs.list().iter().all(|&o| a.is_global(o) == Some(false)),
            _ => false,
        };
        let (true, Some(o)) = (fine, a.site(f, v, Some(b), 0)) else { return };
        out.all.insert(o, 0);
        let mut names = if b.name() == "RegExp#exec" { t } else { x }.objs.list().iter().map(|&r| a.group_names(r));
        let first = names.next().flatten();
        if let (Some(x), Some(n), true) = (a.site(f, v, Some(b), 10), &first, names.all(|n| n == first)) {
            out.named.insert(x, (o, n.iter().filter(|n| n.1.len() == 1).map(|n| (n.0, n.1[0] as u32)).collect()));
        }
    });
    out
}

fn uses(a: &Infer, out: &mut Records) {
    let mut check = |f: FnId, g: &Func, v: Option<V>, x: V, i: usize| {
        let t = a.ty(f, x);
        let objs = t.objs.list();
        let named = objs.iter().filter(|o| out.named.contains_key(o)).count();
        let whose: Vec<Obj> = objs.iter().filter_map(|&o| out.of(o)).collect();
        if whose.is_empty() {
            return;
        }
        let alone = t.only(OBJ | NULL | UNDEF) && !t.objs.any() && whose.len() == objs.len() && (named == 0 || named == objs.len());
        let reads = match v {
            _ if !alone => None,
            None => Some(0),
            Some(v) if named > 0 => named_read(a, out, f, g, v, i, objs),
            Some(v) => read(a, out, f, g, v, i, objs),
        };
        for o in whose {
            match (out.all.get_mut(&o), reads) {
                (Some(n), Some(k)) => *n = k.max(*n),
                _ => drop(out.all.remove(&o)),
            }
        }
    };
    each(a, |f, g, v| g.args(v).iter().enumerate().for_each(|(i, &x)| check(f, g, Some(v), x, i)));
    for (i, x) in a.fns.iter().enumerate().filter(|(_, x)| x.reached) {
        let g = &a.p.fns[i];
        for b in g.rpo().into_iter().filter(|&b| x.live[b as usize]) {
            // Whether there is a result decides where a branch goes. Anything else hands it on.
            let branch = matches!(g.b(b).term, Term::Br(..));
            for x in g.b(b).term.uses() {
                if branch { check(i as FnId, g, None, x, 0) } else { check(i as FnId, g, Some(x), x, usize::MAX) }
            }
        }
    }
}

/// What only hands on a value, or asks whether there is one.
fn passes(a: &Infer, f: FnId, g: &Func, v: V, i: usize) -> bool {
    match (g.op(v), i) {
        (Op::Refine(_), 0) | (Op::Phi, 0..usize::MAX) => !a.ty(f, v).objs.any(),
        (Op::Un(UnOp::Not), 0) => true,
        (Op::Bin(BinOp::SEq | BinOp::SNe | BinOp::Eq | BinOp::Ne), 0 | 1) => a.ty(f, g.args(v)[1 - i]).only(NULLISH),
        _ => false,
    }
}
/// How many groups an instruction needs to know of the result whose `groups` are its `i`th operand.
fn named_read(a: &Infer, all: &Records, f: FnId, g: &Func, v: V, i: usize, objs: &[Obj]) -> Option<u32> {
    match (g.op(v), i) {
        (Op::GetProp(n), 0) => all.position(objs, *n).map(|p| p + 1),
        _ => passes(a, f, g, v, i).then_some(0),
    }
}
/// The same for the result itself. `None` if it needs an array.
fn read(a: &Infer, all: &Records, f: FnId, g: &Func, v: V, i: usize, objs: &[Obj]) -> Option<u32> {
    let position = |x: V| match *g.op(x) {
        Op::Num(n) if n.get() >= 0.0 && n.get() < ibex4_abi::vm::NARGS as f64 && n.get().fract() == 0.0 => Some(n.get() as u32 + 1),
        _ => None,
    };
    match (g.op(v), i) {
        (Op::GetElem, 0) => position(g.args(v)[1]),
        (Op::GetProp(n), 0) => match a.p.atoms.bytes(*n) {
            b"index" => Some(1),
            b"input" => Some(0),
            b"groups" => objs.iter().all(|o| all.named.values().any(|n| n.0 == *o)).then_some(0),
            _ => None,
        },
        (Op::IterInit, 0) if !a.ty(f, v).objs.any() => Some(0),
        (Op::IterTake, 0) => position(g.args(v)[1]),
        (Op::IterClose, 0) => Some(0),
        _ => passes(a, f, g, v, i).then_some(0),
    }
}
