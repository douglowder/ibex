//! Proxies. Reading, writing and looking for a property of one calls a function of the library, which asks the handler's
//! function if there is one. Each name has a copy of both, so that what comes back is known as exactly as for any other
//! object. Whatever has no such function works on the object that the proxy stands for. For the rest the program stops.

use super::*;

/// What a handler can have a function for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trap {
    Get,
    Set,
    Has,
    Delete,
}
impl Trap {
    fn library(self) -> &'static str {
        match self {
            Trap::Get => "$proxyGet",
            Trap::Set => "$proxySet",
            Trap::Has => "$proxyHas",
            Trap::Delete => "$proxyDelete",
        }
    }
}
/// What an instruction, or a built-in, does with a value that may be a proxy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// It doesn't look inside.
    Not,
    /// It takes what the proxy stands for.
    Through,
    /// It asks the handler.
    Asks,
    /// The program stops.
    Stops,
}
/// How many names have copies of their own. A function that reads its own proxy under longer and longer names would
/// need more and more.
const NAMES: usize = 256;
/// How many functions have copies of their own for each name.
const TRAPS: usize = 8;
/// Other functions that a handler can have, which nothing here asks.
const OTHERS: [&str; 7] = ["defineProperty", "getOwnPropertyDescriptor", "getPrototypeOf", "isExtensible", "ownKeys", "preventExtensions", "setPrototypeOf"];

/// What a built-in does with its `this` (0) and its arguments (from 1).
pub fn takes(b: Bi, this: Option<Bi>, i: usize) -> Look {
    let name = b.name();
    match (name, i) {
        ("Function#call", 1) if this.is_some_and(|b| matches!(b.name(), "Object#hasOwnProperty" | "Object#propertyIsEnumerable")) => Look::Through,
        ("Object.keys" | "Object.hasOwn" | "Object.getPrototypeOf", 1) | ("Object#hasOwnProperty" | "Object#propertyIsEnumerable", 0) => Look::Through,
        ("Object.is" | "Array.isArray" | "Array.of" | "Boolean" | "Promise.resolve" | "Promise.reject" | "setTimeout" | "setInterval" | "queueMicrotask", _) => Look::Not,
        ("Array#concat" | "Array#flat" | "Array#join" | "Array#toString", _) => Look::Stops,
        _ if name.starts_with('%') || name.starts_with("Function#") => Look::Not,
        // These only keep, compare or pass on what they're given.
        _ if ["Array#", "Map#", "Set#", "WeakMap#", "WeakSet#", "Promise#"].iter().any(|c| name.starts_with(c)) => Look::Not,
        _ => Look::Stops,
    }
}

impl Infer {
    pub fn is_proxy(&self, o: Obj) -> bool {
        self.obj(o).kind == OKind::Proxy
    }
    /// The proxies that a value can be, and what else it can be. None if it can't be any.
    pub fn proxies(&self, t: &Ty) -> Option<(Ty, Ty)> {
        if !self.p.proxies || !t.objs.list().iter().any(|&o| self.is_proxy(o)) {
            return None;
        }
        Some((self.only_objs(&t.keep(OBJ), |a, o| a.is_proxy(o)), self.only_objs(t, |a, o| !a.is_proxy(o))))
    }
    /// The type of a value with what they stand for in place of proxies.
    pub fn behind(&self, t: &Ty) -> Ty {
        let Some((some, rest)) = self.proxies(t) else { return t.clone() };
        let out = some.objs.list().iter().fold(rest, |t, &o| t.join(&self.obj(o).elem.ty));
        self.only_objs(&out, |a, o| !a.is_proxy(o))
    }
    pub(super) fn bare(&mut self, t: &Ty, r: Reader) -> Ty {
        for &o in self.proxies(t).map_or(Ty::none(), |x| x.0).objs.list() {
            self.elem_read(o, r);
        }
        self.behind(t)
    }
    /// What an instruction does with its operands that may be proxies.
    pub fn looks_at(&self, op: &Op, i: usize) -> Look {
        use Look::*;
        match (op, i) {
            // No proxy has these. The program throws, but as nothing here says so yet, it stops.
            (Op::GetProp(n) | Op::SetProp(n), 0) if self.is_private(*n) => Stops,
            (Op::GetProp(_) | Op::SetProp(_) | Op::DelProp(_) | Op::GetElem | Op::SetElem | Op::DelElem, 0) | (Op::Bin(BinOp::In), 1) => Asks,
            (Op::ForInKeys | Op::ForInHas | Op::Bin(BinOp::InstanceOf), 0) => Through,
            (Op::Class(c), 0) if self.p.classes[*c as usize].has_parent => Stops,
            (Op::Bin(BinOp::SEq | BinOp::SNe | BinOp::Eq | BinOp::Ne) | Op::Un(UnOp::Not | UnOp::TypeOf), _) => Not,
            (Op::Bin(_) | Op::Un(_) | Op::Items | Op::IterInit | Op::ObjRest(_) | Op::GetElem | Op::DelElem, _) | (Op::CopyProps | Op::ArrSpread | Op::SetElem, 1) => Stops,
            (Op::DefProp(_) | Op::DefElem | Op::DefMethod(..), 0) => Stops,
            _ => Not,
        }
    }

    // ----- the rules -----
    /// The rule for an instruction with an operand that can be a proxy. Gives nothing if there's none.
    pub(super) fn at_proxy(&mut self, f: FnId, v: V) -> Option<Ty> {
        let g = &self.p.fns[f as usize];
        let r = (f, v, self.case.1);
        // Without this, all others would be slower for it.
        if !g.args(v).iter().any(|&x| self.ty(f, x).objs.list().iter().any(|&o| self.is_proxy(o))) {
            return None;
        }
        let (op, a) = (g.op(v).clone(), g.args(v).to_vec());
        if op == Op::Call {
            return self.method_of_proxy(f, &a, r);
        }
        for (i, &x) in a.iter().enumerate() {
            let how = self.looks_at(&op, i);
            let Some((some, rest)) = self.proxies(self.ty(f, x)).filter(|_| how != Look::Not) else { continue };
            if a.iter().any(|&y| self.ty(f, y).is_none()) {
                return Some(Ty::none());
            }
            let out = if how == Look::Asks { self.asks(&op, &a, f, &some, r) } else { Ty::none() };
            let rest = if how == Look::Through { self.bare(&some.join(&rest), r) } else { rest };
            return Some(out.join(&self.eval_as(f, v, x, rest)));
        }
        None
    }
    /// The usual rule, where one of the operands has this type instead.
    fn eval_as(&mut self, f: FnId, v: V, x: V, t: Ty) -> Ty {
        self.instead.push(((f, x), t));
        let out = self.eval(f, v);
        self.instead.pop();
        out
    }
    /// A method that is read from what it's called on: the proxies are asked for it once, in the rule for the read.
    fn method_of_proxy(&mut self, f: FnId, a: &[V], r: Reader) -> Option<Ty> {
        let g = &self.p.fns[f as usize];
        let Op::GetProp(name) = *g.op(a[0]) else { return None };
        if g.args(a[0])[0] != a[1] || self.is_private(name) {
            return None;
        }
        let (some, rest) = self.proxies(self.ty(f, a[1]))?;
        let args: Vec<Ty> = a[2..].iter().map(|&x| self.ty(f, x).clone()).collect();
        if args.iter().any(|t| t.is_none()) {
            return Some(Ty::none());
        }
        let m = self.ask_name(Trap::Get, &some, Some(name), &Ty::none(), None, r);
        let out = self.call_value(&m, &some, &args, r);
        if rest.drop(NULLISH).is_none() {
            return Some(out);
        }
        Some(out.join(&self.eval_as(f, r.1, a[1], rest)))
    }
    fn asks(&mut self, op: &Op, a: &[V], f: FnId, some: &Ty, r: Reader) -> Ty {
        let arg = |x: &Self, i: usize| x.ty(f, a[i]).clone();
        let (what, name, x) = match *op {
            Op::GetProp(n) => (Trap::Get, Ok(n), None),
            Op::SetProp(n) => (Trap::Set, Ok(n), Some(arg(self, 1))),
            Op::DelProp(n) => (Trap::Delete, Ok(n), None),
            Op::GetElem => (Trap::Get, Err(arg(self, 1)), None),
            Op::SetElem => (Trap::Set, Err(arg(self, 1)), Some(arg(self, 2))),
            Op::DelElem => (Trap::Delete, Err(arg(self, 1)), None),
            _ => (Trap::Has, Err(arg(self, 0)), None),
        };
        let k = match name {
            Ok(n) => return self.ask_name(what, some, Some(n), &Ty::none(), x, r),
            Err(k) => self.key(&k, r),
        };
        match self.each_name(&k) {
            Some(names) => names.into_iter().fold(Ty::none(), |t, n| {
                let out = self.ask_name(what, some, Some(n), &Ty::none(), x.clone(), r);
                // Compiled code looks for those that have a copy.
                let all = self.asked_for.entry((r.0, r.1)).or_default();
                if let Err(at) = all.binary_search(&Some(n)) {
                    all.insert(at, Some(n));
                }
                t.join(&out)
            }),
            None => {
                let all = self.asked_for.entry((r.0, r.1)).or_default();
                if all.first() != Some(&None) {
                    all.insert(0, None);
                }
                let k = self.named(&k);
                self.ask_name(what, some, None, &k, x, r)
            }
        }
    }
    /// The names that a key can be, if there's a copy for each.
    fn each_name(&self, k: &Ty) -> Option<Vec<Atom>> {
        let few = k.few_names() && !k.may(!(STR | SYM));
        few.then(|| [k.strs.list(), k.syms.list()].concat())
    }
    /// The type of a key as the name that the handler hears.
    fn named(&mut self, k: &Ty) -> Ty {
        let mut t = k.keep(STR | SYM);
        if k.may(OBJ | BIG) {
            t = t.join(&Ty::string());
        }
        if k.may(NUM) {
            t = t.join(&if k.num.int && !k.num.nan { Ty::numeral() } else { Ty::string() });
        }
        for (kind, text) in [(UNDEF, "undefined"), (NULL, "null"), (TRUE, "true"), (FALSE, "false")] {
            if k.may(kind) {
                t = t.join(&Ty::str(self.atom(text)));
            }
        }
        t
    }
    /// Which names an instruction asks for, None first if it can be any other. The last word is what `asker` says.
    pub fn names_asked(&self, f: FnId, v: V) -> &[Option<Atom>] {
        self.asked_for.get(&(f, v)).map_or(&[], |x| x)
    }
    /// Calls the library's function with proxies, one name or one of many, and the value that a store gives.
    fn ask_name(&mut self, what: Trap, some: &Ty, name: Option<Atom>, many: &Ty, x: Option<Ty>, r: Reader) -> Ty {
        let g = self.new_asker(what, name, r);
        let name = name.map_or(many.clone(), |n| if self.is_symbol(n) { Ty::sym(n) } else { Ty::str(n) });
        let args: Vec<Ty> = [some.clone(), name].into_iter().chain(x).collect();
        let out = self.call_fn(g, &Ty::kinds(UNDEF), &args, r);
        if what == Trap::Set { Ty::none() } else { out }
    }
    /// The function that asks for this name.
    pub fn asker(&self, what: Trap, name: Option<Atom>) -> Option<FnId> {
        self.askers.get(&(what, name)).or_else(|| self.askers.get(&(what, None))).copied()
    }
    fn new_asker(&mut self, what: Trap, name: Option<Atom>, r: Reader) -> FnId {
        if let Some(&g) = self.askers.get(&(what, name)) {
            return g;
        }
        let full = self.askers.keys().filter(|k| k.0 == what).count() >= NAMES;
        let name = name.filter(|_| !full);
        if let Some(&g) = self.askers.get(&(what, name)) {
            return g;
        }
        let pos = self.p.fns[r.0 as usize].insts[r.1 as usize].pos;
        let g = self.copy(self.p.library[what.library()], Some(pos));
        self.askers.insert((what, name), g);
        self.asks.insert(g, name);
        g
    }
    /// Is this the library's function that asks a proxy's handler?
    pub(super) fn is_asker(&self, f: FnId) -> bool {
        self.asks.contains_key(&f)
    }
    /// The copy of a handler's function for the name that this function of the library asks for.
    pub fn trap(&self, asker: FnId, g: FnId) -> FnId {
        self.traps[&(g, self.asks[&asker])]
    }
    /// `%trap(f, h, t, name, …)` in the library: calls the function `f` of the handler `h`.
    pub(super) fn call_trap(&mut self, f: &Ty, h: &Ty, args: &[Ty], r: Reader) -> Ty {
        let (name, mut out) = (self.asks[&r.0], Ty::none());
        for &o in f.objs.list() {
            out = out.join(&match self.obj(o).kind {
                OKind::Function(g) if self.can_copy(g) => {
                    let copy = match self.traps.get(&(g, name)) {
                        Some(&c) => c,
                        // If it can be so many, most of them are no traps.
                        None if self.traps.keys().filter(|k| k.1 == name).count() >= TRAPS => {
                            self.traps.insert((g, name), g);
                            g
                        }
                        None => {
                            let c = self.copy(g, None);
                            self.p.fns[c as usize].once = false;
                            self.traps.insert((g, name), c);
                            self.origins.insert(c, g);
                            c
                        }
                    };
                    self.call_fn(copy, h, args, r)
                }
                _ => self.unsupported(r.0, r.1, "this kind of function in the handler of a `Proxy`"),
            });
        }
        out
    }
    fn can_copy(&self, g: FnId) -> bool {
        let g = &self.p.fns[g as usize];
        g.sort == ibex4_abi::FN_PLAIN && g.halves.is_none() && g.insts.iter().all(|i| match i.op {
            Op::Class(_) => false,
            Op::Closure(h) => self.can_copy(h),
            _ => true,
        })
    }
    /// Whose variables a function uses: those of the one that it's a copy of.
    pub fn origin(&self, f: FnId) -> FnId {
        self.origins.get(&f).copied().unwrap_or(f)
    }
    /// `new Proxy`.
    pub(super) fn new_proxy(&mut self, args: &[Ty], r: Reader) -> Ty {
        if !self.p.proxies {
            // The front end has to know that reading any property can run code. Nothing else matters until then.
            self.lacks_proxies = true;
            self.work.clear();
            self.later.clear();
            return Ty::none();
        }
        let get = |i: usize| args.get(i).map_or(Ty::none(), |t| t.keep(OBJ));
        let (to, how, o) = (get(0), get(1), self.at(r.0, r.1, 0, OKind::Proxy));
        let plain = |a: &Self, x: Obj| matches!(a.obj(x).kind, OKind::Literal | OKind::Instance(_)) && !a.obj(x).error;
        let to = self.only_objs(&to, |a, x| !a.is_proxy(x));
        for &x in to.objs.list() {
            if !plain(self, x) {
                let outer = std::mem::replace(&mut self.asked, (OBJ, x));
                self.doubt(r, "a `Proxy` for this kind of object".into());
                self.asked = outer;
            }
        }
        for &h in how.objs.list() {
            let all = OTHERS.iter().filter_map(|n| self.p.atoms.find(n)).collect::<Vec<_>>();
            let odd = all.into_iter().find(|&n| !self.given(h, n, r).drop(NULLISH).is_none());
            if let Some(n) = odd {
                let what = format!("a `Proxy` whose handler has `{}`", self.p.atoms.get(n));
                self.unsupported(r.0, r.1, &what);
            }
        }
        self.elem_write(o, &to);
        self.key_write(o, &how);
        Ty::obj(o)
    }
    /// The language compares what a handler says with properties that can't change, which nothing here does.
    pub(super) fn check_targets(&mut self) {
        let all: Vec<((FnId, V), Ty)> = self.objs.iter().filter(|x| x.kind == OKind::Proxy).map(|x| (x.site, x.elem.ty.clone())).collect();
        for ((f, v), t) in all {
            let fixed = |x: &AObj| x.frozen || x.props.values().any(|p| p.guarded);
            if t.objs.list().iter().any(|&x| fixed(self.obj(x))) {
                let outer = self.calling.replace(Bi::find("Proxy").unwrap());
                self.unsupported(f, v, "a `Proxy` for an object with properties that may not change");
                self.calling = outer;
            }
        }
    }
}
