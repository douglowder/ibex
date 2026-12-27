//! Splits a function that stops on the way in two: one that takes the arguments and makes an object, and one that goes
//! on from where the last `yield` or `await` stopped. What the body needs again after that is kept in the object, as
//! properties that get types and homes like any others. To the rest of the compiler these are two ordinary functions.
//!
//! @ref LLP 0038#6-running-code — a state machine that saves only live, typed variables

use super::{GlobalInfo, Program};
use crate::back::Live;
use crate::ir::*;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::smallvec;
use std::sync::Arc;

/// What to do on the way into a generator, besides going on.
const GO: f64 = 0.0;
pub const THROW: f64 = 1.0;
pub const RETURN: f64 = 2.0;

#[derive(Clone, Copy, PartialEq)]
enum What {
    Generator,
    Async,
    /// Both: an async generator.
    Stream,
    /// The program's own code, which has no caller to give a promise to.
    Main,
}

struct Split<'a> {
    p: &'a mut Program,
    what: What,
    /// The number the second half will have, and how many properties the object has so far.
    number: FnId,
    count: u32,
    f: Func,
    /// The object. An instruction that is in no block until the new entry is made, like the other parameters.
    frame: V,
    /// What `Gen::names` starts with.
    names: [Atom; 3],
    /// Stands for what an async generator is sent.
    sent: Atom,
    /// The property each value is kept in.
    kept: FxHashMap<V, Atom>,
    /// The program's own code runs once, so it keeps things in global variables instead.
    globals: FxHashMap<Atom, u32>,
}

pub fn run(p: &mut Program, id: FnId) {
    let number = p.fns.len() as FnId;
    let mut f = std::mem::replace(&mut p.fns[id as usize], Func::new(String::new(), FnKind::Plain));
    let what = match f.steps {
        _ if id == 0 => What::Main,
        Steps::Awaits => What::Async,
        Steps::Both => What::Stream,
        _ => What::Generator,
    };
    if what == What::Async && !f.rpo().iter().any(|&b| f.b(b).insts.iter().any(|&v| matches!(f.op(v), Op::Await | Op::Next(_)))) {
        p.fns[id as usize] = settle(f);
        return;
    }
    if what == What::Stream {
        super::streams::wrap(&mut f, p.thens);
    }
    let pos = f.pos;
    // The object, what is sent, and how to go on. An async function is sent what a promise had, and whether that is an
    // answer (1) or an error (2), but the first time nothing (0).
    let params: Vec<V> = (0..3).map(|i| f.inst(Op::Param(i), smallvec![], Rep::None, pos)).collect();
    let frame = params[0];
    let mut s = Split { p, what, number, count: 0, f, frame, names: [0; 3], sent: 0, kept: Default::default(), globals: Default::default() };
    s.names = [s.label(), s.label(), s.name()];
    s.sent = s.label();
    let [first_name, second_name, state] = s.names;

    // The body, and what follows each stop, start blocks of their own.
    let mut cuts: Vec<(B, B)> = vec![];
    if what == What::Main {
        let n = s.f.cut(0, 0);
        s.link(0, n);
        cuts.push((0, n));
    }
    for mut b in s.f.rpo() {
        while let Some(i) = s.f.b(b).insts.iter().position(|&v| matches!(s.f.op(v), Op::Start | Op::Yield | Op::Await | Op::Next(_) | Op::Turn)) {
            let n = s.f.cut(b, i);
            let v = s.f.b(n).insts[0];
            let k = cuts.len() as u32;
            match s.f.op(v) {
                Op::Start => {
                    s.f.bm(n).insts.remove(0);
                    if what == What::Stream {
                        // The first request is what makes it run at all, so it comes with the call.
                        let (sent, mode) = (s.f.b(n).insts[0], s.f.b(n).insts[1]);
                        (s.f.insts[sent as usize].op, s.f.insts[sent as usize].a) = (Op::Got(s.sent), smallvec![frame, params[1]]);
                        (s.f.insts[mode as usize].op, s.f.insts[mode as usize].a) = (Op::Copy, smallvec![params[2]]);
                    }
                    s.link(b, n);
                    cuts.push((b, n));
                }
                Op::Yield => {
                    let x = s.f.args(v)[0];
                    s.keep(b, first_name, x);
                    s.keep_number(b, state, k);
                    (s.f.insts[v as usize].op, s.f.insts[v as usize].a) = (Op::Copy, smallvec![params[1]]);
                    s.link(b, n);
                    cuts.push((b, n));
                }
                &Op::Next(ends) => {
                    let (it, sort, pos) = (s.f.args(v)[0], s.label(), s.f.insts[v as usize].pos);
                    s.keep_number(b, state, k);
                    s.f.push(b, Op::Ask(sort, ends), &[frame, it], Rep::None, pos);
                    (s.f.insts[v as usize].op, s.f.insts[v as usize].a) = (Op::Sent(sort), smallvec![frame, params[1], params[2]]);
                    s.link(b, n);
                    cuts.push((b, n));
                }
                Op::Turn => {
                    let cut = s.turn(b, n, k, [params[1], params[2]]);
                    cuts.push(cut);
                }
                _ => {
                    let cut = s.wait(b, n, k, [params[1], params[2]]);
                    cuts.push(cut);
                }
            }
            b = n;
        }
    }
    if what == What::Main {
        s.p.whole = Some((number, s.f.clone()));
    }
    let (early, start) = cuts.remove(0);
    let done = cuts.len() as u32 + 1;
    let body = reach(&s.f, start);
    let mut careful = vec![false; s.f.blocks.len()];
    for &b in &body {
        for v in s.f.b(b).insts.clone() {
            let (op, a): (Op, Args) = match *s.f.op(v) {
                Op::Mode => {
                    careful[b as usize] = true;
                    (Op::Copy, smallvec![params[2]])
                }
                Op::SlotStore(n) => {
                    let n = s.slot(n);
                    s.keeps(n, s.f.args(v)[0])
                }
                Op::SlotLoad(n) => {
                    let n = s.slot(n);
                    s.takes(n)
                }
                ref op @ (Op::Answer(_) | Op::Refuse) => (op.clone(), smallvec![frame, s.f.args(v)[0]]),
                _ => continue,
            };
            (s.f.insts[v as usize].op, s.f.insts[v as usize].a) = (op, a);
        }
    }
    let live = Live::new(&s.f, &vec![false; s.f.insts.len()]).ins;
    let mut made = vec![NO_BLOCK; s.f.insts.len()];
    s.f.rpo().iter().for_each(|&b| s.f.b(b).insts.iter().for_each(|&v| made[v as usize] = b));
    // The parameters reach everything, so they need no keeping.
    let needed = |b: B| live[b as usize].iter().filter(|&v| made[v as usize] != NO_BLOCK).collect::<Vec<V>>();
    let given = needed(start);

    // The first half ends where the body starts, with an object that holds everything made so far.
    let mut first = s.f.clone();
    let zero = first.push(early, Op::Num(F::new(0.0)), &[], Rep::None, pos);
    let held: Vec<V> = given.iter().copied().filter(|&v| !s.again(v)).collect();
    let mut names: Vec<Atom> = [state].into_iter().chain(held.iter().map(|&v| s.home(v))).collect();
    let mut vals: Vec<V> = [zero].into_iter().chain(held).collect();
    let mut promise = NO_BLOCK;
    match what {
        What::Generator | What::Stream => {}
        What::Async => {
            promise = first.push(early, Op::NewPromise, &[], Rep::None, pos);
            names.push(second_name);
            vals.push(promise);
        }
        What::Main => {
            first.push(early, Op::SetGlobal(s.globals[&state]), &[zero], Rep::None, pos);
            (names, vals) = (vec![], vec![]);
        }
    }
    let o = first.push(early, Op::Frame(names.into()), &vals, Rep::None, pos);
    let gives = match what {
        What::Generator | What::Stream => o,
        What::Async => {
            // Asked before anything the arguments' defaults do can call another function.
            let may = first.inst(Op::May, smallvec![], Rep::None, pos);
            let k = given_first(&first);
            first.bm(0).insts.insert(k, may);
            first.push(early, Op::Step, &[o, may], Rep::None, pos);
            promise
        }
        What::Main => first.push(early, Op::Step, &[o], Rep::None, pos),
    };
    first.bm(early).term = Term::Ret(Some(gives));
    first.cleanup();
    if what == What::Async {
        reject(&mut first);
    }

    // The second starts with its parameters and what the first made.
    let mut entry = Block { insts: params.clone(), preds: smallvec![], term: Term::None, handler: None, cold: false };
    std::mem::swap(s.f.bm(0), &mut entry);
    let at = s.take(0, state, pos);
    let map: FxHashMap<V, V> = given.iter().map(|&v| (v, s.fetch(0, v))).collect();
    s.f.replace(&map);

    // What becomes of an exception that leaves the body. The program's own code has nobody to tell, and an async
    // generator has done so.
    let failed = matches!(what, What::Generator | What::Async).then(|| s.failed());
    // The way back to each stop goes through every `try` around it.
    let mut points: Vec<(B, usize)> = vec![];
    let mut caught: FxHashSet<B> = Default::default();
    let (mut ways, mut checked) = (vec![], vec![]);
    for (k, &to) in [start].iter().chain(cuts.iter().map(|c| &c.1)).enumerate() {
        let mut tries = vec![];
        while let Some(x) = s.f.b(tries.last().copied().unwrap_or(to)).handler {
            tries.push(x);
        }
        caught.extend(&tries);
        tries.extend(failed);
        let way = s.f.block();
        if what == What::Generator {
            s.f.push(way, Op::Begin, &[frame], Rep::None, pos);
        }
        let mut b = way;
        s.f.bm(b).term = Term::Jmp(to);
        while let Some(x) = tries.pop() {
            let inner = if tries.is_empty() { to } else { s.f.block() };
            s.f.bm(b).term = Term::Try(inner, x);
            if inner != to {
                s.f.bm(inner).handler = Some(x);
            }
            b = inner;
        }
        let case = (Const::Num(F::new(k as f64)), way);
        ways.push(case);
        if k > 0 {
            points.push((to, 0));
            if careful[to as usize] {
                checked.push(case);
            }
        }
    }
    if what == What::Generator {
        s.enter([at, params[1], params[2]], ways, checked, done);
    } else {
        let last = ways.pop().unwrap();
        s.f.bm(0).term = Term::Cases(at, ways, last.1);
    }

    // What each block of the body does at its end.
    let mut stores = cuts.clone();
    for &b in &body {
        if let Some(x) = failed {
            s.f.bm(b).handler.get_or_insert(x);
        }
        match s.f.b(b).term {
            Term::Ret(x) => s.done(b, x.unwrap(), done),
            Term::Try(_, x) if caught.contains(&x) => {
                points.push((x, 1));
                stores.push((b, x));
            }
            _ => {}
        }
    }
    cuts.iter().for_each(|c| s.leave(c.0, false));
    s.f.cleanup();

    // Values are read back where the body goes on, and where a `try` that has a stop in it catches something.
    let mut fix: FxHashMap<V, Repair> = Default::default();
    for &(b, at) in &points {
        let mut list = vec![];
        for v in needed(b).into_iter().filter(|v| !map.contains_key(v)) {
            let x = s.fetch(b, v);
            s.f.bm(b).insts.pop();
            list.push(x);
            let r = fix.entry(v).or_insert_with(|| Repair::new(Rep::None));
            r.ends.insert(made[v as usize], v);
            r.ends.insert(b, x);
        }
        s.f.bm(b).insts.splice(at..at, list);
    }
    // They are written before that, unless they haven't changed since they were last read.
    for (b, to) in stores {
        for v in needed(to) {
            if !map.contains_key(&v) && !s.again(v) && changed(&s.f, made[v as usize], b, &fix[&v]) {
                let n = s.home(v);
                s.keep(b, n, v);
            }
        }
    }
    repair(&mut s.f, fix);

    let mut names: Vec<Atom> = s.names.into_iter().chain(s.kept.values().copied().filter(|n| !s.globals.contains_key(n))).collect();
    names[3..].sort();
    if what == What::Stream {
        names.insert(3, s.sent);
    }
    // Being told to throw or return is rare, and has a copy to itself, so that going on doesn't have to ask.
    let copies = if what == What::Generator { 2 } else { 1 };
    let halves = Some(Arc::new(Gen { resume: number, stop: number + copies - 1, names, done, careful: careful.contains(&true), waits: what != What::Generator, stream: what == What::Stream }));
    let mut g = s.f;
    (g.nparams, g.nslots, g.kind, g.steps, g.halves) = (3, 0, FnKind::Plain, Steps::One, halves.clone());
    g.trivial_phis();
    first.halves = halves;
    verify(&first, "splitting off the first half");
    verify(&g, "splitting off the second half");
    p.fns[id as usize] = first;
    p.fns.extend((0..copies).map(|_| g.clone()));
}

/// An async function that never waits: it gives a promise that has the answer.
fn settle(mut f: Func) -> Func {
    let pos = f.pos;
    for b in f.rpo() {
        let start: Vec<V> = f.b(b).insts.iter().copied().filter(|&v| f.op(v) != &Op::Start).collect();
        f.bm(b).insts = start;
        if let Term::Ret(Some(x)) = f.b(b).term {
            let p = f.push(b, Op::NewPromise, &[], Rep::None, pos);
            f.push(b, Op::Resolve, &[p, x], Rep::None, pos);
            f.bm(b).term = Term::Ret(Some(p));
        }
    }
    reject(&mut f);
    f.steps = Steps::One;
    verify(&f, "making a function async");
    f
}
/// How many instructions at a function's start only get what it was called with.
fn given_first(f: &Func) -> usize {
    f.b(0).insts.iter().take_while(|&&v| matches!(f.op(v), Op::Param(_) | Op::Rest(_) | Op::This | Op::SelfFn | Op::Undef | Op::May)).count()
}
/// Makes any exception that leaves a function a promise that failed.
fn reject(f: &mut Func) {
    let pos = f.pos;
    let k = given_first(f);
    let n = f.cut(0, k);
    let failed = f.block();
    f.bm(0).term = Term::Try(n, failed);
    for b in f.rpo().into_iter().filter(|&b| b != 0 && b != failed) {
        f.bm(b).handler.get_or_insert(failed);
    }
    let e = f.push(failed, Op::Caught, &[], Rep::None, pos);
    let p = f.push(failed, Op::NewPromise, &[], Rep::None, pos);
    f.push(failed, Op::Reject, &[p, e], Rep::None, pos);
    f.bm(failed).term = Term::Ret(Some(p));
    f.cleanup();
}

impl Split<'_> {
    fn label(&mut self) -> Atom {
        self.count += 1;
        self.p.atoms.str(&format!("%{}.{}", self.number, self.count))
    }
    /// A new place to keep something.
    fn name(&mut self) -> Atom {
        let n = self.label();
        if self.what == What::Main {
            self.globals.insert(n, self.p.globals.len() as u32);
            self.p.globals.push(GlobalInfo { name: self.p.atoms.get(n), constant: false, declared: true, hoisted: false, scope: u32::MAX });
        }
        n
    }
    fn keeps(&self, n: Atom, x: V) -> (Op, Args) {
        match self.globals.get(&n) {
            Some(&g) => (Op::SetGlobal(g), smallvec![x]),
            None => (Op::Keep(n), smallvec![self.frame, x]),
        }
    }
    fn takes(&self, n: Atom) -> (Op, Args) {
        match self.globals.get(&n) {
            Some(&g) => (Op::GetGlobal(g), smallvec![]),
            None => (Op::Take(n), smallvec![self.frame]),
        }
    }
    /// The property that a value is kept in.
    fn home(&mut self, v: V) -> Atom {
        if !self.kept.contains_key(&v) {
            let n = self.name();
            self.kept.insert(v, n);
        }
        self.kept[&v]
    }
    /// A variable that handlers read. Its number can't be mistaken for a value's.
    fn slot(&mut self, n: u16) -> Atom {
        self.home(V::MAX - n as V)
    }
    fn keep(&mut self, b: B, n: Atom, x: V) {
        let ((op, a), pos) = (self.keeps(n, x), self.f.pos);
        self.f.push(b, op, &a, Rep::None, pos);
    }
    fn take(&mut self, b: B, n: Atom, pos: u32) -> V {
        let (op, a) = self.takes(n);
        self.f.push(b, op, &a, Rep::None, pos)
    }
    fn keep_number(&mut self, b: B, n: Atom, x: u32) {
        let pos = self.f.pos;
        let x = self.f.push(b, Op::Num(F::new(x as f64)), &[], Rep::None, pos);
        self.keep(b, n, x);
    }
    fn link(&mut self, b: B, n: B) {
        self.f.bm(b).term = Term::Jmp(n);
        self.f.bm(n).preds = smallvec![b];
    }
    /// Stops at the `await` that starts block `n`, unless there is an answer already and nothing else is waiting to
    /// run. Returns the block that stops, and the one that goes on from there.
    fn wait(&mut self, b: B, n: B, k: u32, [sent, how]: [V; 2]) -> (B, B) {
        let v = self.f.b(n).insts[0];
        let (x, pos, handler) = (self.f.args(v)[0], self.f.insts[v as usize].pos, self.f.b(b).handler);
        // Whether that has a `then` of its own doesn't matter if it's a promise.
        let asks = self.f.op(x) == &Op::Call && matches!(self.f.op(self.f.args(x)[0]), Op::Builtin(b) if b.name() == "%adopt");
        let y = if asks { self.f.args(x)[2] } else { x };
        let mut before = self.f.b(b).insts.iter().rev().filter(|&&i| !asks || i != x && !matches!(self.f.op(i), Op::Builtin(_) | Op::Undef));
        if before.next() == Some(&y) && self.f.op(y) == &Op::Call {
            self.f.direct.insert(y, how);
        }
        let r = self.f.push(b, Op::Ready, &[x, how], Rep::None, pos);
        let [stop, ready, to] = self.fork(b, n, r, handler);
        self.keep_number(stop, self.names[2], k);
        let (sort, frame) = (self.label(), self.frame);
        self.f.push(stop, Op::Park(sort), &[frame, x], Rep::None, pos);
        let now = self.f.push(ready, Op::Settled, &[x], Rep::None, pos);
        let later = self.f.push(to, Op::Sent(sort), &[frame, sent, how], Rep::None, pos);
        (self.f.insts[v as usize].op, self.f.insts[v as usize].a) = (Op::Phi, smallvec![now, later]);
        (stop, to)
    }
    /// Goes on with whoever has waited longest for an async generator, or stops until there is somebody. Returns the
    /// same as `wait`.
    fn turn(&mut self, b: B, n: B, k: u32, [sent, how]: [V; 2]) -> (B, B) {
        let (v, m) = (self.f.b(n).insts[0], self.f.b(n).insts[1]);
        let (frame, pos, handler) = (self.frame, self.f.insts[v as usize].pos, self.f.b(b).handler);
        let r = self.f.push(b, Op::Asked, &[frame], Rep::None, pos);
        let [stop, ready, to] = self.fork(b, n, r, handler);
        self.keep_number(stop, self.names[2], k);
        let now = self.f.push(ready, Op::First(self.sent), &[frame], Rep::None, pos);
        let mode = self.f.push(ready, Op::FirstMode, &[frame], Rep::None, pos);
        let later = self.f.push(to, Op::Got(self.sent), &[frame, sent], Rep::None, pos);
        (self.f.insts[v as usize].op, self.f.insts[v as usize].a) = (Op::Phi, smallvec![now, later]);
        (self.f.insts[m as usize].op, self.f.insts[m as usize].a) = (Op::Phi, smallvec![mode, how]);
        (stop, to)
    }
    /// New blocks between two: one that stops, one that is ready to go on, and one that goes on later.
    fn fork(&mut self, b: B, n: B, ready: V, handler: Option<B>) -> [B; 3] {
        let [stop, go, to] = [(); 3].map(|_| self.f.block());
        [stop, go, to].iter().for_each(|&x| self.f.bm(x).handler = handler);
        self.f.bm(b).term = Term::Br(ready, go, stop);
        self.f.bm(go).term = Term::Jmp(n);
        self.f.bm(to).term = Term::Jmp(n);
        (self.f.bm(go).preds, self.f.bm(stop).preds, self.f.bm(n).preds) = (smallvec![b], smallvec![b], smallvec![go, to]);
        self.link(stop, to);
        [stop, go, to]
    }
    /// Returns, and tells whether that was the end. Nobody asks an async function.
    fn leave(&mut self, b: B, done: bool) {
        let pos = self.f.pos;
        let x = self.f.push(b, if matches!(self.what, What::Async | What::Stream) { Op::Undef } else { Op::Bool(done) }, &[], Rep::None, pos);
        self.f.bm(b).term = Term::Ret(Some(x));
    }
    /// The body's end, with what it returns.
    fn done(&mut self, b: B, x: V, state: u32) {
        let pos = self.f.pos;
        match self.what {
            What::Generator => {
                self.keep(b, self.names[1], x);
                self.keep_number(b, self.names[2], state);
            }
            What::Async => {
                let p = self.take(b, self.names[1], pos);
                self.f.push(b, Op::Resolve, &[p, x], Rep::None, pos);
            }
            What::Main | What::Stream => {}
        }
        self.leave(b, true);
    }
    /// Where exceptions that leave the body go.
    fn failed(&mut self) -> B {
        let pos = self.f.pos;
        let b = self.f.block();
        let e = self.f.push(b, Op::Caught, &[], Rep::None, pos);
        if self.what == What::Generator {
            self.f.push(b, Op::Fail, &[self.frame], Rep::None, pos);
            self.f.bm(b).term = Term::Throw(e);
        } else {
            let p = self.take(b, self.names[1], pos);
            self.f.push(b, Op::Reject, &[p, e], Rep::None, pos);
            self.leave(b, true);
        }
        b
    }
    /// Is this easier to make again than to keep?
    fn again(&self, v: V) -> bool {
        match *self.f.op(v) {
            Op::GetGlobal(g) => self.p.globals[g as usize].constant && !self.p.globals[g as usize].hoisted,
            Op::Num(_) | Op::Str(_) | Op::Sym(_) | Op::Undef | Op::Null | Op::Bool(_) | Op::Empty | Op::Builtin(_) => true,
            _ => false,
        }
    }
    fn fetch(&mut self, b: B, v: V) -> V {
        let pos = self.f.insts[v as usize].pos;
        if self.again(v) {
            let op = self.f.op(v).clone();
            return self.f.push(b, op, &[], Rep::None, pos);
        }
        let n = self.home(v);
        self.take(b, n, pos)
    }

    /// Finds out where a generator should go on.
    fn enter(&mut self, [at, sent, mode]: [V; 3], mut ways: Vec<(Const, B)>, mut checked: Vec<(Const, B)>, done: u32) {
        let (pos, [_, result, state]) = (self.f.pos, self.names);
        let [go, other, over, busy, stop, raise, back] = [(); 7].map(|_| self.f.block());
        let num = |k: u32| Const::Num(F::new(k as f64));
        let test = |s: &mut Self, b: B, what: f64, yes: B, no: B| {
            let k = s.f.push(b, Op::Num(F::new(what)), &[], Rep::None, pos);
            let c = s.f.push(b, Op::Bin(BinOp::SEq), &[mode, k], Rep::None, pos);
            s.f.bm(b).term = Term::Br(c, yes, no);
        };
        test(self, 0, GO, go, other);
        ways.push((num(done), over));
        self.f.bm(go).term = Term::Cases(at, ways, busy);
        let u = self.f.push(over, Op::Undef, &[], Rep::None, pos);
        self.keep(over, result, u);
        self.leave(over, true);
        self.f.push(busy, Op::Busy, &[], Rep::None, pos);
        self.leave(busy, true);
        // Outside every `try`, nothing in the body can tell that it was told to stop.
        checked.push((num(done + 1), busy));
        self.f.bm(other).term = Term::Cases(at, checked, stop);
        self.keep_number(stop, state, done);
        test(self, stop, THROW, raise, back);
        self.f.bm(raise).term = Term::Throw(sent);
        self.keep(back, result, sent);
        self.leave(back, true);
    }
}

/// Blocks that can run after one, and that one.
pub(super) fn reach(f: &Func, from: B) -> Vec<B> {
    let (mut out, mut work) = (vec![], vec![from]);
    while let Some(b) = work.pop() {
        if !out.contains(&b) {
            out.push(b);
            work.extend(f.b(b).term.succs());
        }
    }
    out
}
/// Can a value made in one block still be newer than what was kept when control reaches the end of another?
fn changed(f: &Func, made: B, at: B, r: &Repair) -> bool {
    let (mut seen, mut work) = (vec![], vec![made]);
    while let Some(b) = work.pop() {
        if b == at {
            return true;
        }
        if !seen.contains(&b) {
            seen.push(b);
            work.extend(f.b(b).term.succs().into_iter().filter(|s| !r.ends.contains_key(s)));
        }
    }
    false
}
/// Gives each use the definition that reaches it. A block has at most one, before any use there.
fn repair(f: &mut Func, mut fix: FxHashMap<V, Repair>) {
    for b in f.rpo() {
        for v in f.b(b).insts.clone() {
            let phi = f.op(v) == &Op::Phi;
            for i in 0..f.args(v).len() {
                let Some(r) = fix.get_mut(&f.args(v)[i]) else { continue };
                let from = if phi { f.b(b).preds[i] } else { b };
                let x = r.at_end(f, from);
                f.insts[v as usize].a[i] = x;
            }
        }
        let new: Vec<V> = f.b(b).term.uses().into_iter().map(|x| fix.get_mut(&x).map_or(x, |r| r.at_end(f, b))).collect();
        let mut new = new.into_iter();
        f.bm(b).term.map_uses(|_| new.next().unwrap());
    }
}
