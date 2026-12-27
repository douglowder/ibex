//! Built-in functions that are compiled in place. The rest are calls to the runtime.

use super::objects::Key;
use super::arrays::Elems;
use super::*;
use crate::infer::Answer;

/// A step of an array pipeline: `map`, or else `filter`, and its callback.
type Step = (bool, V);
fn math1(name: &str) -> Option<usize> {
    abi::MATH1.iter().position(|f| name.strip_prefix("Math.") == Some(f))
}
/// Which argument has to be a function, and how the error for others reads (`abi::NEED_CALLBACK`...).
pub(super) fn takes_function(name: &str) -> Option<(usize, i64)> {
    let (what, i) = match name.split_once('#') {
        Some(("Array" | "Typed", "sort" | "toSorted")) => (abi::NEED_ORDER, 0),
        Some((of @ ("Array" | "Typed"), m)) if m.starts_with("find") || m.starts_with("reduce") || matches!(m, "map" | "filter" | "forEach" | "some" | "every" | "flatMap") => (if of == "Typed" { abi::NEED_VALUE } else { abi::NEED_CALLBACK }, 0),
        Some(("Map" | "Set", "forEach")) => (abi::NEED_CALLBACK, 0),
        Some(("TypedArray", "from")) => (abi::NEED_CALLBACK | abi::NEED_MAYBE, 1),
        None if name == "Array.from" => (abi::NEED_CALLBACK | abi::NEED_MAYBE, 1),
        None if matches!(name, "Object.groupBy" | "Map.groupBy") => (abi::NEED_VALUE, 1),
        None if name == "Promise" => (abi::NEED_RESOLVER, 0),
        _ => return None,
    };
    Some((i, what as i64))
}
/// What to do about elements that were never set.
#[derive(Clone, Copy, PartialEq)]
enum Gaps {
    Skip,
    Undefined,
    /// What comes out would have them too, and its type says it can't.
    Stop,
}

impl<'a> Low<'a> {
    /// Finds `map` and `filter` calls whose only use is to feed another array method, and whose callbacks can't
    /// tell when they run. The consumer then does all the steps for each element in turn, and the arrays in
    /// between are never made.
    ///
    /// @ref LLP 0038#7-the-compiler — pipelines become one loop
    pub(super) fn find_chains(&mut self, order: &[B]) {
        for &b in order {
            let insts = &self.src.b(b).insts;
            for (at, &v) in insts.iter().enumerate() {
                let Some((name, base)) = self.array_call(v) else { continue };
                if !matches!(name, "map" | "filter" | "reduce" | "forEach" | "some" | "every" | "find" | "findIndex") || !matches!(self.src.op(base), Op::Call) {
                    continue;
                }
                let Some((inner, _)) = self.array_call(base) else { continue };
                let ours = |v: V, m: &str| self.a.library_for(self.f, v, Bi::find(&format!("Array#{m}")).unwrap()).is_some();
                if ours(v, name) || ours(base, inner) {
                    continue;
                }
                if !matches!(inner, "map" | "filter") || self.uses[base as usize] != 2 || !self.plain_callback(base) || !self.plain_callback(v) {
                    continue;
                }
                let Some(from) = insts.iter().position(|&x| x == base) else { continue };
                // These see positions, and the elements that were never set.
                let whole = !matches!(self.elems(self.source(base)), Some(Elems::Array { holes: true, .. }));
                if name.starts_with("find") && !(whole && (name == "find" || self.keeps_all(base))) {
                    continue;
                }
                let quiet = insts[from + 1..at].iter().all(|&x| {
                    matches!(self.src.op(x), Op::Closure(_) | Op::GetProp(_) | Op::Undef | Op::Num(_) | Op::Str(_) | Op::Sym(_) | Op::Null | Op::Bool(_) | Op::Refine(_) | Op::GetGlobal(_)) || self.fused[x as usize]
                });
                if quiet {
                    self.fused[base as usize] = true;
                }
            }
        }
    }
    /// The array that the steps folded into this one start from.
    fn source(&self, mut v: V) -> V {
        loop {
            v = self.src.args(v)[1];
            if !self.fused[v as usize] {
                return v;
            }
        }
    }
    /// Does this step, and all that are folded into it, give an element for each it gets?
    fn keeps_all(&self, v: V) -> bool {
        self.array_call(v).unwrap().0 == "map" && (!self.fused[self.src.args(v)[1] as usize] || self.keeps_all(self.src.args(v)[1]))
    }
    /// Is this a call of an array method on arrays? Gives the method and the array.
    fn array_call(&self, v: V) -> Option<(&'static str, V)> {
        if self.src.op(v) != &Op::Call {
            return None;
        }
        let a = self.src.args(v);
        let Some(Known::Builtin(b)) = constant(self.a, self.ty(a[0])) else { return None };
        self.elems(a[1])?;
        Some((b.name().strip_prefix("Array#")?, a[1]))
    }
    /// A callback that only computes: it can't fail, change anything, or see the array or how many came before.
    fn plain_callback(&self, call: V) -> bool {
        let a = self.src.args(call);
        let reduce = self.array_call(call).unwrap().0 == "reduce";
        if a.len() != if reduce { 4 } else { 3 } {
            return false;
        }
        let objs = self.objs(a[2]);
        self.ty(a[2]).only(OBJ)
            && !objs.is_empty()
            && objs.iter().all(|&o| match self.a.obj(o).kind {
                OKind::Function(g) => self.l.sigs[g as usize].params.iter().all(|p| p.0 < 1 + reduce as u16) && self.l.sigs[g as usize].rest.is_none() && self.a.is_plain(g),
                _ => false,
            })
    }

    /// Runs `body` for each element, after any steps folded into the array. The body returns the values carried to
    /// the next element. It may end the loop early by leaving the block dead.
    fn each(&mut self, base: V, gaps: Gaps, init: &[V], body: &mut dyn FnMut(&mut Self, V, V, &[V]) -> Vec<V>) -> Vec<V> {
        let mut steps: Vec<Step> = vec![];
        let mut src = base;
        while self.fused[src as usize] {
            let a = self.src.args(src);
            steps.push((self.array_call(src).unwrap().0 == "map", a[2]));
            src = a[1];
        }
        steps.reverse();
        let e = self.elems(src).unwrap();
        let r = self.get(src, Rep::Ref);
        let p = self.ptr(r);
        let n = self.len(p, e);
        let shrinks = self.objs(src).iter().any(|&o| self.a.obj(o).shrinks);
        let holes = matches!(e, Elems::Array { holes: true, .. });
        self.count(n, init, |s, i, vars| {
            let mut skipped: Vec<(B, Vec<V>)> = vec![];
            let mut leave = |s: &mut Self, b: B, stop: bool| {
                let at = s.cur;
                s.start(b);
                if stop {
                    s.rt(Rt::no_gaps, &[]);
                } else {
                    skipped.push((s.cur, vars.to_vec()));
                    s.dead = true;
                }
                s.cur = at;
                s.dead = false;
            };
            let inside = shrinks.then(|| {
                let m = s.len(p, e);
                s.cmp(Cc::Lt, i, m)
            });
            let all = gaps == Gaps::Undefined && steps.is_empty();
            let mut x = match inside {
                Some(ok) if all => {
                    let load = |s: &mut Self| {
                        let d = s.data(p, e);
                        s.load(e, d, i)
                    };
                    s.either(ok, Rep::Loose, load, |s| s.known(Known::Odd(abi::UNDEF), Rep::Loose))
                }
                _ => {
                    if let Some(ok) = inside {
                        let no = s.unless(ok, true);
                        leave(s, no, gaps == Gaps::Stop);
                    }
                    let d = s.data(p, e);
                    if gaps == Gaps::Undefined { s.load(e, d, i) } else { s.load_raw(e, d, i) }
                }
            };
            if holes && gaps != Gaps::Undefined {
                let hole = s.is_hole(e, x);
                let ok = s.e(Op::Not, &[hole], Rep::Bool);
                let no = s.unless(ok, gaps == Gaps::Stop);
                leave(s, no, gaps == Gaps::Stop);
            }
            for &(map, f) in &steps {
                let t = s.returns(f);
                let y = s.call_value(f, Arg::Undef, &[Arg::New(x)], rep_of(&t));
                if map {
                    x = y;
                } else {
                    let c = s.truth_of(y, &t);
                    let no = s.unless(c, false);
                    leave(s, no, false);
                }
            }
            let next = body(s, x, i, vars);
            if !s.dead {
                skipped.insert(0, (s.cur, next.clone()));
                s.dead = true;
            }
            if skipped.len() == 1 && skipped[0].0 == s.cur {
                s.dead = false;
                return next;
            }
            // Everything meets before the next element.
            let b = s.block(false);
            s.out.bm(b).cold = false;
            for (q, _) in &skipped {
                s.out.bm(*q).term = Term::Jmp(b);
                s.out.add_edge(*q, b);
            }
            s.start(b);
            (0..vars.len())
                .map(|k| {
                    let r = s.out.rep(vars[k]);
                    let a: Vec<V> = skipped.iter().map(|q| q.1[k]).collect();
                    s.e(Op::Phi, &a, r)
                })
                .collect()
        })
    }
    fn load_raw(&mut self, e: Elems, d: V, i: V) -> V {
        match e {
            Elems::Array { class, slot, .. } => self.load(Elems::Array { class, slot, holes: false }, d, i),
            e => self.load(e, d, i),
        }
    }
    fn is_hole(&mut self, e: Elems, x: V) -> V {
        let Elems::Array { slot, .. } = e else { unreachable!() };
        match slot.store {
            abi::Store::Ref => self.cmpk(Cc::Eq, x, abi::EMPTY as i64),
            abi::Store::Any => self.cmpk(Cc::Eq, x, (abi::TAG_REF | abi::EMPTY as u64) as i64),
            _ => self.k(0, Rep::Bool),
        }
    }

    fn array_method(&mut self, v: V, m: &str, this: V, a: &[V]) -> bool {
        let Some(e) = self.elems(this) else { return false };
        let t = self.ty(v);
        let rep = rep_of(t);
        let quiet = constant(self.a, t).is_some();
        if let Some(x) = self.lists(v, m, this, e, a) {
            if !quiet && !self.dead && x != NONE {
                let x = self.conv(x, rep);
                self.set(v, x);
            }
            return true;
        }
        // The array the call makes.
        let made = self.site(v, 0);
        let library = self.a.library_for(self.f, v, Bi::find(&format!("Array#{m}")).unwrap());
        // What a callback has as its `this`.
        let own = a.get(1).map_or(Arg::Undef, |&x| Arg::Src(x));
        match m {
            "push" if matches!(e, Elems::Array { .. }) => {
                let Elems::Array { slot, .. } = e else { unreachable!() };
                self.check_nullish(this, Key::Name(self.a.p.atoms.find(m).unwrap()), false);
                let r = self.get(this, Rep::Ref);
                let vals: Vec<V> = a.iter().map(|&x| self.get(x, slot.rep())).collect();
                let mut n = NONE;
                for (&x, y) in a.iter().zip(vals) {
                    n = self.push(r, e, y, self.ty(x));
                }
                if n == NONE {
                    let p = self.ptr(r);
                    n = self.len(p, e);
                }
                self.set(v, n);
            }
            "pop" if matches!(e, Elems::Array { .. }) => {
                let r = self.get(this, Rep::Ref);
                let p = self.ptr(r);
                let n = self.len(p, e);
                let ok = self.cmpk(Cc::Gt, n, 0);
                let x = self.either(
                    ok,
                    if quiet { Rep::None } else { rep },
                    |s| {
                        let i = s.aluk(Alu::Sub, n, 1);
                        s.out.range.insert(i, (0, abi::MAX_LEN as i64));
                        let d = s.data(p, e);
                        let x = s.load(e, d, i);
                        s.st(Mt::W, p, abi::ARR_LEN, Alias::ArrLen(e.class()), i);
                        x
                    },
                    |s| s.missing(if quiet { Rep::Ref } else { rep }),
                );
                self.set(v, x);
            }
            "slice" if matches!(e, Elems::Array { .. }) && a.iter().all(|&x| self.ty(x).only(NUM) && self.ty(x).num.fits_i32()) => {
                let r = self.get(this, Rep::Ref);
                let (from, to) = self.span(a);
                let s = self.i(self.l.elem(made.unwrap()).array() as i64);
                let x = self.rt(Rt::arr_slice, &[r, from, to, s]);
                self.set(v, x);
            }
            "sort" if library.is_some() => {
                self.sort(library.unwrap(), Arg::Src(this), a[0]);
                if !self.dead {
                    let r = self.get(this, Rep::Ref);
                    self.set(v, r);
                }
            }
            _ if library.is_some() => {
                let args: Vec<Arg> = [this].iter().chain(a).map(|&x| Arg::Src(x)).collect();
                let mut x = self.call_fn(library.unwrap(), NONE, Arg::Undef, &args);
                if m == "copyWithin" && !self.dead {
                    x = self.get(this, rep);
                }
                self.set(v, x);
            }
            "map" => {
                let o = made.unwrap();
                let (class, slot) = (self.l.class(o), self.l.elem(o));
                let to = Elems::Array { class, slot, holes: false };
                let ret = self.returns(a[0]);
                // One result for each element, unless steps folded in drop some.
                let filtered = self.fused[this as usize] && !self.keeps_all(this);
                let src = self.source(v);
                if filtered {
                    let r = self.new_array(class, slot, &[]);
                    self.each(this, Gaps::Skip, &[], &mut |s, x, i, _| {
                        let y = s.call_value(a[0], own, &[Arg::New(x), Arg::New(i), Arg::Src(this)], slot.rep());
                        s.push(r, to, y, &ret);
                        vec![]
                    });
                    self.set(v, r);
                    return true;
                }
                let sr = self.get(src, Rep::Ref);
                let sp = self.ptr(sr);
                let se = self.elems(src).unwrap();
                let (n, k) = (self.len(sp, se), self.i(slot.array() as i64));
                let r = self.rt(Rt::arr_new, &[k, n]);
                let p = self.ptr(r);
                self.each(this, Gaps::Stop, &[], &mut |s, x, i, _| {
                    let y = s.call_value(a[0], own, &[Arg::New(x), Arg::New(i), Arg::Src(this)], slot.rep());
                    if !s.dead {
                        let d = s.data(p, to);
                        s.store(to, d, i, y, &ret);
                    }
                    vec![]
                });
                self.set(v, r);
            }
            "filter" => {
                let o = made.unwrap();
                let (class, slot) = (self.l.class(o), self.l.elem(o));
                let to = Elems::Array { class, slot, holes: false };
                // With room for all, each is written where the next one goes that stays, and only the position depends on
                // what the callback says.
                let src = self.source(v);
                let sr = self.get(src, Rep::Ref);
                let sp = self.ptr(sr);
                let (n, k) = (self.len(sp, self.elems(src).unwrap()), self.i(slot.array() as i64));
                let r = self.rt(Rt::arr_new, &[k, n]);
                let (p, zero) = (self.ptr(r), self.i(0));
                let t = self.returns(a[0]);
                let end = self.each(this, Gaps::Skip, &[zero], &mut |s, x, i, at| {
                    let y = s.call_value(a[0], own, &[Arg::New(x), Arg::New(i), Arg::Src(this)], rep_of(&t));
                    if s.dead {
                        return vec![];
                    }
                    let c = s.truth_of(y, &t);
                    let (d, x) = (s.data(p, to), s.conv(x, slot.rep()));
                    s.store(to, d, at[0], x, &Ty::any());
                    let next = s.aluk(Alu::Add, at[0], 1);
                    vec![s.sel(c, next, at[0])]
                });
                self.rt(Rt::arr_trim, &[r, end[0]]);
                self.set(v, r);
            }
            "forEach" => {
                self.each(this, Gaps::Skip, &[], &mut |s, x, i, _| {
                    s.call_value(a[0], own, &[Arg::New(x), Arg::New(i), Arg::Src(this)], Rep::None);
                    vec![]
                });
            }
            "reduce" if a.len() > 1 => {
                let init = self.get(a[1], rep);
                let x = self.each(this, Gaps::Skip, &[init], &mut |s, x, i, acc| vec![s.call_value(a[0], Arg::Undef, &[Arg::New(acc[0]), Arg::New(x), Arg::New(i), Arg::Src(this)], rep)]);
                self.set(v, x[0]);
            }
            "reduce" => {
                // Without elements there's no result, so its type may say nothing.
                let rep = if rep == Rep::None { Rep::Loose } else { rep };
                // The first element there is starts it off.
                let zero = match rep {
                    Rep::F64 => self.f(0.0),
                    Rep::I32 | Rep::I64 | Rep::Bool => self.k(0, rep),
                    r => self.missing(r),
                };
                let no = self.k(0, Rep::Bool);
                let x = self.each(this, Gaps::Skip, &[zero, no], &mut |s, x, i, acc| {
                    let y = s.either(
                        acc[1],
                        rep,
                        |s| s.call_value(a[0], Arg::Undef, &[Arg::New(acc[0]), Arg::New(x), Arg::New(i), Arg::Src(this)], rep),
                        |s| s.conv(x, rep),
                    );
                    vec![y, s.k(1, Rep::Bool)]
                });
                let bad = self.unless(x[1], true);
                let good = self.cur;
                self.start(bad);
                let (k, m) = (self.i(1), self.text("Reduce of empty array with no initial value"));
                let m = self.conv(m, Rep::Loose);
                let e = self.rt(Rt::new_error, &[k, m]);
                let e = self.conv(e, Rep::Loose);
                self.rt(Rt::throw_value, &[e]);
                self.start(good);
                if !self.ty(v).is_none() {
                    self.set(v, x[0]);
                }
            }
            "some" | "every" | "find" | "findIndex" => {
                let t = self.returns(a[0]);
                let stop_on = m != "every";
                let gaps = if m.starts_with("find") { Gaps::Undefined } else { Gaps::Skip };
                // The call can also give something else, if what it's called on isn't always an array.
                let rep = match m {
                    "find" => rep,
                    "findIndex" => Rep::I32,
                    _ => Rep::Bool,
                };
                // Its answer may be known: then all ways out have that.
                let one = constant(self.a, self.ty(v));
                // Whatever ends the search leaves with its answer.
                let mut out: Vec<(B, V)> = vec![];
                self.each(this, gaps, &[], &mut |s, x, i, _| {
                    let y = s.call_value(a[0], own, &[Arg::New(x), Arg::New(i), Arg::Src(this)], rep_of(&t));
                    if s.dead {
                        return vec![];
                    }
                    let mut c = s.truth_of(y, &t);
                    if stop_on {
                        c = s.e(Op::Not, &[c], Rep::Bool);
                    }
                    let hit = s.unless(c, false);
                    let on = s.cur;
                    s.start(hit);
                    let y = match (one, m) {
                        (Some(k), _) => s.known(k, rep),
                        (_, "find") => s.conv(x, rep),
                        (_, "findIndex") => i,
                        (_, m) => s.k((m == "some") as i64, Rep::Bool),
                    };
                    s.arm(&mut out, y);
                    s.cur = on;
                    s.dead = false;
                    vec![]
                });
                let y = match (one, m) {
                    (Some(k), _) => self.known(k, rep),
                    (_, "find") => self.missing(rep),
                    (_, "findIndex") => self.i(-1),
                    (_, m) => self.k((m == "every") as i64, Rep::Bool),
                };
                self.arm(&mut out, y);
                let x = self.meet(out, rep);
                if one.is_none() {
                    self.set(v, x);
                }
            }
            _ => return false,
        }
        true
    }
    /// A position in a string, and whether it is inside.
    pub(super) fn in_string(&mut self, r: V, v: V) -> (V, V) {
        let p = self.ptr(r);
        let n = self.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32);
        if self.ty(v).num.fits_i32() {
            let i = self.get(v, Rep::I32);
            return (i, self.cmp(Cc::Lo, i, n));
        }
        let w = self.whole(v);
        self.below(w, n)
    }
    /// The two positions `slice` takes, either of which can be left out.
    pub(super) fn span(&mut self, a: &[V]) -> (V, V) {
        let from = if a.is_empty() { self.i(0) } else { self.narrow(a[0]) };
        let to = if a.len() < 2 { self.i(i32::MAX as i64) } else { self.narrow(a[1]) };
        (from, to)
    }
    /// A number as an integer: truncated, with NaN as zero, and as far as 64 bits reach.
    pub(super) fn whole(&mut self, v: V) -> V {
        if rep_of(self.ty(v)) == Rep::F64 {
            let f = self.get(v, Rep::F64);
            return self.cv(Conv::F2L, f, Rep::I64);
        }
        self.get(v, Rep::I64)
    }
    /// The same in 32 bits. What doesn't fit becomes the nearest number that does.
    pub(super) fn narrow(&mut self, v: V) -> V {
        let n = self.ty(v).num;
        if n.fits_i32() {
            return self.get(v, Rep::I32);
        }
        let mut w = self.whole(v);
        for (k, c, out) in [(i32::MAX as i64, Cc::Gt, n.hi > I32_MAX || n.nan), (i32::MIN as i64, Cc::Lt, n.lo < I32_MIN || n.nan)] {
            if out {
                let past = self.cmpk(c, w, k);
                let k = self.k(k, Rep::I64);
                w = self.sel(past, k, w);
            }
        }
        self.cv(Conv::Low, w, Rep::I32)
    }
    /// Sorts an array with a function from the library, unless there's no function to compare with.
    pub(super) fn sort(&mut self, g: FnId, this: Arg, by: V) {
        let args = [this, Arg::Src(by)];
        if self.ty(by).may(UNDEF) {
            let given = self.is_kind(by, !UNDEF);
            self.either(given, Rep::None, |s| s.call_fn(g, NONE, Arg::Undef, &args), |s| s.builtin_call(Bi::find("Array#sort").unwrap(), this, &[], 0));
        } else {
            self.call_fn(g, NONE, Arg::Undef, &args);
        }
    }

    /// Raises an error unless this argument can be called, or can be left out and is.
    pub(super) fn need_function(&mut self, f: Option<V>, what: i64) {
        let what_ = self.i(what);
        let Some(f) = f else {
            if what & abi::NEED_MAYBE as i64 == 0 {
                let u = self.k(abi::UNDEF as i64, Rep::Ref);
                self.rt(Rt::throw_not_callable, &[u, what_]);
            }
            return;
        };
        let t = self.ty(f);
        let t = if what & abi::NEED_MAYBE as i64 != 0 { &t.drop(UNDEF) } else { t };
        let can = |k: OKind| matches!(k, OKind::Function(_) | OKind::Builtin(_) | OKind::Class(_));
        let objs = t.objs.list();
        if t.only(OBJ) && !t.objs.any() && objs.iter().all(|&o| can(self.a.obj(o).kind)) {
            return;
        }
        let never = !t.may(OBJ) || !t.objs.any() && !objs.iter().any(|&o| can(self.a.obj(o).kind));
        let x = self.raw(f);
        self.rt(if never && !self.ty(f).may(UNDEF) || never && what & abi::NEED_MAYBE as i64 == 0 { Rt::throw_not_callable } else { Rt::need_function }, &[x, what_]);
    }
    pub(super) fn call_builtin(&mut self, v: V, b: Bi, this: V, a: &[V]) {
        if self.takes_proxy(v, b, this, a) || self.proxy_part(v, b, a) {
            return;
        }
        let t = self.ty(v);
        let rep = rep_of(t);
        let name = b.name();
        let quiet = constant(self.a, t).is_some();
        let given: Vec<Ty> = a.iter().map(|&x| self.ty(x).clone()).collect();
        match self.a.answer(b, self.ty(this), &given) {
            // Here more can be known of the text than the analysis did, which then hasn't made the pieces.
            Some(Answer::List(list)) if !self.a.in_cases(self.f, v) && list.iter().all(|t| self.a.p.atoms.find(std::str::from_utf8(t).unwrap()).is_some()) => {
                let o = self.site(v, 0).unwrap();
                let slot = self.l.elem(o);
                let text = |t: &Vec<u8>| Known::Str(self.a.p.atoms.find(std::str::from_utf8(t).unwrap()).unwrap());
                let items: Vec<V> = list.iter().map(text).collect::<Vec<_>>().into_iter().map(|t| self.known(t, slot.rep())).collect();
                let r = self.new_array(self.l.class(o), slot, &items);
                return self.set(v, r);
            }
            Some(_) if quiet => return,
            _ => {}
        }
        if name == "RegExp#exec" && self.matched(v, this, a.first().copied().unwrap_or(this)) || name == "String#match" && self.matched(v, a.first().copied().unwrap_or(this), this) {
            return;
        }
        self.need_receiver(b, Arg::Src(this));
        if let Some((i, what)) = takes_function(name) {
            self.need_function(a.get(i).copied(), what);
            if self.dead {
                return;
            }
        }
        if let Some(m) = name.strip_prefix("Array#") {
            let args: Vec<Arg> = a.iter().map(|&x| Arg::Src(x)).collect();
            self.guard_call(name, this, &args, None);
            if self.array_method(v, m, this, a) {
                return;
            }
        }
        if !quiet && self.unsure(v, b, this, a) {
            return;
        }
        let num = |s: &Self, i: usize| a.get(i).is_some_and(|&x| s.ty(x).only(NUM));
        let small = |s: &Self, i: usize| num(s, i) && s.ty(a[i]).num.fits_i32();
        let found = if name.starts_with("Map#") || name.starts_with("Set#") { self.table_method(name, this, a) } else { None };
        let found = if quiet { None } else { found.or_else(|| self.letters(v, name, this, a)) };
        let x = match name {
            _ if found.is_some() => found.unwrap(),
            "Math.floor" | "Math.ceil" | "Math.trunc" | "Math.round" | "Math.abs" | "Math.sqrt" if !a.is_empty() => {
                if quiet {
                    return;
                }
                let n = crate::infer::num_of(self.ty(a[0]));
                if num(self, 0) && n.exact_int() && !n.nz && !matches!(name, "Math.sqrt" | "Math.abs") {
                    return self.alias(v, a[0]);
                }
                // Rounding a quotient of integers down is an integer division when neither is negative.
                if matches!(name, "Math.floor" | "Math.trunc") && rep == Rep::I32 {
                    if let Op::Bin(BinOp::Div) = self.src.op(a[0]) {
                        let (p, q) = (self.src.args(a[0])[0], self.src.args(a[0])[1]);
                        let (x, y) = (self.ty(p), self.ty(q));
                        if x.only(NUM) && y.only(NUM) && x.num.fits_i32() && y.num.fits_i32() && y.num.lo > 0.0 && x.num.lo >= 0.0 {
                            let r = self.to_i32(a[0]);
                            return self.set(v, r);
                        }
                    }
                }
                if name == "Math.abs" && matches!(rep, Rep::I32) && small(self, 0) {
                    let x = self.get(a[0], Rep::I32);
                    let (z, c) = (self.k(0, Rep::I32), self.cmpk(Cc::Lt, x, 0));
                    let m = self.alu(Alu::Sub, z, x);
                    let y = self.sel(c, m, x);
                    return self.set(v, y);
                }
                let mut x = self.to_f64(a[0]);
                let f = match name {
                    "Math.floor" => Fun::Floor,
                    "Math.ceil" => Fun::Ceil,
                    "Math.trunc" => Fun::Trunc,
                    "Math.abs" => Fun::Abs,
                    "Math.sqrt" => Fun::Sqrt,
                    _ => {
                        // Halves round up, and adding a half could itself round.
                        let c = self.e(Op::F1(Fun::Ceil), &[x], Rep::F64);
                        let (h, one) = (self.f(0.5), self.f(1.0));
                        let d = self.fpu(Fpu::Sub, c, h);
                        let up = self.cmp(Cc::Gt, d, x);
                        let less = self.fpu(Fpu::Sub, c, one);
                        x = self.sel(up, less, c);
                        Fun::Ceil
                    }
                };
                self.e(Op::F1(f), &[x], Rep::F64)
            }
            "Math.min" | "Math.max" if !a.is_empty() => {
                let min = name == "Math.min";
                let ints = (0..a.len()).all(|i| small(self, i));
                let all: Vec<V> = a.iter().map(|&x| if ints { self.get(x, Rep::I32) } else { self.to_f64(x) }).collect();
                let mut x = all[0];
                for &y in &all[1..] {
                    x = if ints {
                        let c = self.cmp(if min { Cc::Lt } else { Cc::Gt }, x, y);
                        self.sel(c, x, y)
                    } else {
                        self.fpu(if min { Fpu::Min } else { Fpu::Max }, x, y)
                    };
                }
                x
            }
            "Object#hasOwnProperty" if a.len() == 1 => self.has_own(this, a[0]),
            "Object.hasOwn" if a.len() == 2 => self.has_own(a[0], a[1]),
            "%class" => {
                let name = self.a.p.atoms.find("constructor").unwrap();
                self.atom(name);
                self.builtin_call(b, Arg::Undef, &[Arg::Src(a[0])], 0)
            }
            "Math.imul" if a.len() == 2 => {
                let (x, y) = (self.to_i32(a[0]), self.to_i32(a[1]));
                self.alu(Alu::Mul, x, y)
            }
            "Math.pow" if a.len() == 2 => {
                let (x, y) = (self.to_f64(a[0]), self.to_f64(a[1]));
                self.power(x, y)
            }
            "Math.clz32" if a.len() == 1 => {
                let x = self.to_i32(a[0]);
                self.cv(Conv::Clz, x, Rep::I32)
            }
            "Number.isInteger" | "Number.isSafeInteger" | "Number.isFinite" | "Number.isNaN" | "isNaN" | "isFinite" if num(self, 0) => {
                if quiet {
                    return;
                }
                let x = self.to_f64(a[0]);
                if name.ends_with("NaN") {
                    self.cmp(Cc::Ne, x, x)
                } else {
                    let size = self.e(Op::F1(Fun::Abs), &[x], Rep::F64);
                    let most = self.f(if name == "Number.isSafeInteger" { (1u64 << 53) as f64 } else { f64::INFINITY });
                    let less = self.cmp(Cc::Lt, size, most);
                    if name.ends_with("Finite") {
                        less
                    } else {
                        let n = self.e(Op::F1(Fun::Trunc), &[x], Rep::F64);
                        let whole = self.cmp(Cc::Eq, n, x);
                        self.e(Op::A(Alu::And), &[less, whole], Rep::Bool)
                    }
                }
            }
            // Nothing but a number is one of these.
            "Number.isInteger" | "Number.isSafeInteger" | "Number.isFinite" | "Number.isNaN" if a.len() == 1 && self.ty(a[0]).may(NUM) => {
                let (is, t) = (self.is_kind(a[0], NUM), self.ty(a[0]).keep(NUM));
                let ask = |s: &mut Self| {
                    s.with(a[0], t, |s| s.call_builtin(v, b, this, a));
                    let x = s.get(v, Rep::Bool);
                    s.val[v as usize] = NONE;
                    x
                };
                self.either(is, Rep::Bool, ask, |s| s.k(0, Rep::Bool))
            }
            "Math.atan2" | "Math.hypot" if a.len() == 2 => {
                let (x, y) = (self.to_f64(a[0]), self.to_f64(a[1]));
                self.rt(if name == "Math.atan2" { Rt::atan2 } else { Rt::hypot }, &[x, y])
            }
            "Math.sign" if a.len() == 1 => {
                let (x, up, down, zero) = (self.to_f64(a[0]), self.f(1.0), self.f(-1.0), self.f(0.0));
                let (above, below) = (self.cmp(Cc::Gt, x, zero), self.cmp(Cc::Lt, x, zero));
                let y = self.sel(below, down, x);
                self.sel(above, up, y)
            }
            _ if a.len() == 1 && math1(name).is_some() => {
                let (x, id) = (self.to_f64(a[0]), self.i(math1(name).unwrap() as i64));
                self.rt(Rt::math1, &[x, id])
            }
            "performance.now" => self.rt(Rt::now, &[]),
            "String" if a.len() == 1 && !self.ty(a[0]).may(SYM) => {
                if constant(self.a, self.ty(a[0])).is_some() && self.ty(a[0]).only(STR) {
                    self.get(a[0], Rep::Ref)
                } else {
                    self.to_str(a[0])
                }
            }
            "Number" if a.len() == 1 && !self.ty(a[0]).may(BIG) => {
                if quiet {
                    return;
                }
                self.to_f64(a[0])
            }
            "Boolean" if a.len() == 1 => self.truthy(a[0]),
            "Array.isArray" if quiet => return,
            "Array.isArray" => {
                let t = self.ty(a[0]);
                let x = self.raw(a[0]);
                let r = self.conv(x, Rep::Ref);
                let p = self.ptr(r);
                let s = self.shape_of(p);
                // How each of the arrays that it can be stores its elements.
                let mut shapes: Vec<u32> = t.objs.list().iter().filter(|&&o| self.a.obj(o).kind == OKind::Array).map(|&o| self.l.elem(o).array()).collect();
                if t.objs.any() {
                    shapes = vec![shape::ARR_I32, shape::ARR_F64, shape::ARR_REF, shape::ARR_ANY, shape::ARR_ANYI];
                }
                shapes.sort();
                shapes.dedup();
                let mut all: Vec<V> = shapes.iter().map(|&n| self.cmpk(Cc::Eq, s, n as i64)).collect();
                if t.objs.list().iter().any(|&o| self.a.is_array_prototype(o)) {
                    let one = self.im.builtin(Bi::prototype("Array").unwrap());
                    all.push(self.cmpk(Cc::Eq, r, one as i64));
                }
                let mut ok = all[0];
                for &y in &all[1..] {
                    ok = self.e(Op::A(Alu::Or), &[ok, y], Rep::Bool);
                }
                if self.out.rep(x).untyped() {
                    let is = self.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
                    ok = self.e(Op::A(Alu::And), &[is, ok], Rep::Bool);
                }
                ok
            }
            "RegExp#test" if a.len() == 1 && !self.ty(a[0]).may(OBJ | SYM | BIG) && self.a.only_regexes(self.ty(this)) => {
                let (r, s) = (self.get(this, Rep::Ref), self.flat_str(a[0]));
                self.look(this, r, s, 0)
            }
            "Map#values" | "Map#keys" | "Map#entries" | "Set#values" | "Set#entries" | "Array#values" | "Array#keys" | "Array#entries" => {
                if let Some(r) = self.make_walk(v, this) {
                    return self.set(v, r);
                }
                let x = self.raw(this);
                self.new_iter(v, x, match name.split('#').nth(1).unwrap() { "values" => 0, "keys" => 1, _ => 2 })
            }
            "Object.create" if self.site(v, 1).is_some() => self.create(v, Arg::Src(a[0])).unwrap(),
            "Iterator#next" | "Iterator#throw" | "Iterator#return" => {
                let mode = ["next", "throw", "return"].iter().position(|m| name.ends_with(m)).unwrap();
                self.stepped(self.site(v, 0).unwrap(), this, a.first().map_or(Arg::Undef, |&x| Arg::Src(x)), mode as i64)
            }
            "Function#call" if a.len() == 2 && !self.ty(a[1]).may(OBJ) && constant(self.a, self.ty(this)) == Bi::find("Object#hasOwnProperty").map(Known::Builtin) => {
                if quiet {
                    return;
                }
                self.has_own(a[0], a[1])
            }
            "Function#call" if !a.is_empty() => {
                let args: Vec<Arg> = a[1..].iter().map(|&x| Arg::Src(x)).collect();
                self.call_value(this, Arg::Src(a[0]), &args, if quiet { Rep::None } else { rep })
            }
            // An array that may be `null` is rare enough for the runtime.
            "Function#apply" if a.len() > 1 && self.a.only_arrays(self.ty(a[1])) => {
                self.call_with_items(this, Arg::Src(a[0]), &[], a[1], if quiet { Rep::None } else { rep }, None)
            }
            "%value" if self.ty(a[0]) == t => self.get(a[0], rep),
            "%value" => {
                let x = self.raw(a[0]);
                let number = a.get(1).is_some_and(|&n| self.ty(n).truth() == Some(true));
                let number = self.k(number as i64, Rep::I32);
                self.rt(Rt::value, &[x, number])
            }
            _ if name.starts_with("%date") => self.date(name, a),
            "%load" => return self.load_bytes(v, a),
            "%store" => return self.store_bytes(a),
            "%buffer" => {
                if self.ty(a[0]) == t {
                    let x = self.get(a[0], rep);
                    return self.set(v, x);
                }
                if quiet {
                    return;
                }
                let x = self.raw(a[0]);
                let (_, s, _) = self.any_shape(x);
                let is = self.cmpk(Cc::Eq, s, shape::BUFFER as i64);
                let (r, none) = (self.conv(x, Rep::Ref), self.k(abi::UNDEF as i64, Rep::Ref));
                let r = self.sel(is, r, none);
                self.conv(r, rep)
            }
            "%count" => {
                let x = self.raw(a[0]);
                self.rt(Rt::count, &[x])
            }
            "Object.keys" | "Object.values" | "Object.entries" if a.len() == 1 && self.site(v, 0).is_some() => {
                let what = ["Object.keys", "Object.values", "Object.entries"].iter().position(|n| *n == name).unwrap() as i64;
                let made = self.l.elem(self.site(v, 0).unwrap()).array() as i64 | self.pairs(v) << 8;
                let (x, what, made) = (self.raw(a[0]), self.i(what), self.i(made));
                self.rt(Rt::list, &[x, what, made])
            }
            "%iterable" | "%points" => {
                let g = self.a.library_for(self.f, v, b).unwrap();
                let args: Vec<V> = if name == "%points" { vec![this] } else { a.to_vec() };
                self.call_fn(g, NONE, Arg::Undef, &args.into_iter().map(Arg::Src).collect::<Vec<_>>())
            }
            "%plain" if quiet => return,
            "%own" | "%plain" if self.ty(a[0]) == t => {
                let x = self.get(a[0], rep);
                return self.set(v, x);
            }
            "%iterator" if self.ty(a[0]).only(OBJ) && !self.ty(a[0]).objs.any() && self.ty(a[0]).objs.list().iter().all(|&o| self.a.is_ours(o)) => {
                return self.get_prop(v, a[0], self.a.p.iterator.unwrap());
            }
            "Array.of" => {
                let o = self.site(v, 0).unwrap();
                let slot = self.l.elem(o);
                let items: Vec<V> = a.iter().map(|&x| self.get(x, slot.rep())).collect();
                self.new_array(self.l.class(o), slot, &items)
            }
            "%find" => self.find_next(b, a),
            "%start" | "%end" => self.found(name == "%end", a),
            "%like" => {
                let r = self.get(a[0], Rep::Ref);
                let (p, n) = (self.ptr(r), self.get(a[1], Rep::I32));
                let s = self.shape_of(p);
                self.rt(Rt::typed_new, &[s, n])
            }
            "%apply" => self.call_with_items(a[0], Arg::Src(a[1]), &[], a[2], if quiet { Rep::None } else { rep }, None),
            "%call" => {
                let args: Vec<Arg> = a[2..].iter().map(|&x| Arg::Src(x)).collect();
                self.call_value(a[0], Arg::Src(a[1]), &args, if quiet { Rep::None } else { rep })
            }
            "String#replace" | "String#replaceAll" if a.len() > 1 && self.a.replacer(name == "String#replaceAll", self.ty(a[0]), self.ty(a[1])).is_some() => {
                let g = self.a.replacer(name == "String#replaceAll", self.ty(a[0]), self.ty(a[1])).unwrap();
                let g = self.a.library_at(self.f, v, &g).unwrap();
                self.call_fn(g, NONE, Arg::Undef, &[Arg::Src(this), Arg::Src(a[0]), Arg::Src(a[1])])
            }
            "String#replace" | "String#replaceAll" if self.ty(this).only(STR) && a.len() == 2 && self.a.only_regexes(self.ty(a[0])) && self.ty(a[1]).only(STR) => {
                let (s, r, by, all) = (self.flat_str(this), self.get(a[0], Rep::Ref), self.flat_str(a[1]), self.i((name == "String#replaceAll") as i64));
                self.rt(Rt::regex_put, &[s, r, by, all])
            }
            "Typed#set" if (a.len() == 1 || a.len() == 2 && num(self, 1)) && self.elems(this).is_some() && self.elems(a[0]).is_some() && self.ty(a[0]).only(OBJ) => {
                let (r, x, at) = (self.get(this, Rep::Ref), self.get(a[0], Rep::Ref), if a.len() == 2 { self.narrow(a[1]) } else { self.i(0) });
                match (self.elems(this).unwrap(), self.elems(a[0]).unwrap()) {
                    (e @ Elems::Typed { kind: j, .. }, f @ Elems::Typed { kind: k, .. }) if j == k => {
                        let (p, q) = (self.ptr(r), self.ptr(x));
                        let (n, m) = (self.len(p, e), self.len(q, f));
                        // If the other is longer, this is below zero.
                        let most = self.alu(Alu::Sub, n, m);
                        let (above, within) = (self.cmpk(Cc::Ge, at, 0), self.cmp(Cc::Le, at, most));
                        let fits = self.alu(Alu::And, above, within);
                        self.either(fits, Rep::None, |s| s.rt(Rt::typed_move, &[r, x, at]), |s| s.rt(Rt::typed_set, &[r, x, at]))
                    }
                    _ => self.rt(Rt::typed_set, &[r, x, at]),
                };
                NONE
            }
            "Promise.resolve" if !a.is_empty() && self.a.library_at(self.f, v, "$adopt").is_none() => self.promise_of(a[0]),
            "%pending" => self.new_promise(None),
            "%settled" => self.settled(a[0]),
            "%fulfilled" => self.fulfilled(a[0]),
            "Array" | "RegExp" => return self.new_builtin(v, b, a),
            _ if crate::infer::error_kind(b).is_some() => return self.new_builtin(v, b, a),
            _ => {
                let (args, made) = (a.iter().map(|&x| Arg::Src(x)).collect::<Vec<_>>(), self.made(v));
                match self.stream_builtin(v, name, a).or_else(|| self.in_library(v, b, Arg::Src(this), &args)) {
                    Some(x) => x,
                    None => self.builtin_call(b, Arg::Src(this), &args, made),
                }
            }
        };
        // Calling something that's no function gives nothing.
        if quiet || self.dead || x == NONE {
            return;
        }
        let x = self.conv(x, rep);
        self.set(v, x);
    }
    /// Part of a flat string. How it's made is decided once it's known what it's for.
    pub(super) fn slice(&mut self, r: V, from: V, to: V) -> V {
        let x = self.rt(Rt::str_slice, &[r, from, to]);
        self.cuts.insert(x, (r, from, to));
        x
    }
    /// Shapes for the arrays a built-in makes: the result, and pairs inside it.
    pub(super) fn made(&self, v: V) -> u32 {
        let of = |k: u8| self.site(v, k).filter(|&o| self.a.obj(o).kind == OKind::Array).map_or(0, |o| self.l.elem(o).array());
        of(0) | of(9) << 8
    }
    pub(super) fn new_builtin(&mut self, v: V, b: Bi, a: &[V]) {
        let name = b.name();
        if let Some((i, what)) = takes_function(name) {
            self.need_function(a.get(i).copied(), what);
            if self.dead {
                return;
            }
        }
        let x = match name {
            "Promise" => {
                let g = self.a.library_for(self.f, v, b).unwrap();
                let args: Vec<Arg> = a.iter().map(|&x| Arg::Src(x)).collect();
                self.call_fn(g, NONE, Arg::Undef, &args)
            }
            "Map" | "Set" if a.is_empty() => {
                let k = self.i((name == "Set") as i64);
                self.rt(Rt::map_new, &[k])
            }
            _ if crate::infer::error_kind(b).is_some() => {
                let k = self.i(crate::infer::error_kind(b).unwrap());
                let m = match a.first() {
                    Some(&m) => self.raw(m),
                    None => self.k(abi::UNDEF as i64, Rep::Ref),
                };
                let e = self.rt(Rt::new_error, &[k, m]);
                if let Some(g) = self.a.library_at(self.f, v, "$cause") {
                    self.call_fn(g, NONE, Arg::Undef, &[Arg::New(e), Arg::Src(a[1])]);
                }
                e
            }
            _ => match abi::TYPED_NAMES.iter().position(|n| *n == name) {
                Some(k) => {
                    let s = self.i(shape::TYPED as i64 + k as i64);
                    match a.first() {
                        None => {
                            let z = self.i(0);
                            self.rt(Rt::typed_new, &[s, z])
                        }
                        Some(&n) if self.ty(n).only(NUM) && self.ty(n).num.fits_i32() => {
                            let n = self.get(n, Rep::I32);
                            self.rt(Rt::typed_new, &[s, n])
                        }
                        Some(&n) => {
                            let u = self.k(abi::UNDEF as i64, Rep::Ref);
                            let [x, y, z] = [0, 1, 2].map(|i| a.get(i).map_or(u, |&x| self.raw(x)));
                            debug_assert_eq!(a[0], n);
                            self.rt(Rt::typed_from, &[s, x, y, z])
                        }
                    }
                }
                None => {
                    let args: Vec<Arg> = a.iter().map(|&x| Arg::Src(x)).collect();
                    let made = self.made(v);
                    self.builtin_call(b, Arg::Undef, &args, made)
                }
            },
        };
        if self.dead {
            return;
        }
        let r = rep_of(self.ty(v));
        let x = self.conv(x, r);
        self.set(v, x);
    }
}
