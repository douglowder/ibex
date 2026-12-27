//! Gives equal computations one value, replaces reads of memory with what is known to be there, and uses what each
//! branch proves in the code it leads to.

use super::effect::{Effect, Facts, root};
use super::fold::{self, R};
use crate::ir::*;
use crate::rtsig::Rt;
use ibex4_abi as abi;
use rustc_hash::FxHashMap;
use smallvec::{SmallVec, smallvec};

pub const NONE: V = V::MAX;

/// A place in memory: base, position if it isn't constant, offset.
pub type Loc = (Alias, Mt, V, V, i32);
#[derive(Clone, Default)]
pub struct Mem {
    pub at: FxHashMap<Loc, V>,
    /// Runtime calls that read which keys a `Map` or `Set` has.
    calls: FxHashMap<(Rt, Args), V>,
    /// Changes whenever the collector can have run.
    epoch: u32,
}
/// What a comparison of two values proved: the block where it holds, and the orders that remain possible.
type Order = SmallVec<[(B, u8); 2]>;

pub struct Values<'a> {
    pub f: &'a mut Func,
    pub facts: &'a Facts<'a>,
    pub d: Dom,
    /// What replaces each value.
    pub to: Vec<V>,
    pub home: Vec<B>,
    /// The position of each value in its block.
    seq: Vec<u32>,
    pub table: FxHashMap<(Op, Args, Rep), SmallVec<[V; 1]>>,
    ranges: Vec<Option<R>>,
    /// Narrower ranges that hold in a block and whatever it dominates.
    narrow: FxHashMap<V, SmallVec<[(B, R); 2]>>,
    orders: FxHashMap<(V, V), Order>,
    pub intcmp: bool,
    pub b: B,
    pub out: Vec<V>,
    consts: Vec<V>,
    /// Phis made for the current block.
    pub phis: Vec<V>,
    mem: Mem,
    pub ends: Vec<Option<Mem>>,
    live: Vec<bool>,
    pub done: Vec<bool>,
    born: FxHashMap<V, u32>,
    epochs: u32,
    /// What `assume` has added, so that it can be taken back.
    added: Vec<Result<V, (V, V)>>,
    pub changed: bool,
}

pub fn run(f: &mut Func, facts: &Facts) {
    simplify(f, facts, false)
}

pub fn simplify(f: &mut Func, facts: &Facts, intcmp: bool) {
    for _ in 0..4 {
        let mut again = once(f, facts, intcmp);
        f.cleanup();
        f.trivial_phis();
        again |= super::same::run(f);
        sweep(f);
        if !again {
            return;
        }
    }
}

fn once(f: &mut Func, facts: &Facts, intcmp: bool) -> bool {
    let (mut s, _) = number(f, facts, intcmp);
    s.finish();
    s.changed
}
/// Goes through the whole function. What is known at the end of each block can be asked for before it's finished.
pub fn walk<'a>(f: &'a mut Func, facts: &'a Facts) -> (Values<'a>, Loops) {
    number(f, facts, false)
}

fn number<'a>(f: &'a mut Func, facts: &'a Facts, intcmp: bool) -> (Values<'a>, Loops) {
    let d = Dom::new(f);
    let loops = Loops::new(f, &d);
    let (n, nb) = (f.insts.len(), f.blocks.len());
    // What each loop can change, including what the loops inside it can.
    let changes: Vec<Effect> = loops
        .blocks
        .iter()
        .map(|bs| {
            let mut e = Effect::default();
            bs.iter().for_each(|&b| f.b(b).insts.iter().for_each(|&v| e.add(&facts.of(f, v))));
            e
        })
        .collect();
    let mut s = Values {
        intcmp,
        facts,
        to: (0..n as V).collect(),
        home: vec![NO_BLOCK; n],
        seq: vec![0; n],
        table: Default::default(),
        ranges: vec![None; n],
        narrow: Default::default(),
        orders: Default::default(),
        b: 0,
        out: vec![],
        consts: vec![],
        phis: vec![],
        mem: Mem::default(),
        ends: vec![None; nb],
        live: vec![false; nb],
        done: vec![false; nb],
        born: Default::default(),
        epochs: 0,
        added: vec![],
        changed: false,
        d,
        f,
    };
    s.live[0] = true;
    for b in s.d.order.clone() {
        // A loop with two ways in may only be entered by the one that comes later.
        let hoped = |s: &Values| s.f.b(b).preds.iter().any(|&p| s.later(p, b) && !s.d.dominates(b, p));
        if s.live[b as usize] || hoped(&s) {
            let header = loops.of[b as usize].filter(|&l| loops.header[l] == b);
            s.block(b, header.map(|l| &changes[l]));
        }
    }
    (s, loops)
}

impl<'a> Values<'a> {
    // ----- looking things up -----
    pub fn find(&self, mut v: V) -> V {
        while self.to[v as usize] != v {
            v = self.to[v as usize];
        }
        v
    }
    /// What a value is here: a constant if only one is possible.
    pub fn val(&mut self, v: V) -> V {
        let w = self.find(v);
        // Where it's known which of two values was chosen, it's that one.
        if let (Op::Sel, &[c, x, y]) = (self.f.op(w), self.f.args(w)) {
            if let Some(yes) = self.known(c) {
                return self.val(if yes { x } else { y });
            }
        }
        let r = self.f.rep(w);
        if matches!(r, Rep::I32 | Rep::Bool | Rep::I64 | Rep::Ref) && !self.f.op(w).constant() {
            let (lo, hi) = self.range(w);
            if lo == hi {
                return self.int(lo, r);
            }
        }
        w
    }
    pub fn known(&mut self, v: V) -> Option<bool> {
        match self.range(v) {
            (0, 0) => Some(false),
            (1, 1) => Some(true),
            _ => None,
        }
    }
    pub fn range(&mut self, v: V) -> R {
        let mut r = self.base_range(v, 0);
        if let Some(n) = self.narrow.get(&v) {
            for &(b, (lo, hi)) in n {
                if self.d.dominates(b, self.b) {
                    r = (r.0.max(lo), r.1.min(hi));
                }
            }
        }
        // Code that can't run may believe anything.
        if r.0 > r.1 { (r.0, r.0) } else { r }
    }
    /// What the operation itself says.
    pub fn base_range(&mut self, v: V, depth: u32) -> R {
        if let Some(r) = self.ranges[v as usize] {
            return r;
        }
        if depth > 6 || self.home[v as usize] == NO_BLOCK && !self.f.op(v).constant() {
            return fold::full(self.f.rep(v));
        }
        let from = if fold::passes_range(self.f.op(v)) { self.f.insts[v as usize].a.clone() } else { smallvec![] };
        let mut of: SmallVec<[R; 4]> = smallvec![];
        for x in from {
            let x = self.find(x);
            of.push(self.base_range(x, depth + 1));
        }
        let r = fold::op_range(self.f, v, &of);
        self.ranges[v as usize] = Some(r);
        r
    }

    // ----- making values -----
    pub fn fresh(&mut self, op: Op, a: Args, rep: Rep) -> V {
        let v = self.f.inst(op, a, rep, 0);
        self.to.push(v);
        self.home.push(NO_BLOCK);
        self.seq.push(0);
        self.ranges.push(None);
        v
    }
    /// Constants are all kept in the first block. The back end puts copies where they're needed.
    pub fn constant(&mut self, op: Op, rep: Rep) -> V {
        let key = (op.clone(), smallvec![], rep);
        if let Some(v) = self.table.get(&key) {
            return v[0];
        }
        let v = self.fresh(op, smallvec![], rep);
        self.home[v as usize] = 0;
        self.consts.push(v);
        self.table.insert(key, smallvec![v]);
        v
    }
    pub fn int(&mut self, n: i64, rep: Rep) -> V {
        self.constant(Op::I(fold::norm(rep, n)), rep)
    }
    pub fn num(&mut self, x: f64) -> V {
        self.constant(Op::Num(F::new(if x.is_nan() { f64::NAN } else { x })), Rep::F64)
    }
    fn place(&mut self, v: V) {
        self.home[v as usize] = self.b;
        self.seq[v as usize] = self.out.len() as u32 + 1;
        self.out.push(v);
    }
    /// The simplest value equal to this computation. `me` is the instruction that asked for it, if there is one.
    pub fn make(&mut self, mut op: Op, mut a: Args, rep: Rep, me: Option<V>) -> V {
        // Each rule makes things simpler, so this ends soon. If two ever undo each other, any of the forms will do.
        for n in 0..64 {
            debug_assert!(n < 63, "{}: {op:?} is never done", self.f.name);
            match self.simplify(&op, &a, rep) {
                super::simplify::Step::Keep => break,
                super::simplify::Step::Is(v) => {
                    debug_assert_eq!(self.f.rep(v), rep, "{}: {op:?} became v{v} = {:?}", self.f.name, self.f.op(v));
                    self.changed = true;
                    return v;
                }
                super::simplify::Step::Now(o, b) => {
                    self.changed = true;
                    (op, a) = (o, b);
                }
            }
        }
        if op.constant() {
            return self.constant(op, rep);
        }
        self.unique(op, a, rep, me)
    }
    fn unique(&mut self, op: Op, a: Args, rep: Rep, me: Option<V>) -> V {
        let key = (op.clone(), a.clone(), rep);
        if let Some(list) = self.table.get(&key) {
            if let Some(&v) = list.iter().find(|&&v| self.d.dominates(self.home[v as usize], self.b)) {
                return v;
            }
        }
        let v = self.settle(op, a, rep, me);
        self.table.entry(key).or_default().push(v);
        v
    }
    /// Puts an instruction in the current block.
    pub fn settle(&mut self, op: Op, a: Args, rep: Rep, me: Option<V>) -> V {
        let v = match me {
            Some(v) => {
                self.f.insts[v as usize].op = op;
                self.f.insts[v as usize].a = a;
                v
            }
            None => self.fresh(op, a, rep),
        };
        self.place(v);
        if matches!(self.f.op(v), Op::Short(_)) || self.f.op(v) == &Op::Char && self.range(self.f.args(v)[0]).1 > 255 {
            // Making the string can start a collection.
            self.wipe(&Effect { collects: true, ..Default::default() });
        }
        v
    }
    pub fn e(&mut self, op: Op, a: &[V], rep: Rep) -> V {
        self.make(op, a.into(), rep, None)
    }

    // ----- what branches prove -----
    fn limit(&mut self, v: V, r: R) {
        if self.f.op(v).constant() {
            return;
        }
        self.push(v, r);
        // The same about what it was computed from.
        let (lo, hi) = self.range(v);
        let a = self.f.insts[v as usize].a.clone();
        match *self.f.op(v) {
            Op::Conv(Conv::Sext) => self.limit(a[0], (lo.max(i32::MIN as i64), hi.min(i32::MAX as i64))),
            Op::Conv(Conv::Zext) => {
                if self.range(a[0]).0 >= 0 || hi <= i32::MAX as i64 {
                    let all = fold::full(self.f.rep(a[0]));
                    self.limit(a[0], (lo.max(0), hi.min(all.1)));
                }
            }
            Op::AK(Alu::Add, k) => {
                // Only when the sum can't have wrapped.
                let (x, all) = (self.range(a[0]), fold::full(self.f.rep(v)));
                let fits = |n: i64| n.checked_add(k).is_some_and(|n| n >= all.0 && n <= all.1);
                if fits(x.0) && fits(x.1) {
                    self.limit(a[0], (lo.saturating_sub(k), hi.saturating_sub(k)));
                }
            }
            _ => {}
        }
    }
    fn push(&mut self, v: V, r: R) {
        self.narrow.entry(v).or_default().push((self.b, r));
        self.added.push(Ok(v));
    }
    /// Records that a condition is true or false in the current block and those it dominates.
    pub fn assume(&mut self, c: V, yes: bool) {
        self.push(c, (yes as i64, yes as i64));
        let a = self.f.insts[c as usize].a.clone();
        match *self.f.op(c) {
            Op::Not => self.assume(a[0], !yes),
            Op::A(Alu::And) if yes => a.iter().for_each(|&x| self.assume(x, true)),
            Op::A(Alu::Or) if !yes => a.iter().for_each(|&x| self.assume(x, false)),
            // What is of one kind isn't a constant of another.
            Op::Tag(t) => {
                let r = self.f.rep(a[0]);
                let t = match (r, t) {
                    _ if yes => t,
                    (Rep::Any, Tag::Ref) => Tag::Double,
                    (Rep::AnyI, Tag::Ref) => Tag::Int,
                    (Rep::Any, Tag::Double) | (Rep::AnyI, Tag::Int) => Tag::Ref,
                    _ => return,
                };
                if t != Tag::Ref {
                    for k in [abi::EMPTY, abi::UNDEF] {
                        let same = self.table.get(&(Op::CmpK(Cc::Eq, r, abi::reference(k) as i64), smallvec![a[0]], Rep::Bool)).cloned();
                        same.into_iter().flatten().for_each(|v| self.push(v, (0, 0)));
                    }
                }
            }
            Op::CmpK(c, r, k) if !r.float() => {
                let c = if yes { c } else { c.negate(false) };
                let x = self.range(a[0]);
                let r = match c {
                    Cc::Eq => (k, k),
                    Cc::Ne if x.0 == k => (k + 1, x.1),
                    Cc::Ne if x.1 == k => (x.0, k - 1),
                    Cc::Lt => (x.0, k.saturating_sub(1)),
                    Cc::Le => (x.0, k),
                    Cc::Gt => (k.saturating_add(1), x.1),
                    Cc::Ge => (k, x.1),
                    // Below as unsigned numbers means not negative either.
                    Cc::Lo if k >= 0 => (0, k - 1),
                    Cc::Ls if k >= 0 => (0, k),
                    Cc::Hs if k >= 0 && x.0 >= 0 => (k, x.1),
                    Cc::Hi if k >= 0 && x.0 >= 0 => (k + 1, x.1),
                    _ => return,
                };
                self.limit(a[0], r);
            }
            Op::Cmp(c, r) if !r.float() => {
                let c = if yes { c } else { c.negate(false) };
                let (x, y) = (self.range(a[0]), self.range(a[1]));
                let plain = x.0 >= 0 && y.0 >= 0;
                let c = match c {
                    Cc::Lo | Cc::Ls if y.0 >= 0 => {
                        self.limit(a[0], (0, x.1));
                        fold::signed(c)
                    }
                    Cc::Hi | Cc::Hs if x.0 >= 0 => {
                        self.limit(a[1], (0, y.1));
                        fold::signed(c)
                    }
                    c if plain => fold::signed(c),
                    c => c,
                };
                let Some(m) = fold::orders(c) else { return };
                self.orders.entry((a[0], a[1])).or_default().push((self.b, m));
                self.added.push(Err((a[0], a[1])));
                let (lo, hi) = match c {
                    Cc::Lt => ((x.0, y.1.saturating_sub(1)), (x.0.saturating_add(1), y.1)),
                    Cc::Le => ((x.0, y.1), (x.0, y.1)),
                    Cc::Gt => ((y.0.saturating_add(1), x.1), (y.0, x.1.saturating_sub(1))),
                    Cc::Ge => ((y.0, x.1), (y.0, x.1)),
                    Cc::Eq => ((x.0.max(y.0), x.1.min(y.1)), (x.0.max(y.0), x.1.min(y.1))),
                    _ => return,
                };
                self.limit(a[0], (x.0.max(lo.0), x.1.min(lo.1)));
                self.limit(a[1], (y.0.max(hi.0), y.1.min(hi.1)));
            }
            _ => {}
        }
    }
    /// The answer to a comparison, from ranges and from earlier comparisons of the same values.
    pub fn compare(&mut self, c: Cc, x: V, y: V) -> Option<bool> {
        let (rx, ry) = (self.range(x), self.range(y));
        if let Some(b) = fold::decide(c, rx, ry) {
            return Some(b);
        }
        let c = if rx.0 >= 0 && ry.0 >= 0 { fold::signed(c) } else { c };
        let m = fold::orders(c)?;
        let flip = |m: u8| (m & 2) | (m & 1) << 2 | m >> 2;
        let mut can = 7;
        for (key, back) in [((x, y), false), ((y, x), true)] {
            for &(b, o) in self.orders.get(&key).into_iter().flatten() {
                if self.d.dominates(b, self.b) {
                    can &= if back { flip(o) } else { o };
                }
            }
        }
        if can & !m == 0 { Some(true) } else if can & m == 0 { Some(false) } else { None }
    }

    // ----- memory -----
    /// Can two addresses not be in the same object?
    fn apart(&self, p: V, q: V) -> bool {
        let (p, q) = (root(self.f, p), root(self.f, q));
        if p == q {
            return false;
        }
        let new = |v: V| matches!(self.f.op(v), Op::Alloc(_));
        // A value that existed before an object was made can't refer to it.
        let before = |x: V, a: V| {
            let (hx, ha) = (self.home[x as usize], self.home[a as usize]);
            self.f.op(x).constant() || hx != NO_BLOCK && ha != NO_BLOCK && if hx == ha { self.seq[x as usize] < self.seq[a as usize] } else { self.d.dominates(hx, ha) }
        };
        new(p) && new(q) || new(p) && before(q, p) || new(q) && before(p, q)
    }
    fn wipe(&mut self, e: &Effect) {
        if e.collects {
            self.epochs += 1;
            self.mem.epoch = self.epochs;
        }
        if e.nothing() {
            return;
        }
        self.mem.at.retain(|k, _| !e.changes(k.0));
        if e.changes(Alias::Keys) {
            self.mem.calls.clear();
        }
    }
    /// The base and offset of an address, as far as it can be followed.
    pub fn address(&self, mut p: V, mut off: i32) -> (V, i32) {
        while let Op::AK(Alu::Add, k) = *self.f.op(p) {
            let Ok(n) = i32::try_from(off as i64 + k) else { break };
            (p, off) = (self.f.args(p)[0], n);
        }
        (p, off)
    }
    /// The string that was made flat to get the one at this address.
    fn flat(&self, p: V) -> Option<V> {
        let r = self.f.args(p).first().filter(|_| self.f.op(p) == &Op::PtrOf)?;
        (self.f.op(*r) == &Op::CallRt(Rt::flat)).then(|| self.f.args(*r)[0])
    }
    /// What is at an offset in a string that is known, or that is known to be one character.
    fn known_text(&mut self, p: V, m: Mt, off: i32) -> Option<V> {
        let r = self.f.args(p).first().copied().filter(|_| self.f.op(p) == &Op::PtrOf)?;
        match (self.f.op(r).clone(), off as u32, m) {
            (Op::I(at), abi::STR_LEN, Mt::W) => {
                let n = self.facts.im.narrow(at)?.len() as i64;
                Some(self.int(n, Rep::I32))
            }
            (Op::I(at), abi::STR_FROM, Mt::W) => {
                self.facts.im.narrow(at)?;
                Some(self.int(at + abi::STR_DATA as i64, Rep::Ref))
            }
            (Op::Short(two), at @ (abi::H_SHAPE | abi::STR_LEN | abi::STR_HASH), Mt::W) => Some(match at {
                abi::H_SHAPE => self.int(abi::shape::STR1 as i64, Rep::I32),
                abi::STR_LEN => self.f.args(r)[1 + two as usize],
                _ => self.f.args(r)[2 + two as usize],
            }),
            (Op::Short(two), at @ (abi::STR_DATA | abi::STR_LAST), Mt::D) if two || at == abi::STR_DATA => Some(self.f.args(r)[(at == abi::STR_LAST) as usize]),
            (Op::Char, abi::STR_LEN, Mt::W) => Some(self.int(1, Rep::I32)),
            // Its first characters, whose place has been loaded from it.
            (Op::Ld(Mt::W, from, _), at @ (0 | 8), Mt::D) if from == abi::STR_FROM as i32 => {
                let r = self.f.args(self.f.args(r)[0]).first().copied()?;
                let x = self.f.args(r).get(at as usize / 8).copied()?;
                match self.f.op(r) {
                    Op::Short(two) if *two || at == 0 => Some(x),
                    Op::Char if at == 0 => Some(self.e(Op::Conv(Conv::Zext), &[x], Rep::I64)),
                    _ => None,
                }
            }
            (Op::Char, abi::H_SHAPE, Mt::W) => {
                let c = self.f.args(r)[0];
                let one = self.e(Op::CmpK(Cc::Lo, Rep::I32, 256), &[c], Rep::Bool);
                let (x, y) = (self.int(abi::shape::STR1 as i64, Rep::I32), self.int(abi::shape::STR2 as i64, Rep::I32));
                Some(self.e(Op::Sel, &[one, x, y], Rep::I32))
            }
            _ => None,
        }
    }
    /// Characters of a string that is a word in a register, from a position on.
    fn in_word(&mut self, m: Mt, p: V, i: V, off: i32) -> Option<V> {
        // The word behind the address where the characters of such a string start.
        let of = |p: V| {
            let arg = |v: V, ok: fn(&Op) -> bool| ok(self.f.op(v)).then(|| self.f.args(v)[0]);
            let r = arg(arg(p, |op| *op == Op::PtrOf)?, |op| matches!(op, Op::Ld(Mt::W, from, _) if *from == abi::STR_FROM as i32))?;
            arg(arg(r, |op| *op == Op::PtrOf)?, |op| *op == Op::Short(false))
        };
        let (word, i) = match (self.f.op(p), self.f.args(p)) {
            _ if i != NONE => (of(p)?, Some(i)),
            (Op::A(Alu::Add), &[x, y]) if off == 0 => of(x).map(|w| (w, Some(y))).or_else(|| Some((of(y)?, Some(x))))?,
            _ => (of(p)?, None),
        };
        let by = match i {
            Some(i) if self.range(i).0 >= 0 && self.range(i).1 < 8 => {
                let i = if self.f.rep(i).wide() { i } else { self.e(Op::Conv(Conv::Zext), &[i], Rep::I64) };
                self.e(Op::AK(Alu::Shl, 3), &[i], Rep::I64)
            }
            None if (0..8).contains(&off) => self.int(8 * off as i64, Rep::I64),
            _ => return None,
        };
        let x = self.e(Op::A(Alu::Shr), &[word, by], Rep::I64);
        if m == Mt::D {
            return Some(x);
        }
        let x = self.e(Op::AK(Alu::And, 255), &[x], Rep::I64);
        (m == Mt::U8).then(|| self.e(Op::Conv(Conv::Low), &[x], Rep::I32))
    }
    fn load(&mut self, op: Op, a: Args, rep: Rep, v: V) -> V {
        let (op, a, loc) = match op {
            Op::LdX(m, al) => match self.f.int(a[1]) {
                Some(i) if (0..1 << 24).contains(&i) => {
                    let (p, off) = self.address(a[0], i as i32 * m.size() as i32);
                    (Op::Ld(m, off, al), smallvec![p], (al, m, p, NONE, off))
                }
                _ => (op, a.clone(), (al, m, a[0], a[1], 0)),
            },
            Op::Ld(m, off, al) => {
                let (mut p, off) = self.address(a[0], off);
                // A rope is as long as the text that takes its place.
                while let (abi::STR_LEN, Mt::W, Some(x)) = (off as u32, m, self.flat(p)) {
                    p = self.e(Op::PtrOf, &[x], Rep::Ptr);
                }
                (Op::Ld(m, off, al), smallvec![p], (al, m, p, NONE, off))
            }
            _ => unreachable!(),
        };
        if let (NONE, Some(x)) = (loc.3, self.known_text(loc.2, loc.1, loc.4)) {
            return x;
        }
        if let (Alias::Frozen, Some(x)) = (loc.0, if matches!(loc.1, Mt::D | Mt::U8) { self.in_word(loc.1, loc.2, loc.3, loc.4) } else { None }) {
            return x;
        }
        if let Some(&x) = self.mem.at.get(&loc) {
            let x = self.find(x);
            if self.f.rep(x) == rep {
                return x;
            }
            if self.f.rep(x).wide() == rep.wide() && !self.f.rep(x).float() && !rep.float() {
                return self.make(Op::Copy, smallvec![x], rep, Some(v));
            }
        }
        // Half of what was written there in one go.
        if let (Mt::W, NONE) = (loc.1, loc.3) {
            for (off, high) in [(loc.4, false), (loc.4 - 4, true)] {
                let Some(&x) = self.mem.at.get(&(loc.0, Mt::D, loc.2, NONE, off)) else { continue };
                let mut x = self.find(x);
                if self.f.rep(x) == Rep::I64 {
                    if high {
                        x = self.e(Op::AK(Alu::Shr, 32), &[x], Rep::I64);
                    }
                    return self.make(Op::Conv(Conv::Low), smallvec![x], rep, Some(v));
                }
            }
        }
        if loc.0 == Alias::Frozen {
            return self.unique(op, a, rep, Some(v));
        }
        self.settle(op, a, rep, Some(v));
        self.mem.at.insert(loc, v);
        v
    }
    fn store(&mut self, op: Op, a: Args, v: V) {
        let (op, a, loc, x) = match op {
            Op::StX(m, al) => match self.f.int(a[1]) {
                Some(i) if (0..1 << 24).contains(&i) => {
                    let (p, off) = self.address(a[0], i as i32 * m.size() as i32);
                    (Op::St(m, off, al), smallvec![p, a[2]], (al, m, p, NONE, off), a[2])
                }
                _ => {
                    let x = a[2];
                    let loc = (al, m, a[0], a[1], 0);
                    (op, a, loc, x)
                }
            },
            Op::St(m, off, al) => {
                let (p, off) = self.address(a[0], off);
                (Op::St(m, off, al), smallvec![p, a[1]], (al, m, p, NONE, off), a[1])
            }
            _ => unreachable!(),
        };
        let (al, m, p, i, off) = loc;
        // The length and the storage of an array are written together.
        let also = if let (Mt::D, Alias::ArrLen(c)) = (m, al) { Some(Alias::ArrStore(c)) } else { None };
        let size = m.size() as i32;
        if al == Alias::Keys {
            self.mem.calls.clear();
        }
        let gone: Vec<Loc> = self
            .mem
            .at
            .keys()
            .filter(|k| k.0.meets(al) || Some(k.0) == also)
            .filter(|k| {
                let clear = k.2 == p && k.3 == NONE && i == NONE && (k.4 >= off + size || off >= k.4 + k.1.size() as i32);
                !clear && !self.apart(k.2, p)
            })
            .copied()
            .collect();
        gone.iter().for_each(|k| { self.mem.at.remove(k); });
        self.settle(op, a, Rep::None, Some(v));
        match (m, self.f.op(x)) {
            (Mt::D, &Op::I(k)) if matches!(al, Alias::Shape | Alias::ArrLen(_)) => {
                let lo = self.int(k as u32 as i32 as i64, Rep::I32);
                self.mem.at.insert((al, Mt::W, p, NONE, off), lo);
                if let Some(c) = also {
                    let hi = self.int((k as u64 >> 32) as i64, Rep::Ref);
                    self.mem.at.insert((c, Mt::W, p, NONE, off + 4), hi);
                }
            }
            (Mt::W | Mt::D | Mt::F64 | Mt::Raw, _) => drop(self.mem.at.insert(loc, x)),
            _ => {}
        }
    }
    /// Does an edge come from a block that the walk hasn't got to?
    fn later(&self, p: B, b: B) -> bool {
        !self.done[p as usize] && self.d.reachable(p) && self.d.pos[p as usize] >= self.d.pos[b as usize]
    }
    /// What memory holds at the start of a block.
    fn enter(&mut self, b: B, changes: Option<&Effect>) {
        self.epochs += 1;
        self.mem = Mem { epoch: self.epochs, ..Default::default() };
        let preds = self.f.b(b).preds.clone();
        // The unwinder can arrive from anywhere in the region.
        if b == 0 || self.f.catches(b) {
            return;
        }
        // Edges that come later must be a loop's, whose changes are known.
        if preds.iter().any(|&p| self.later(p, b) && (changes.is_none() || !self.d.dominates(b, p))) {
            return;
        }
        let from: Vec<B> = preds.iter().copied().filter(|&p| self.done[p as usize] && self.f.b(p).term.succs().contains(&b)).collect();
        if from.is_empty() {
            return;
        }
        let mut m = self.ends[from[0] as usize].clone().unwrap();
        for &p in &from[1..] {
            let q = self.ends[p as usize].as_ref().unwrap();
            m.at.retain(|k, v| q.at.get(k) == Some(v));
            m.calls.retain(|k, v| q.calls.get(k) == Some(v));
            if m.epoch != q.epoch {
                m.epoch = self.epochs;
            }
        }
        self.mem = m;
        if let Some(e) = changes {
            self.wipe(e);
        }
    }

    // ----- the walk -----
    fn block(&mut self, b: B, changes: Option<&Effect>) {
        self.b = b;
        self.enter(b, changes);
        // What is known on the only way into a loop stays true inside it.
        let preds = self.f.b(b).preds.clone();
        let mut ways = preds.iter().filter(|&&p| self.d.reachable(p) && !self.d.dominates(b, p));
        if let (Some(&p), None) = (ways.next(), ways.next()) {
            self.arrive(p, b);
        }
        let insts = std::mem::take(&mut self.f.bm(b).insts);
        let count = insts.len();
        for v in insts {
            self.inst(v);
        }
        let mut t = std::mem::replace(&mut self.f.bm(b).term, Term::None);
        let old = t.clone();
        let mut uses = t.uses().iter().map(|&x| self.val(x)).collect::<Vec<V>>().into_iter();
        t.map_uses(|_| uses.next().unwrap());
        let t = self.end(t);
        self.changed |= t != old || count != self.out.len() + self.phis.len();
        for s in t.succs() {
            self.live[s as usize] = true;
        }
        self.f.bm(b).term = t;
        let mut list = std::mem::take(&mut self.phis);
        list.append(&mut self.out);
        self.f.bm(b).insts = list;
        self.ends[b as usize] = Some(std::mem::take(&mut self.mem));
        self.done[b as usize] = true;
    }
    /// What the only way into a block proves.
    fn arrive(&mut self, p: B, b: B) {
        match self.f.b(p).term.clone() {
            Term::Br(c, t, e) if t != e => self.assume(c, t == b),
            Term::Table(v, base, to, _) => {
                let hits: Vec<i64> = to.iter().enumerate().filter(|x| *x.1 == b).map(|x| base + x.0 as i64).collect();
                if let (Some(&lo), Some(&hi)) = (hits.first(), hits.last()) {
                    self.limit(v, (lo, hi));
                }
            }
            _ => {}
        }
    }
    fn same(&mut self, v: V, w: V) {
        if v == w {
            return;
        }
        self.to[v as usize] = w;
        // What was known about the old name holds wherever that was defined.
        if let Some(&r) = self.f.range.get(&v) {
            if !self.f.op(w).constant() {
                self.narrow.entry(w).or_default().push((self.b, r));
            }
        }
    }
    fn inst(&mut self, v: V) {
        let i = self.f.insts[v as usize].clone();
        if i.op == Op::Phi {
            return self.phi(v, i);
        }
        let a: Args = i.a.iter().map(|&x| self.val(x)).collect();
        if let Some(w) = self.answer(&i.op, &a) {
            return self.same(v, w);
        }
        match i.op {
            Op::I(_) | Op::Num(_) => {
                let w = self.constant(i.op, i.rep);
                self.same(v, w);
            }
            Op::Ld(..) | Op::LdX(..) => {
                let w = self.load(i.op, a, i.rep, v);
                self.same(v, w);
            }
            Op::St(..) | Op::StX(..) => self.store(i.op, a, v),
            Op::Barrier(off) => {
                // An object that has never been through a collection needs no record.
                let (p, off) = self.address(a[0], off);
                if self.born.get(&root(self.f, p)) != Some(&self.mem.epoch) {
                    self.settle(Op::Barrier(off), smallvec![p], i.rep, Some(v));
                }
            }
            Op::Alloc(_) => {
                self.settle(i.op, a, i.rep, Some(v));
                self.wipe(&Effect { collects: true, ..Default::default() });
                self.born.insert(v, self.mem.epoch);
            }
            Op::Join => {
                let n = self.out.len();
                let w = self.unique(i.op, a, i.rep, Some(v));
                self.same(v, w);
                if self.out.len() > n {
                    self.wipe(&Effect { collects: true, ..Default::default() });
                }
            }
            Op::CallRt(r) if !r.has('w') && !r.has('x') && (r.has('p') || r.has('r')) => {
                if r == Rt::flat && matches!(self.f.op(a[0]), Op::Char | Op::Short(_) | Op::I(_) | Op::RefOf | Op::CallRt(Rt::flat | Rt::str_slice)) {
                    return self.same(v, a[0]);
                }
                if r.has('p') {
                    let n = self.out.len();
                    let w = self.unique(i.op, a, i.rep, Some(v));
                    self.same(v, w);
                    if r.has('g') && self.out.len() > n {
                        self.wipe(&Effect { collects: true, ..Default::default() });
                    }
                    return;
                }
                let key = (r, a.clone());
                if let Some(&w) = self.mem.calls.get(&key) {
                    return self.same(v, self.find(w));
                }
                self.settle(i.op, a, i.rep, Some(v));
                let e = self.facts.of(self.f, v);
                self.wipe(&e);
                self.mem.calls.insert(key, v);
            }
            Op::CallRt(_) | Op::CallFn(_) | Op::Poll => {
                self.settle(i.op, a, i.rep, Some(v));
                let e = self.facts.of(self.f, v);
                self.wipe(&e);
            }
            Op::Param(_) | Op::SlotLoad(_) | Op::SlotStore(_) | Op::Caught => drop(self.settle(i.op, a, i.rep, Some(v))),
            op => {
                let w = self.make(op, a, i.rep, Some(v));
                self.same(v, w);
            }
        }
    }
    /// What a runtime function gives for arguments that are known.
    fn answer(&mut self, op: &Op, a: &Args) -> Option<V> {
        let Op::CallRt(r) = *op else { return None };
        match (r, self.f.int(*a.first()?)?) {
            // What isn't a number, a string or an object is one of the pseudo-objects.
            (Rt::to_number, k) => Some(match (k as u64 ^ abi::TAG_REF) as u32 {
                _ if k as u64 & abi::TAG_REF != abi::TAG_REF => return None,
                abi::UNDEF => self.num(f64::NAN),
                abi::NULL | abi::FALSE => self.num(0.0),
                abi::TRUE => self.num(1.0),
                _ => return None,
            }),
            _ => None,
        }
    }
    fn phi(&mut self, v: V, i: Inst) {
        let preds = self.f.b(self.b).preds.clone();
        // Values that arrive along edges that are never taken don't count.
        let mut a: Args = smallvec![];
        let mut one = None;
        let mut many = false;
        let mut open = false;
        for (&p, &x) in preds.iter().zip(&i.a) {
            let done = self.done[p as usize];
            if !done && (self.d.pos[p as usize] < self.d.pos[self.b as usize] || !self.d.reachable(p)) || done && !self.f.b(p).term.succs().contains(&self.b) {
                a.push(x);
                continue;
            }
            open |= !done;
            let y = if done { self.find(x) } else { x };
            a.push(y);
            if y != v {
                many |= one.is_some_and(|o| o != y);
                one = Some(y);
            }
        }
        if let (Some(x), false, false) = (one, many, open) {
            self.changed = true;
            return self.same(v, x);
        }
        let key = (Op::Phi, a.clone(), i.rep);
        if !open {
            if let Some(&w) = self.table.get(&key).into_iter().flatten().find(|&&w| self.home[w as usize] == self.b) {
                return self.same(v, w);
            }
            self.table.entry(key).or_default().push(v);
        }
        self.f.insts[v as usize].a = a;
        self.home[v as usize] = self.b;
        self.phis.push(v);
    }
    /// Makes a phi in the current block with one value for each way in, if they are all known by now.
    pub fn meet(&mut self, phi: V, rep: Rep, mut of: impl FnMut(&mut Self, V) -> Option<V>) -> Option<V> {
        let h = self.home[phi as usize];
        if h == NO_BLOCK || self.f.b(h).preds.iter().any(|&p| !self.done[p as usize]) {
            return None;
        }
        let from = self.f.insts[phi as usize].a.clone();
        let a: Args = from.iter().map(|&x| of(self, x)).collect::<Option<_>>()?;
        let key = (Op::Phi, a.clone(), rep);
        if let Some(&w) = self.table.get(&key).into_iter().flatten().find(|&&w| self.home[w as usize] == h) {
            return Some(w);
        }
        let v = self.fresh(Op::Phi, a, rep);
        self.home[v as usize] = h;
        if h == self.b {
            self.phis.push(v);
        } else {
            self.f.bm(h).insts.insert(0, v);
        }
        self.table.entry(key).or_default().push(v);
        Some(v)
    }

    fn end(&mut self, t: Term) -> Term {
        match t {
            Term::Br(c, x, y) => match self.known(c) {
                Some(b) => Term::Jmp(if b { x } else { y }),
                None if x == y => Term::Jmp(x),
                None if self.f.op(c) == &Op::Not => Term::Br(self.f.args(c)[0], y, x),
                None => Term::Br(c, x, y),
            },
            Term::Table(v, base, to, default) => {
                let (lo, hi) = self.range(v);
                let at = |n: i64| if n >= base && n - base < to.len() as i64 { Some(to[(n - base) as usize]) } else { default };
                let (first, last) = (lo.max(base), hi.min(base + to.len() as i64 - 1));
                let sure = lo >= base && hi < base + to.len() as i64;
                if lo == hi {
                    return at(lo).map_or(Term::Dead, Term::Jmp);
                }
                if first > last {
                    return default.map_or(Term::Dead, Term::Jmp);
                }
                let to: Vec<B> = to[(first - base) as usize..=(last - base) as usize].to_vec();
                let default = if sure { None } else { default };
                if to.iter().all(|&t| t == to[0]) && default.is_none_or(|d| d == to[0]) {
                    return Term::Jmp(to[0]);
                }
                Term::Table(v, first, to, default)
            }
            t => t,
        }
    }
    /// Works out what a loop's variable can be from the values that arrive at the top of the loop.
    fn around(&mut self, b: B, v: V) {
        let all = fold::full(self.f.rep(v));
        let old = self.base_range(v, 0);
        let (mut lo, mut hi) = (i64::MAX, i64::MIN);
        // The most it goes up or down by in one turn, when a turn does nothing else to it.
        let (mut up, mut down) = (0, 0);
        for (p, x) in self.f.b(b).preds.clone().into_iter().zip(self.f.insts[v as usize].a.clone()) {
            if !self.done[p as usize] || !self.f.b(p).term.succs().contains(&b) || x == v {
                continue;
            }
            // What is known at the end of that block, and what taking this way out of it proves.
            self.b = p;
            let n = self.added.len();
            if let Term::Br(c, t, e) = self.f.b(p).term {
                if t != e {
                    self.assume(c, t == b);
                }
            }
            let r = self.range(x);
            for a in self.added.split_off(n) {
                match a {
                    Ok(v) => drop(self.narrow.get_mut(&v).unwrap().pop()),
                    Err(k) => drop(self.orders.get_mut(&k).unwrap().pop()),
                }
            }
            match *self.f.op(x) {
                Op::AK(Alu::Add, k) if self.f.args(x)[0] == v && k >= 0 => {
                    up = up.max(k);
                    hi = hi.max(r.1);
                }
                Op::AK(Alu::Add, k) if self.f.args(x)[0] == v => {
                    down = down.min(k);
                    lo = lo.min(r.0);
                }
                _ => (lo, hi) = (lo.min(r.0), hi.max(r.1)),
            }
        }
        // Going up can't make it smaller, as long as it can't go past the end.
        if up > 0 && hi.checked_add(up).is_none_or(|n| n > all.1) {
            lo = all.0;
        }
        if down < 0 && lo.checked_add(down).is_none_or(|n| n < all.0) {
            hi = all.1;
        }
        let new = (lo.max(old.0), hi.min(old.1));
        if new.0 <= new.1 && new != old {
            self.f.range.insert(v, new);
            self.changed = true;
        }
    }
    pub fn finish(&mut self) {
        // Back edges were unknown when their phis were visited.
        for b in 0..self.f.blocks.len() {
            for k in 0..self.f.blocks[b].insts.len() {
                let v = self.f.blocks[b].insts[k];
                if self.f.op(v) == &Op::Phi {
                    let a: Args = self.f.args(v).iter().map(|&x| self.find(x)).collect();
                    self.f.insts[v as usize].a = a;
                }
            }
        }
        for b in self.d.order.clone() {
            for v in self.f.b(b).insts.clone() {
                if self.f.op(v) != &Op::Phi {
                    break;
                }
                if self.done[b as usize] && matches!(self.f.rep(v), Rep::I32 | Rep::I64) && self.f.b(b).preds.iter().any(|&p| self.d.pos[p as usize] >= self.d.pos[b as usize]) {
                    self.around(b, v);
                }
            }
        }
        for b in 0..self.f.blocks.len() {
            if !self.done[b] {
                self.f.blocks[b].insts.clear();
                self.f.blocks[b].term = Term::Dead;
            }
        }
        let at = self.f.b(0).insts.iter().position(|&v| !matches!(self.f.op(v), Op::Param(_))).unwrap_or(self.f.b(0).insts.len());
        let consts = std::mem::take(&mut self.consts);
        self.f.bm(0).insts.splice(at..at, consts);
    }
}
