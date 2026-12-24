//! Decides where every value lives. A value that must survive a call goes either to a register that calls
//! preserve, whose old contents then have to be saved, or to a slot in the frame, from which it is reloaded where
//! it is next needed. Both are priced by how often the code runs, and the cheaper wins. Everything else is
//! coloured in dominance order.
//!
//! @ref LLP 0038#71-machine-code-our-own — frames and registers are where our emitter earns its place

use super::asm::Reg;
use super::prep::{folded, split_critical};
use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};

pub const NOREG: Reg = 255;
const GP_KEPT: [Reg; 8] = [19, 20, 21, 22, 23, 24, 25, 26];
const FP_KEPT: [Reg; 8] = [8, 9, 10, 11, 12, 13, 14, 15];
const GP_FREE: [Reg; 16] = [8, 9, 10, 11, 12, 13, 14, 15, 7, 6, 5, 4, 3, 2, 1, 0];
const FP_FREE: [Reg; 23] = [16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 7, 6, 5, 4, 3, 2, 1, 0];

pub struct Frame {
    pub reg: Vec<Reg>,
    /// Whether the frame exists at the end of each block.
    pub framed: Vec<bool>,
    pub size: i32,
    pub gp: Vec<Reg>,
    pub fp: Vec<Reg>,
    /// Where spilled values start, and where the variables of `try` statements do.
    pub slots: i32,
    pub vars: i32,
}

#[derive(Clone, PartialEq)]
pub struct Bits(Vec<u64>);
impl Bits {
    pub fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }
    pub fn has(&self, i: V) -> bool {
        self.0[i as usize / 64] >> (i % 64) & 1 != 0
    }
    pub fn add(&mut self, i: V) {
        self.0[i as usize / 64] |= 1 << (i % 64);
    }
    pub fn del(&mut self, i: V) {
        self.0[i as usize / 64] &= !(1 << (i % 64));
    }
    pub fn or(&mut self, o: &Bits) -> bool {
        let mut c = false;
        for (a, b) in self.0.iter_mut().zip(&o.0) {
            c |= *b & !*a != 0;
            *a |= b;
        }
        c
    }
    pub fn iter(&self) -> impl Iterator<Item = V> + '_ {
        self.0.iter().enumerate().flat_map(|(i, &w)| {
            let mut w = w;
            std::iter::from_fn(move || {
                (w != 0).then(|| {
                    let b = w.trailing_zeros();
                    w &= w - 1;
                    i as V * 64 + b
                })
            })
        })
    }
}

pub struct Live {
    pub ins: Vec<Bits>,
    pub outs: Vec<Bits>,
}
impl Live {
    pub fn new(f: &Func, skip: &[bool]) -> Live {
        let n = f.insts.len();
        let order = f.rpo();
        let mut ins = vec![Bits::new(n); f.blocks.len()];
        let mut outs = ins.clone();
        let mut again = true;
        while again {
            again = false;
            for &b in order.iter().rev() {
                let mut l = Bits::new(n);
                for s in f.b(b).term.succs() {
                    l.or(&ins[s as usize]);
                    let nth: Vec<usize> = f.b(s).preds.iter().enumerate().filter(|p| *p.1 == b).map(|p| p.0).collect();
                    for &v in f.b(s).insts.iter().take_while(|&&v| f.op(v) == &Op::Phi) {
                        for &k in &nth {
                            let x = f.args(v)[k];
                            if !skip[x as usize] {
                                l.add(x);
                            }
                        }
                    }
                }
                outs[b as usize] = l.clone();
                f.b(b).term.uses().iter().filter(|&&x| !skip[x as usize]).for_each(|&x| l.add(x));
                for &v in f.b(b).insts.iter().rev() {
                    l.del(v);
                    if f.op(v) != &Op::Phi {
                        f.args(v).iter().filter(|&&x| !skip[x as usize]).for_each(|&x| l.add(x));
                    }
                }
                again |= ins[b as usize].or(&l);
            }
        }
        Live { ins, outs }
    }
}

/// Values needed after some call that they were made before, and values that a handler needs.
fn crossing(f: &Func, live: &Live) -> (Bits, Bits) {
    let mut out = Bits::new(f.insts.len());
    let mut caught = Bits::new(f.insts.len());
    for b in f.rpo() {
        let mut l = live.outs[b as usize].clone();
        f.b(b).term.uses().iter().for_each(|&x| l.add(x));
        for &v in f.b(b).insts.iter().rev() {
            l.del(v);
            if f.op(v).calls() {
                out.or(&l);
            }
            if f.op(v) != &Op::Phi {
                f.args(v).iter().for_each(|&x| l.add(x));
            }
        }
        if let Term::Try(_, h) = f.b(b).term {
            caught.or(&live.ins[h as usize]);
        }
    }
    out.or(&caught);
    (out, caught)
}

/// Puts the frame's setup on every edge from a path that has no use for a frame to one that does. `whole` puts it at
/// the start instead.
fn place_frames(f: &mut Func, whole: bool) -> Vec<bool> {
    let needs = |f: &Func, b: B| f.b(b).handler.is_some() || matches!(f.b(b).term, Term::Try(..)) || f.b(b).insts.iter().any(|&v| f.op(v).calls() || matches!(f.op(v), Op::SlotLoad(_) | Op::SlotStore(_)));
    let order = f.rpo();
    let mut framed = vec![false; f.blocks.len()];
    let mut work: Vec<B> = order.iter().copied().filter(|&b| needs(f, b)).collect();
    while let Some(b) = work.pop() {
        if !std::mem::replace(&mut framed[b as usize], true) {
            work.extend(f.b(b).term.succs());
        }
    }
    let enter = |f: &mut Func, b: B| {
        let v = f.inst(Op::Enter, Default::default(), Rep::None, 0);
        let at = f.b(b).insts.iter().take_while(|&&v| matches!(f.op(v), Op::Phi | Op::Param(_))).count();
        f.bm(b).insts.insert(at, v);
    };
    // What a handler uses must be in the same place whichever way it was reached.
    if whole || framed[0] || order.iter().any(|&b| f.b(b).preds.len() > 1 && f.catches(b)) {
        enter(f, 0);
        return vec![true; f.blocks.len()];
    }
    for &s in &order {
        if !framed[s as usize] {
            continue;
        }
        let from: Vec<B> = f.b(s).preds.iter().copied().filter(|&p| !framed[p as usize]).collect();
        if from.is_empty() {
            continue;
        }
        if from.len() == f.b(s).preds.len() {
            enter(f, s);
            continue;
        }
        let mut seen = vec![];
        for p in from {
            if seen.contains(&p) {
                continue;
            }
            seen.push(p);
            for k in 0..f.b(p).term.succs().len() {
                if f.b(p).term.succs()[k] == s {
                    let n = f.split_edge(p, k);
                    framed.push(true);
                    debug_assert_eq!(framed.len(), n as usize + 1);
                    enter(f, n);
                }
            }
        }
    }
    framed
}

/// Renames values where the frame is set up, so that they can live elsewhere from there on.
fn split_at_frames(f: &mut Func) {
    let skip = folded(f);
    let live = Live::new(f, &skip);
    let (cross, _) = crossing(f, &live);
    let mut spots: Vec<(B, usize)> = vec![];
    for b in f.rpo() {
        if let Some(i) = f.b(b).insts.iter().position(|&v| f.op(v) == &Op::Enter) {
            if b != 0 {
                spots.push((b, i));
            }
        }
    }
    if spots.is_empty() {
        return;
    }
    let mut home = vec![NO_BLOCK; f.insts.len()];
    for b in f.rpo() {
        f.b(b).insts.iter().for_each(|&v| home[v as usize] = b);
    }
    // For each value, the copies made for it.
    let mut copies: FxHashMap<V, Vec<(B, V)>> = Default::default();
    for (b, i) in spots {
        let mut at = i + 1;
        // The block's own phis too: their moves come before the old contents of the registers are saved.
        let mut here: Vec<V> = f.b(b).insts[..i].to_vec();
        here.extend(live.ins[b as usize].iter());
        here.retain(|&v| cross.has(v));
        for v in here {
            let r = f.rep(v);
            let c = f.inst(Op::Copy, [v].as_slice().into(), r, 0);
            if let Some(&g) = f.range.get(&v) {
                f.range.insert(c, g);
            }
            f.bm(b).insts.insert(at, c);
            at += 1;
            copies.entry(v).or_default().push((b, c));
        }
    }
    let mut list: Vec<_> = copies.into_iter().collect();
    list.sort();
    for (v, defs) in list {
        let mut r = Repair::new(f.rep(v));
        defs.iter().for_each(|&(b, c)| {
            r.ends.insert(b, c);
        });
        r.ends.entry(home[v as usize]).or_insert(v);
        let copies: FxHashSet<V> = defs.iter().map(|x| x.1).collect();
        for b in f.rpo() {
            let old_len = f.insts.len();
            for u in f.b(b).insts.clone() {
                if u as usize >= old_len || copies.contains(&u) {
                    continue;
                }
                for k in 0..f.args(u).len() {
                    if f.args(u)[k] != v {
                        continue;
                    }
                    let w = if f.op(u) == &Op::Phi {
                        let p = f.b(b).preds[k];
                        r.at_end(f, p)
                    } else if home[v as usize] == b && !defs.iter().any(|d| d.0 == b) {
                        v
                    } else if let Some(d) = defs.iter().find(|d| d.0 == b) {
                        // Uses after the setup see the copy.
                        d.1
                    } else {
                        r.at_start(f, b)
                    };
                    f.insts[u as usize].a[k] = w;
                }
            }
            if f.b(b).term.uses().contains(&v) {
                let w = r.at_end(f, b);
                f.bm(b).term.map_uses(|x| if x == v { w } else { x });
            }
        }
    }
    f.trivial_phis();
    sweep(f);
}
/// Values kept in memory, and whether each is reloaded for every use rather than once after each call.
type Mem = FxHashMap<V, bool>;

struct Plan {
    /// Values that are in a register when a block starts.
    avail: Vec<Bits>,
    /// Values to load before entering a loop that has no calls.
    early: FxHashMap<B, Vec<V>>,
}
fn plan(f: &Func, mem: &Mem, d: &Dom, l: &Loops) -> Plan {
    let n = f.insts.len();
    let mut home = vec![NO_BLOCK; n];
    for &b in &d.order {
        f.b(b).insts.iter().for_each(|&v| home[v as usize] = b);
    }
    let mut early: FxHashMap<B, Vec<V>> = Default::default();
    let quiet: Vec<bool> = l.blocks.iter().map(|b| !b.iter().any(|&b| f.b(b).insts.iter().any(|&v| f.op(v).calls()))).collect();
    for i in 0..l.header.len() {
        if !quiet[i] || l.parent[i].is_some_and(|p| quiet[p]) {
            continue;
        }
        let out: Vec<B> = f.b(l.header[i]).preds.iter().copied().filter(|&p| !l.contains(i, p)).collect();
        let [p] = out[..] else { continue };
        let mut want: Vec<V> = vec![];
        for &b in &l.blocks[i] {
            let k = f.b(b);
            for x in k.insts.iter().flat_map(|&v| f.args(v)).copied().chain(k.term.uses()) {
                if mem.get(&x) == Some(&false) && !l.contains(i, home[x as usize]) && !want.contains(&x) {
                    want.push(x);
                }
            }
        }
        early.entry(p).or_default().extend(want);
    }
    let mut all = Bits::new(n);
    mem.iter().filter(|m| !m.1).for_each(|m| all.add(*m.0));
    let mut avail = vec![all.clone(); f.blocks.len()];
    avail[0] = Bits::new(n);
    let mut again = true;
    let mut outs = vec![all; f.blocks.len()];
    while again {
        again = false;
        for &b in &d.order {
            let mut a = if b == 0 { Bits::new(n) } else { outs[f.b(b).preds[0] as usize].clone() };
            for &p in &f.b(b).preds {
                a.0.iter_mut().zip(&outs[p as usize].0).for_each(|(x, y)| *x &= y);
            }
            // Nothing is in a register when a handler starts.
            if f.catches(b) {
                a = Bits::new(n);
            }
            avail[b as usize] = a.clone();
            walk(f, b, mem, &early, a, &mut |_, _, _| {}, &mut |end| {
                if outs[b as usize] != *end {
                    outs[b as usize] = end.clone();
                    again = true;
                }
            });
        }
    }
    Plan { avail, early }
}
/// Goes through a block in order, telling `load` each place where a value must be reloaded: before which
/// instruction (or the end), and which value.
fn walk(f: &Func, b: B, mem: &Mem, early: &FxHashMap<B, Vec<V>>, mut a: Bits, load: &mut dyn FnMut(usize, V, bool), end: &mut dyn FnMut(&Bits)) {
    let k = f.b(b);
    let mut need = |a: &mut Bits, at: usize, x: V| {
        if let Some(&hard) = mem.get(&x) {
            if hard {
                load(at, x, true);
            } else if !a.has(x) {
                load(at, x, false);
                a.add(x);
            }
        }
    };
    for (i, &v) in k.insts.iter().enumerate() {
        if f.op(v) != &Op::Phi {
            let mut seen: smallvec::SmallVec<[V; 4]> = Default::default();
            for &x in f.args(v) {
                if !seen.contains(&x) {
                    need(&mut a, i, x);
                    seen.push(x);
                }
            }
        }
        if f.op(v).calls() {
            a = Bits::new(f.insts.len());
        }
        if mem.get(&v) == Some(&false) {
            a.add(v);
        }
    }
    let n = k.insts.len();
    let mut last: Vec<V> = k.term.uses().to_vec();
    for s in k.term.succs() {
        for (i, _) in f.b(s).preds.iter().enumerate().filter(|p| *p.1 == b) {
            last.extend(f.b(s).insts.iter().take_while(|&&v| f.op(v) == &Op::Phi).map(|&v| f.args(v)[i]));
        }
    }
    last.extend(early.get(&b).into_iter().flatten());
    last.sort();
    last.dedup();
    for x in last {
        need(&mut a, n, x);
    }
    end(&a);
}

/// The place in the frame of each value kept there. A vector takes two.
fn slots(f: &Func, vals: &[V]) -> FxHashMap<V, u32> {
    let mut n = 0;
    vals.iter()
        .map(|&v| {
            let at = n;
            n += if f.rep(v) == Rep::Vec { 2 } else { 1 };
            (v, at)
        })
        .collect()
}

/// Values that came from a variable in the frame and can come from there again, because nothing else is put there as
/// long as they are needed. A handler may need them at any time, so those it needs aren't among them.
fn in_place(f: &Func, vals: &[V], live: &Live, caught: &Bits) -> FxHashMap<V, u16> {
    let mut stores: FxHashMap<u16, Vec<(B, usize)>> = Default::default();
    for b in f.rpo() {
        for (i, &v) in f.b(b).insts.iter().enumerate() {
            if let Op::SlotStore(n) = *f.op(v) {
                stores.entry(n).or_default().push((b, i));
            }
        }
    }
    let gone = |v: V, &(b, i): &(B, usize)| {
        let k = f.b(b);
        !live.outs[b as usize].has(v) && !k.term.uses().contains(&v) && !k.insts[i + 1..].iter().any(|&u| f.args(u).contains(&v))
    };
    let stays = |v: V, n: u16| !caught.has(v) && stores.get(&n).is_none_or(|s| s.iter().all(|at| gone(v, at)));
    vals.iter().filter_map(|&v| if let Op::SlotLoad(n) = *f.op(v) { stays(v, n).then_some((v, n)) } else { None }).collect()
}

/// Adds the stores and loads for values kept in memory. Returns how many slots they take, and which value each new
/// name stands for.
fn rewrite(f: &mut Func, mem: &Mem, d: &Dom, l: &Loops, live: &Live, caught: &Bits) -> (u32, FxHashMap<V, V>) {
    let mut stands: FxHashMap<V, V> = Default::default();
    if mem.is_empty() {
        return (0, stands);
    }
    let p = plan(f, mem, d, l);
    let mut vals: Vec<V> = mem.keys().copied().collect();
    vals.sort();
    let slot = slots(f, &vals);
    let again = in_place(f, &vals, live, caught);
    let mut fix: FxHashMap<V, Repair> = vals.iter().map(|&v| (v, Repair::new(f.rep(v)))).collect();
    // Uses that see whatever is in the register at the start of their block: instruction (or end), argument.
    let mut later: Vec<(B, Option<V>, usize, V)> = vec![];
    let mut early_ends: Vec<(B, V)> = vec![];
    for &b in &d.order {
        let mut loads: Vec<(usize, V, bool)> = vec![];
        walk(f, b, mem, &p.early, p.avail[b as usize].clone(), &mut |i, v, h| loads.push((i, v, h)), &mut |_| {});
        let old = std::mem::take(&mut f.bm(b).insts);
        let mut new = Vec::with_capacity(old.len() + loads.len());
        // The current name of each value: none means the block's start.
        let mut now: FxHashMap<V, Option<V>> = p.avail[b as usize].iter().map(|v| (v, None)).collect();
        let mut at = loads.into_iter().peekable();
        let mut saves = vec![];
        for i in 0..=old.len() {
            let v = old.get(i).copied();
            if v.is_none_or(|v| !matches!(f.op(v), Op::Phi | Op::Param(_) | Op::Enter)) {
                new.append(&mut saves);
            }
            let mut once: FxHashMap<V, V> = Default::default();
            while let Some(&(k, x, hard)) = at.peek() {
                if k != i {
                    break;
                }
                at.next();
                let r = f.rep(x);
                let c = f.inst(again.get(&x).map_or(Op::Reload(slot[&x]), |&n| Op::SlotLoad(n)), Default::default(), r, 0);
                stands.insert(c, x);
                new.push(c);
                if hard { once.insert(x, c); } else { now.insert(x, Some(c)); }
            }
            let Some(v) = v else {
                // The end: the branch, and what successors' phis take from here.
                let mut t = f.b(b).term.clone();
                let mut n = 0;
                t.map_uses(|x| {
                    n += 1;
                    match (mem.contains_key(&x), once.get(&x), now.get(&x)) {
                        (true, Some(&c), _) | (true, _, Some(&Some(c))) => c,
                        (true, _, _) => {
                            later.push((b, None, n - 1, x));
                            x
                        }
                        _ => x,
                    }
                });
                f.bm(b).term = t;
                for (x, c) in once {
                    early_ends.push((b, c));
                    fix.get_mut(&x).unwrap().ends.insert(b, c);
                }
                break;
            };
            if f.op(v) != &Op::Phi {
                for k in 0..f.args(v).len() {
                    let x = f.args(v)[k];
                    if !mem.contains_key(&x) {
                        continue;
                    }
                    match once.get(&x).copied().or(now.get(&x).copied().flatten()) {
                        Some(c) => f.insts[v as usize].a[k] = c,
                        None => later.push((b, Some(v), k, x)),
                    }
                }
            }
            if f.op(v).calls() {
                now.clear();
            }
            new.push(v);
            if let Some(&hard) = mem.get(&v) {
                if !again.contains_key(&v) {
                    let s = f.inst(Op::Spill(slot[&v]), [v].as_slice().into(), Rep::None, 0);
                    saves.push(s);
                }
                if !hard {
                    now.insert(v, Some(v));
                }
            }
        }
        f.bm(b).insts = new;
        for (x, c) in now {
            if let Some(c) = c {
                fix.get_mut(&x).unwrap().ends.insert(b, c);
            }
        }
    }
    // Phi arguments name the value at the end of each predecessor.
    for &b in &d.order {
        for v in f.b(b).insts.clone() {
            if f.op(v) != &Op::Phi {
                break;
            }
            for k in 0..f.args(v).len() {
                let x = f.args(v)[k];
                if let Some(r) = fix.get_mut(&x) {
                    let p = f.b(b).preds[k];
                    let w = r.at_end(f, p);
                    f.insts[v as usize].a[k] = w;
                }
            }
        }
    }
    for (b, u, k, x) in later {
        let w = fix.get_mut(&x).unwrap().at_start(f, b);
        match u {
            Some(u) => f.insts[u as usize].a[k] = w,
            None => {
                let mut n = 0;
                f.bm(b).term.map_uses(|y| {
                    n += 1;
                    if n - 1 == k { w } else { y }
                });
            }
        }
    }
    for (&x, r) in &fix {
        stands.extend(r.names().filter(|&v| v != x).map(|v| (v, x)));
    }
    f.trivial_phis();
    sweep(f);
    (vals.iter().map(|&v| if f.rep(v) == Rep::Vec { 2 } else { 1 }).sum(), stands)
}

/// Colours the values that survive calls with registers that calls preserve, for one register class.
struct Kept {
    cands: Vec<V>,
    cost: Vec<f64>,
    near: Vec<Bits>,
}
impl Kept {
    /// With `n` registers: which value gets which, and what the rest cost.
    fn colour(&self, n: usize, hints: &FxHashMap<V, Vec<V>>) -> (FxHashMap<V, usize>, f64) {
        let mut order: Vec<usize> = (0..self.cands.len()).collect();
        order.sort_by(|&a, &b| self.cost[b].total_cmp(&self.cost[a]).then(self.cands[a].cmp(&self.cands[b])));
        let mut out: FxHashMap<V, usize> = Default::default();
        let mut has: Vec<Bits> = vec![Bits::new(self.cands.len()); n];
        let mut left = 0.0;
        for i in order {
            let v = self.cands[i];
            let free = |c: usize| !self.near[i].0.iter().zip(&has[c].0).any(|(a, b)| a & b != 0);
            let hint = hints.get(&v).into_iter().flatten().filter_map(|x| out.get(x).copied()).find(|&c| free(c));
            match hint.or_else(|| (0..n).find(|&c| free(c))) {
                Some(c) => {
                    out.insert(v, c);
                    has[c].add(i as V);
                }
                None => left += self.cost[i],
            }
        }
        (out, left)
    }
}

/// What gives up its register for others: a value, which is loaded wherever it's used from then on, or the place where
/// values from different paths meet, which is in memory then.
#[derive(Clone, Copy, PartialEq)]
enum Give {
    Value(V),
    Meeting(V),
}
/// Lets values that meet at the start of a block do so in the frame: each way into it leaves its own there.
pub fn meet_in_memory(f: &mut Func, b: B, v: V) {
    let n = f.nslots;
    f.nslots += 1;
    for (k, x) in f.args(v).to_vec().into_iter().enumerate() {
        f.push(f.b(b).preds[k], Op::SlotStore(n), &[x], Rep::None, 0);
    }
    (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::SlotLoad(n), Default::default());
    f.bm(b).insts.retain(|&x| x != v);
    let at = f.b(b).insts.iter().take_while(|&&x| f.op(x) == &Op::Phi).count();
    f.bm(b).insts.insert(at, v);
}
/// Where more values meet than there are registers, those that are used least meet in memory from the start.
fn thin_out(f: &mut Func) -> bool {
    let room = |fp: bool| if fp { FP_KEPT.len() + FP_FREE.len() } else { GP_KEPT.len() + GP_FREE.len() };
    let meet = |f: &Func, b: B, fp: bool| -> Vec<V> {
        let phis = f.b(b).insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi);
        phis.filter(|&v| f.rep(v) != Rep::Vec && f.rep(v).float() == fp).collect()
    };
    let full: Vec<(B, bool)> = f.rpo().into_iter().flat_map(|b| [(b, false), (b, true)]).filter(|&(b, fp)| meet(f, b, fp).len() > room(fp)).collect();
    if full.is_empty() {
        return false;
    }
    let d = Dom::new(f);
    let freq = frequencies(f, &d, &Loops::new(f, &d));
    let mut uses: FxHashMap<V, f64> = Default::default();
    for &b in &d.order {
        let k = f.b(b);
        k.insts.iter().flat_map(|&v| f.args(v)).copied().chain(k.term.uses()).for_each(|x| *uses.entry(x).or_default() += freq[b as usize]);
    }
    for (b, fp) in full {
        let mut phis = meet(f, b, fp);
        phis.sort_by(|x, y| uses.get(x).unwrap_or(&0.0).total_cmp(uses.get(y).unwrap_or(&0.0)));
        phis.truncate(phis.len() - room(fp));
        phis.into_iter().for_each(|v| meet_in_memory(f, b, v));
    }
    true
}

pub fn allocate(f: &mut Func) -> Frame {
    split_critical(f);
    f.cleanup();
    f.compact();
    let named = f.insts.len();
    // Does the frame exist from the start?
    let mut early = thin_out(f);
    let mut whole = f.clone();
    let mut framed = place_frames(f, early);
    split_at_frames(f);
    let mut base = f.clone();
    let mut hard: FxHashSet<V> = Default::default();
    for tries in 0.. {
        // One at a time gives better code. But if there's no end to it, many give up their registers at once.
        match attempt(f, &hard, tries > 8) {
            Ok((reg, slots)) => {
                framed.resize(f.blocks.len(), false);
                // Running out of registers can put values in a frame that isn't there yet.
                if f.blocks.iter().zip(&framed).any(|(b, &x)| !x && b.insts.iter().any(|&v| matches!(f.op(v), Op::Spill(_) | Op::Reload(_)))) {
                    *f = whole.clone();
                    framed = place_frames(f, true);
                    base = f.clone();
                    hard.clear();
                    early = true;
                    continue;
                }
                let used = |set: &[Reg], fp: bool| -> Vec<Reg> {
                    let every = f.blocks.iter().any(|b| matches!(b.term, Term::Try(..)));
                    set.iter().copied().filter(|r| every || reg.iter().zip(&f.insts).any(|(x, i)| x == r && i.rep.float() == fp)).collect()
                };
                let (gp, fp) = (used(&GP_KEPT, false), used(&FP_KEPT, true));
                // The return address shares a pair with the first register.
                let saved = 8 * ((gp.len() + 1).next_multiple_of(2) + fp.len().next_multiple_of(2)) as i32;
                let vars = saved;
                let slots_at = vars + 8 * f.nslots as i32;
                let size = (slots_at + 8 * slots as i32 + 15) & !15;
                return Frame { reg, framed, size, gp, fp, slots: slots_at, vars };
            }
            Err(list) => {
                let mut again = false;
                for g in list {
                    match g {
                        Give::Value(v) => assert!(hard.insert(v), "{}: v{v} can't get a register\n{}", f.name, f.dump(&|a| a.to_string())),
                        Give::Meeting(v) => {
                            // Those that only setting up the frame late has made are gone when it exists from the start.
                            let ours = (v as usize) < named;
                            assert!(ours || !early, "{}: v{v} can't get a register\n{}", f.name, f.dump(&|a| a.to_string()));
                            if ours {
                                let b = whole.rpo().into_iter().find(|&b| whole.b(b).insts.contains(&v)).unwrap();
                                meet_in_memory(&mut whole, b, v);
                            }
                            hard.remove(&v);
                            again = true;
                        }
                    }
                }
                if again {
                    *f = whole.clone();
                    framed = place_frames(f, true);
                    base = f.clone();
                    hard.retain(|&v| early && (v as usize) < named);
                    early = true;
                } else {
                    *f = base.clone();
                }
            }
        }
    }
    unreachable!()
}

fn attempt(f: &mut Func, hard: &FxHashSet<V>, many: bool) -> Result<(Vec<Reg>, u32), Vec<Give>> {
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    let freq = frequencies(f, &d, &l);
    let skip = folded(f);
    let live = Live::new(f, &skip);
    let (cross, caught) = crossing(f, &live);
    let every: Mem = cross.iter().map(|v| (v, false)).chain(hard.iter().map(|&v| (v, true))).collect();
    let mut cost: FxHashMap<V, f64> = Default::default();
    let p = plan(f, &every, &d, &l);
    for &b in &d.order {
        let q = freq[b as usize];
        for &v in &f.b(b).insts {
            if cross.has(v) {
                *cost.entry(v).or_default() += q;
            }
        }
        walk(f, b, &every, &p.early, p.avail[b as usize].clone(), &mut |_, v, _| *cost.entry(v).or_default() += q, &mut |_| {});
    }
    let enters: f64 = d.order.iter().filter(|&&b| f.b(b).insts.iter().any(|&v| f.op(v) == &Op::Enter)).map(|&b| freq[b as usize]).sum();
    let protects = f.blocks.iter().any(|b| matches!(b.term, Term::Try(..)));
    let worth = worth(f, &live, &freq);
    // Values joined by phis and copies like to share a register.
    let mut hints: FxHashMap<V, Vec<V>> = Default::default();
    for &b in &d.order {
        for &v in &f.b(b).insts {
            if matches!(f.op(v), Op::Phi | Op::Copy) {
                for &x in f.args(v) {
                    hints.entry(v).or_default().push(x);
                    hints.entry(x).or_default().push(v);
                }
            }
        }
    }
    let mut fixed: FxHashMap<V, Reg> = Default::default();
    for fp in [false, true] {
        let cands: Vec<V> = cross.iter().filter(|&v| f.rep(v).float() == fp && !caught.has(v) && !hard.contains(&v) && f.rep(v) != Rep::Vec).collect();
        let k = interference(f, &live, &d, cands, &cost);
        let price = |n: usize| match (protects, fp, n) {
            (true, ..) | (_, _, 0) => 0.0,
            (_, false, n) => enters * (0.3 + (n - 1) as f64),
            (_, true, n) => enters * (n as f64 * 1.1 + (n % 2) as f64 * 0.4),
        };
        let mut best: Option<(f64, FxHashMap<V, usize>)> = None;
        for n in 0..=8 {
            let (c, left) = k.colour(n, &hints);
            let total = left + price(n);
            if best.as_ref().is_none_or(|b| total < b.0 - 1e-9) {
                best = Some((total, c));
            }
        }
        let set = if fp { &FP_KEPT } else { &GP_KEPT };
        fixed.extend(best.unwrap().1.into_iter().map(|(v, c)| (v, set[c])));
    }
    let mem: Mem = every.into_iter().filter(|(v, _)| !fixed.contains_key(v)).collect();
    let (slots, stands) = rewrite(f, &mem, &d, &l, &live, &caught);
    if cfg!(debug_assertions) {
        verify(f, "spilling");
    }
    // If a value has to give up its register, that means the one it was loaded for. Once is all it can do.
    let known = |v: V| stands.get(&v).copied().unwrap_or(v);
    colour(f, &fixed, &known, &|v| hard.contains(&known(v)), &|v| worth.get(known(v) as usize).copied().unwrap_or(0.0), many).map(|r| (r, slots))
}

/// How often each value is used, for each instruction that it's kept over: what a register for it is good for.
fn worth(f: &Func, live: &Live, freq: &[f64]) -> Vec<f64> {
    let n = f.insts.len();
    let (mut uses, mut long) = (vec![0.0; n], vec![1.0; n]);
    for b in f.rpo() {
        let (k, q) = (f.b(b), freq[b as usize]);
        let len = k.insts.len() as f64;
        live.outs[b as usize].iter().for_each(|v| long[v as usize] += len);
        let mut last = live.outs[b as usize].clone();
        let mut see = |x: V, at: f64, often: f64| {
            uses[x as usize] += often;
            if at >= 0.0 && !last.has(x) {
                last.add(x);
                long[x as usize] += at;
            }
        };
        k.term.uses().iter().for_each(|&x| see(x, len, q));
        for (i, &v) in k.insts.iter().enumerate().rev() {
            match f.op(v) {
                Op::Phi => f.args(v).iter().zip(&k.preds).for_each(|(&x, &p)| see(x, -1.0, freq[p as usize])),
                _ => f.args(v).iter().for_each(|&x| see(x, i as f64, q)),
            }
        }
        for (i, &v) in k.insts.iter().enumerate() {
            uses[v as usize] += q;
            long[v as usize] -= i as f64;
        }
    }
    uses.iter().zip(&long).map(|(u, l)| u / l.max(1.0)).collect()
}

fn interference(f: &Func, live: &Live, d: &Dom, cands: Vec<V>, cost: &FxHashMap<V, f64>) -> Kept {
    let index: FxHashMap<V, u32> = cands.iter().enumerate().map(|(i, &v)| (v, i as u32)).collect();
    let n = cands.len();
    let mut near = vec![Bits::new(n); n];
    for &b in &d.order {
        let mut l = Bits::new(n);
        for v in live.outs[b as usize].iter() {
            if let Some(&i) = index.get(&v) {
                l.add(i);
            }
        }
        let mut meet = |l: &Bits, i: u32| {
            near[i as usize].or(l);
            l.iter().for_each(|j| near[j as usize].add(i));
            near[i as usize].del(i);
        };
        for x in f.b(b).term.uses() {
            if let Some(&i) = index.get(&x) {
                l.add(i);
            }
        }
        let mut heads = vec![];
        for &v in f.b(b).insts.iter().rev() {
            if f.op(v) == &Op::Phi {
                if let Some(&i) = index.get(&v) {
                    l.add(i);
                    heads.push(i);
                }
                continue;
            }
            if let Some(&i) = index.get(&v) {
                l.del(i);
                meet(&l, i);
            }
            for x in f.args(v) {
                if let Some(&i) = index.get(x) {
                    l.add(i);
                }
            }
        }
        for i in heads {
            meet(&l, i);
        }
    }
    let cost = cands.iter().map(|v| cost.get(v).copied().unwrap_or(0.0)).collect();
    Kept { cands, cost, near }
}

/// Gives every value a register. On failure says what should be in memory instead, and isn't yet: the first that it
/// finds, or `many`. `known` gives the value that another name was made for.
fn colour(f: &Func, fixed: &FxHashMap<V, Reg>, known: &dyn Fn(V) -> V, given_up: &dyn Fn(V) -> bool, worth: &dyn Fn(V) -> f64, many: bool) -> Result<Vec<Reg>, Vec<Give>> {
    let skip = folded(f);
    let live = Live::new(f, &skip);
    let d = Dom::new(f);
    let mut reg = vec![NOREG; f.insts.len()];
    // Registers each value would like: where a call wants it, and where its phi or its copies are.
    let mut want: FxHashMap<V, Vec<Reg>> = Default::default();
    let mut web: Vec<V> = (0..f.insts.len() as V).collect();
    fn find(web: &mut [V], v: V) -> V {
        let mut r = v;
        while web[r as usize] != r {
            r = web[r as usize];
        }
        web[v as usize] = r;
        r
    }
    for &b in &d.order {
        for &v in &f.b(b).insts {
            match f.op(v) {
                Op::Phi | Op::Copy | Op::Conv(Conv::Zext) => {
                    for &x in f.args(v) {
                        if !skip[x as usize] && f.rep(x).float() == f.rep(v).float() {
                            let (x, y) = (find(&mut web, x), find(&mut web, v));
                            web[x as usize] = y;
                        }
                    }
                }
                op if op.calls() => {
                    for (x, r) in super::emit::arg_regs(f, v) {
                        want.entry(x).or_default().push(r);
                    }
                    want.entry(v).or_default().push(0);
                }
                Op::Param(k) => want.entry(v).or_default().extend(super::emit::param_place(f, *k)),
                _ => {}
            }
        }
        if let Term::Ret(Some(x)) = f.b(b).term {
            want.entry(x).or_default().push(0);
        }
    }
    let mut liked: FxHashMap<V, Vec<Reg>> = Default::default();
    let mut gives: Vec<Give> = vec![];
    // Names that have given up their registers. Without one, nothing after this is more than a search for others.
    let mut gone = Bits::new(f.insts.len());
    for &b in &d.order {
        let mut busy = [0u32; 2];
        let mut held: Vec<V> = vec![];
        for v in live.ins[b as usize].iter().filter(|&v| !gone.has(v)) {
            busy[f.rep(v).float() as usize] |= 1 << reg[v as usize];
            held.push(v);
        }
        // The last use of each value in the block.
        let mut dies: Vec<Vec<V>> = vec![vec![]; f.b(b).insts.len()];
        let mut l = live.outs[b as usize].clone();
        f.b(b).term.uses().iter().filter(|&&x| !skip[x as usize]).for_each(|&x| l.add(x));
        for (i, &v) in f.b(b).insts.iter().enumerate().rev() {
            if f.op(v) == &Op::Phi {
                continue;
            }
            for &x in f.args(v) {
                if !skip[x as usize] && !l.has(x) {
                    l.add(x);
                    dies[i].push(x);
                }
            }
        }
        let mut l = live.outs[b as usize].clone();
        f.b(b).term.uses().iter().for_each(|&x| l.add(x));
        let mut used_later = vec![false; f.b(b).insts.len()];
        for (i, &v) in f.b(b).insts.iter().enumerate().rev() {
            used_later[i] = l.has(v);
            if f.op(v) != &Op::Phi {
                f.args(v).iter().for_each(|&x| l.add(x));
            }
        }
        for (i, &v) in f.b(b).insts.iter().enumerate() {
            let c = f.rep(v).float() as usize;
            for &x in dies[i].iter().filter(|&&x| !gone.has(x)) {
                busy[f.rep(x).float() as usize] &= !(1 << reg[x as usize]);
                held.retain(|&h| h != x);
            }
            if skip[v as usize] {
                continue;
            }
            let w = find(&mut web, v);
            let r = match fixed.get(&v) {
                Some(&r) => Some(r),
                None => {
                    let free = |r: &Reg| busy[c] >> r & 1 == 0;
                    let set: &[Reg] = if c == 1 { &FP_FREE } else { &GP_FREE };
                    let ok = |r: &&Reg| free(r) && set.contains(r);
                    want.get(&v).into_iter().flatten().find(ok).or_else(|| liked.get(&w).into_iter().flatten().find(ok)).or_else(|| set.iter().find(ok)).copied()
                }
            };
            let r = match r {
                Some(r) => r,
                None => {
                    // The value for which a register does the least gives it up. Among those that meet at the start of
                    // this block that takes more than being loaded for each use: they have to meet somewhere else.
                    let meets = |h: V| f.op(v) == &Op::Phi && f.op(h) == &Op::Phi && known(h) == h && f.b(b).insts[..=i].contains(&h);
                    let far = held
                        .iter()
                        .copied()
                        .filter(|&h| (f.rep(h).float() as usize) == c && !fixed.contains_key(&h) && !f.args(v).contains(&h) && (!given_up(h) || meets(h)) && f.rep(h) != Rep::Vec)
                        .min_by(|&g, &h| worth(g).total_cmp(&worth(h)).then(g.cmp(&h)));
                    let give = match far {
                        Some(h) if meets(h) => Give::Meeting(h),
                        Some(h) => Give::Value(known(h)),
                        None if meets(v) => Give::Meeting(v),
                        None if !given_up(v) => Give::Value(known(v)),
                        // What the next block's meeting values take from here doesn't fit into registers all at once.
                        None => {
                            let mut next = vec![];
                            for s in f.b(b).term.succs() {
                                let k = f.b(s).preds.iter().position(|&p| p == b).unwrap();
                                next.extend(f.b(s).insts.iter().copied().take_while(|&p| f.op(p) == &Op::Phi).filter(|&p| (f.rep(p).float() as usize) == c && (f.args(p)[k] == v || held.contains(&f.args(p)[k]))));
                            }
                            let new = |p: &&V| !gives.contains(&Give::Meeting(**p)) && !gives.contains(&Give::Value(known(**p)));
                            match next.iter().find(new) {
                                Some(&p) if known(p) == p => Give::Meeting(p),
                                Some(&p) => Give::Value(known(p)),
                                None => Give::Value(known(v)),
                            }
                        }
                    };
                    if !gives.contains(&give) {
                        gives.push(give);
                    }
                    if !many {
                        return Err(gives);
                    }
                    match far {
                        Some(h) => {
                            gone.add(h);
                            held.retain(|&x| x != h);
                            busy[c] &= !(1 << reg[h as usize]);
                            reg[h as usize]
                        }
                        None => {
                            gone.add(v);
                            continue;
                        }
                    }
                }
            };
            assert!(busy[c] >> r & 1 == 0, "{}: v{v} and another value both want register {r}\n{}", f.name, f.dump(&|a| a.to_string()));
            reg[v as usize] = r;
            liked.entry(w).or_default().push(r);
            if used_later[i] {
                busy[c] |= 1 << r;
                held.push(v);
            }
        }
    }
    if gives.is_empty() { Ok(reg) } else { Err(gives) }
}

/// Follows every path and checks that each use finds its value in the register it was given, whatever moves,
/// spills and calls came before.
///
/// @ref LLP 0038#72-rules-for-the-optimizer — register assignment is checked, not trusted
pub fn check(f: &Func, fr: &Frame) {
    // What each register and slot holds: a value, or nothing that can be relied on.
    #[derive(Clone, PartialEq)]
    struct State {
        regs: [[V; 32]; 2],
        slots: Vec<V>,
        framed: bool,
    }
    const NOTHING: V = V::MAX;
    let nslots = f.insts.iter().filter_map(|i| if let Op::Spill(n) = i.op { Some(n as usize + 1) } else { None }).max().unwrap_or(0);
    let start = State { regs: [[NOTHING; 32]; 2], slots: vec![NOTHING; nslots], framed: false };
    let mut ins: Vec<Option<State>> = vec![None; f.blocks.len()];
    ins[0] = Some(start.clone());
    // The value a reload gives is the one that was spilled there.
    let order = f.rpo();
    let mut again = true;
    let mut last = false;
    while again || !last {
        last = !again;
        again = false;
        for &b in &order {
            let Some(mut s) = ins[b as usize].clone() else { continue };
            let k = f.b(b);
            let die = |m: String| -> ! { panic!("{}: registers are wrong in b{b}: {m}\n{}", f.name, f.dump(&|a| a.to_string())) };
            let holds = |s: &State, x: V| {
                let r = fr.reg[x as usize];
                r == NOREG || s.regs[f.rep(x).float() as usize][r as usize] == x
            };
            for &v in &k.insts {
                let i = &f.insts[v as usize];
                if i.op != Op::Phi {
                    if last {
                        for &x in &i.a {
                            if !holds(&s, x) {
                                die(format!("v{v} uses v{x}, which isn't in register {}", fr.reg[x as usize]));
                            }
                        }
                        if let Op::Reload(n) = i.op {
                            if s.slots[n as usize] == NOTHING {
                                die(format!("v{v} reloads slot {n}, which holds nothing"));
                            }
                        }
                        if (i.op.calls() || matches!(i.op, Op::Spill(_) | Op::Reload(_) | Op::SlotLoad(_) | Op::SlotStore(_))) && !s.framed {
                            die(format!("v{v} needs a frame"));
                        }
                        if i.op == Op::Enter && s.framed {
                            die(format!("v{v} makes a second frame"));
                        }
                    }
                    match i.op {
                        Op::Spill(n) => s.slots[n as usize] = i.a[0],
                        Op::Enter => s.framed = true,
                        _ => {}
                    }
                    if i.op.calls() {
                        (0..19).chain([30]).for_each(|r| s.regs[0][r] = NOTHING);
                        (0..8).chain(16..32).for_each(|r| s.regs[1][r] = NOTHING);
                    }
                }
                let r = fr.reg[v as usize];
                if r != NOREG {
                    let c = f.rep(v).float() as usize;
                    let kept = if c == 0 { (19..27).contains(&r) } else { (8..16).contains(&r) };
                    if last && kept && !s.framed && !(b == 0 && matches!(i.op, Op::Param(_)) && k.insts.iter().any(|&v| f.op(v) == &Op::Enter)) {
                        die(format!("v{v} is written to register {r} before its old contents are saved"));
                    }
                    s.regs[c][r as usize] = v;
                }
            }
            if last {
                if let Some(x) = k.term.uses().iter().find(|&&x| !holds(&s, x)) {
                    die(format!("the end uses v{x}, which isn't in its register"));
                }
                if s.framed != fr.framed[b as usize] {
                    die(format!("a frame is {} but should be {}", s.framed, fr.framed[b as usize]));
                }
            }
            for t in k.term.succs() {
                let mut out = s.clone();
                if matches!(k.term, Term::Try(_, h) if h == t) {
                    out.regs = start.regs;
                }
                let n = f.b(t).preds.iter().position(|&p| p == b).unwrap();
                let phis: Vec<V> = f.b(t).insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi).collect();
                for &v in &phis {
                    let x = f.args(v)[n];
                    if last && !holds(&s, x) {
                        die(format!("v{v} in b{t} takes v{x}, which isn't in its register"));
                    }
                }
                // Moves into a block's phis replace what those registers held.
                for &v in &phis {
                    if fr.reg[v as usize] != NOREG {
                        out.regs[f.rep(v).float() as usize][fr.reg[v as usize] as usize] = NOTHING;
                    }
                }
                let new = match &ins[t as usize] {
                    None => out,
                    Some(old) => {
                        let meet = |a: V, b: V| if a == b { a } else { NOTHING };
                        let mut m = old.clone();
                        for c in 0..2 {
                            for r in 0..32 {
                                m.regs[c][r] = meet(old.regs[c][r], out.regs[c][r]);
                            }
                        }
                        for (x, &y) in m.slots.iter_mut().zip(&out.slots) {
                            *x = meet(*x, y);
                        }
                        if last && old.framed != out.framed {
                            die(format!("b{t} is reached both with a frame and without"));
                        }
                        m
                    }
                };
                if ins[t as usize].as_ref() != Some(&new) {
                    ins[t as usize] = Some(new);
                    again = true;
                }
            }
        }
    }
}
