//! Iteration: over arrays and strings by position, over generators by calling them, and over everything else through
//! the runtime.

use super::arrays::Elems;
use super::*;
use crate::infer::cases::original;

impl<'a> Low<'a> {
    /// The strings that `f` goes over, where nothing but the loop or the pattern sees how that is done.
    pub(super) fn find_texts(a: &Infer, f: FnId, src: &Func) -> FxHashSet<V> {
        let mut out = FxHashSet::default();
        let insts = || src.rpo().into_iter().flat_map(|b| src.b(b).insts.iter().copied());
        out.extend(insts().filter(|&v| src.op(v) == &Op::IterInit && a.ty(f, src.args(v)[0]).only(STR)));
        for v in insts() {
            let ours = matches!(src.op(v), Op::IterDone | Op::IterValue | Op::IterTake | Op::IterClose | Op::IterFail);
            src.args(v).iter().skip(ours as usize).for_each(|x| { out.remove(x); });
        }
        src.rpo().iter().for_each(|&b| src.b(b).term.uses().iter().for_each(|x| { out.remove(x); }));
        out
    }
    /// The same operations when the iterator is the string, or an array if some characters are pairs of code units.
    fn iterate_text(&mut self, v: V, op: &Op, a: &[V]) {
        if op == &Op::IterInit {
            let r = self.get(a[0], Rep::Ref);
            let f = self.flat(r);
            let p = self.ptr(f);
            let shape = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
            let one = self.cmpk(Cc::Eq, shape, shape::STR1 as i64);
            let r = self.either(one, Rep::Ref, |_| f, |s| s.rt(Rt::str_points, &[f]));
            return self.set(v, r);
        }
        if matches!(op, Op::IterClose | Op::IterFail) || constant(self.a, self.ty(v)).is_some() {
            return;
        }
        let r = self.get(a[0], Rep::Ref);
        let (p, i) = (self.ptr(r), self.get(a[1], Rep::I32));
        // Strings and arrays have their length at the same place.
        let n = self.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32);
        if op == &Op::IterDone {
            let x = self.cmp(Cc::Ge, i, n);
            return self.set(v, x);
        }
        let read = |s: &mut Self| {
            let shape = s.ld(Mt::W, p, abi::H_SHAPE, Alias::Frozen, Rep::I32);
            let one = s.cmpk(Cc::Eq, shape, shape::STR1 as i64);
            let short = |s: &mut Self| {
                let d = s.chars(p);
                let c = s.e(Op::LdX(Mt::U8, Alias::Frozen), &[d, i], Rep::I32);
                s.out.range.insert(c, (0, 255));
                s.char_text(c)
            };
            s.either(one, Rep::Ref, short, |s| s.rt(Rt::str_point, &[r, i]))
        };
        let rep = rep_of(self.ty(v));
        let x = if op == &Op::IterValue {
            read(self)
        } else {
            let ok = self.cmp(Cc::Lo, i, n);
            self.either(ok, rep, read, |s| s.missing(rep))
        };
        self.set(v, x);
    }
    pub(super) fn iterate(&mut self, v: V, op: &Op, a: &[V]) {
        if self.texts.contains(if op == &Op::IterInit { &v } else { &a[0] }) {
            return self.iterate_text(v, op, a);
        }
        if self.is_record(a[0]) {
            return self.match_items(v, op, a);
        }
        let t = self.ty(a[0]);
        let rep = rep_of(self.ty(v));
        let e = self.elems(a[0]);
        match op {
            Op::IterInit => {
                let all = |s: &Self, f: &dyn Fn(OKind) -> bool| t.only(OBJ) && s.objs(a[0]).iter().all(|&o| f(s.a.obj(o).kind));
                let want = self.elems(v);
                if want.is_some() && all(self, &|k| matches!(k, OKind::Array | OKind::Typed(_))) || all(self, &|k| matches!(k, OKind::Iter | OKind::Generator(_))) {
                    return self.alias(v, a[0]);
                }
                if let (true, Some(Elems::Array { slot, .. })) = (t.only(STR), want) {
                    let (s, k) = (self.get(a[0], Rep::Ref), self.i(slot.array() as i64));
                    let x = self.rt(Rt::str_chars, &[s, k]);
                    return self.set(v, x);
                }
                if let Some(r) = self.make_walk(v, a[0]) {
                    return self.set(v, r);
                }
                let x = self.raw(a[0]);
                let Some(e) = want else {
                    let r = self.new_iter(v, x, 3);
                    return self.set(v, r);
                };
                // An array in the format the loop expects, a string, or something that can't be iterated.
                let s = match e {
                    Elems::Array { slot, .. } => slot.array(),
                    Elems::Typed { kind, .. } => shape::TYPED + kind as u32,
                };
                let mut bad = vec![];
                if self.out.rep(x).untyped() {
                    let is = self.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
                    bad.push(self.unless(is, true));
                }
                let r = self.conv(x, Rep::Ref);
                let p = self.ptr(r);
                let have = self.shape_of(p);
                let mut arms = vec![];
                let ok = self.cmpk(Cc::Eq, have, s as i64);
                let other = self.unless(ok, true);
                self.arm(&mut arms, r);
                self.start(other);
                if t.may(STR) {
                    let d = self.aluk(Alu::Sub, have, shape::STR1 as i64);
                    let ok = self.cmpk(Cc::Ls, d, (shape::ROPE - shape::STR1) as i64);
                    bad.push(self.unless(ok, true));
                    let k = self.i(s as i64);
                    let y = self.rt(Rt::str_chars, &[r, k]);
                    self.arm(&mut arms, y);
                } else {
                    let said = self.said();
                    self.rt(Rt::throw_not_iterable, &[x, said]);
                }
                for b in bad {
                    self.start(b);
                    let said = self.said();
                    self.rt(Rt::throw_not_iterable, &[x, said]);
                }
                let r = self.meet(arms, Rep::Ref);
                self.set(v, r);
            }
            Op::IterDone => {
                let x = match e {
                    Some(e) => {
                        let r = self.get(a[0], Rep::Ref);
                        let p = self.ptr(r);
                        let (n, i) = (self.len(p, e), self.get(a[1], Rep::I32));
                        self.cmp(Cc::Ge, i, n)
                    }
                    None => self.advance(a[0], a.get(2).map_or(Arg::Undef, |&x| Arg::Src(x)), 0),
                };
                self.set(v, x);
            }
            Op::IterThrow | Op::IterReturn => {
                // Arrays, strings and collections have neither method.
                let x = match (self.runs(a[0]), op) {
                    (true, _) => self.advance(a[0], Arg::Src(a[1]), if op == &Op::IterThrow { 1 } else { 2 }),
                    (_, Op::IterThrow) => self.rt(Rt::throw_no_throw, &[]),
                    _ => self.k(1, Rep::Bool),
                };
                self.set(v, x);
            }
            Op::IterResult => {
                let x = match (self.runs(a[0]), self.a.generator(self.ty(a[0]))) {
                    (false, _) => self.get(a[1], rep),
                    (_, Some(_)) => self.last(a[0], true, rep),
                    _ => {
                        // Of several things, only generators return something of their own.
                        let ours = self.is_generator(a[0]);
                        self.either(ours, rep, |s| s.last(a[0], true, rep), |s| s.get(a[1], rep))
                    }
                };
                self.set(v, x);
            }
            Op::IterValue => {
                let x = match e {
                    Some(e) => {
                        let r = self.get(a[0], Rep::Ref);
                        let p = self.ptr(r);
                        let (d, i) = (self.data(p, e), self.get(a[1], Rep::I32));
                        self.load(e, d, i)
                    }
                    None => self.last(a[0], false, rep),
                };
                self.set(v, x);
            }
            Op::IterTake if constant(self.a, self.ty(v)).is_some() && e.is_some() => {}
            Op::IterTake => {
                let r = self.get(a[0], Rep::Ref);
                let x = match e {
                    Some(e) => {
                        let p = self.ptr(r);
                        let i = self.get(a[1], Rep::I32);
                        let sure = self.within(a[0], a[1]);
                        if sure {
                            let d = self.data(p, e);
                            self.load(e, d, i)
                        } else {
                            let n = self.len(p, e);
                            let ok = self.cmp(Cc::Lo, i, n);
                            self.either(
                                ok,
                                rep,
                                |s| {
                                    let d = s.data(p, e);
                                    s.load(e, d, i)
                                },
                                |s| s.missing(rep),
                            )
                        }
                    }
                    None => {
                        let done = self.advance(a[0], Arg::Undef, 0);
                        if self.dead {
                            return;
                        }
                        let more = self.e(Op::Not, &[done], Rep::Bool);
                        self.either(more, rep, |s| s.last(a[0], false, rep), |s| s.missing(rep))
                    }
                };
                self.set(v, x);
            }
            Op::IterRest => {
                let o = self.site(v, 0).unwrap();
                let (r, slot) = (self.get(a[0], Rep::Ref), self.l.elem(o));
                let x = if e.is_none() {
                    // The iterator goes on from where it is, and knows what its pairs look like.
                    let (x, k) = (self.new_array(self.l.class(o), slot, &[]), self.i(0));
                    let (r, none) = (self.conv(r, Rep::Loose), self.k(0, Rep::Ref));
                    self.rt(Rt::arr_push_all, &[x, r, k, none]);
                    x
                } else {
                    // Missing elements are missing in a slice too, but `undefined` here.
                    let holes = matches!(e, Some(Elems::Array { holes: true, .. }));
                    let s = if holes { shape::ARR_ANY } else { slot.array() };
                    let (i, z, s) = (self.get(a[1], Rep::I32), self.i(i32::MAX as i64), self.i(s as i64));
                    let part = self.rt(Rt::arr_slice, &[r, i, z, s]);
                    if holes {
                        let x = self.new_array(self.l.class(o), slot, &[]);
                        let (part, k, none) = (self.conv(part, Rep::Loose), self.i(0), self.k(0, Rep::Ref));
                        self.rt(Rt::arr_push_all, &[x, part, k, none]);
                        x
                    } else {
                        part
                    }
                };
                self.set(v, x);
            }
            Op::IterClose => self.finish(a[0]),
            Op::IterFail => {
                // Whatever this throws gives way to the exception that is the reason for it.
                let (try_it, ignore, on) = (self.block(true), self.block(true), self.block(true));
                self.end(Term::Try(try_it, ignore));
                self.out.bm(try_it).handler = Some(ignore);
                self.start(try_it);
                self.finish(a[0]);
                self.go(on);
                self.start(ignore);
                self.go(on);
                self.start(on);
            }
            Op::ForInKeys => {
                let x = self.raw(a[0]);
                let y = self.rt(Rt::keys, &[x]);
                let vm = self.vm();
                let s = self.ld(Mt::W, vm, abi::vm::LISTS, Alias::Vm, Rep::I32);
                self.lists.insert(v, s);
                self.set(v, y);
            }
            Op::ForInHas => {
                // Text never changes, and nothing else that isn't an object has names to list.
                let fixed = self.objs(a[0]).iter().all(|&o| {
                    let x = self.a.obj(o);
                    !x.table() && matches!(x.kind, OKind::Literal | OKind::Instance(_)) && x.props.values().all(|p| p.always || !p.exists)
                });
                let x = if fixed && !t.may(BIG) {
                    self.k(1, Rep::Bool)
                } else {
                    let ask = |s: &mut Self| {
                        let is = s.is_kind(a[0], OBJ);
                        s.either(is, Rep::Bool, |s| s.with(a[0], t.keep(OBJ), |s| s.is_in(a[1], a[0])), |s| s.k(1, Rep::Bool))
                    };
                    match self.still(a[0], a[1]) {
                        Some(same) => self.either(same, Rep::Bool, |s| s.k(1, Rep::Bool), ask),
                        None => ask(self),
                    }
                };
                self.set(v, x);
            }
            _ => unreachable!(),
        }
    }
    /// If a key comes from a loop over an object's names: does the object still have the shape that it had when they were
    /// listed? Then it has them all.
    pub(super) fn still(&mut self, base: V, k: V) -> Option<V> {
        let key = original(self.src, k);
        let list = *self.src.args(key).first().filter(|_| self.src.op(key) == &Op::IterValue)?;
        let then = *self.lists.get(&list)?;
        if original(self.src, self.src.args(list)[0]) != original(self.src, base) {
            return None;
        }
        let x = self.raw(base);
        let (_, s, _) = self.any_shape(x);
        Some(self.cmp(Cc::Eq, s, then))
    }
    /// An iterator object. Kind 0 gives values, 1 keys, 2 pairs, and 3 whatever a loop over the value gives.
    pub(super) fn new_iter(&mut self, v: V, x: V, what: i64) -> V {
        let k = self.i(what | self.pairs(v) << 8);
        let said = self.said();
        self.rt(Rt::iter_new, &[x, k, said])
    }
    /// The shape of the arrays of a key and a value that an instruction makes for each entry of a `Map`.
    pub(super) fn pairs(&self, v: V) -> i64 {
        self.site(v, 9).map_or(0, |o| self.l.elem(o).array()) as i64
    }
    // ----- generators -----
    /// Can this be a generator, which runs code of the program when it is iterated?
    pub(super) fn runs(&self, it: V) -> bool {
        self.objs(it).iter().any(|&o| matches!(self.a.obj(o).kind, OKind::Generator(_)))
    }
    /// Moves an iteration on, and tells whether that was its end. `mode` is 1 to throw what is sent, and 2 to return it.
    pub(super) fn advance(&mut self, it: V, sent: Arg, mode: i64) -> V {
        if let (0, Some((w, _))) = (mode, self.walk(it)) {
            return self.step(it, w);
        }
        let m = self.i(mode);
        if let Some(g) = self.a.generator(self.ty(it)) {
            return self.call_fn(g + (mode != 0) as FnId, NONE, Arg::Undef, &[Arg::Src(it), sent, Arg::New(m)]);
        }
        let (r, x) = (self.get(it, Rep::Ref), self.arg(sent, Rep::Loose));
        self.rt(Rt::iter_step, &[r, x, m])
    }
    /// What an iteration gave last, or what it returned.
    pub(super) fn last(&mut self, it: V, returned: bool, rep: Rep) -> V {
        if let Some(g) = self.a.generator(self.ty(it)) {
            let h = self.a.p.fns[g as usize].halves.as_ref().unwrap();
            return self.take(it, if returned { h.result() } else { h.value() }, rep);
        }
        if let Some((w, what)) = self.walk(it) {
            return if returned { self.missing(rep) } else { self.item(it, w, what, rep) };
        }
        let (r, k) = (self.get(it, Rep::Ref), self.i(returned as i64));
        let x = self.rt(Rt::iter_value, &[r, k]);
        self.conv(x, rep)
    }
    /// Ends an iteration before it is over.
    fn finish(&mut self, it: V) {
        if !self.runs(it) {
            return;
        }
        match self.a.generator(self.ty(it)) {
            Some(g) if self.l.quiet.contains(&g) => {
                let h = self.a.p.fns[g as usize].halves.as_ref().unwrap();
                self.keep_state(it, h.state(), h.done);
            }
            _ => drop(self.advance(it, Arg::Undef, 2)),
        }
    }
    /// Would a handler do nothing but pass an exception on?
    pub(super) fn idle(&self, h: B) -> bool {
        let k = self.src.b(h);
        matches!(k.term, Term::Throw(v) if self.src.op(v) == &Op::Caught)
            && k.insts.iter().all(|&v| match self.src.op(v) {
                Op::Caught | Op::Take(_) | Op::Phi => true,
                Op::IterFail => !self.runs(self.src.args(v)[0]),
                Op::Fail => !self.l.recursive[self.f as usize],
                _ => false,
            })
    }
    /// Reads what a generator keeps under a name.
    fn take(&mut self, it: V, n: Atom, rep: Rep) -> V {
        let t = &self.a.obj(self.objs(it)[0]).props[&n].cell.ty;
        if let Some(k) = constant(self.a, t).or(t.is_none().then_some(Known::Odd(abi::UNDEF))) {
            return self.known(k, rep);
        }
        let Some(&h) = self.l.homes.get(&n) else {
            self.unsupported("a generator that keeps this many values");
            return NONE;
        };
        let r = self.get(it, Rep::Ref);
        let p = self.ptr(r);
        let x = self.ld(h.slot.mt(), p, h.off, Alias::Field(n), h.slot.rep());
        self.learn(x, t);
        self.conv(x, rep)
    }
    fn keep(&mut self, it: V, n: Atom, x: Arg, t: &Ty) {
        let Some(&h) = self.l.homes.get(&n) else {
            let all = &self.a.obj(self.objs(it)[0]).props[&n].cell.ty;
            if constant(self.a, all).is_none() && !all.is_none() {
                self.unsupported("a generator that keeps this many values");
            }
            return;
        };
        let (r, x) = (self.get(it, Rep::Ref), self.arg(x, h.slot.rep()));
        let p = self.ptr(r);
        self.st(h.slot.mt(), p, h.off, Alias::Field(n), x);
        self.barrier(p, 0, t);
    }
    fn keep_state(&mut self, it: V, n: Atom, state: u32) {
        let x = self.i(state as i64);
        self.keep(it, n, Arg::New(x), &Ty::number());
    }
    pub(super) fn is_generator(&mut self, v: V) -> V {
        let r = self.get(v, Rep::Ref);
        let p = self.ptr(r);
        let s = self.shape_of(p);
        let p = self.record(s);
        let kind = self.ld(Mt::U8, p, abi::SHAPES + abi::sh::KIND, Alias::Frozen, Rep::I32);
        self.cmpk(Cc::Eq, kind, abi::Kind::Generator as i64)
    }
    /// The object that `next`, `throw` or `return` gives, unless that never comes back.
    pub(super) fn stepped(&mut self, o: Obj, it: V, sent: Arg, mode: i64) -> V {
        let done = self.advance(it, sent, mode);
        if self.dead {
            return NONE;
        }
        let names = ["value", "done"].map(|n| self.a.p.atoms.find(n).unwrap());
        let of = |i: usize| &self.a.obj(o).props[&names[i]].cell.ty;
        let (rep, may) = (rep_of(of(0)), of(1));
        let x = match (may.may(FALSE), may.may(TRUE)) {
            (true, false) => self.last(it, false, rep),
            (false, _) => self.last(it, true, rep),
            _ => {
                let more = self.e(Op::Not, &[done], Rep::Bool);
                self.either(more, rep, |s| s.last(it, false, rep), |s| s.last(it, true, rep))
            }
        };
        self.made_with(o, &[(names[0], Arg::New(x)), (names[1], Arg::New(done))])
    }
    pub(super) fn generator(&mut self, v: V, op: &Op, a: &[V]) {
        let h = self.src.halves.as_ref().unwrap();
        match op {
            Op::Frame(names) => {
                let o = self.objs(v)[0];
                let mut vals = vec![];
                for (n, &x) in names.iter().zip(a) {
                    match self.l.homes.get(n) {
                        Some(&s) => vals.push((*n, s, self.get(x, s.slot.rep()))),
                        None if constant(self.a, self.ty(x)).is_none() => return self.unsupported("a generator that keeps this many values"),
                        None => {}
                    }
                }
                let p = self.alloc(self.l.sizes[&o], self.l.shape[&o]);
                if h.stream {
                    let nobody = self.k(0, Rep::Ref);
                    self.st(Mt::W, p, abi::STREAM_QUEUE, Alias::Promise, nobody);
                }
                // The collector looks at every place that can hold a reference, filled or not.
                for &n in h.names.iter().filter(|n| !vals.iter().any(|x| x.0 == **n)) {
                    match self.l.homes.get(&n) {
                        Some(s) if s.slot.store == abi::Store::Ref => {
                            let zero = self.k(0, Rep::Ref);
                            self.st(Mt::W, p, s.off, Alias::Field(n), zero);
                        }
                        Some(s) if s.slot.store == abi::Store::Any => {
                            let zero = self.k(0, Rep::I64);
                            self.st(Mt::D, p, s.off, Alias::Field(n), zero);
                        }
                        _ => {}
                    }
                }
                for (n, s, x) in vals {
                    self.st(s.slot.mt(), p, s.off, Alias::Field(n), x);
                }
                let r = self.conv(p, Rep::Ref);
                self.set(v, r);
            }
            Op::Keep(n) => self.keep(a[0], *n, Arg::Src(a[1]), self.ty(a[1])),
            Op::Take(n) => {
                if constant(self.a, self.ty(v)).is_none() {
                    let x = self.take(a[0], *n, rep_of(self.ty(v)));
                    self.set(v, x);
                }
            }
            // Only one that can end up calling itself can be found running.
            Op::Begin => self.keep_state(a[0], h.state(), h.done + self.l.recursive[self.f as usize] as u32),
            Op::Fail if self.l.recursive[self.f as usize] => self.keep_state(a[0], h.state(), h.done),
            Op::Fail => {}
            _ => drop(self.rt(Rt::throw_running, &[])),
        }
    }
}
