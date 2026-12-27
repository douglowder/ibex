//! The last changes before registers are assigned: comparisons join their branches, addresses join their loads,
//! constants move next to their uses, and returns are copied so that a path without a frame never needs one.

use super::{asm, emit};
use crate::ir::*;
use crate::opt::joins::leave;
use crate::rtsig::Rt;
use ibex4_abi as abi;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

/// The most comparisons in a chain. All of their operands are in registers at once.
const LINKS: usize = 6;

/// Gathers a condition made of comparisons into a chain that sets the flags once for all of them.
struct Gather<'a> {
    f: &'a Func,
    links: Vec<Link>,
    args: Args,
    /// Combined conditions that the chain takes the place of.
    inner: Vec<V>,
}
fn combined(f: &Func, v: V) -> bool {
    match f.op(v) {
        Op::Not => combined(f, f.args(v)[0]),
        Op::A(Alu::And | Alu::Or) => f.rep(v) == Rep::Bool,
        _ => false,
    }
}
impl Gather<'_> {
    /// `most` limits how many comparisons this takes in. What's left is a chain of its own.
    fn whole(&mut self, mut v: V, mut yes: bool, most: usize) {
        while self.f.op(v) == &Op::Not {
            (v, yes) = (self.f.args(v)[0], !yes);
        }
        let Op::A(k) = *self.f.op(v) else { return self.link(v, yes, true) };
        if !combined(self.f, v) || most < 2 {
            return self.link(v, yes, true);
        }
        self.inner.push(v);
        let (x, y) = (self.f.args(v)[0], self.f.args(v)[1]);
        // Only one side can be a chain. The other is a single test, or an answer worked out before.
        let (x, y) = if combined(self.f, y) && !combined(self.f, x) { (y, x) } else { (x, y) };
        self.whole(x, yes, most - 1);
        self.link(y, yes, (k == Alu::And) == yes);
    }
    fn link(&mut self, mut v: V, mut yes: bool, and: bool) {
        while self.f.op(v) == &Op::Not {
            (v, yes) = (self.f.args(v)[0], !yes);
        }
        let op = match self.f.op(v) {
            op @ (Op::Cmp(..) | Op::CmpK(..) | Op::Tag(_)) => {
                self.args.extend_from_slice(self.f.args(v));
                op.clone()
            }
            _ => {
                self.args.push(v);
                Op::CmpK(Cc::Ne, Rep::Bool, 0)
            }
        };
        self.links.push(Link { and, yes, op });
    }
}
/// Turns conditions that combine others into chains, from the outside in.
fn chains(f: &mut Func) {
    let mut n = uses(f);
    for b in f.rpo() {
        while let Term::Br(c, t, e) = f.b(b).term {
            if f.op(c) != &Op::Not {
                break;
            }
            let x = f.args(c)[0];
            n[c as usize] -= 1;
            n[x as usize] += 1;
            f.bm(b).term = Term::Br(x, e, t);
        }
        let gather = |f: &Func, v: V, n: &mut Vec<u32>| {
            let mut g = Gather { f, links: vec![], args: smallvec![], inner: vec![] };
            g.whole(v, true, LINKS);
            // What the chain takes the place of may not be needed any more.
            g.inner.iter().for_each(|&x| n[x as usize] = n[x as usize].saturating_sub(1));
            (Chain::from(g.links), g.args)
        };
        if let Term::Br(c, t, e) = f.b(b).term {
            if combined(f, c) {
                let (l, a) = gather(f, c, &mut n);
                f.bm(b).term = Term::BrAll(l, a, t, e);
            }
        }
        for v in f.b(b).insts.clone().into_iter().rev() {
            if n[v as usize] == 0 {
                continue;
            }
            let c = match f.op(v) {
                Op::Sel => f.args(v)[0],
                Op::A(_) => v,
                _ => continue,
            };
            if !combined(f, c) {
                continue;
            }
            let (l, mut a) = gather(f, c, &mut n);
            if c == v {
                n[v as usize] += 1;
            }
            f.insts[v as usize].op = if c == v {
                Op::All(l)
            } else {
                a.extend_from_slice(&f.insts[v as usize].a[1..]);
                Op::SelAll(l)
            };
            f.insts[v as usize].a = a;
        }
    }
}

/// Can the emitter multiply by this without a multiplication?
pub fn shifts(k: i64) -> bool {
    k > 0 && k & (k - 1) == 0 || k > 2 && (k - 1) & (k - 2) == 0
}
/// Multipliers are kept in registers, and what is added to a product becomes part of the multiplication.
fn factors(f: &mut Func) {
    let n = uses(f);
    let mut made: FxHashMap<(i64, Rep), V> = Default::default();
    for b in f.rpo() {
        for v in f.b(b).insts.clone() {
            let (rep, x) = (f.rep(v), f.args(v).first().copied());
            let (op, k) = match (f.op(v), x) {
                (&Op::AK(Alu::Mul, k), _) if !shifts(k) => (Alu::Mul, k),
                (&Op::AK(Alu::Add, k), Some(x)) if f.op(x) == &Op::A(Alu::Mul) && n[x as usize] == 1 => (Alu::Add, k),
                _ => continue,
            };
            let k = *made.entry((k, rep)).or_insert_with(|| {
                let k = f.inst(Op::I(k), smallvec![], rep, 0);
                let at = f.b(0).insts.iter().take_while(|&&v| matches!(f.op(v), Op::Param(_))).count();
                f.bm(0).insts.insert(at, k);
                k
            });
            let i = &mut f.insts[v as usize];
            i.op = Op::A(op);
            i.a.push(k);
        }
    }
}

// See LLP 0038.022 §2 — a select can use the flags of a single-use mask.
fn test(f: &Func, n: &[u32], c: V) -> Option<(Cc, i64, V)> {
    let &Op::CmpK(k @ (Cc::Eq | Cc::Ne), Rep::I32, 0) = f.op(c) else { return None };
    let a = f.args(c)[0];
    let &Op::AK(Alu::And, mask) = f.op(a) else { return None };
    if n[c as usize] != 1 || n[a as usize] != 1 || f.rep(a) != Rep::I32 || !(mask as u32).is_power_of_two() {
        return None;
    }
    let sense = if k == Cc::Ne { Cc::Has } else { Cc::Lacks };
    Some((sense, mask, f.args(a)[0]))
}

// See LLP 0038.026 §2 — CSINC adds one to the second choice in the result width.
fn increment(f: &Func, n: &[u32], rep: Rep, y: V) -> bool {
    matches!(rep, Rep::I32 | Rep::I64) && n[y as usize] == 1 && f.rep(y) == rep
        && f.op(y) == &Op::AK(Alu::Add, 1) && f.rep(f.args(y)[0]) == rep
}

fn fuse(f: &mut Func, testbit: bool, csinc: bool) {
    let n = uses(f);
    for b in 0..f.blocks.len() {
        // A comparison is repeated rather than kept, unless that would keep its operands instead.
        let near = |f: &Func, c: V| n[c as usize] == 1 || f.blocks[b].insts.contains(&c);
        if let Term::BrCmp(k @ (Cc::Eq | Cc::Ne), r, a, Err(0), t, e) = f.blocks[b].term {
            if let (Op::AK(Alu::And, m), 1) = (f.op(a), n[a as usize]) {
                f.blocks[b].term = Term::BrCmp(if k == Cc::Eq { Cc::Lacks } else { Cc::Has }, r, f.args(a)[0], Err(*m), t, e);
            }
        }
        if let Term::Br(c, t, e) = f.blocks[b].term {
            if near(f, c) {
                let a = f.args(c);
                let new = match f.op(c) {
                    Op::Cmp(k, r) => Some(Term::BrCmp(*k, *r, a[0], Ok(a[1]), t, e)),
                    Op::CmpK(k, r, x) => Some(Term::BrCmp(*k, *r, a[0], Err(*x), t, e)),
                    Op::Tag(k) => Some(Term::BrTag(*k, a[0], t, e)),
                    _ => None,
                };
                if let Some(t) = new {
                    f.blocks[b].term = t;
                }
            }
        }
        for v in f.blocks[b].insts.clone() {
            let i = f.insts[v as usize].clone();
            match i.op {
                Op::Sel => {
                    let (c, x, y) = (i.a[0], i.a[1], i.a[2]);
                    let k = f.insts[c as usize].clone();
                    if let Op::CmpK(cc, r, m) = k.op {
                        let bit = if testbit { test(f, &n, c) } else { None };
                        let (sense, mask, q) = bit.unwrap_or((cc, m, k.a[0]));
                        let inc = csinc && increment(f, &n, i.rep, y);
                        let last = if inc { f.args(y)[0] } else { y };
                        let t = &mut f.insts[v as usize];
                        t.op = Op::SelCmpK(sense, r, mask, inc);
                        t.a = smallvec![q, x, last];
                        continue;
                    }
                    let mut set = |op: Op, a: &[V]| {
                        f.insts[v as usize].op = op;
                        f.insts[v as usize].a = a.into();
                    };
                    match k.op {
                        Op::Cmp(c, r) => set(Op::SelCmp(c, r), &[k.a[0], k.a[1], x, y]),
                        Op::Tag(t) => set(Op::SelTag(t), &[k.a[0], x, y]),
                        _ => {}
                    }
                }
                Op::CallRt(Rt::flat) => f.insts[v as usize].op = Op::Flat,
                Op::CallRt(Rt::map_find) => f.insts[v as usize].op = Op::Find(false),
                Op::CallRt(Rt::map_find_text) => f.insts[v as usize].op = Op::Find(true),
                Op::PtrOf => {
                    if let Some(r) = f.int(i.a[0]) {
                        let i = &mut f.insts[v as usize];
                        i.op = Op::VmPtr(r as u32);
                        i.a.clear();
                    }
                }
                Op::Ld(m, 0, al) if f.op(i.a[0]) == &Op::PtrOf && n[i.a[0] as usize] == 1 => {
                    let r = f.args(i.a[0])[0];
                    f.insts[v as usize].op = Op::LdR(m, al);
                    f.insts[v as usize].a = smallvec![r];
                }
                Op::A(k @ (Alu::Add | Alu::Sub)) => {
                    let (x, y) = (i.a[0], i.a[1]);
                    let mul = |v: V| f.op(v) == &Op::A(Alu::Mul) && n[v as usize] == 1;
                    let new = if mul(y) { Some((f.args(y)[0], f.args(y)[1], x)) } else if k == Alu::Add && mul(x) { Some((f.args(x)[0], f.args(x)[1], y)) } else { None };
                    if let Some((p, q, r)) = new {
                        f.insts[v as usize].op = if k == Alu::Add { Op::MAdd } else { Op::MSub };
                        f.insts[v as usize].a = smallvec![p, q, r];
                    }
                }
                _ => {}
            }
        }
    }
}

/// Whether an instruction reads only the low half of its `k`th operand.
fn reads_low(f: &Func, v: V, k: usize) -> bool {
    let narrow = |r: Rep| !r.wide() && !r.float();
    let mine = narrow(f.rep(v));
    match f.op(v) {
        Op::A(_) | Op::AK(..) | Op::AShl(..) | Op::MAdd | Op::MSub => mine,
        Op::Not | Op::Conv(Conv::I2F | Conv::Sext | Conv::Low) => true,
        Op::Cmp(_, r) | Op::CmpK(_, r, _) => narrow(*r),
        Op::Sel => k == 0 || mine,
        Op::SelCmp(_, r) => if k < 2 { narrow(*r) } else { mine },
        Op::SelCmpK(_, r, ..) => if k == 0 { narrow(*r) } else { mine },
        Op::SelTag(_) => k > 0 && mine,
        Op::All(l) => chain_reads_low(l, k) == Some(true),
        Op::SelAll(l) => chain_reads_low(l, k).unwrap_or(mine),
        Op::St(m, ..) => k == 1 && m.size() <= 4 && *m != Mt::F32,
        Op::StX(m, _) => k == 2 && m.size() <= 4 && *m != Mt::F32,
        _ => false,
    }
}
/// The same for a chain. `None` for what comes after its operands.
fn chain_reads_low(l: &Chain, mut k: usize) -> Option<bool> {
    for x in l.iter() {
        let (n, r) = match x.op {
            Op::Cmp(_, r) => (2, r),
            Op::CmpK(_, r, _) => (1, r),
            _ => (1, Rep::Any),
        };
        if k < n {
            return Some(!r.wide() && !r.float());
        }
        k -= n;
    }
    None
}
/// Where only the name of a value has changed, or the half that isn't read, uses the value it came from.
fn rename(f: &mut Func) {
    let new = |f: &Func, mut v: V, low: bool| {
        loop {
            let x = match f.op(v) {
                Op::Copy | Op::Conv(Conv::Zext) => f.args(v)[0],
                Op::Conv(Conv::Low) | Op::RefOf if low => f.args(v)[0],
                _ => return v,
            };
            if f.op(x).constant() || f.rep(x).float() != f.rep(v).float() {
                return v;
            }
            v = x;
        }
    };
    for b in 0..f.blocks.len() {
        for v in f.blocks[b].insts.clone() {
            for k in 0..f.args(v).len() {
                let x = new(f, f.args(v)[k], reads_low(f, v, k));
                f.insts[v as usize].a[k] = x;
            }
        }
        let mut t = f.blocks[b].term.clone();
        let narrow = |r: Rep| !r.wide() && !r.float();
        let mut k = 0;
        let kind = t.clone();
        t.map_uses(|x| {
            let low = match &kind {
                Term::Br(..) => true,
                Term::BrCmp(_, r, ..) => narrow(*r),
                Term::BrAll(l, ..) => chain_reads_low(l, k) == Some(true),
                _ => false,
            };
            k += 1;
            new(f, x, low)
        });
        f.blocks[b].term = t;
    }
}

/// Arguments that registers have no room for are stored just before the call, and loaded where the function starts, so
/// that the two never need as many registers as there are arguments.
fn memory_args(f: &mut Func) {
    let kind = |f: &Func, x: V| if f.rep(x).float() { Mt::F64 } else { Mt::D };
    for b in f.rpo() {
        let mut out = vec![];
        let mut later = vec![];
        for v in std::mem::take(&mut f.bm(b).insts) {
            match *f.op(v) {
                Op::Param(k) => {
                    if let Err(off) = emit::param_place(f, k) {
                        let vm = f.inst(Op::VmPtr(0), smallvec![], Rep::Ptr, 0);
                        (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::Ld(kind(f, v), off as i32, Alias::Vm), smallvec![vm]);
                        later.extend([vm, v]);
                        continue;
                    }
                }
                Op::CallFn(_) => {
                    let mut keep = Args::new();
                    for (x, p) in f.args(v).to_vec().into_iter().zip(emit::arg_places(f, v)) {
                        let Err(off) = p else {
                            keep.push(x);
                            continue;
                        };
                        let vm = f.inst(Op::VmPtr(0), smallvec![], Rep::Ptr, 0);
                        out.extend([vm, f.inst(Op::St(kind(f, x), off as i32, Alias::Vm), smallvec![vm, x], Rep::None, 0)]);
                    }
                    f.insts[v as usize].a = keep;
                }
                _ => {}
            }
            if !matches!(f.op(v), Op::Param(_)) {
                out.append(&mut later);
            }
            out.push(v);
        }
        out.append(&mut later);
        f.bm(b).insts = out;
    }
}
/// Every edge whose ends both have other edges gets a block, so that there is a place for its moves.
/// A block that only gathers values on the way to another is left out: each way into it leads on with its own values.
/// They would be moved twice otherwise, with a jump in between.
fn passages(f: &mut Func) {
    let mut n = uses(f);
    for b in f.rpo() {
        let k = f.b(b).clone();
        let Term::Jmp(s) = k.term else { continue };
        let (phis, rest): (Vec<V>, Vec<V>) = k.insts.iter().partition(|&&v| f.op(v) == &Op::Phi);
        let cheap = |v: V| matches!(f.op(v), Op::Copy | Op::Conv(_) | Op::AK(Alu::Add | Alu::Sub, _));
        let to = f.b(s).clone();
        let once = to.preds.iter().filter(|&&p| p == b).count() == 1 && (0..k.preds.len()).all(|i| !k.preds[..i].contains(&k.preds[i]));
        if b == 0 || s == b || k.preds.len() < 2 || to.preds.len() < 2 || rest.len() > 2 || !rest.iter().all(|&v| cheap(v)) {
            continue;
        }
        if !once || k.handler != to.handler || f.catches(b) || f.catches(s) || k.preds.iter().any(|&p| p == b || matches!(f.b(p).term, Term::Try(..))) {
            continue;
        }
        let at = to.preds.iter().position(|&p| p == b).unwrap();
        let next: Vec<V> = to.insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi).collect();
        let here = |x: V| rest.iter().flat_map(|&v| f.args(v)).chain(next.iter().map(|&v| &f.args(v)[at])).filter(|&&y| y == x).count() as u32;
        if k.insts.iter().any(|&x| n[x as usize] != here(x)) {
            continue;
        }
        let gives: Vec<V> = next.iter().map(|&v| f.args(v)[at]).collect();
        f.bm(s).preds.remove(at);
        next.iter().for_each(|&v| { f.insts[v as usize].a.remove(at); });
        for (i, &p) in k.preds.iter().enumerate() {
            let mut now: FxHashMap<V, V> = phis.iter().map(|&v| (v, f.args(v)[i])).collect();
            let from = if f.b(p).term == Term::Jmp(b) {
                f.bm(p).term = Term::Jmp(s);
                p
            } else {
                let e = f.block();
                f.bm(p).term.map_succs(|t| if t == b { e } else { t });
                let m = f.bm(e);
                (m.term, m.preds, m.handler, m.cold) = (Term::Jmp(s), smallvec![p], k.handler, k.cold);
                e
            };
            for &v in &rest {
                let i = f.insts[v as usize].clone();
                let a: Args = i.a.iter().map(|x| now.get(x).copied().unwrap_or(*x)).collect();
                let x = f.push(from, i.op, &a, i.rep, i.pos);
                if let Some(&r) = f.range.get(&v) {
                    f.range.insert(x, r);
                }
                now.insert(v, x);
            }
            f.bm(s).preds.push(from);
            for (&v, x) in next.iter().zip(&gives) {
                let x = now.get(x).copied().unwrap_or(*x);
                f.insts[v as usize].a.push(x);
            }
        }
        f.bm(b).insts.clear();
        f.bm(b).preds.clear();
        f.bm(b).term = Term::Dead;
        n = uses(f);
    }
    f.cleanup();
    f.trivial_phis();
}
pub fn split_critical(f: &mut Func) {
    for b in f.rpo() {
        let s = f.b(b).term.succs();
        if s.len() < 2 {
            continue;
        }
        for (k, &t) in s.iter().enumerate() {
            // The unwinder goes straight to a handler.
            if f.b(t).preds.len() > 1 && !(k == 1 && matches!(f.b(b).term, Term::Try(..))) {
                f.split_edge(b, k);
            }
        }
    }
}
/// Nothing is in a register when a handler starts, so what differs between the ways to it goes through memory.
fn catch_phis(f: &mut Func) {
    for h in f.rpo() {
        if !f.catches(h) {
            continue;
        }
        for v in f.b(h).insts.clone().into_iter().filter(|&v| f.op(v) == &Op::Phi).collect::<Vec<V>>() {
            super::alloc::meet_in_memory(f, h, v);
        }
    }
}
/// Copies short endings into the blocks that lead to them.
fn copy_returns(f: &mut Func) {
    loop {
        let mut again = false;
        for r in f.rpo() {
            let k = f.b(r).clone();
            let short = k.insts.iter().filter(|&&v| f.op(v) != &Op::Phi).count() <= 2 && !k.insts.iter().any(|&v| f.op(v).calls());
            if !matches!(k.term, Term::Ret(_)) || k.preds.len() < 2 || !short {
                continue;
            }
            // Nothing after a return can use its values, so the copies need no phis.
            for (i, &p) in k.preds.iter().enumerate() {
                if !matches!(f.b(p).term, Term::Jmp(_)) {
                    continue;
                }
                let mut map: FxHashMap<V, V> = Default::default();
                let get = |map: &FxHashMap<V, V>, x: V| map.get(&x).copied().unwrap_or(x);
                for &v in &k.insts {
                    let i0 = f.insts[v as usize].clone();
                    if i0.op == Op::Phi {
                        map.insert(v, i0.a[i]);
                        continue;
                    }
                    let a: Args = i0.a.iter().map(|&x| get(&map, x)).collect();
                    let w = f.inst(i0.op, a, i0.rep, i0.pos);
                    f.bm(p).insts.push(w);
                    map.insert(v, w);
                }
                let mut t = k.term.clone();
                t.map_uses(|x| get(&map, x));
                f.bm(p).term = t;
                again = true;
            }
            f.cleanup();
        }
        if !again {
            return;
        }
    }
}

/// Where a constant is needed in a register, rather than as part of an instruction or of a move.
fn wants_register(f: &Func, v: V, k: usize, x: V) -> bool {
    let op = f.op(v);
    if let Some(n) = f.int(x) {
        if n == 0 {
            // Reads as zero from register 31, except where that means the stack pointer.
            return matches!(op, Op::Ld(..) | Op::St(..) | Op::LdX(..) | Op::StX(..) | Op::PtrOf | Op::Barrier(_) | Op::Flat | Op::Char | Op::Code | Op::LdR(..) | Op::AK(..) | Op::CmpK(..) | Op::SelCmpK(..)) && !matches!((op, k), (Op::St(..), 1) | (Op::StX(..), 2) | (Op::SelCmpK(..), 1 | 2));
        }
    }
    if let Op::Num(z) = f.op(x) {
        if z.0 == 0 && matches!((op, k), (Op::St(Mt::F64 | Mt::Raw, ..), 1) | (Op::StX(Mt::F64 | Mt::Raw, _), 2)) {
            return false;
        }
        if z.0 == 0 && k == 1 && matches!(op, Op::Cmp(_, Rep::F64) | Op::SelCmp(_, Rep::F64)) {
            return false;
        }
    }
    !matches!(op, Op::Phi) && !op.calls()
}

/// Gives every use of a constant its own copy nearby: before a loop when the loop has no calls, and otherwise at
/// the first use in each block or after each call.
fn place_constants(f: &mut Func) {
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    let quiet: Vec<bool> = l.blocks.iter().map(|b| !b.iter().any(|&b| f.b(b).insts.iter().any(|&v| f.op(v).calls()))).collect();
    // The outermost loop without calls around each block, and the block before it.
    let mut before: FxHashMap<usize, B> = Default::default();
    let mut outer: Vec<Option<usize>> = vec![None; f.blocks.len()];
    for &b in &d.order {
        let mut at = l.of[b as usize];
        while let Some(i) = at {
            if quiet[i] {
                outer[b as usize] = Some(i);
            }
            at = l.parent[i];
        }
    }
    for i in 0..l.header.len() {
        if quiet[i] && l.parent[i].is_none_or(|p| !quiet[p]) {
            let h = l.header[i];
            let out: Vec<B> = f.b(h).preds.iter().copied().filter(|&p| d.reachable(p) && !l.contains(i, p)).collect();
            if let [p] = out[..] {
                if f.b(p).term.succs().len() == 1 {
                    before.insert(i, p);
                }
            }
        }
    }
    let mut hoisted: FxHashMap<(B, V), V> = Default::default();
    for &b in &d.order {
        let spot = outer[b as usize].and_then(|i| before.get(&i).copied()).filter(|_| !f.b(b).cold);
        let mut here: FxHashMap<V, V> = Default::default();
        let old = std::mem::take(&mut f.bm(b).insts);
        let mut new = vec![];
        let term = f.b(b).term.clone();
        for step in old.into_iter().map(Some).chain([None]) {
            let args: Vec<V> = match step {
                Some(v) => f.args(v).to_vec(),
                None => term.uses().to_vec(),
            };
            let mut repl: Vec<V> = vec![];
            for (k, &x) in args.iter().enumerate() {
                let need = f.op(x).constant()
                    && match step {
                        Some(v) => wants_register(f, v, k, x),
                        None => !matches!(term, Term::Ret(_)) && !(f.int(x) == Some(0) && !matches!(term, Term::Table(..))) && !matches!((&term, f.op(x)), (Term::BrCmp(_, Rep::F64, _, Ok(y), ..), Op::Num(z)) if *y == x && z.0 == 0),
                    };
                if !need {
                    repl.push(x);
                    continue;
                }
                let i = f.insts[x as usize].clone();
                let c = match spot {
                    Some(p) => match hoisted.get(&(p, x)) {
                        Some(&c) => c,
                        None => {
                            let c = f.inst(i.op, smallvec![], i.rep, i.pos);
                            f.bm(p).insts.push(c);
                            hoisted.insert((p, x), c);
                            c
                        }
                    },
                    None => match here.get(&x) {
                        Some(&c) => c,
                        None => {
                            let c = f.inst(i.op, smallvec![], i.rep, i.pos);
                            new.push(c);
                            here.insert(x, c);
                            c
                        }
                    },
                };
                repl.push(c);
            }
            match step {
                Some(v) => {
                    f.insts[v as usize].a = repl.into();
                    if f.op(v).calls() {
                        here.clear();
                    }
                    new.push(v);
                }
                None => {
                    let mut it = repl.into_iter();
                    let mut t = term.clone();
                    t.map_uses(|_| it.next().unwrap());
                    f.bm(b).term = t;
                }
            }
        }
        // A block before a loop may already have been given constants for it.
        let add = std::mem::take(&mut f.bm(b).insts);
        new.extend(add);
        f.bm(b).insts = new;
    }
}

/// Values that need no register, because every use takes them as part of the instruction.
pub fn folded(f: &Func) -> Vec<bool> {
    let mut out: Vec<bool> = f.insts.iter().map(|i| i.op.constant() || matches!(i.op, Op::VmPtr(_)) || i.rep == Rep::None).collect();
    for b in &f.blocks {
        for &v in &b.insts {
            for (k, &x) in f.args(v).iter().enumerate() {
                match f.op(x) {
                    Op::VmPtr(o) => {
                        let ok = match f.op(v) {
                            Op::Ld(m, off, _) => reach(*m, *o, *off),
                            Op::St(m, off, _) if k == 0 => reach(*m, *o, *off),
                            _ => false,
                        };
                        out[x as usize] &= ok;
                    }
                    op if op.constant() => out[x as usize] &= !wants_register(f, v, k, x),
                    _ => {}
                }
            }
        }
        for x in b.term.uses() {
            let zero_ok = f.int(x) == Some(0) && !matches!(b.term, Term::Table(..)) || matches!((&b.term, f.op(x)), (Term::BrCmp(_, Rep::F64, _, Ok(y), ..), Op::Num(z)) if *y == x && z.0 == 0);
            if !matches!(b.term, Term::Ret(_)) && !zero_ok {
                out[x as usize] = false;
            }
            if matches!(f.op(x), Op::VmPtr(_)) {
                out[x as usize] = false;
            }
        }
    }
    out
}
/// Can the VM register reach this field in one instruction?
fn reach(m: Mt, base: u32, off: i32) -> bool {
    let at = base as i64 + off as i64;
    at >= 0 && at <= i32::MAX as i64 && asm::Asm::fits(super::emit::size(m, Rep::I64), at as i32)
}

/// Makes a string of characters that are in registers.
fn short(f: &mut Func, b: B, v: V, two: bool) {
    let (a, pos) = (f.insts[v as usize].a.clone(), f.insts[v as usize].pos);
    let mut e = |op: Op, a: &[V], rep: Rep| f.push(b, op, a, rep, pos);
    let p = e(Op::Alloc(abi::str_size(if two { 8 } else { 7 })), &[], Rep::Ptr);
    let (r, shape) = (e(Op::RefOf, &[p], Rep::Ref), e(Op::I(abi::shape::STR1 as i64), &[], Rep::I64));
    let (from, home) = (e(Op::AK(Alu::Add, abi::STR_DATA as i64), &[r], Rep::I32), e(Op::I(0), &[], Rep::I32));
    let (size, hash) = (a[1 + two as usize], a[2 + two as usize]);
    let mut put = |m: Mt, off: u32, x: V| e(Op::St(m, off as i32, Alias::Frozen), &[p, x], Rep::None);
    put(Mt::D, abi::H_SHAPE, shape);
    for (off, x) in [(abi::STR_LEN, size), (abi::STR_HASH, hash), (abi::STR_HOME, home), (abi::STR_FROM, from)] {
        put(Mt::W, off, x);
    }
    put(Mt::D, abi::STR_DATA, a[0]);
    if two {
        // A string of up to seven characters ends before the second word, and something has to be in the room that's left.
        let (less, hole) = (e(Op::CmpK(Cc::Lt, Rep::I32, 8), &[size], Rep::Bool), e(Op::I(abi::shape::HOLE as i64), &[], Rep::I64));
        let last = e(Op::Sel, &[less, hole, a[1]], Rep::I64);
        e(Op::St(Mt::D, abi::STR_LAST as i32, Alias::Frozen), &[p, last], Rep::None);
    }
    f.insts[v as usize].op = Op::RefOf;
    f.insts[v as usize].a = smallvec![p];
}
/// Gives the runtime the parts of a text: two strings in registers, and anything else where long argument lists go.
fn joins(f: &mut Func) {
    let n = uses(f);
    for b in 0..f.blocks.len() {
        if !f.blocks[b].insts.iter().any(|&v| matches!(f.op(v), Op::Join | Op::Short(_))) {
            continue;
        }
        for v in std::mem::take(&mut f.blocks[b].insts) {
            if let Op::Short(two) = *f.op(v) {
                short(f, b as B, v, two);
            }
            if f.op(v) == &Op::Join {
                let (a, pos) = (f.insts[v as usize].a.clone(), f.insts[v as usize].pos);
                for &x in a.iter().filter(|&&x| a.len() > 1 && n[x as usize] == 1) {
                    // It needn't be a string of its own.
                    let op = &mut f.insts[x as usize].op;
                    if *op == Op::CallRt(Rt::str_slice) {
                        *op = Op::CallRt(Rt::str_piece);
                    }
                }
                let reps: Vec<Rep> = a.iter().map(|&x| f.rep(x)).collect();
                let (rt, args) = match reps[..] {
                    [Rep::I32] => (Rt::int_to_str, a),
                    [Rep::F64] => (Rt::num_to_str, a),
                    [_] => (Rt::to_str, a),
                    [Rep::Ref, Rep::Ref] => (Rt::concat, a),
                    _ => {
                        leave(f, b as B, &a, pos);
                        let n = f.push(b as B, Op::I(a.len() as i64), &[], Rep::I32, pos);
                        (Rt::join, smallvec![n])
                    }
                };
                f.insts[v as usize].op = Op::CallRt(rt);
                f.insts[v as usize].a = args;
            }
            f.blocks[b].insts.push(v);
        }
    }
}

/// Works out what takes a loop variable's place after the variable was used for the last time, where nothing is in the
/// way. Then both can have the same register, and nothing has to be copied from turn to turn.
fn sink(f: &mut Func) {
    let l = Loops::new(f, &Dom::new(f));
    let mut home = vec![NO_BLOCK; f.insts.len()];
    (0..f.blocks.len()).for_each(|b| f.blocks[b].insts.iter().for_each(|&v| home[v as usize] = b as B));
    for (i, &h) in l.header.iter().enumerate() {
        let vars: Vec<V> = f.b(h).insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi).collect();
        let back: Vec<usize> = (0..f.b(h).preds.len()).filter(|&k| l.contains(i, f.b(h).preds[k])).collect();
        for &v in &vars {
            for &k in &back {
                let x = f.args(v)[k];
                let b = home[x as usize];
                let op = f.op(x);
                if b == NO_BLOCK || op.constant() || !pure(op) || matches!(op, Op::Phi | Op::Param(_) | Op::Ld(..) | Op::LdX(..) | Op::CallRt(_) | Op::Join | Op::Flat | Op::Char) || op.calls() {
                    continue;
                }
                let list = &f.b(b).insts;
                let at = |x: V| list.iter().position(|&y| y == x);
                let (from, last) = (at(x).unwrap(), list.iter().rposition(|&y| f.args(y).contains(&v)));
                let Some(to) = last.filter(|&n| n > from) else { continue };
                // It may be needed before that, or need another variable that has changed by then.
                let early = list[from + 1..=to].iter().any(|&y| f.args(y).contains(&x));
                let late = f.args(x).iter().any(|q| vars.contains(q) && back.iter().any(|&k| home[f.args(*q)[k] as usize] == b && at(f.args(*q)[k]).is_some_and(|n| n > from && n <= to)));
                if !early && !late && !f.b(b).term.uses().contains(&v) {
                    f.bm(b).insts[from..=to].rotate_left(1);
                }
            }
        }
    }
}

pub fn prep(f: &mut Func, testbit: bool, csinc: bool) {
    joins(f);
    f.cleanup();
    passages(f);
    chains(f);
    factors(f);
    fuse(f, testbit, csinc);
    rename(f);
    sweep(f);
    catch_phis(f);
    split_critical(f);
    copy_returns(f);
    memory_args(f);
    f.cleanup();
    f.trivial_phis();
    sink(f);
    place_constants(f);
    sweep(f);
    if cfg!(debug_assertions) {
        verify(f, "preparing for registers");
    }
}
