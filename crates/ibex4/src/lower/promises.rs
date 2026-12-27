//! Promises, and the functions that stop to wait for them.

use super::*;
use ibex4_abi::{FULFILLED, PROMISE_NEXT, PROMISE_SIZE, PROMISE_STATE, PROMISE_VALUE, REJECTED};

impl<'a> Low<'a> {
    /// Is a value always a promise, or never, or can't one tell?
    fn is_promise(&self, x: V) -> Option<bool> {
        let (t, objs) = (self.ty(x), self.objs(x));
        let n = objs.iter().filter(|&&o| self.a.obj(o).kind == OKind::Promise).count();
        match n {
            _ if t.objs.any() => None,
            0 => Some(false),
            n if t.only(OBJ) && n == objs.len() => Some(true),
            _ => None,
        }
    }
    /// Does the runtime have to look at this first? It could be a promise, or something with a method called `then`.
    fn may_wait(&self, x: V) -> bool {
        let has = |o: Obj| self.a.obj(o).dict || self.a.p.atoms.find("then").is_some_and(|n| self.a.inherits(o, n));
        self.is_promise(x) != Some(false) || self.objs(x).iter().any(|&o| has(o))
    }
    /// A new promise, with an answer if there is one already.
    pub(super) fn new_promise(&mut self, answer: Option<V>) -> V {
        let x = answer.map(|x| self.raw(x)).map(|x| self.conv(x, Rep::Loose));
        let p = self.alloc(PROMISE_SIZE, shape::PROMISE);
        let (none, s) = (self.k(0, Rep::Ref), self.i(if x.is_some() { FULFILLED as i64 } else { 0 }));
        self.st(Mt::W, p, PROMISE_NEXT, Alias::Promise, none);
        self.st(Mt::W, p, PROMISE_STATE, Alias::Promise, s);
        let x = x.unwrap_or_else(|| self.k(0, Rep::Loose));
        self.st(Mt::D, p, PROMISE_VALUE, Alias::Promise, x);
        self.conv(p, Rep::Ref)
    }
    /// `Promise.resolve`.
    pub(super) fn promise_of(&mut self, x: V) -> V {
        match self.is_promise(x) {
            Some(true) => self.get(x, Rep::Ref),
            Some(false) if !self.may_wait(x) => self.new_promise(Some(x)),
            _ => {
                let b = crate::builtins::Bi::find("Promise.resolve").unwrap();
                self.builtin_call(b, Arg::Undef, &[Arg::Src(x)], 0)
            }
        }
    }
    /// What a promise has, or the value itself for anything else.
    pub(super) fn settled(&mut self, x: V) -> V {
        match self.is_promise(x) {
            Some(false) => self.raw(x),
            Some(true) => {
                let r = self.get(x, Rep::Ref);
                let p = self.ptr(r);
                self.ld(Mt::D, p, PROMISE_VALUE, Alias::Promise, Rep::Loose)
            }
            None => {
                let x = self.raw(x);
                self.rt(Rt::settled, &[x])
            }
        }
    }
    pub(super) fn fulfilled(&mut self, x: V) -> V {
        let r = self.get(x, Rep::Ref);
        let p = self.ptr(r);
        let s = self.ld(Mt::W, p, PROMISE_STATE, Alias::Promise, Rep::I32);
        let bit = self.aluk(Alu::And, s, FULFILLED as i64);
        self.cmpk(Cc::Ne, bit, 0)
    }

    /// Before a function of the program is called: if it's an async one, and the running one waits for it and does
    /// nothing else first, whether it may go on instead of stopping. The running one needs that permission itself.
    pub(super) fn allow(&mut self, g: FnId) {
        let Some(&how) = self.src.direct.get(&self.now) else { return };
        if !self.a.p.fns[g as usize].halves.as_ref().is_some_and(|h| h.waits && !h.stream && h.resume != g) {
            return;
        }
        let how = self.get(how, Rep::I32);
        let (first, zero) = (self.i(3), self.i(0));
        let deeper = self.aluk(Alu::Add, how, 1);
        let resumed = self.cmpk(Cc::Lo, how, 3);
        let n = self.sel(resumed, first, deeper);
        let before = self.aluk(Alu::Sub, how, 1);
        let ok = self.cmpk(Cc::Lo, before, abi::vm::DEEPEST as i64 - 1);
        let (n, vm) = (self.sel(ok, n, zero), self.vm());
        self.st(Mt::W, vm, abi::vm::MAY, Alias::Vm, n);
    }

    pub(super) fn promise(&mut self, v: V, op: &Op, a: &[V]) {
        let (t, rep) = (self.ty(v), rep_of(self.ty(v)));
        let quiet = t.is_none() || constant(self.a, t).is_some();
        match op {
            Op::NewPromise => {
                let r = self.new_promise(None);
                self.set(v, r);
            }
            Op::Resolve if self.a.library_at(self.f, v, "$fulfill").is_some() => {
                let g = self.a.library_at(self.f, v, "$fulfill").unwrap();
                self.call_fn(g, NONE, Arg::Undef, &[Arg::Src(a[0]), Arg::Src(a[1])]);
            }
            Op::Resolve => {
                let (p, x) = (self.get(a[0], Rep::Ref), self.raw(a[1]));
                if self.may_wait(a[1]) {
                    self.rt(Rt::resolve, &[p, x]);
                    return;
                }
                let x = self.conv(x, Rep::Loose);
                let q = self.ptr(p);
                let first = self.ld(Mt::W, q, PROMISE_NEXT, Alias::Promise, Rep::Ref);
                let (alone, s) = (self.cmpk(Cc::Eq, first, 0), self.i(FULFILLED as i64));
                self.either(
                    alone,
                    Rep::None,
                    |l| {
                        l.st(Mt::W, q, PROMISE_STATE, Alias::Promise, s);
                        l.st(Mt::D, q, PROMISE_VALUE, Alias::Promise, x);
                        l.barrier(q, 0, l.ty(a[1]));
                        NONE
                    },
                    |l| l.rt(Rt::settle, &[p, x, s]),
                );
            }
            Op::Reject => {
                let (p, x, s) = (self.get(a[0], Rep::Ref), self.raw(a[1]), self.i(REJECTED as i64));
                self.rt(Rt::settle, &[p, x, s]);
            }
            Op::Ready => {
                let (how, vm) = (self.get(a[1], Rep::I32), self.vm());
                let n = self.ld(Mt::W, vm, abi::vm::JOBS, Alias::Jobs, Rep::I32);
                let mut ok = self.cmpk(Cc::Gt, how, 0);
                let idle = self.cmpk(Cc::Eq, n, 0);
                ok = self.alu(Alu::And, ok, idle);
                let there = match self.is_promise(a[0]) {
                    Some(true) => self.fulfilled(a[0]),
                    Some(false) if !self.may_wait(a[0]) => self.k(1, Rep::Bool),
                    _ => {
                        let x = self.raw(a[0]);
                        self.rt(Rt::is_ready, &[x])
                    }
                };
                ok = self.alu(Alu::And, ok, there);
                self.set(v, ok);
            }
            Op::Settled if quiet => {}
            Op::Settled => {
                let x = self.settled(a[0]);
                let x = self.conv(x, rep);
                self.set(v, x);
            }
            Op::Park(_) => {
                let (r, x) = (self.get(a[0], Rep::Ref), self.raw(a[1]));
                self.rt(Rt::park, &[r, x]);
            }
            Op::Sent(_) => {
                let how = self.get(a[2], Rep::I32);
                let ok = self.cmpk(Cc::Ne, how, REJECTED as i64);
                let failed = self.unless(ok, true);
                let on = self.cur;
                self.start(failed);
                let x = self.raw(a[1]);
                self.rt(Rt::throw_value, &[x]);
                self.start(on);
                if !quiet {
                    let x = self.get(a[1], rep);
                    self.set(v, x);
                }
            }
            Op::May => {
                let (vm, zero) = (self.vm(), self.i(0));
                let x = self.ld(Mt::W, vm, abi::vm::MAY, Alias::Vm, Rep::I32);
                self.st(Mt::W, vm, abi::vm::MAY, Alias::Vm, zero);
                self.set(v, x);
            }
            _ => {
                let how = if self.f == 0 { self.i(1) } else { self.get(a[1], Rep::I32) };
                let g = self.src.halves.as_ref().unwrap().resume;
                let x = self.call_fn(g, NONE, Arg::Undef, &[Arg::Src(a[0]), Arg::Undef, Arg::New(how)]);
                if !quiet && !self.dead {
                    let x = self.conv(x, rep);
                    self.set(v, x);
                }
            }
        }
    }
}
