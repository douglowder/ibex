//! Proxies, among other objects or alone. What looks into a value that may be one tests that first. Then it calls the
//! function of the library that asks the handler, or goes on with the object behind it, or stops the program.

use super::calls::Args;
use super::*;
use crate::infer::proxies::{Look, Trap, takes};
use ibex4_abi::{PROXY_HANDLER, PROXY_TARGET};

impl Low<'_> {
    /// Takes care of an instruction with an operand that may be a proxy. Gives false if there's none.
    pub(super) fn at_proxy(&mut self, v: V) -> bool {
        let list = self.src.args(v);
        if !self.a.p.proxies || list.iter().all(|&x| self.a.proxies(self.ty(x)).is_none()) {
            return false;
        }
        let (op, a) = (self.src.op(v).clone(), list.to_vec());
        if op == Op::Call {
            return self.method_of_proxy(v, &a);
        }
        for (i, &x) in a.iter().enumerate() {
            let how = self.a.looks_at(&op, i);
            let Some((some, rest)) = self.a.proxies(self.ty(x)).filter(|_| how != Look::Not) else { continue };
            match how {
                Look::Through => self.through(x, |s| s.usual(v)),
                Look::Asks => self.ask_either(v, x, some, rest, &op, &a),
                _ => self.no_proxy(x, rest, |s| s.usual(v)),
            }
            return true;
        }
        false
    }
    /// The same for what a built-in is called with.
    pub(super) fn takes_proxy(&mut self, v: V, b: Bi, this: V, a: &[V]) -> bool {
        if !self.a.p.proxies {
            return false;
        }
        let by = if let Some(Known::Builtin(b)) = constant(self.a, self.ty(this)) { Some(b) } else { None };
        for (i, &x) in [this].iter().chain(a).enumerate() {
            let Some((_, rest)) = self.a.proxies(self.ty(x)) else { continue };
            match takes(b, by, i) {
                Look::Not => continue,
                _ if b.name().starts_with("console.") => continue,
                Look::Through => self.through(x, |s| s.call_builtin(v, b, this, a)),
                _ => self.no_proxy(x, rest, |s| s.call_builtin(v, b, this, a)),
            }
            return true;
        }
        false
    }
    /// The same where a value turns out to be a built-in function.
    pub(super) fn gives_proxy(&mut self, b: Bi, this: Arg, args: Args, want: Rep, at: Option<V>) -> Option<V> {
        if !self.a.p.proxies {
            return None;
        }
        for (i, &x) in [this].iter().chain(args.first).enumerate() {
            let Arg::Src(x) = x else { continue };
            let Some((_, rest)) = self.a.proxies(self.ty(x)) else { continue };
            let mut y = NONE;
            match takes(b, None, i) {
                Look::Not => continue,
                _ if b.name().starts_with("console.") => continue,
                Look::Through => y = self.through(x, |s| s.call_generally(b, this, args, want, at)),
                _ => self.no_proxy(x, rest, |s| y = s.call_generally(b, this, args, want, at)),
            }
            return Some(y);
        }
        None
    }
    fn is_proxy(&mut self, x: V) -> (V, V) {
        let x = self.raw(x);
        let (p, s, _) = self.any_shape(x);
        (p, self.cmpk(Cc::Eq, s, shape::PROXY as i64))
    }
    /// Does something with the object behind a proxy in its place.
    fn through<T>(&mut self, x: V, run: impl FnOnce(&mut Self) -> T) -> T {
        let t = self.a.behind(self.ty(x));
        let old = self.raw(x);
        let (p, is) = self.is_proxy(x);
        let to = self.ld(Mt::W, p, PROXY_TARGET, Alias::Frozen, Rep::Ref);
        let to = self.conv(to, self.out.rep(old));
        let new = self.sel(is, to, old);
        let before = std::mem::replace(&mut self.val[x as usize], new);
        let out = self.with(x, t, run);
        self.val[x as usize] = before;
        out
    }
    /// Stops the program if this is a proxy, and otherwise goes on.
    fn no_proxy(&mut self, x: V, rest: Ty, run: impl FnOnce(&mut Self)) {
        if rest.is_none() {
            return self.give_up("what the program does with a `Proxy` here isn't supported yet");
        }
        let (_, is) = self.is_proxy(x);
        let not = self.e(Op::Not, &[is], Rep::Bool);
        let bad = self.unless(not, true);
        let good = self.cur;
        self.start(bad);
        self.give_up("what the program does with a `Proxy` here isn't supported yet");
        self.start(good);
        self.with(x, rest, run);
    }
    /// The format of an instruction's value, or none if nobody needs one.
    fn wanted(&self, v: V) -> Rep {
        let t = self.ty(v);
        if self.uses[v as usize] == 0 || constant(self.a, t).is_some() { Rep::None } else { rep_of(t) }
    }
    /// Goes the usual way if an object is no proxy, and else the other one.
    fn unless_proxy(&mut self, v: V, x: V, rest: Ty, usual: impl FnOnce(&mut Self), other: impl FnOnce(&mut Self) -> V) {
        let want = self.wanted(v);
        let last = |s: &mut Self, x: V| if s.dead || want == Rep::None { NONE } else { s.conv(x, want) };
        let y = if rest.is_none() {
            let y = other(self);
            last(self, y)
        } else {
            let (_, is) = self.is_proxy(x);
            let not = self.e(Op::Not, &[is], Rep::Bool);
            let go = |s: &mut Self| {
                s.with(x, rest, usual);
                let y = if s.dead || want == Rep::None {
                    NONE
                } else if s.val[v as usize] == NONE {
                    // A method that's picked where it's called.
                    s.unread.insert(v);
                    s.missing(want)
                } else {
                    s.get(v, want)
                };
                s.val[v as usize] = NONE;
                y
            };
            self.either(not, want, go, |s| {
                let y = other(s);
                last(s, y)
            })
        };
        if !self.dead && want != Rep::None {
            self.set(v, y);
        }
    }
    fn ask_either(&mut self, v: V, x: V, some: Ty, rest: Ty, op: &Op, a: &[V]) {
        self.unless_proxy(v, x, rest, |s| s.usual(v), |s| s.with(x, some, |s| s.ask(v, x, op, a)));
    }
    /// A method called on something that may be a proxy, which has been asked for it already.
    fn method_of_proxy(&mut self, v: V, a: &[V]) -> bool {
        let Op::GetProp(name) = *self.src.op(a[0]) else { return false };
        if self.src.args(a[0])[0] != a[1] || self.a.is_private(name) {
            return false;
        }
        let Some((some, rest)) = self.a.proxies(self.ty(a[1])) else { return false };
        let found = self.a.fns[self.a.asker(Trap::Get, Some(name)).unwrap() as usize].ret.ty.clone();
        let want = self.wanted(v);
        let read = self.val[a[0] as usize];
        let usual = |s: &mut Self| {
            if s.unread.contains(&a[0]) {
                s.val[a[0] as usize] = NONE;
            }
            s.call(v, a);
            s.val[a[0] as usize] = read;
        };
        let rest = if rest.drop(NULLISH).is_none() { Ty::none() } else { rest };
        self.unless_proxy(v, a[1], rest, usual, |s| {
            let args: Vec<Arg> = a[2..].iter().map(|&x| Arg::Src(x)).collect();
            s.with(a[1], some, |s| s.with(a[0], found, |s| s.call_any(a[0], Arg::Src(a[1]), Args { first: &args, more: None }, want, Some(v))))
        });
        true
    }
    /// Asks the handler of a proxy.
    fn ask(&mut self, v: V, p: V, op: &Op, a: &[V]) -> V {
        let (what, name, x) = match *op {
            Op::GetProp(n) => (Trap::Get, Ok(n), None),
            Op::SetProp(n) => (Trap::Set, Ok(n), Some(a[1])),
            Op::DelProp(n) => (Trap::Delete, Ok(n), None),
            Op::GetElem => (Trap::Get, Err(a[1]), None),
            Op::SetElem => (Trap::Set, Err(a[1]), Some(a[2])),
            Op::DelElem => (Trap::Delete, Err(a[1]), None),
            _ => (Trap::Has, Err(a[0]), None),
        };
        let call = |s: &mut Self, name: Option<Atom>, k: Arg| {
            let g = s.a.asker(what, name).unwrap();
            let args: Vec<Arg> = [Arg::Src(p), k].into_iter().chain(x.map(Arg::Src)).collect();
            s.call_fn(g, NONE, Arg::Undef, &args)
        };
        let k = match name {
            Ok(n) => {
                let k = self.name_value(n);
                return call(self, Some(n), Arg::New(k));
            }
            Err(k) => k,
        };
        // Those with a copy of their own come first. Any other name goes to the one for all.
        let want = self.wanted(v);
        let all: Vec<Option<Atom>> = self.a.names_asked(self.f, v).to_vec();
        let any = all.first() == Some(&None);
        let names: Vec<Atom> = all.into_iter().flatten().collect();
        let mut arms = vec![];
        for (i, &n) in names.iter().enumerate() {
            let mut next = None;
            if any || i + 1 < names.len() {
                let is = self.is_name(k, n);
                next = Some(self.unless(is, false));
            }
            let y = self.name_value(n);
            let y = call(self, Some(n), Arg::New(y));
            let y = if self.dead || want == Rep::None { NONE } else { self.conv(y, want) };
            self.arm(&mut arms, y);
            if let Some(b) = next {
                self.start(b);
            }
        }
        if any {
            let y = self.name_of(k);
            let y = call(self, None, Arg::New(y));
            let y = if self.dead || want == Rep::None { NONE } else { self.conv(y, want) };
            self.arm(&mut arms, y);
        } else if names.is_empty() {
            self.stop();
        }
        self.meet(arms, want)
    }
    /// A name as the value that a function gets for it.
    fn name_value(&mut self, n: Atom) -> V {
        let k = if self.a.is_symbol(n) { Known::Sym(n) } else { Known::Str(n) };
        self.known(k, Rep::Ref)
    }
    fn is_name(&mut self, k: V, n: Atom) -> V {
        let t = self.ty(k);
        if !self.a.is_symbol(n) {
            let is = self.is_kind(k, STR);
            let t = t.keep(STR);
            return self.either(is, Rep::Bool, |s| s.with(k, t, |s| s.is_const(k, Const::Str(n))), |s| s.k(0, Rep::Bool));
        }
        let (x, y) = (self.raw(k), self.name_value(n));
        let (x, y) = (self.conv(x, Rep::Loose), self.conv(y, Rep::Loose));
        self.cmp(Cc::Eq, x, y)
    }
    /// A key as a text or a symbol.
    fn name_of(&mut self, k: V) -> V {
        let x = self.raw(k);
        if self.ty(k).only(STR | SYM) {
            return self.conv(x, Rep::Ref);
        }
        let x = self.conv(x, Rep::Loose);
        let y = self.rt(Rt::to_key, &[x]);
        self.conv(y, Rep::Ref)
    }

    // ----- what the library calls -----
    pub(super) fn proxy_part(&mut self, v: V, b: Bi, a: &[V]) -> bool {
        let at = match b.name() {
            "%target" => PROXY_TARGET,
            "%handler" => PROXY_HANDLER,
            "%trap" => {
                let want = self.wanted(v);
                let args: Vec<Arg> = a[2..].iter().map(|&x| Arg::Src(x)).collect();
                self.asking = true;
                let x = self.call_any(a[0], Arg::Src(a[1]), Args { first: &args, more: None }, want, Some(v));
                self.asking = false;
                if !self.dead && want != Rep::None {
                    self.set(v, x);
                }
                return true;
            }
            _ => return false,
        };
        let r = self.get(a[0], Rep::Ref);
        let p = self.ptr(r);
        let x = self.ld(Mt::W, p, at, Alias::Frozen, Rep::Ref);
        self.set(v, x);
        true
    }
}
