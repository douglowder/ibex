//! Async generators and the loops that wait for what they give.

use super::*;
use ibex4_abi::{FULFILLED, GO, REJECTED, RETURN, STREAM_QUEUE};

impl<'a> Low<'a> {
    /// Who waits for an async generator, if anybody does.
    fn queue(&mut self, frame: V) -> V {
        let p = self.ptr(frame);
        self.ld(Mt::W, p, STREAM_QUEUE, Alias::Promise, Rep::Ref)
    }
    pub(super) fn stream(&mut self, v: V, op: &Op, a: &[V]) {
        let rep = rep_of(self.ty(v));
        let quiet = self.ty(v).is_none() || constant(self.a, self.ty(v)).is_some();
        let frame = self.get(a[0], Rep::Ref);
        match *op {
            Op::Ask(_, ends) if self.a.streams(self.ty(a[1])) => {
                let (it, how) = (self.get(a[1], Rep::Ref), self.i(if ends { RETURN } else { GO } as i64));
                let none = self.known(Known::Odd(abi::UNDEF), Rep::Loose);
                let one = if let [o] = *self.objs(a[1]) { Some(self.a.obj(o).kind) } else { None };
                let Some(OKind::Stream(g)) = one else {
                    self.rt(Rt::stream_ask, &[it, frame, none, how]);
                    return;
                };
                // Nobody else is there, as a rule. Then the loop is all there is in the queue.
                let first = self.queue(it);
                let alone = self.cmpk(Cc::Eq, first, 0);
                self.either(
                    alone,
                    Rep::None,
                    |s| {
                        let p = s.ptr(it);
                        s.st(Mt::W, p, STREAM_QUEUE, Alias::Promise, frame);
                        s.barrier(p, 0, s.ty(a[0]));
                        s.call_fn(g, NONE, Arg::Undef, &[Arg::Src(a[1]), Arg::Undef, Arg::New(how)]);
                        NONE
                    },
                    |s| s.rt(Rt::stream_ask, &[it, frame, none, how]),
                );
            }
            Op::Ask(_, ends) => {
                let Some(g) = self.a.library_at(self.f, v, if ends { "$asyncLeave" } else { "$asyncAsk" }) else { return self.end(Term::Dead) };
                let x = self.library_call(g, &[a[1]]);
                if !self.dead {
                    self.rt(Rt::park, &[frame, x]);
                }
            }
            Op::Answer(over) => {
                let x = self.raw(a[1]);
                let (x, who, state) = (self.conv(x, Rep::Loose), self.rt(Rt::stream_take, &[frame]), self.i(FULFILLED as i64));
                let bare = |s: &mut Self| {
                    let x = if over { s.known(Known::Odd(abi::EMPTY), Rep::Loose) } else { x };
                    s.rt(Rt::wake, &[who, x, state])
                };
                let Some(o) = self.site(v, 0) else {
                    bare(self);
                    return;
                };
                let p = self.ptr(who);
                let s = self.shape_of(p);
                let asked = self.cmpk(Cc::Eq, s, shape::PROMISE as i64);
                let names = ["value", "done"].map(|n| self.a.p.atoms.find(n).unwrap());
                self.either(
                    asked,
                    Rep::None,
                    |s| {
                        let done = s.k(over as i64, Rep::Bool);
                        let made = s.made_with(o, &[(names[0], Arg::New(x)), (names[1], Arg::New(done))]);
                        let made = s.conv(made, Rep::Loose);
                        s.rt(Rt::settle, &[who, made, state])
                    },
                    bare,
                );
            }
            Op::Refuse => {
                let x = self.raw(a[1]);
                let (x, who, state) = (self.conv(x, Rep::Loose), self.rt(Rt::stream_take, &[frame]), self.i(REJECTED as i64));
                self.rt(Rt::wake, &[who, x, state]);
            }
            _ if quiet => {}
            Op::Got(_) => {
                let x = self.get(a[1], rep);
                self.set(v, x);
            }
            _ => {
                let x = match *op {
                    Op::Asked => {
                        let q = self.queue(frame);
                        self.cmpk(Cc::Ne, q, 0)
                    }
                    Op::First(_) => self.rt(Rt::stream_first, &[frame]),
                    _ => self.rt(Rt::stream_mode, &[frame]),
                };
                let x = self.conv(x, rep);
                self.set(v, x);
            }
        }
    }
    /// Calls this instruction's copy of a library function, and gives what that returns in any form.
    fn library_call(&mut self, g: FnId, a: &[V]) -> V {
        let args: Vec<Arg> = a.iter().map(|&x| Arg::Src(x)).collect();
        let x = self.call_fn(g, NONE, Arg::Undef, &args);
        if self.dead {
            return NONE;
        }
        match constant(self.a, &self.a.fns[g as usize].ret.ty) {
            Some(k) => self.known(k, Rep::Loose),
            None => self.conv(x, Rep::Loose),
        }
    }
    /// The built-ins that `for await` uses.
    pub(super) fn stream_builtin(&mut self, v: V, name: &str, a: &[V]) -> Option<V> {
        let rep = rep_of(self.ty(v));
        let ours = a.first().is_some_and(|&x| self.a.streams(self.ty(x)));
        Some(match name {
            "%async" | "%asyncItem" if ours => self.get(*a.last().unwrap(), rep),
            "%asyncOver" if ours => self.is_kind(a[1], EMPTY),
            // One of them always wants to know, and what it answers needs no check.
            "%asyncCloses" | "%asyncChecked" if ours => NONE,
            "%async" => {
                let (x, said) = (self.raw(a[0]), self.said());
                let x = self.conv(x, Rep::Loose);
                self.rt(Rt::async_check, &[x, said]);
                self.call_library(v, "$async", &a[..1])
            }
            "%asyncOver" | "%asyncItem" | "%asyncChecked" => self.call_library(v, &format!("${}", &name[1..]), &a[1..2]),
            "%asyncCloses" => self.call_library(v, "$asyncCloses", &a[..1]),
            "%walk" => {
                let all = self.ty(a[0]).only(OBJ) && self.objs(a[0]).iter().all(|&o| matches!(self.a.obj(o).kind, OKind::Iter | OKind::Generator(_)));
                if all {
                    self.get(a[0], rep)
                } else {
                    let x = self.raw(a[0]);
                    let x = self.conv(x, Rep::Loose);
                    self.new_iter(v, x, 3)
                }
            }
            "%stop" => {
                let null = |s: &mut Self| s.known(Known::Odd(abi::NULL), rep);
                let Some(o) = self.site(v, 0) else { return Some(null(self)) };
                let stop = |s: &mut Self| {
                    let x = s.stepped(o, a[0], Arg::Undef, 2);
                    if s.dead { NONE } else { s.conv(x, rep) }
                };
                if self.objs(a[0]).iter().all(|&o| matches!(self.a.obj(o).kind, OKind::Generator(_))) {
                    stop(self)
                } else {
                    let ours = self.is_generator(a[0]);
                    self.either(ours, rep, stop, null)
                }
            }
            _ => return None,
        })
    }
    fn call_library(&mut self, v: V, name: &str, a: &[V]) -> V {
        match self.a.library_at(self.f, v, name) {
            Some(g) => self.library_call(g, a),
            None => {
                self.end(Term::Dead);
                NONE
            }
        }
    }
}
