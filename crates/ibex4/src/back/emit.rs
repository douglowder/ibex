//! Writes the machine code of one function.
//!
//! Compiled functions take arguments in x0 to x15 and d0 to d7, in order, and return in x0 or d0. They preserve
//! x19 to x26 and d8 to d15. x28 is the cage and x27 the next free byte. x16, x17 and d31 are scratch.
//!
//! @ref LLP 0038#71-machine-code-our-own — the calling convention and out-of-line slow paths

use super::alloc::{Frame, NOREG};
use super::asm::*;
use crate::ir::*;
use ibex4_abi as abi;
use ibex4_abi::vm;

pub struct Code {
    pub words: Vec<u32>,
    pub calls: Vec<(u32, Sym)>,
    /// For each call inside a `try`: the word it returns to, and the word where its handler starts.
    pub handlers: Vec<(u32, u32)>,
    pub frame: i32,
}

/// Where a moved value comes from.
#[derive(Clone, Copy)]
enum From {
    Reg(Reg),
    Constant(V),
}
/// Rare work done out of line. All registers but the scratch ones keep their values.
enum Slow {
    Alloc(Reg, u32),
    Barrier(Reg, i32),
    Flat(Reg, Reg),
    Char(Reg, Reg),
    Find { d: Reg, t: Reg, h: Reg, k: Reg, text: bool },
    Poll,
    Overflow,
}

struct Emit<'a> {
    f: &'a Func,
    fr: &'a Frame,
    a: Asm,
    at: Vec<Label>,
    cur: B,
    next: B,
    slow: Vec<(Label, Label, Slow, bool)>,
    tables: Vec<(Label, Vec<Label>)>,
    handlers: Vec<(u32, Label)>,
}

pub fn size(m: Mt, r: Rep) -> Sz {
    match m {
        Mt::I8 => Sz::I8,
        Mt::U8 => Sz::U8,
        Mt::I16 => Sz::I16,
        Mt::U16 => Sz::U16,
        Mt::W => Sz::W,
        Mt::D | Mt::F64 | Mt::Raw if r.float() => Sz::D,
        Mt::D | Mt::F64 | Mt::Raw => Sz::X,
        Mt::F32 => Sz::S,
        Mt::Q => Sz::Q,
    }
}
/// Everything a register holds.
fn whole(r: Rep) -> Sz {
    match r {
        Rep::Vec => Sz::Q,
        r if r.float() => Sz::D,
        _ => Sz::X,
    }
}
/// The register for each argument, or its place in memory when registers run out.
fn places(reps: impl Iterator<Item = Rep>, first: Reg) -> Vec<Result<Reg, u32>> {
    let (mut i, mut d, mut m) = (first, 0, 0);
    reps.map(|r| {
        let (n, max) = if r.float() { (&mut d, 8) } else { (&mut i, 16) };
        *n += 1;
        if *n <= max {
            return Ok(*n - 1);
        }
        m += 1;
        Err(vm::ARGS + 8 * (m - 1))
    })
    .collect()
}
pub fn param_place(f: &Func, k: u16) -> Result<Reg, u32> {
    places(f.params.iter().copied(), 0)[k as usize]
}
pub fn arg_places(f: &Func, v: V) -> Vec<Result<Reg, u32>> {
    // The runtime's functions take the VM first.
    places(f.args(v).iter().map(|&x| f.rep(x)), matches!(f.op(v), Op::CallRt(_)) as Reg)
}
pub fn arg_regs(f: &Func, v: V) -> Vec<(V, Reg)> {
    f.args(v).iter().zip(arg_places(f, v)).filter_map(|(&x, p)| Some((x, p.ok()?))).collect()
}

/// Blocks in the order they're written: loops in one piece with their tests at the bottom, what's likely to come after a
/// block right behind it, and rare code last.
fn order(f: &Func) -> Vec<B> {
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    fn place(f: &Func, l: &Loops, inside: Option<usize>, blocks: &[B], out: &mut Vec<B>, done: &mut [bool]) {
        for &b in blocks {
            let mut child = l.of[b as usize];
            while child.is_some() && child != inside && l.parent[child.unwrap()] != inside {
                child = l.parent[child.unwrap()];
            }
            if child == inside {
                let (first, mut at) = (b, Some(b));
                while let Some(b) = at.filter(|&b| !std::mem::replace(&mut done[b as usize], true)) {
                    out.push(b);
                    let next = match f.b(b).term {
                        Term::Jmp(s) if b != first => Some(s),
                        ref t => f.odds(b).map(|x| t.succs()[(x < 0.5) as usize]),
                    };
                    at = next.filter(|&s| l.of[s as usize] == inside && !f.b(s).cold);
                }
                continue;
            }
            if done[b as usize] {
                continue;
            }
            let (c, start) = (child.unwrap(), out.len());
            place(f, l, child, &l.blocks[c], out, done);
            let (head, last) = (out[start], *out.last().unwrap());
            let s = f.b(head).term.succs();
            if head == l.header[c] && head != 0 && head != last && f.b(last).term == Term::Jmp(head) && s.len() == 2 && s.iter().any(|&s| !l.contains(c, s)) {
                out[start..].rotate_left(1);
            }
        }
    }
    let mut out = vec![];
    place(f, &l, None, &d.order, &mut out, &mut vec![false; f.blocks.len()]);
    let (cold, mut warm): (Vec<B>, Vec<B>) = out.into_iter().partition(|&b| f.b(b).cold && b != 0);
    warm.extend(cold);
    if let Some(i) = warm.iter().position(|&b| b == 0) {
        warm[..=i].rotate_right(1);
    }
    warm
}

/// Branches are as short as they can be, unless `long`.
pub fn emit(f: &Func, fr: &Frame, long: bool) -> Code {
    for reach in [Reach::Bits, Reach::Conditions, Reach::Anywhere].into_iter().skip(if long { 2 } else { 0 }) {
        let mut a = Asm::default();
        a.reach = reach;
        let at = f.blocks.iter().map(|_| a.label()).collect();
        let mut e = Emit { f, fr, a, at, cur: 0, next: NO_BLOCK, slow: vec![], tables: vec![], handlers: vec![] };
        e.function();
        if e.a.resolve() {
            let handlers = e.handlers.iter().map(|&(at, l)| (at, e.a.at(l))).collect();
            return Code { words: e.a.code, calls: e.a.calls, handlers, frame: fr.size };
        }
    }
    panic!("{} is too long", f.name)
}

impl<'a> Emit<'a> {
    fn function(&mut self) {
        let mut order = order(self.f);
        // Blocks with nothing in them are skipped, and branches to them go where they lead.
        let to: Vec<B> = (0..self.f.blocks.len() as B)
            .map(|b| {
                let mut b = b;
                for _ in 0..64 {
                    match self.f.b(b).term {
                        Term::Jmp(t) if b != 0 && self.f.b(b).insts.iter().all(|&v| self.silent(v)) && self.phi_moves(b, t).is_empty() => b = t,
                        _ => break,
                    }
                }
                b
            })
            .collect();
        order.retain(|&b| to[b as usize] == b);
        let at = self.at.clone();
        self.at = to.iter().map(|&b| at[b as usize]).collect();
        for (i, &b) in order.iter().enumerate() {
            (self.cur, self.next) = (b, order.get(i + 1).copied().unwrap_or(NO_BLOCK));
            self.a.bind(at[b as usize]);
            let mut insts = &self.f.b(b).insts[..];
            if b == 0 {
                let n = insts.iter().take_while(|&&v| matches!(self.f.op(v), Op::Param(_))).count();
                let (params, rest) = insts.split_at(n);
                insts = rest;
                // Registers are saved before parameters move into them.
                if insts.first().is_some_and(|&v| self.f.op(v) == &Op::Enter) {
                    self.enter();
                    insts = &insts[1..];
                }
                let m: Vec<_> = params
                    .iter()
                    .map(|&v| {
                        let Op::Param(k) = *self.f.op(v) else { unreachable!() };
                        (self.fr.reg[v as usize], From::Reg(param_place(self.f, k).unwrap()), self.f.rep(v))
                    })
                    .collect();
                self.moves(&m);
            }
            for &v in insts {
                self.inst(v);
            }
            self.term();
        }
        for (enter, back, s, framed) in std::mem::take(&mut self.slow) {
            self.a.bind(enter);
            if let Slow::Find { d, t, h, k, text } = s {
                self.next_entries(d, t, k, text.then_some(h), back);
            }
            if !matches!(s, Slow::Find { text: false, .. }) {
                self.slow_path(s, framed);
            }
            self.a.b(back);
        }
        self.write_tables();
    }
    fn write_tables(&mut self) {
        for (l, to) in std::mem::take(&mut self.tables) {
            self.a.bind(l);
            for t in to {
                self.a.entry(l, t);
            }
        }
    }
    /// Does the instruction need no code?
    fn silent(&self, v: V) -> bool {
        self.fr.reg[v as usize] == NOREG && (self.f.op(v).constant() || matches!(self.f.op(v), Op::VmPtr(_))) || self.f.op(v) == &Op::Phi
    }

    // ----- values -----
    fn r(&self, v: V) -> Reg {
        let r = self.fr.reg[v as usize];
        if r != NOREG {
            return r;
        }
        assert!(self.f.int(v) == Some(0), "{}: v{v} = {:?} has no register", self.f.name, self.f.op(v));
        ZR
    }
    fn from(&self, v: V) -> From {
        let r = self.fr.reg[v as usize];
        if r == NOREG { From::Constant(v) } else { From::Reg(r) }
    }
    fn constant(&mut self, d: Reg, v: V) {
        match *self.f.op(v) {
            Op::I(n) => self.a.mov(d, n as u64, self.f.rep(v).wide()),
            Op::Num(x) => self.a.fconst(d, x.get()),
            ref op => panic!("{}: v{v} = {op:?} has no register", self.f.name),
        }
    }
    /// Moves that all happen at once.
    fn moves(&mut self, list: &[(Reg, From, Rep)]) {
        for fp in [false, true] {
            let mut left: Vec<(Reg, Reg)> = list
                .iter()
                .filter_map(|m| match m.1 {
                    From::Reg(s) if m.2.float() == fp && s != m.0 => Some((m.0, s)),
                    _ => None,
                })
                .collect();
            let mut mv = |d: Reg, s: Reg| if fp { self.a.vmov(d, s) } else { self.a.movr(true, d, s) };
            while !left.is_empty() {
                match left.iter().position(|m| !left.iter().any(|o| o.1 == m.0)) {
                    Some(i) => {
                        let (d, s) = left.remove(i);
                        mv(d, s);
                    }
                    None => {
                        // Every target is still needed: set one aside.
                        let (t, d) = (if fp { FT } else { T0 }, left[0].0);
                        mv(t, d);
                        left.iter_mut().filter(|m| m.1 == d).for_each(|m| m.1 = t);
                    }
                }
            }
        }
        for m in list {
            match m.1 {
                From::Reg(_) => {}
                From::Constant(v) => self.constant(m.0, v),
            }
        }
    }
    fn phi_moves(&self, b: B, t: B) -> Vec<(Reg, From, Rep)> {
        let Some(k) = self.f.b(t).preds.iter().position(|&p| p == b) else { return vec![] };
        let phis = self.f.b(t).insts.iter().take_while(|&&v| self.f.op(v) == &Op::Phi);
        phis.map(|&v| (self.fr.reg[v as usize], self.from(self.f.args(v)[k]), self.f.rep(v))).filter(|m| !matches!(m.1, From::Reg(s) if s == m.0)).collect()
    }
    /// The base register and offset for an access at `off` past a pointer.
    fn addr(&self, p: V, off: i32) -> (Reg, i32) {
        match *self.f.op(p) {
            Op::VmPtr(k) if self.fr.reg[p as usize] == NOREG => (VM, k as i32 + off),
            _ => (self.r(p), off),
        }
    }

    // ----- frames -----
    fn saves(&mut self, load: bool) {
        let gp = self.fr.gp.clone();
        for (i, p) in gp.get(1..).unwrap_or(&[]).chunks(2).enumerate() {
            let at = 16 * (i as i32 + 1);
            match *p {
                [a, b] => self.a.pair(load, Sz::X, a, b, SP, at),
                _ => self.a.mem(load, Sz::X, p[0], SP, at),
            }
        }
        let base = 8 * (gp.len() + 1).next_multiple_of(2) as i32;
        for (i, p) in self.fr.fp.clone().chunks(2).enumerate() {
            let at = base + 16 * i as i32;
            match *p {
                [a, b] => self.a.pair(load, Sz::D, a, b, SP, at),
                _ => self.a.mem(load, Sz::D, p[0], SP, at),
            }
        }
    }
    fn enter(&mut self) {
        let (n, x) = (self.fr.size, self.fr.gp.first().copied().unwrap_or(ZR));
        if n <= 504 {
            self.a.push(LR, x, n);
        } else {
            self.a.addk(true, SP, SP, -n as i64);
            self.a.pair(false, Sz::X, LR, x, SP, 0);
        }
        self.saves(false);
        if self.f.recursive {
            self.a.mem(true, Sz::X, T0, VM, vm::STACK_LIMIT as i32);
            self.a.cmp_sp(T0);
            let l = self.defer(Slow::Overflow);
            self.a.bc(C::Lo, l.0);
            self.a.bind(l.1);
        }
    }
    fn leave(&mut self) {
        self.saves(true);
        let (n, x) = (self.fr.size, self.fr.gp.first().copied().unwrap_or(ZR));
        if n <= 504 {
            self.a.pop(LR, x, n);
        } else {
            self.a.pair(true, Sz::X, LR, x, SP, 0);
            self.a.addk(true, SP, SP, n as i64);
        }
    }
    /// Labels for an out-of-line path: where it starts, and where it comes back.
    fn defer(&mut self, s: Slow) -> (Label, Label) {
        let l = (self.a.label(), self.a.label());
        self.slow.push((l.0, l.1, s, self.fr.framed[self.cur as usize]));
        l
    }
    /// What follows when the first entry in a bucket isn't the right one. T0 is its place, or 0. Strings may be the
    /// same though their addresses aren't, so they are left to the runtime, unless there is no entry at all.
    fn next_entries(&mut self, d: Reg, t: Reg, k: Reg, hash: Option<Reg>, back: Label) {
        let (next, none) = (self.a.label(), self.a.label());
        self.a.bind(next);
        if let Some(h) = hash {
            self.a.cbz(false, false, T0, none);
            // Not worked out yet.
            self.a.cbz(false, true, h, none);
            self.a.mov(d, 0, false);
            self.a.b(back);
            return self.a.bind(none);
        }
        self.a.cbz(false, true, T0, none);
        self.a.add(true, T0, t, T0, 0);
        self.a.mem(true, Sz::W, T0, T0, abi::ENTRY_NEXT as i32);
        self.a.memx(true, Sz::X, T1, t, T0, false);
        self.a.cmp(true, T1, k);
        self.a.bc(C::Ne, next);
        self.a.add(false, d, t, T0, 0);
        self.a.b(back);
        self.a.bind(none);
        self.a.mov(d, 0, false);
    }
    fn slow_path(&mut self, s: Slow, framed: bool) {
        // Without a frame, nothing has saved the return address.
        if !framed {
            self.a.push(LR, ZR, 16);
        }
        let done = |e: &mut Self| {
            if !framed {
                e.a.pop(LR, ZR, 16);
            }
        };
        match s {
            Slow::Alloc(d, n) => {
                self.a.mov(T0, n as u64, true);
                self.a.call(Sym::Extern("alloc_slow"));
                done(self);
                self.a.movr(true, d, T1);
            }
            Slow::Barrier(p, off) => {
                self.a.addk(true, T0, p, off as i64);
                self.a.call(Sym::Extern("barrier_slow"));
                done(self);
            }
            Slow::Flat(d, s) => {
                self.a.movr(true, T0, s);
                self.a.call(Sym::Extern("flat_slow"));
                done(self);
                self.a.movr(true, d, T1);
            }
            Slow::Char(d, c) => {
                self.a.movr(true, T0, c);
                self.a.call(Sym::Extern("char_slow"));
                done(self);
                self.a.movr(true, d, T1);
            }
            Slow::Find { d, t, k, .. } => {
                self.a.movr(false, T0, t);
                self.a.movr(true, T1, k);
                self.a.call(Sym::Extern("find_slow"));
                done(self);
                self.a.movr(true, d, T1);
            }
            Slow::Poll => {
                self.a.call(Sym::Extern("poll_slow"));
                done(self);
            }
            Slow::Overflow => self.a.call(Sym::Stub(crate::rtsig::Rt::throw_overflow)),
        }
    }

    // ----- instructions -----
    fn alu(&mut self, op: Alu, w: bool, d: Reg, n: Reg, m: Reg, lsl: u8) {
        match op {
            Alu::Add => self.a.add(w, d, n, m, lsl),
            Alu::Sub => self.a.sub(w, d, n, m, lsl),
            Alu::And => self.a.logic(Logic::And, w, d, n, m, lsl),
            Alu::Or => self.a.logic(Logic::Or, w, d, n, m, lsl),
            Alu::Xor => self.a.logic(Logic::Xor, w, d, n, m, lsl),
            Alu::AndNot => self.a.logic(Logic::AndNot, w, d, n, m, lsl),
            Alu::OrNot => self.a.logic(Logic::OrNot, w, d, n, m, lsl),
            _ => {
                assert!(lsl == 0);
                match op {
                    Alu::Mul => self.a.mul(w, d, n, m),
                    Alu::Div => self.a.sdiv(w, d, n, m),
                    Alu::Rem => {
                        self.a.sdiv(w, T0, n, m);
                        self.a.msub(w, d, T0, m, n);
                    }
                    Alu::High if w => self.a.umulh(d, n, m),
                    Alu::High => {
                        self.a.umull(d, n, m);
                        self.a.shiftk(1, true, d, d, 32);
                    }
                    Alu::Shl => self.a.shift(0, w, d, n, m),
                    Alu::Shr => self.a.shift(1, w, d, n, m),
                    Alu::Ror => self.a.shift(3, w, d, n, m),
                    _ => self.a.shift(2, w, d, n, m),
                }
            }
        }
    }
    fn aluk(&mut self, op: Alu, w: bool, d: Reg, n: Reg, k: i64) {
        let bits = if w { 63 } else { 31 };
        match op {
            Alu::Add if n != ZR => return self.addk(w, d, n, k),
            Alu::Sub if n != ZR => return self.addk(w, d, n, -k),
            Alu::And | Alu::Or | Alu::Xor => {
                let l = [Logic::And, Logic::Or, Logic::Xor][match op { Alu::And => 0, Alu::Or => 1, _ => 2 }];
                if self.a.logick(l, w, d, n, k as u64) {
                    return;
                }
            }
            Alu::Shl => return self.a.shiftk(0, w, d, n, k as u32 & bits),
            Alu::Shr => return self.a.shiftk(1, w, d, n, k as u32 & bits),
            Alu::Sar => return self.a.shiftk(2, w, d, n, k as u32 & bits),
            Alu::Ror => return self.a.rork(w, d, n, k as u32 & bits),
            Alu::Mul if super::prep::shifts(k) && k & 1 == 0 || k == 1 => return self.a.shiftk(0, w, d, n, k.trailing_zeros()),
            Alu::Mul if super::prep::shifts(k) => return self.a.add(w, d, n, n, (k - 1).trailing_zeros() as u8),
            _ => {}
        }
        self.a.mov(T1, k as u64, w);
        self.alu(op, w, d, n, T1, 0);
    }
    fn addk(&mut self, w: bool, d: Reg, n: Reg, k: i64) {
        // Adding nothing still has to clear the upper half.
        if k == 0 { self.a.movr(w, d, n) } else { self.a.addk(w, d, n, k) }
    }
    /// Compares, and gives the condition that holds when the answer is yes.
    fn compare(&mut self, c: Cc, rep: Rep, a: V, b: Result<V, i64>) -> C {
        if rep.float() {
            let x = self.r(a);
            match b {
                Ok(b) if self.fr.reg[b as usize] == NOREG => self.a.fcmp0(x),
                Ok(b) => {
                    let y = self.r(b);
                    self.a.fcmp(x, y);
                }
                Err(k) => {
                    self.a.fconst(FT, k as f64);
                    self.a.fcmp(x, FT);
                }
            }
            return cond(c, true);
        }
        let w = rep.wide();
        let mut x = self.r(a);
        match b {
            Ok(b) => {
                let y = self.r(b);
                self.a.cmp(w, x, y);
            }
            Err(k) => {
                if x == ZR {
                    self.a.mov(T0, 0, w);
                    x = T0;
                }
                if matches!(c, Cc::Has | Cc::Lacks) {
                    if !self.a.logick(Logic::Tst, w, ZR, x, k as u64) {
                        self.a.mov(T1, k as u64, w);
                        self.a.logic(Logic::Tst, w, ZR, x, T1, 0);
                    }
                } else {
                    self.a.cmpk(w, x, k);
                }
            }
        }
        cond(c, false)
    }
    /// Makes a chain of comparisons, each only while the answer is still open.
    fn chain(&mut self, links: &[Link], a: &[V]) -> C {
        let mut at = 0;
        let mut c = C::Eq;
        for (i, l) in links.iter().enumerate() {
            let x = &a[at..];
            at += if matches!(l.op, Op::Cmp(..)) { 2 } else { 1 };
            let open = if l.and { c } else { c.not() };
            let sense = |c: C| if l.yes { c } else { c.not() };
            if i == 0 {
                c = sense(match l.op {
                    Op::Cmp(k, r) => self.compare(k, r, x[0], Ok(x[1])),
                    Op::CmpK(k, r, n) => self.compare(k, r, x[0], Err(n)),
                    Op::Tag(t) => self.tag(t, x[0]),
                    _ => unreachable!(),
                });
                continue;
            }
            let p = self.r(x[0]);
            // Flags that give the answer already known.
            let done = |c: C| c.flags(!l.and);
            c = match l.op {
                Op::Cmp(k, r) if r.float() => {
                    let (c, q) = (sense(cond(k, true)), self.r(x[1]));
                    self.a.fccmp(p, q, done(c), open);
                    c
                }
                Op::Cmp(k, r) => {
                    let (c, q) = (sense(cond(k, false)), self.r(x[1]));
                    self.a.ccmp(r.wide(), p, q, done(c), open);
                    c
                }
                Op::CmpK(k, r, n) => {
                    assert!(!matches!(k, Cc::Has | Cc::Lacks), "a chain can't test bits");
                    let c = sense(cond(k, false));
                    let n = if r.wide() { n } else { n as i32 as i64 };
                    if n.abs() < 32 {
                        self.a.ccmpk(r.wide(), p, n, done(c), open);
                    } else {
                        self.a.mov(T1, n as u64, r.wide());
                        self.a.ccmp(r.wide(), p, T1, done(c), open);
                    }
                    c
                }
                Op::Tag(Tag::Double) => {
                    let c = sense(C::Lo);
                    self.a.mov(T0, abi::TAG_INT, true);
                    self.a.ccmp(true, p, T0, done(c), open);
                    c
                }
                Op::Tag(t) => {
                    let c = sense(C::Eq);
                    self.a.shiftk(2, true, T0, p, 32);
                    self.a.ccmpk(true, T0, if t == Tag::Int { -2 } else { -1 }, done(c), open);
                    c
                }
                _ => unreachable!(),
            };
        }
        c
    }
    fn tag(&mut self, t: Tag, v: V) -> C {
        let x = self.r(v);
        if self.f.rep(v) == Rep::AnyI && t != Tag::Double {
            // The two tags differ in one bit.
            self.a.logick(Logic::Tst, true, ZR, x, 1 << 32);
            return if t == Tag::Int { C::Eq } else { C::Ne };
        }
        if t == Tag::Double {
            self.a.mov(T0, abi::TAG_INT, true);
            self.a.cmp(true, x, T0);
            return C::Lo;
        }
        self.a.shiftk(2, true, T0, x, 32);
        self.a.cmpk(true, T0, if t == Tag::Int { -2 } else { -1 });
        C::Eq
    }
    fn select(&mut self, d: Reg, rep: Rep, x: V, y: V, c: C) {
        let (x, y) = (self.r(x), self.r(y));
        if rep.float() { self.a.fcsel(d, x, y, c) } else { self.a.csel(rep.wide(), d, x, y, c) }
    }
    fn call(&mut self, v: V) {
        let args = self.f.args(v).to_vec();
        let mut m = vec![];
        for (&x, p) in args.iter().zip(arg_places(self.f, v)) {
            m.push((p.expect("every argument here has a register"), self.from(x), self.f.rep(x)));
        }
        self.moves(&m);
        let mut narrow = false;
        match *self.f.op(v) {
            Op::CallFn(g) => self.a.call(Sym::Fn(g)),
            Op::CallRt(r) => {
                narrow = !self.f.rep(v).wide();
                if r.has('g') || r.has('t') {
                    self.a.call(Sym::Stub(r));
                } else {
                    self.a.movr(true, 0, VM);
                    self.a.call(Sym::Extern(r.sig().name));
                }
            }
            _ => unreachable!(),
        }
        if let Some(h) = self.f.b(self.cur).handler {
            self.handlers.push((self.a.here(), self.at[h as usize]));
        }
        let (d, r) = (self.fr.reg[v as usize], self.f.rep(v));
        if r == Rep::None || d == NOREG {
        } else if r.float() {
            self.a.vmov(d, 0);
        } else if narrow {
            // C functions may leave anything in the upper half.
            self.a.logic(Logic::Or, false, d, ZR, 0, 0);
        } else {
            self.a.movr(true, d, 0);
        }
    }

    fn inst(&mut self, v: V) {
        let i = &self.f.insts[v as usize];
        let (d, w, a) = (self.fr.reg[v as usize], i.rep.wide(), &i.a[..]);
        match i.op {
            Op::Phi | Op::Param(_) => {}
            Op::I(_) | Op::Num(_) => {
                if d != NOREG {
                    self.constant(d, v);
                }
            }
            Op::Copy => match self.from(a[0]) {
                From::Reg(s) if i.rep.float() => self.a.vmov(d, s),
                From::Reg(s) => self.a.movr(true, d, s),
                _ => self.constant(d, a[0]),
            },
            Op::SlotLoad(n) => self.a.mem(true, whole(i.rep), d, SP, self.fr.vars + 8 * n as i32),
            Op::SlotStore(n) => {
                let (x, r) = (self.r(a[0]), self.f.rep(a[0]));
                self.a.mem(false, whole(r), x, SP, self.fr.vars + 8 * n as i32);
            }
            Op::Spill(n) => {
                let (x, r) = (self.r(a[0]), self.f.rep(a[0]));
                self.a.mem(false, whole(r), x, SP, self.fr.slots + 8 * n as i32);
            }
            Op::Reload(n) => self.a.mem(true, whole(i.rep), d, SP, self.fr.slots + 8 * n as i32),
            Op::A(op) => {
                let (x, y) = (self.r(a[0]), self.r(a[1]));
                self.alu(op, w, d, x, y, 0);
            }
            Op::AShl(op, k) => {
                let (x, y) = (self.r(a[0]), self.r(a[1]));
                self.alu(op, w, d, x, y, k);
            }
            Op::AK(op, k) => {
                let x = self.r(a[0]);
                self.aluk(op, w, d, x, k);
            }
            Op::MAdd | Op::MSub => {
                let (x, y, z) = (self.r(a[0]), self.r(a[1]), self.r(a[2]));
                match i.op {
                    Op::MAdd => self.a.madd(w, d, x, y, z),
                    _ if i.rep == Rep::F64 => self.a.fmsub(d, x, y, z),
                    _ => self.a.msub(w, d, x, y, z),
                }
            }
            Op::FA(op) => {
                let (x, y) = (self.r(a[0]), self.r(a[1]));
                self.a.fpu(op, d, x, y);
            }
            Op::VA(op) => {
                let (x, y) = (self.r(a[0]), self.r(a[1]));
                self.a.vfpu(op, d, x, y);
            }
            Op::V1(op) => {
                let x = self.r(a[0]);
                self.a.vf1(op, d, x);
            }
            Op::VMul => {
                let (x, y) = (self.r(a[0]), self.r(a[1]));
                self.a.vmul1(d, x, y);
            }
            Op::Dup => {
                let x = self.r(a[0]);
                self.a.dup(d, x);
            }
            Op::F1(op) => {
                let x = self.r(a[0]);
                self.a.f1(op, d, x);
            }
            Op::Conv(c) => {
                let x = self.r(a[0]);
                match c {
                    Conv::Zext => self.a.movr(true, d, x),
                    // Written even when it's the same register, to clear the upper half.
                    Conv::Low => self.a.logic(Logic::Or, false, d, ZR, x, 0),
                    Conv::Sext => self.a.sxtw(d, x),
                    Conv::Clz => self.a.clz(d, x),
                    Conv::Rev => self.a.rev(d, x),
                    Conv::Half2F => {
                        self.a.conv(FMOV_SW, FT, x);
                        self.a.conv(FCVT_DS, d, FT);
                    }
                    Conv::F2Half => {
                        self.a.conv(FCVT_SD, FT, x);
                        self.a.conv(FMOV_WS, d, FT);
                    }
                    _ => {
                        let op = match c {
                            Conv::I2F => SCVTF_W,
                            Conv::L2F => SCVTF_X,
                            Conv::F2I => FCVTZS_W,
                            Conv::F2L => FCVTZS_X,
                            Conv::JsI32 => FJCVTZS,
                            Conv::Bits2F => FMOV_DX,
                            _ => FMOV_XD,
                        };
                        self.a.conv(op, d, x);
                    }
                }
            }
            Op::Cmp(c, r) => {
                let c = self.compare(c, r, a[0], Ok(a[1]));
                self.a.cset(d, c);
            }
            Op::CmpK(c, r, k) => {
                let c = self.compare(c, r, a[0], Err(k));
                self.a.cset(d, c);
            }
            Op::Tag(t) => {
                let c = self.tag(t, a[0]);
                self.a.cset(d, c);
            }
            Op::Sel => {
                let c = self.r(a[0]);
                self.a.cmp(false, c, ZR);
                self.select(d, i.rep, a[1], a[2], C::Ne);
            }
            Op::SelCmp(c, r) => {
                let c = self.compare(c, r, a[0], Ok(a[1]));
                self.select(d, i.rep, a[2], a[3], c);
            }
            Op::SelCmpK(c, r, k, inc) => {
                let c = self.compare(c, r, a[0], Err(k));
                if inc {
                    let (x, y) = (self.r(a[1]), self.r(a[2]));
                    self.a.csinc(i.rep.wide(), d, x, y, c);
                } else {
                    self.select(d, i.rep, a[1], a[2], c);
                }
            }
            Op::SelTag(t) => {
                let c = self.tag(t, a[0]);
                self.select(d, i.rep, a[1], a[2], c);
            }
            Op::All(ref l) => {
                let c = self.chain(l, a);
                self.a.cset(d, c);
            }
            Op::SelAll(ref l) => {
                let c = self.chain(l, a);
                self.select(d, i.rep, a[a.len() - 2], a[a.len() - 1], c);
            }
            Op::Not => {
                let x = self.r(a[0]);
                self.a.logick(Logic::Xor, false, d, x, 1);
            }
            Op::PtrOf => {
                let x = self.r(a[0]);
                self.a.add(true, d, VM, x, 0);
            }
            // The cage is aligned to its size, so an offset is the low half of an address.
            Op::RefOf => {
                let x = self.r(a[0]);
                self.a.logic(Logic::Or, false, d, ZR, x, 0);
            }
            Op::VmPtr(k) => {
                if d != NOREG {
                    self.a.addk(true, d, VM, k as i64);
                }
            }
            Op::Ld(m, off, _) => {
                let (b, off) = self.addr(a[0], off);
                self.a.mem(true, size(m, i.rep), d, b, off);
                self.widen(m, d);
            }
            Op::LdR(m, _) => {
                let x = self.r(a[0]);
                self.a.memx(true, size(m, i.rep), d, VM, x, false);
                self.widen(m, d);
            }
            Op::LdX(m, _) => {
                let (p, x) = (self.r(a[0]), self.r(a[1]));
                let s = size(m, i.rep);
                self.a.memx(true, s, d, p, x, s.log2() > 0);
                self.widen(m, d);
            }
            Op::St(m, off, _) => {
                let (b, off) = self.addr(a[0], off);
                let (x, s) = self.stored(m, a[1]);
                self.a.mem(false, s, x, b, off);
            }
            Op::StX(m, _) => {
                let (p, k) = (self.r(a[0]), self.r(a[1]));
                let (x, s) = self.stored(m, a[2]);
                self.a.memx(false, s, x, p, k, s.log2() > 0);
            }
            Op::Alloc(n) => {
                self.a.movr(true, d, ALLOC);
                self.a.addk(true, ALLOC, ALLOC, n as i64);
                self.a.mem(true, Sz::X, T0, VM, vm::LIMIT as i32);
                self.a.cmp(true, ALLOC, T0);
                let l = self.defer(Slow::Alloc(d, n));
                self.a.bc(C::Hi, l.0);
                self.a.bind(l.1);
            }
            Op::Barrier(off) => {
                let p = self.r(a[0]);
                self.a.mem(true, Sz::W, T0, p, off + abi::H_META as i32);
                let l = self.defer(Slow::Barrier(p, off));
                self.bit(true, T0, 0, l.0);
                self.a.bind(l.1);
            }
            Op::Flat => {
                let x = self.r(a[0]);
                self.a.memx(true, Sz::W, T0, VM, x, false);
                self.a.cmpk(false, T0, abi::shape::ROPE as i64);
                let l = self.defer(Slow::Flat(d, x));
                self.a.bc(C::Eq, l.0);
                self.a.movr(true, d, x);
                self.a.bind(l.1);
            }
            Op::Find(text) => {
                let (t, mask, h, k) = (self.r(a[0]), self.r(a[1]), self.r(a[2]), self.r(a[3]));
                self.a.logic(Logic::And, false, T0, h, mask, 0);
                self.a.add(true, T0, t, T0, 2);
                self.a.mem(true, Sz::W, T0, T0, abi::TABLE_BUCKETS as i32);
                // If the bucket is empty, this is the table's header, which is no key.
                self.a.memx(true, Sz::X, T1, t, T0, false);
                self.a.cmp(true, T1, k);
                let l = self.defer(Slow::Find { d, t, h, k, text });
                self.a.bc(C::Ne, l.0);
                self.a.add(false, d, t, T0, 0);
                self.a.bind(l.1);
            }
            Op::Char => {
                let c = self.r(a[0]);
                let make = |e: &mut Self| {
                    e.a.shiftk(0, false, d, c, abi::CHAR_SHIFT);
                    e.a.addk(false, d, d, abi::CHARS as i64);
                };
                if crate::opt::narrow(self.f, a[0]) {
                    make(self);
                } else {
                    self.a.cmpk(false, c, 256);
                    let l = self.defer(Slow::Char(d, c));
                    self.a.bc(C::Hs, l.0);
                    make(self);
                    self.a.bind(l.1);
                }
            }
            Op::Code => {
                let r = self.r(a[0]);
                self.a.addk(false, d, r, -(abi::CHARS as i64));
                self.a.rork(false, d, d, abi::CHAR_SHIFT);
            }
            Op::Poll => {
                self.a.mem(true, Sz::W, T0, VM, vm::POLL as i32);
                let l = self.defer(Slow::Poll);
                self.a.cbz(false, false, T0, l.0);
                self.a.bind(l.1);
            }
            Op::Enter => self.enter(),
            Op::CallFn(_) | Op::CallRt(_) => self.call(v),
            ref op => panic!("{}: {op:?} reached the emitter", self.f.name),
        }
    }
    fn widen(&mut self, m: Mt, d: Reg) {
        if m == Mt::F32 {
            self.a.conv(FCVT_DS, d, d);
        }
    }
    /// The register holding what a store writes, and the size to write.
    fn stored(&mut self, m: Mt, x: V) -> (Reg, Sz) {
        if self.fr.reg[x as usize] == NOREG {
            return (ZR, size(m, Rep::I64));
        }
        let r = self.r(x);
        if m == Mt::F32 {
            self.a.conv(FCVT_SD, FT, r);
            return (FT, Sz::S);
        }
        (r, size(m, self.f.rep(x)))
    }

    // ----- branches -----
    /// Branches if a bit is set, or if it's clear.
    fn bit(&mut self, set: bool, r: Reg, k: u32, l: Label) {
        if self.a.reach != Reach::Bits {
            self.a.logick(Logic::Tst, true, ZR, r, 1 << k);
            return self.a.bc(if set { C::Ne } else { C::Eq }, l);
        }
        self.a.tbz(!set, r, k, l);
    }
    /// Emits a two-way branch, given how to branch on the answer being yes or no.
    fn two_way(&mut self, t: B, e: B, mut go: impl FnMut(&mut Self, bool, Label)) {
        let (lt, le) = (self.at[t as usize], self.at[e as usize]);
        let next = if self.next == NO_BLOCK { Label::MAX } else { self.at[self.next as usize] };
        if lt == le {
            if next != lt {
                self.a.b(lt);
            }
        } else if next == lt {
            go(self, false, le);
        } else {
            go(self, true, lt);
            if next != le {
                self.a.b(le);
            }
        }
    }
    fn term(&mut self) {
        let f = self.f;
        match &f.b(self.cur).term {
            Term::Jmp(t) => {
                let m = self.phi_moves(self.cur, *t);
                self.moves(&m);
                self.go(*t);
            }
            Term::Try(t, _) => self.go(*t),
            Term::Br(c, t, e) => {
                let c = self.r(*c);
                self.two_way(*t, *e, |s, yes, l| s.a.cbz(false, !yes, c, l));
            }
            &Term::BrCmp(c, r, a, b, t, e) => {
                let w = r.wide();
                let top = if w { 63 } else { 31 };
                match (c, b) {
                    (Cc::Eq | Cc::Ne, Err(0)) if !r.float() => {
                        let x = self.r(a);
                        self.two_way(t, e, |s, yes, l| s.a.cbz(w, (c == Cc::Eq) == yes, x, l));
                    }
                    (Cc::Lt | Cc::Ge, Err(0)) if !r.float() => {
                        let x = self.r(a);
                        self.two_way(t, e, |s, yes, l| s.bit((c == Cc::Lt) == yes, x, top, l));
                    }
                    (Cc::Has | Cc::Lacks, Err(k)) if (k as u64).is_power_of_two() => {
                        let x = self.r(a);
                        self.two_way(t, e, |s, yes, l| s.bit((c == Cc::Has) == yes, x, k.trailing_zeros(), l));
                    }
                    _ => {
                        let c = self.compare(c, r, a, b);
                        self.two_way(t, e, |s, yes, l| s.a.bc(if yes { c } else { c.not() }, l));
                    }
                }
            }
            &Term::BrTag(k, v, t, e) => {
                if f.rep(v) == Rep::AnyI && k != Tag::Double {
                    let x = self.r(v);
                    self.two_way(t, e, |s, yes, l| s.bit((k == Tag::Ref) == yes, x, 32, l));
                } else {
                    let c = self.tag(k, v);
                    self.two_way(t, e, |s, yes, l| s.a.bc(if yes { c } else { c.not() }, l));
                }
            }
            Term::BrAll(l, a, t, e) => {
                let c = self.chain(l, a);
                self.two_way(*t, *e, |s, yes, l| s.a.bc(if yes { c } else { c.not() }, l));
            }
            Term::Table(v, base, to, default) => {
                let x = self.r(*v);
                let i = if *base == 0 {
                    x
                } else {
                    self.a.addk(false, T0, x, -base);
                    T0
                };
                if let Some(d) = default {
                    self.a.cmpk(false, i, to.len() as i64);
                    self.a.bc(C::Hs, self.at[*d as usize]);
                }
                let l = self.a.label();
                self.a.adr(T1, l, 0);
                self.a.ldrsw(T0, T1, i);
                self.a.add(true, T1, T1, T0, 0);
                self.a.br(T1);
                self.tables.push((l, to.iter().map(|&t| self.at[t as usize]).collect()));
                if self.a.reach == Reach::Anywhere {
                    self.write_tables();
                }
            }
            Term::Ret(x) => {
                if let Some(x) = x {
                    let m = [(0, self.from(*x), f.rep(*x))];
                    self.moves(&m);
                }
                if self.fr.framed[self.cur as usize] {
                    self.leave();
                }
                self.a.ret();
            }
            Term::Dead => {
                let last = f.b(self.cur).insts.last();
                if !last.is_some_and(|&v| matches!(f.op(v), Op::CallRt(r) if r.has('x'))) {
                    self.a.brk();
                }
            }
            t => panic!("{}: {t:?} reached the emitter", f.name),
        }
    }
    fn go(&mut self, t: B) {
        let l = self.at[t as usize];
        if self.next == NO_BLOCK || self.at[self.next as usize] != l {
            self.a.b(l);
        }
    }
}

/// The condition that holds after comparing when the answer is yes.
fn cond(c: Cc, float: bool) -> C {
    match (c, float) {
        (Cc::Eq | Cc::Lacks, _) => C::Eq,
        (Cc::Ne | Cc::Has, _) => C::Ne,
        (Cc::Lt, true) => C::Mi,
        (Cc::Le, true) => C::Ls,
        (Cc::Gt, _) => C::Gt,
        (Cc::Ge, _) => C::Ge,
        (Cc::NotLt, true) => C::Pl,
        (Cc::NotLe, true) => C::Hi,
        (Cc::NotGt, true) => C::Le,
        (Cc::NotGe, true) => C::Lt,
        (Cc::Lt, false) => C::Lt,
        (Cc::Le, false) => C::Le,
        (Cc::Lo, false) => C::Lo,
        (Cc::Ls, false) => C::Ls,
        (Cc::Hi, false) => C::Hi,
        (Cc::Hs, false) => C::Hs,
        _ => panic!("{c:?} can't be tested here"),
    }
}
