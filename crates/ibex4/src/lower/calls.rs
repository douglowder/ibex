//! Calls, closures and classes.

use super::arrays::Elems;
use super::objects::Way;
use super::*;

/// The elements of an array, as arguments.
#[derive(Clone, Copy)]
pub(super) struct Items<'b> {
    r: V,
    p: V,
    n: V,
    e: Elems,
    ty: &'b Ty,
}
#[derive(Clone, Copy)]
pub(super) struct Args<'b> {
    pub first: &'b [Arg],
    pub more: Option<Items<'b>>,
}
/// What says which method a call means.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum By {
    Shape,
    Proto,
}

/// The class whose methods something of this kind has, if programs can't make such classes.
pub(super) fn class_of(k: OKind) -> Option<&'static str> {
    Some(match k {
        OKind::Array => "Array",
        OKind::Typed(_) => "Typed",
        OKind::Buffer => "ArrayBuffer",
        OKind::Map => "Map",
        OKind::Set => "Set",
        OKind::WeakMap => "WeakMap",
        OKind::WeakSet => "WeakSet",
        OKind::Promise => "Promise",
        OKind::Regex => "RegExp",
        OKind::Iter | OKind::Generator(_) => "Iterator",
        OKind::Stream(_) => "AsyncGenerator",
        _ => return None,
    })
}

impl<'a> Low<'a> {
    pub(super) fn arg(&mut self, x: Arg, want: Rep) -> V {
        match x {
            Arg::Src(v) => self.get(v, want),
            Arg::New(v) => self.conv(v, want),
            Arg::Undef => self.known(Known::Odd(abi::UNDEF), want),
        }
    }
    /// Calls a function of the program. Gives its result, or nothing if it never returns.
    pub(super) fn call_fn(&mut self, g: FnId, env: V, this: Arg, args: &[Arg]) -> V {
        self.call_with(g, env, this, Args { first: args, more: None }, None)
    }
    /// The same, with the array for its rest parameter if that's already made.
    pub(super) fn call_with(&mut self, g: FnId, env: V, this: Arg, args: Args, rest: Option<V>) -> V {
        let s = &self.l.sigs[g as usize];
        let mut a = vec![];
        if s.env {
            assert!(env != NONE, "{} needs its closure", self.a.p.fns[g as usize].name);
            a.push(self.conv(env, Rep::Ref));
        }
        if let Some(r) = s.this {
            a.push(self.arg(this, r));
        }
        for &(i, r) in &s.params {
            a.push(self.nth(args, i as usize, r));
        }
        if let (Some(_), Some(x)) = (s.rest, rest) {
            a.push(x);
        } else if let Some((from, _)) = s.rest.filter(|_| s.counted) {
            let from = from as i64 - args.first.len() as i64;
            a.push(match args.more {
                Some(m) => self.beyond(m.n, from),
                None => self.i((-from).max(0)),
            });
        } else if let Some((from, o)) = s.rest {
            a.push(self.rest(args, from as usize, o));
        }
        self.allow(g);
        let t = &self.a.fns[g as usize].ret.ty;
        let x = self.e(Op::CallFn(g), &a, s.ret.0);
        if t.is_none() {
            self.stop();
            return NONE;
        }
        match constant(self.a, t) {
            Some(k) => self.known(k, rep_of(t)),
            None => {
                self.learn(x, t);
                x
            }
        }
    }
    /// An argument, or `undefined` if there aren't as many.
    fn nth(&mut self, args: Args, i: usize, want: Rep) -> V {
        let Some(m) = args.more.filter(|_| i >= args.first.len()) else {
            return self.arg(args.first.get(i).copied().unwrap_or(Arg::Undef), want);
        };
        let i = (i - args.first.len()) as i64;
        let (at, there) = (self.i(i), self.cmpk(Cc::Gt, m.n, i));
        self.either(
            there,
            want,
            |s| {
                let d = s.data(m.p, m.e);
                let x = s.load(m.e, d, at);
                s.learn(x, m.ty);
                s.conv(x, want)
            },
            |s| s.missing(want),
        )
    }
    /// How much more a number is than another that is known, or 0.
    fn beyond(&mut self, n: V, k: i64) -> V {
        let (more, over, zero) = (self.aluk(Alu::Sub, n, k), self.cmpk(Cc::Gt, n, k), self.i(0));
        self.sel(over, more, zero)
    }
    /// The array for a rest parameter.
    fn rest(&mut self, args: Args, from: usize, o: Obj) -> V {
        let slot = self.l.elem(o);
        if let (Some(m), true) = (args.more, from >= args.first.len()) {
            if matches!(m.e, Elems::Array { holes: false, .. }) {
                let (from, s) = (self.i((from - args.first.len()) as i64), self.i(slot.array() as i64));
                return self.rt(Rt::arr_slice, &[m.r, from, m.n, s]);
            }
        }
        let items: Vec<V> = args.first.iter().skip(from).map(|&x| self.arg(x, slot.rep())).collect();
        let Some(m) = args.more else { return self.new_array(self.l.class(o), slot, &items) };
        let skip = from.saturating_sub(args.first.len());
        let r = self.new_array(self.l.class(o), slot, &items);
        let mut list = m.r;
        if skip > 0 {
            let (from, s) = (self.i(skip as i64), self.i(shape::ARR_ANY as i64));
            list = self.rt(Rt::arr_slice, &[m.r, from, m.n, s]);
        }
        let (list, zero, none) = (self.conv(list, Rep::Loose), self.i(0), self.k(0, Rep::Ref));
        self.rt(Rt::arr_push_all, &[r, list, zero, none]);
        r
    }
    /// What calling a value can return.
    pub(super) fn returns(&self, callee: V) -> Ty {
        if self.ty(callee).objs.any() {
            return Ty::any();
        }
        self.objs(callee).iter().fold(Ty::none(), |t, &o| match self.a.obj(o).kind {
            OKind::Function(g) => t.join(&self.a.fns[g as usize].ret.ty),
            OKind::Builtin(b) if b.name() == "Boolean" => t.join(&Ty::kinds(BOOL)),
            _ => Ty::any(),
        })
    }
    /// Calls whatever function a value is.
    pub(super) fn call_value(&mut self, callee: V, this: Arg, args: &[Arg], want: Rep) -> V {
        self.call_any(callee, this, Args { first: args, more: None }, want, None)
    }
    /// The same. `at` is the instruction that makes the call, unless a built-in does.
    pub(super) fn call_any(&mut self, callee: V, this: Arg, args: Args, want: Rep, at: Option<V>) -> V {
        self.apart(callee, want, |s, b| s.call_built(b, this, args, want, at), |s| s.call_ours(callee, this, args, want))
    }
    /// Calls a value that can be a built-in function, among other things. Each built-in gets a branch of its own, and
    /// in the last one the value can only be something else.
    fn apart(&mut self, callee: V, want: Rep, mut built: impl FnMut(&mut Self, Bi) -> V, rest: impl FnOnce(&mut Self) -> V) -> V {
        let t = self.ty(callee);
        let is = |o: u32| if let OKind::Builtin(b) = self.a.obj(o).kind { Some(b) } else { None };
        let all: Vec<Bi> = t.objs.list().iter().filter_map(|&o| is(o)).collect();
        if all.is_empty() {
            return rest(self);
        }
        let mut left = t.clone();
        left.objs = t.objs.filter(|o| is(o).is_none());
        if left.objs.list().is_empty() && !t.objs.any() {
            left = left.drop(OBJ);
        }
        let mut arms = vec![];
        for (i, &b) in all.iter().enumerate() {
            let last = left.is_none() && i + 1 == all.len();
            let mut other = None;
            if !last {
                let x = self.raw(callee);
                let k = self.known(Known::Builtin(b), self.out.rep(x));
                let is = self.cmp(Cc::Eq, x, k);
                other = Some(self.unless(is, false));
            }
            let x = built(self, b);
            let x = if self.dead || want == Rep::None { x } else { self.conv(x, want) };
            self.arm(&mut arms, x);
            if let Some(b) = other {
                self.start(b);
            }
        }
        if !left.is_none() {
            let x = self.with(callee, left, rest);
            let x = if self.dead || want == Rep::None { x } else { self.conv(x, want) };
            self.arm(&mut arms, x);
        }
        self.meet(arms, want)
    }
    /// Does something where a value is known to have this type.
    pub(super) fn with<T>(&mut self, v: V, t: Ty, run: impl FnOnce(&mut Self) -> T) -> T {
        // There are few of these, and the compiler ends soon.
        let old = self.narrowed.insert(v, Box::leak(Box::new(t)));
        let x = run(self);
        match old {
            Some(t) => self.narrowed.insert(v, t),
            None => self.narrowed.remove(&v),
        };
        x
    }
    /// Calls a built-in with arguments that can come from anywhere. The arrays that it makes hold what the types of `at`
    /// say, or anything when it's called as a value.
    fn call_built(&mut self, b: Bi, this: Arg, args: Args, want: Rep, at: Option<V>) -> V {
        let mut x = NONE;
        self.calling(b, |s| x = s.call_generally(b, this, args, want, at));
        x
    }
    pub(super) fn call_generally(&mut self, b: Bi, this: Arg, args: Args, want: Rep, at: Option<V>) -> V {
        if let Some(x) = self.gives_proxy(b, this, args, want, at) {
            return x;
        }
        let name = b.name();
        if let Arg::Src(x) = this {
            self.guard_call(name, x, args.first, args.more.map(|m| m.n));
        }
        if let Some(x) = self.call_simple(name, this, args) {
            return if self.dead || want == Rep::None { NONE } else { self.conv(x, want) };
        }
        if let (Some(v), "Object.create") = (at, name) {
            let p = self.nth(args, 0, Rep::Loose);
            if let Some(x) = self.create(v, Arg::New(p)) {
                return if self.dead || want == Rep::None { NONE } else { self.conv(x, want) };
            }
        }
        self.need_receiver(b, this);
        if let (Some((i, what)), None) = (builtins::takes_function(name), args.more) {
            match args.first.get(i) {
                Some(&Arg::Src(f)) => self.need_function(Some(f), what),
                Some(&Arg::New(f)) => {
                    let (f, what) = (self.conv(f, Rep::Loose), self.i(what));
                    self.rt(Rt::need_function, &[f, what]);
                }
                _ => self.need_function(None, what),
            }
            if self.dead {
                return NONE;
            }
        }
        if args.more.is_none() {
            if let Some(x) = self.in_library(self.now, b, this, args.first) {
                return if self.dead || want == Rep::None { NONE } else { self.conv(x, want) };
            }
        }
        // The runtime calls the functions that it's given.
        let given = args.first.iter().filter_map(|x| if let Arg::Src(v) = x { Some(self.ty(*v)) } else { None }).chain(args.more.map(|m| m.ty));
        let given: Vec<&Ty> = given.collect();
        given.into_iter().for_each(|t| self.called_back(t));
        let made = at.map_or(0, |v| self.made(v));
        let x = if args.more.is_some() {
            self.im.called.push(b);
            let list = self.listed(args);
            let (id, m) = (self.i(b.0 as i64), self.i(made as i64));
            let this = self.arg(this, Rep::Loose);
            self.rt(Rt::builtin_items, &[id, this, list, m])
        } else {
            self.builtin_call(b, this, args.first, made)
        };
        if self.dead || want == Rep::None { NONE } else { self.conv(x, want) }
    }
    /// Calls the version of a built-in that's written in JavaScript, if the types of this call come from there.
    pub(super) fn in_library(&mut self, v: V, b: Bi, this: Arg, args: &[Arg]) -> Option<V> {
        let (g, name) = (self.a.library_for(self.f, v, b)?, b.name());
        let x = match args.first() {
            Some(&Arg::Src(by)) if name == "Array#sort" => {
                self.sort(g, this, by);
                NONE
            }
            _ => {
                let list: Vec<Arg> = name.contains('#').then_some(this).into_iter().chain(args.iter().copied()).collect();
                self.call_fn(g, NONE, Arg::Undef, &list)
            }
        };
        let same = !self.dead && matches!(name, "Array#sort" | "Array#copyWithin");
        Some(if same { self.arg(this, Rep::Ref) } else { x })
    }
    /// The value of calling one of the built-ins that are often given as callbacks, or called with all elements of an
    /// array, if it takes no general call.
    fn call_simple(&mut self, name: &str, this: Arg, args: Args) -> Option<V> {
        let Some(m) = args.more else {
            let Some(&Arg::New(x)) = args.first.first() else { return None };
            let rep = self.out.rep(x);
            return Some(match name {
                "Boolean" => self.truth_of(x, &Ty::any().drop(BIG)),
                "Number" if matches!(rep, Rep::I32 | Rep::F64) => x,
                "Number" => {
                    let x = self.conv(x, Rep::Loose);
                    self.rt(Rt::to_number, &[x])
                }
                "String" if rep == Rep::I32 => self.rt(Rt::int_to_str, &[x]),
                "String" if rep == Rep::F64 => self.rt(Rt::num_to_str, &[x]),
                _ => return None,
            });
        };
        let Elems::Array { slot, .. } = m.e else { return None };
        match (name, this) {
            ("Math.max" | "Math.min", _) if matches!(slot.store, abi::Store::I32 | abi::Store::F64) => {
                if !args.first.iter().all(|x| if let Arg::Src(v) = x { self.ty(*v).only(NUM) } else { false }) {
                    return None;
                }
                let min = self.i((name == "Math.min") as i64);
                let mut x = self.rt(Rt::arr_most, &[m.r, min]);
                for &y in args.first {
                    let y = self.arg(y, Rep::F64);
                    x = self.fpu(if name == "Math.min" { Fpu::Min } else { Fpu::Max }, y, x);
                }
                Some(x)
            }
            ("Array#push", Arg::Src(to)) => {
                let e = self.elems(to)?;
                let Elems::Array { slot, .. } = e else { return None };
                let r = self.get(to, Rep::Ref);
                let vals: Vec<V> = args.first.iter().map(|&x| self.arg(x, slot.rep())).collect();
                vals.into_iter().for_each(|x| { self.push(r, e, x, &Ty::any()); });
                let zero = self.i(0);
                self.rt(Rt::arr_append, &[r, m.r, zero]);
                let p = self.ptr(r);
                Some(self.len(p, e))
            }
            _ => None,
        }
    }
    fn called_back(&mut self, t: &Ty) {
        for &o in t.objs.list() {
            if let OKind::Function(g) = self.a.obj(o).kind {
                self.im.back.insert(g);
            }
        }
    }
    /// All arguments in one array.
    fn listed(&mut self, args: Args) -> V {
        let list = args.more.unwrap().r;
        if args.first.is_empty() {
            return list;
        }
        let any = Slot::of(&Ty::any());
        let items: Vec<V> = args.first.iter().map(|&x| self.arg(x, any.rep())).collect();
        let (r, zero) = (self.new_array(u32::MAX, any, &items), self.i(0));
        let (from, none) = (self.conv(list, Rep::Loose), self.k(0, Rep::Ref));
        self.rt(Rt::arr_push_all, &[r, from, zero, none]);
        r
    }
    /// Calls a value that isn't a built-in function.
    fn call_ours(&mut self, callee: V, this: Arg, args: Args, want: Rep) -> V {
        let asking = std::mem::take(&mut self.asking);
        let code = |s: &Self, g: FnId| if asking { s.a.trap(s.f, g) } else { g };
        let t = self.ty(callee);
        let objs = self.objs(callee);
        let fns: Vec<(FnId, u32)> = objs.iter().filter_map(|&o| if let OKind::Function(g) = self.a.obj(o).kind { Some((g, self.l.shape[&o])) } else { None }).collect();
        if fns.is_empty() {
            return self.call_unknown(callee, this, args, want);
        }
        if !t.only(OBJ) {
            let ok = self.is_kind(callee, OBJ);
            let bad = self.unless(ok, true);
            let good = self.cur;
            self.start(bad);
            let (x, said) = (self.raw(callee), self.said());
            self.rt(Rt::throw_not_function, &[x, said]);
            self.start(good);
        }
        let mixed = fns.len() < objs.len();
        if let (&[(g, _)], false) = (&fns[..], mixed) {
            let g = code(self, g);
            let f = if self.l.sigs[g as usize].env { self.get(callee, Rep::Ref) } else { NONE };
            let x = self.call_with(g, f, this, args, None);
            return if self.dead { NONE } else { self.conv(x, want) };
        }
        let f = self.get(callee, Rep::Ref);
        let p = self.ptr(f);
        let mut s = self.shape_of(p);
        // A function that has been given a property has another shape, but every shape knows whose it is.
        let same = objs.iter().all(|&o| self.l.stable(self.a, o));
        if !same {
            let rec = self.record(s);
            s = self.ld(Mt::W, rec, abi::SHAPES + abi::sh::AUX, Alias::Frozen, Rep::I32);
            if mixed {
                let kind = self.ld(Mt::U8, rec, abi::SHAPES + abi::sh::KIND, Alias::Frozen, Rep::I32);
                let (is, none) = (self.cmpk(Cc::Eq, kind, abi::Kind::Function as i64), self.i(i32::MAX as i64));
                s = self.sel(is, s, none);
            }
        }
        let to: Vec<(i64, B)> = fns.iter().map(|x| (if same { x.1 } else { x.0 } as i64, self.block(false))).collect();
        let (lo, hi) = (to.iter().map(|x| x.0).min().unwrap(), to.iter().map(|x| x.0).max().unwrap());
        // The runtime calls everything that isn't a function of the program.
        let other = mixed.then(|| self.block(false));
        self.int_switch(s, to.clone(), other, if mixed { (0, i32::MAX as i64) } else { (lo, hi) });
        let mut arms = vec![];
        if let Some(b) = other {
            self.start(b);
            let x = self.call_unknown(callee, this, args, want);
            self.arm(&mut arms, x);
        }
        for ((g, _), (_, b)) in fns.into_iter().zip(to) {
            self.start(b);
            let x = self.call_with(code(self, g), f, this, args, None);
            let x = if self.dead || want == Rep::None { x } else { self.conv(x, want) };
            self.arm(&mut arms, x);
        }
        self.meet(arms, want)
    }
    fn call_unknown(&mut self, callee: V, this: Arg, args: Args, want: Rep) -> V {
        let f = self.raw(callee);
        let x = if args.more.is_some() {
            let list = self.listed(args);
            self.builtin_call(Bi::find("Function#apply").unwrap(), Arg::New(f), &[this, Arg::New(list)], 0)
        } else {
            let n = self.store_args(args.first);
            let this = self.arg(this, Rep::Loose);
            let said = self.said();
            self.rt(Rt::call, &[f, this, n, said])
        };
        if self.dead || want == Rep::None { NONE } else { self.conv(x, want) }
    }
    /// Calls a value with the elements of an array after the other arguments.
    pub(super) fn call_with_items(&mut self, callee: V, this: Arg, first: &[Arg], list: V, want: Rep, at: Option<V>) -> V {
        self.with_items(first, list, |s, args| s.call_any(callee, this, args, want, at))
    }
    /// Arguments, the last of which are the elements of an array.
    fn with_items<T>(&mut self, first: &[Arg], list: V, run: impl FnOnce(&mut Self, Args) -> T) -> T {
        let (r, t) = (self.get(list, Rep::Ref), self.ty(list));
        let e = self.elems(list).unwrap();
        let p = self.ptr(r);
        let n = self.len(p, e);
        let ty = t.objs.list().iter().fold(Ty::none(), |t, &o| t.join(&self.a.obj(o).elem.ty));
        run(self, Args { first, more: Some(Items { r, p, n, e, ty: &ty }) })
    }
    /// Puts arguments where the runtime looks for them.
    pub(super) fn store_args(&mut self, args: &[Arg]) -> V {
        if args.len() > abi::vm::NARGS as usize {
            self.unsupported("a call with more than 64 arguments");
        }
        let vals: Vec<V> = args.iter().map(|&x| self.arg(x, Rep::Loose)).collect();
        let vm = self.vm();
        for (i, x) in vals.into_iter().enumerate() {
            self.st(Mt::D, vm, abi::vm::ARGS + 8 * i as u32, Alias::Vm, x);
        }
        self.i(args.len() as i64)
    }
    /// The general way to call a built-in. `made` gives the shapes of arrays it makes.
    pub(super) fn builtin_call(&mut self, b: Bi, this: Arg, args: &[Arg], made: u32) -> V {
        self.im.called.push(b);
        if let Some(&Arg::Src(f)) = builtins::takes_function(b.name()).and_then(|(i, _)| args.get(i)) {
            self.called_back(self.ty(f));
        }
        let n = self.store_args(args);
        let (id, m) = (self.i(b.0 as i64), self.i(made as i64));
        let this = self.arg(this, Rep::Loose);
        self.rt(Rt::builtin, &[id, this, n, m])
    }

    /// The method that something of each shape has, when a property read gives a method that depends on nothing else. For
    /// objects whose shapes vary it's the method of each class, whose prototype tells.
    pub(super) fn by_shape(&self, read: V) -> Option<(By, Vec<(u32, Known)>)> {
        let Op::GetProp(name) = *self.src.op(read) else { return None };
        let base = self.src.args(read)[0];
        let (b, objs) = (self.ty(base), self.objs(base));
        if !b.drop(NULLISH).only(OBJ | STR) || b.objs.any() || objs.len() + usize::from(b.may(STR)) < 2 || constant(self.a, self.ty(read)).is_some() {
            return None;
        }
        let mut out = vec![];
        let steady = |o: &Obj| !matches!(self.a.obj(*o).kind, OKind::Instance(_)) || self.l.stable(self.a, *o);
        if !b.may(STR) && !objs.iter().all(steady) {
            for &o in objs {
                let (Way::Known(k @ Known::Func(_)), Root::Class(c)) = (self.way(o, name), self.l.root(self.a, o)) else { return None };
                out.push((c, k));
            }
            out.sort_by_key(|x| x.0);
            out.dedup();
            return out.windows(2).all(|w| w[0].0 != w[1].0).then_some((By::Proto, out));
        }
        if b.may(STR) {
            let m = self.own_method(None, name)?;
            out.extend([shape::STR1, shape::STR2, shape::ROPE].map(|s| (s, m)));
        }
        for &o in objs {
            out.push(match self.a.obj(o).kind {
                OKind::Array => (self.l.elem(o).array(), self.own_method(Some(o), name)?),
                OKind::Typed(k) => (shape::TYPED + k as u32, self.own_method(Some(o), name)?),
                OKind::Map => (shape::MAP, self.own_method(Some(o), name)?),
                OKind::Set => (shape::SET, self.own_method(Some(o), name)?),
                OKind::WeakMap => (shape::WEAK_MAP, self.own_method(Some(o), name)?),
                OKind::WeakSet => (shape::WEAK_SET, self.own_method(Some(o), name)?),
                _ => match self.way(o, name) {
                    Way::Known(k @ Known::Func(_)) if self.l.stable(self.a, o) => (self.l.shape[&o], k),
                    _ => return None,
                },
            });
        }
        out.sort_by_key(|x| x.0);
        out.dedup();
        out.windows(2).all(|w| w[0].0 != w[1].0).then_some((By::Shape, out))
    }
    /// The built-in method that an object, or a string, has under a name, if it can't be anything else.
    fn own_method(&self, o: Option<Obj>, name: Atom) -> Option<Known> {
        let class = match o.map(|o| self.a.obj(o)) {
            None => "String",
            Some(x) if self.a.is_open(o.unwrap(), name) || x.props.get(&name).is_some_and(|p| p.exists) => return None,
            Some(x) => class_of(x.kind)?,
        };
        let n = self.a.p.atoms.get(name);
        Bi::method(class, &n).map(Known::Builtin)
    }
    /// What a value can be, given that reading a property of it gave this built-in.
    fn having(&self, v: V, name: Atom, b: Bi) -> Ty {
        let t = self.ty(v);
        let (class, m) = b.name().split_once('#').unwrap_or((b.name(), ""));
        let kinds = match class {
            "String" => STR,
            "Number" => NUM,
            "Object" => !0,
            _ => 0,
        };
        let mut out = t.drop(OBJ | NULLISH).keep(kinds);
        for &o in t.objs.list() {
            let x = self.a.obj(o);
            if matches!(x.kind, OKind::Builtin(_)) && !m.is_empty() && !matches!(class, "Function" | "Object") {
                continue;
            }
            let plain = class_of(x.kind).filter(|_| !self.a.is_open(o, name) && !x.props.get(&name).is_some_and(|p| p.exists));
            if plain.is_none_or(|c| c == class || class == "Object" || c == "Typed" && Bi::method(c, m) == Some(b)) {
                out = out.join(&Ty::obj(o));
            }
        }
        if t.objs.any() || out.is_none() { t.clone() } else { out }
    }
    /// The function under each of a few names, when an object is read with one of them.
    pub(super) fn by_name(&self, read: V) -> Option<Vec<(Atom, FnId)>> {
        let (Op::GetElem, &[base, k]) = (self.src.op(read), self.src.args(read)) else { return None };
        let (b, names) = (self.ty(base), self.ty(k));
        if !b.only(OBJ) || b.objs.any() || b.objs.list().is_empty() || !names.only(STR) || names.strs.any() || constant(self.a, names).is_some() {
            return None;
        }
        let one = |o: Obj, n: Atom| match self.way(o, n) {
            Way::Home(_) => constant(self.a, &self.a.obj(o).props[&n].cell.ty),
            Way::Known(k) if self.l.stable(self.a, o) => Some(k),
            _ => None,
        };
        let each = |&n: &Atom| {
            let k = one(b.objs.list()[0], n)?;
            let Known::Func(g) = k else { return None };
            b.objs.list().iter().all(|&o| one(o, n) == Some(k)).then_some((n, g))
        };
        names.strs.list().iter().map(each).collect()
    }
    pub(super) fn call(&mut self, v: V, a: &[V]) {
        let (callee, this) = (a[0], a[1]);
        let t = self.ty(v);
        let want = if self.uses[v as usize] == 0 || constant(self.a, t).is_some() { Rep::None } else { rep_of(t) };
        let args: Vec<Arg> = a[2..].iter().map(|&x| Arg::Src(x)).collect();
        // Calls a built-in that was read from `this`, which says something about what `this` is.
        let read = |s: &mut Self, b: Bi| {
            let run = |s: &mut Self| s.calling(b, |s| s.call_builtin(v, b, this, &a[2..]));
            match *s.src.op(callee) {
                Op::GetProp(name) if s.src.args(callee)[0] == this => {
                    let t = s.having(this, name, b);
                    s.with(this, t, run)
                }
                _ => run(s),
            }
        };
        if let Some(Known::Builtin(b)) = constant(self.a, self.ty(callee)) {
            return read(self, b);
        }
        let built = |s: &mut Self, b: Bi| {
            read(s, b);
            let x = if s.dead || want == Rep::None { NONE } else { s.get(v, want) };
            s.val[v as usize] = NONE;
            x
        };
        if let (Some((by, ways)), true) = (self.by_shape(callee), self.src.args(callee).first() == Some(&this)) {
            let r = self.get(this, Rep::Ref);
            let p = self.ptr(r);
            let mut s = self.shape_of(p);
            if by == By::Proto {
                s = self.about(s, abi::sh::PROTO, Rep::I32);
            }
            let mut all: Vec<(Known, B)> = vec![];
            let mut to = vec![];
            for (n, k) in ways {
                let b = match all.iter().find(|f| f.0 == k) {
                    Some(f) => f.1,
                    None => {
                        let b = self.block(false);
                        all.push((k, b));
                        b
                    }
                };
                let n = if by == By::Proto { self.proto_object(n) } else { n };
                to.push((n as i64, b));
            }
            let (lo, hi) = (to.iter().map(|x| x.0).min().unwrap(), to.iter().map(|x| x.0).max().unwrap());
            self.int_switch(s, to, None, (lo, hi));
            let mut arms = vec![];
            for (k, b) in all {
                self.start(b);
                let x = match k {
                    Known::Func(g) => self.call_fn(g, NONE, Arg::New(r), &args),
                    Known::Builtin(b) => built(self, b),
                    _ => unreachable!(),
                };
                let x = if self.dead || want == Rep::None { x } else { self.conv(x, want) };
                self.arm(&mut arms, x);
            }
            let x = self.meet(arms, want);
            return if want == Rep::None { () } else { self.set(v, x) };
        }
        if let (Some((what, b)), true) = (self.by_kind(callee), self.src.args(callee).first() == Some(&this)) {
            let Op::GetProp(name) = *self.src.op(callee) else { unreachable!() };
            let (is, x, y) = self.among(this, what, Some(name)).unwrap();
            let read = self.val[callee as usize];
            let other = |s: &mut Self| {
                s.tried.push((callee, what));
                if read == NONE {
                    s.get_prop(callee, this, name);
                }
                if !s.dead {
                    s.call(v, a);
                }
                let x = if s.dead || want == Rep::None { NONE } else { s.get(v, want) };
                (s.val[v as usize], s.val[callee as usize]) = (NONE, read);
                s.tried.pop();
                x
            };
            let x = self.either(is, want, |s| s.with(this, x, |s| built(s, b)), |s| s.with(this, y, other));
            return if want == Rep::None || self.dead { () } else { self.set(v, x) };
        }
        if let (Some(ways), true) = (self.by_name(callee), self.src.args(callee).first() == Some(&this)) {
            let mut fns: Vec<(FnId, B)> = vec![];
            let mut cases = vec![];
            for (n, g) in ways {
                if !fns.iter().any(|f| f.0 == g) {
                    fns.push((g, self.block(false)));
                }
                cases.push((Const::Str(n), fns.iter().find(|f| f.0 == g).unwrap().1));
            }
            self.name_switch(self.src.args(callee)[1], &cases);
            return self.call_each(v, fns, Arg::Src(this), &args, want);
        }
        let x = self.apart(callee, want, built, |s| s.call_ours(callee, Arg::Src(this), Args { first: &args, more: None }, want));
        if want != Rep::None {
            self.set(v, x);
        }
    }

    /// Calls one of these functions, depending on which block was reached.
    fn call_each(&mut self, v: V, fns: Vec<(FnId, B)>, this: Arg, args: &[Arg], want: Rep) {
        let mut arms = vec![];
        for (g, b) in fns {
            self.start(b);
            let x = self.call_fn(g, NONE, this, args);
            let x = if self.dead || want == Rep::None { x } else { self.conv(x, want) };
            self.arm(&mut arms, x);
        }
        let x = self.meet(arms, want);
        self.set(v, x);
    }

    pub(super) fn call_op(&mut self, v: V, op: &Op, a: &[V]) {
        match *op {
            Op::Call => self.call(v, a),
            Op::CallSpread => {
                let n = a.len() - 1;
                let first: Vec<Arg> = a[2..n].iter().map(|&x| Arg::Src(x)).collect();
                let quiet = constant(self.a, self.ty(v)).is_some();
                let x = self.call_with_items(a[0], Arg::Src(a[1]), &first, a[n], if quiet { Rep::None } else { rep_of(self.ty(v)) }, Some(v));
                if !quiet && !self.dead {
                    self.set(v, x);
                }
            }
            Op::Closure(g) => {
                if constant(self.a, self.ty(v)).is_some() {
                    return;
                }
                let o = self.a.find_single(OKind::Function(g)).unwrap();
                let (caps, size) = &self.l.caps[g as usize];
                let vals: Vec<V> = a.iter().zip(caps).map(|(&x, c)| self.get(x, c.1.rep())).collect();
                let p = self.alloc(*size, self.l.shape[&o]);
                for (i, (x, c)) in vals.into_iter().zip(caps).enumerate() {
                    self.st(c.1.mt(), p, c.0, Alias::Cap(g, i as u32), x);
                }
                let r = self.conv(p, Rep::Ref);
                self.set(v, r);
            }
            Op::Class(c) => {
                let info = &self.a.p.classes[c as usize];
                let captures = info.ctor_caps > 0 || info.methods.iter().any(|m| m.caps > 0);
                let parent = self.a.parents[c as usize].ty.objs.list().first();
                if info.has_parent && parent.is_none() {
                    let x = self.raw(a[0]);
                    self.rt(Rt::throw_not_parent, &[x]);
                } else if !info.once || captures {
                    self.unsupported("a class that isn't at the top level of the program");
                } else if let Some(&p) = parent {
                    self.parent_fits(a[0], p);
                }
            }
            Op::New => {
                let args: Vec<Arg> = a[1..].iter().map(|&x| Arg::Src(x)).collect();
                self.new_op(v, a, Args { first: &args, more: None });
            }
            Op::NewSpread => {
                let n = a.len() - 1;
                let first: Vec<Arg> = a[1..n].iter().map(|&x| Arg::Src(x)).collect();
                self.with_items(&first, a[n], |s, args| s.new_op(v, a, args));
            }
            Op::SuperCall | Op::SuperForward | Op::SuperSpread => {
                let c = self.a.class_of(self.f).0;
                let parents = self.a.parents[c as usize].ty.objs.list();
                let &[p] = parents else { return self.unsupported("a class with more than one possible parent") };
                if *op == Op::SuperSpread {
                    let n = a.len() - 1;
                    let first: Vec<Arg> = a[1..n].iter().map(|&x| Arg::Src(x)).collect();
                    return self.with_items(&first, a[n], |s, args| s.parent(v, a[0], p, args, None));
                }
                let mut rest = None;
                let args: Vec<Arg> = if *op == Op::SuperCall {
                    a[1..].iter().map(|&x| Arg::Src(x)).collect()
                } else {
                    let s = &self.l.sigs[self.f as usize];
                    let base = s.env as usize + s.this.is_some() as usize;
                    rest = s.rest.map(|_| self.param(self.out.params.len() - 1));
                    (0..self.src.nparams)
                        .map(|i| match s.params.iter().position(|p| p.0 == i) {
                            Some(k) => Arg::New(self.param(base + k)),
                            None => match constant(self.a, &self.a.fns[self.f as usize].params[i as usize].ty) {
                                Some(k) => {
                                    let x = self.known(k, Rep::Loose);
                                    Arg::New(x)
                                }
                                None => Arg::Undef,
                            },
                        })
                        .collect()
                };
                self.parent(v, a[0], p, Args { first: &args, more: None }, rest);
            }
            Op::Regex(s, f) if self.unseen(v, f) => {
                let r = self.im.regex(&self.a.p.atoms, self.l, s, f);
                let x = self.k(r as i64, Rep::Ref);
                self.set(v, x);
            }
            Op::Regex(s, f) => {
                let (s, f) = (self.atom(s), self.atom(f));
                let x = self.rt(Rt::regex_new, &[s, f]);
                self.set(v, x);
            }
            _ => unreachable!(),
        }
    }
    /// Is a regular expression only given to built-in functions that leave it as it was? Then there can be one for all
    /// times that the program gets here.
    fn unseen(&self, v: V, flags: Atom) -> bool {
        let flags = self.a.p.atoms.bytes(flags);
        let fits = |x: V| {
            let a = self.src.args(x);
            let place = a.iter().position(|&y| y == v);
            match self.src.op(x) {
                Op::GetProp(_) => true,
                Op::Call => match constant(self.a, self.ty(a[0])) {
                    Some(Known::Builtin(b)) => match b.name() {
                        "RegExp#test" | "RegExp#exec" => place == Some(1) && !a[2..].contains(&v) && !flags.contains(&b'g'),
                        "String#replace" | "String#replaceAll" | "String#match" | "String#search" | "String#split" => place == Some(2) && !a[3..].contains(&v),
                        _ => false,
                    },
                    _ => false,
                },
                _ => false,
            }
        };
        let used = |x: V| self.src.args(x).contains(&v);
        !flags.contains(&b'y') && self.src.blocks.iter().all(|b| b.insts.iter().all(|&x| !used(x) || fits(x)) && !b.term.uses().contains(&v))
    }
    /// Throws unless a value is the one class that it can be.
    fn parent_fits(&mut self, v: V, p: Obj) {
        let t = self.ty(v);
        if t.only(OBJ) && t.objs.list().len() == 1 {
            return;
        }
        let Some(k) = constant(self.a, &Ty::obj(p)) else { return self.unsupported("extending a class that isn't at the top level of the program") };
        let x = self.raw(v);
        let k = self.known(k, self.out.rep(x));
        let is = self.cmp(Cc::Eq, x, k);
        let bad = self.unless(is, true);
        let good = self.cur;
        self.start(bad);
        self.rt(Rt::throw_not_parent, &[x]);
        self.start(good);
    }
    /// Runs the constructor of a parent class. What its rest parameter takes may already be in an array.
    fn parent(&mut self, v: V, this: V, p: Obj, args: Args, rest: Option<V>) {
        match self.a.obj(p).kind {
            OKind::Class(p) => {
                self.call_with(self.a.p.classes[p as usize].ctor, NONE, Arg::Src(this), args, rest);
            }
            OKind::Builtin(b) => {
                let (r, k) = (self.get(this, Rep::Ref), self.i(crate::infer::error_kind(b).unwrap()));
                let m = self.nth(args, 0, Rep::Loose);
                self.rt(Rt::error_init, &[r, k, m]);
                if let Some(g) = self.a.library_at(self.f, v, "$cause") {
                    let o = match args.first.get(1) {
                        Some(&x) => x,
                        None => Arg::New(self.nth(args, 1, Rep::Loose)),
                    };
                    self.call_fn(g, NONE, Arg::Undef, &[Arg::Src(this), o]);
                }
            }
            _ => return self.unsupported("this kind of parent class"),
        }
        if constant(self.a, self.ty(v)).is_none() && !self.dead {
            self.alias(v, this);
        }
    }
    fn new_op(&mut self, v: V, a: &[V], args: Args) {
        let t = self.ty(a[0]);
        let all: Vec<Obj> = t.objs.list().iter().copied().filter(|&o| self.a.constructs(o)).collect();
        // What else it can be is no constructor.
        let other = !t.only(OBJ) || t.objs.any() || all.len() < t.objs.list().len();
        let want = if constant(self.a, self.ty(v)).is_some() { Rep::None } else { rep_of(self.ty(v)) };
        let mut arms = vec![];
        for (i, &o) in all.iter().enumerate() {
            let k = constant(self.a, &Ty::obj(o));
            if !other && all.len() == 1 {
                return self.new_known(v, o, k, a, args);
            }
            let next = (other || i + 1 < all.len()).then(|| {
                let x = self.raw(a[0]);
                let is = match (k, self.a.obj(o).kind) {
                    (Some(k), _) => {
                        let y = self.known(k, self.out.rep(x));
                        self.cmp(Cc::Eq, x, y)
                    }
                    (_, OKind::Function(f)) => self.is_closure(x, f),
                    _ => self.k(1, Rep::Bool), // refused below
                };
                self.unless(is, false)
            });
            self.new_known(v, o, k, a, args);
            let x = if self.dead || want == Rep::None { NONE } else { self.get(v, want) };
            self.val[v as usize] = NONE;
            self.arm(&mut arms, x);
            if let Some(b) = next {
                self.start(b);
            }
        }
        if other {
            let (x, said) = (self.raw(a[0]), self.said());
            self.rt(Rt::throw_not_constructor, &[x, said]);
        }
        let x = self.meet(arms, want);
        if want != Rep::None && !self.dead {
            self.set(v, x);
        }
    }
    /// The same for one thing that it can be, and which is always the same object if that's `known`.
    fn new_known(&mut self, v: V, o: Obj, known: Option<Known>, a: &[V], args: Args) {
        match known {
            _ if let OKind::Function(f) = self.a.obj(o).kind => self.new_plain(v, f, a[0], args),
            Some(Known::Class(c)) => {
                let r = self.instance(c, None);
                let g = self.a.p.classes[c as usize].ctor;
                self.call_with(g, NONE, Arg::New(r), args, None);
                if self.a.fns[g as usize].ret.ty.may(OBJ) {
                    return self.unsupported("a constructor that returns an object");
                }
                self.set(v, r);
            }
            Some(Known::Builtin(b)) => self.calling(b, |s| s.new_builtin(v, b, &a[1..])),
            _ => self.unsupported("`new` with a class chosen at run time"),
        }
    }
}

/// The function the runtime calls when it calls `g`: it takes untyped arguments from memory.
pub fn wrapper(a: &Infer, l: &Layout, im: &mut Image, g: FnId) -> Func {
    let src = &a.p.fns[g as usize];
    let mut w = Low {
        a,
        l,
        im,
        errors: vec![],
        f: g,
        src,
        out: Func::new(format!("{} (from the runtime)", src.name), src.kind),
        cur: 0,
        dead: false,
        val: vec![],
        entry: Default::default(),
        owner: vec![0],
        from: 0,
        phis: vec![],
        pos: src.pos,
        now: 0,
        uses: vec![],
        first: 0,
        fused: vec![],
        cuts: Default::default(),
        texts: Default::default(),
        parts: Default::default(),
        calling: None,
        estimate: false,
        intrem: false,
        places: false,
        check: false,
        narrowed: Default::default(),
        lists: Default::default(),
        tried: vec![],
        hoped: false,
        lacking: vec![],
        unread: Default::default(),
        asking: false,
    };
    w.out.params = vec![Rep::Ref, Rep::Loose, Rep::Ptr, Rep::I32];
    w.out.ret = Rep::Loose;
    let (env, this, args, n) = (w.param(0), w.param(1), w.param(2), w.param(3));
    let count = l.sigs[g as usize].params.iter().map(|p| p.0 + 1).max().unwrap_or(0);
    if count as u32 > abi::vm::NARGS {
        panic!("{}: the runtime can't call a function with more than {} parameters", src.name, abi::vm::NARGS);
    }
    let undef = w.known(Known::Odd(abi::UNDEF), Rep::Loose);
    let vals: Vec<Arg> = (0..count)
        .map(|i| {
            let there = w.cmpk(Cc::Gt, n, i as i64);
            let x = w.ld(Mt::D, args, 8 * i as u32, Alias::Other, Rep::Loose);
            Arg::New(w.sel(there, x, undef))
        })
        .collect();
    let rest = l.sigs[g as usize].rest.map(|(from, o)| {
        if l.sigs[g as usize].counted {
            return w.beyond(n, from as i64);
        }
        let (from, s) = (w.i(from as i64), w.i(l.elem(o).array() as i64));
        w.rt(Rt::arr_args, &[args, from, n, s])
    });
    let x = w.call_with(g, env, Arg::New(this), Args { first: &vals, more: None }, rest);
    if !w.dead {
        let x = w.conv(x, Rep::Loose);
        w.end(Term::Ret(Some(x)));
    }
    assert!(w.errors.is_empty(), "{}: {}", src.name, w.errors[0].1);
    w.out.cleanup();
    verify(&w.out, "making a wrapper");
    w.out
}
