//! What built-in functions return, and which of the program's functions they call.

use super::*;

/// Does every object have this, whether or not it works yet?
pub fn inherited(name: &str) -> bool {
    ibex4_abi::has_method("Object", |n| n == name)
}

/// Does a built-in function turn this argument into text or a number? That may call the program's own functions.
fn converts(name: &str, i: usize) -> bool {
    let (of, m) = name.split_once(['#', '.']).unwrap_or((name, ""));
    match of {
        "Array" => match m {
            "join" | "slice" | "splice" | "toSpliced" => i < 2,
            "at" | "flat" | "with" => i == 0,
            "fill" | "indexOf" | "lastIndexOf" | "includes" => i > 0,
            _ => false,
        },
        "Object" => matches!(m, "hasOwnProperty" | "propertyIsEnumerable") || i == 1 && matches!(m, "hasOwn" | "defineProperty"),
        "JSON" => m == "parse",
        "setTimeout" | "setInterval" => i == 1,
        "Map" | "Set" | "WeakMap" | "WeakSet" | "Promise" | "Function" | "Iterator" | "Boolean" | "console" | "structuredClone" | "queueMicrotask" => false,
        "ArrayBuffer" => m != "isView",
        _ => !name.starts_with('%'),
    }
}

/// The function in the library, without its `$`, that does what a method of typed arrays does.
fn in_typed(name: &str) -> String {
    let (_, m) = name.split_once('#').unwrap();
    format!("typed{}{}", m[..1].to_uppercase(), &m[1..])
}

impl Infer {
    /// What the runtime gets by iterating over something from start to end.
    pub(super) fn iterated(&mut self, t: &Ty, r: Reader) -> Ty {
        self.enter_from_runtime(t, 0);
        self.advance(t, &Ty::kinds(UNDEF), 0, r);
        self.items(t, r)
    }
    /// The keys and values that the runtime takes from what an iteration gives. If one has none, it ends the iteration.
    fn entries(&mut self, t: &Ty, r: Reader) -> (Ty, Ty) {
        let items = self.iterated(t, r);
        self.enter_from_runtime(t, 2);
        self.advance(t, &Ty::kinds(UNDEF), 2, r);
        self.pairs(&items, r)
    }
    pub(super) fn enter_from_runtime(&mut self, t: &Ty, mode: u8) {
        for &o in t.objs.list() {
            if let OKind::Generator(g) = self.obj(o).kind {
                self.fns[g as usize + (mode != 0) as usize].escapes = true;
            }
        }
    }
    /// What each step of an iteration gives.
    pub(super) fn items(&mut self, t: &Ty, r: Reader) -> Ty {
        let mut out = if t.may(STR) { Ty::string() } else { Ty::none() };
        for &o in t.objs.list() {
            out = out.join(&match self.obj(o).kind {
                OKind::Map => self.pair(o, r),
                OKind::Set => self.key_read(o, r),
                OKind::Generator(g) => self.take(o, self.p.fns[g as usize].halves.as_ref().unwrap().value(), r),
                _ => self.elems(o, r),
            });
        }
        out
    }
    /// What a generator keeps under a name.
    pub(super) fn take(&mut self, o: Obj, name: Atom, r: Reader) -> Ty {
        let c = &mut self.objs[o as usize].props.entry(name).or_default().cell;
        Self::note(c, r);
        c.ty.clone()
    }
    /// Moves an iteration on, and tells whether that was its end. `mode` is 1 to throw what is sent, and 2 to return it.
    pub(super) fn advance(&mut self, t: &Ty, sent: &Ty, mode: u8, r: Reader) -> Ty {
        if self.generator(t).is_none() {
            self.enter_from_runtime(t, mode);
        }
        let mut out = if t.only(OBJ) && !t.objs.any() { Ty::none() } else { Ty::kinds(BOOL) };
        for &o in t.objs.list() {
            out = out.join(&if let OKind::Generator(g) = self.obj(o).kind {
                self.call_fn(g + (mode != 0) as FnId, &Ty::kinds(UNDEF), &[Ty::obj(o), sent.clone(), Ty::num(Num::constant(mode as f64))], r)
            } else {
                Ty::kinds(BOOL)
            });
        }
        out
    }
    /// Ends an iteration before it is over.
    pub(super) fn finish(&mut self, t: &Ty, r: Reader) {
        for &o in t.objs.list() {
            let OKind::Generator(g) = self.obj(o).kind else { continue };
            let h = self.p.fns[g as usize].halves.clone().unwrap();
            if h.careful || self.generator(t).is_none() {
                self.advance(t, &Ty::kinds(UNDEF), 2, r);
            } else {
                self.put(o, h.state(), &Ty::num(Num::constant(h.done as f64)));
            }
        }
    }
    // ----- promises -----
    /// Whatever a `catch` can get.
    pub(super) fn caught(&mut self, r: Reader) -> Ty {
        Self::note(&mut self.thrown, r);
        let e = self.error_object(r);
        self.thrown.ty.join(&Ty::obj(e))
    }
    /// What waiting for a value gives.
    pub(super) fn settled(&mut self, t: &Ty, r: Reader) -> Ty {
        let mut out = if t.objs.any() { t.clone() } else { t.drop(OBJ) };
        for &o in t.objs.list() {
            if self.obj(o).kind == OKind::Promise {
                out = out.join(&self.elem_read(o, r));
                continue;
            }
            if self.thenables(&Ty::obj(o), r).is_empty() {
                out = out.join(&Ty::obj(o));
            } else if !self.p.thens {
                return self.unsupported(r.0, r.1, "waiting for an object with a method called `then`");
            }
            // Otherwise the front end has asked first, and there is a promise in its place. The runtime stops if not.
        }
        out
    }
    /// Which of these objects stand for a promise of their own, because they have a method called `then`? Getting it can
    /// run code of the program too. The runtime looks at those that are written under names it only gets while running.
    fn thenables(&mut self, t: &Ty, r: Reader) -> Vec<Obj> {
        let Some(then) = self.p.atoms.find("then") else { return vec![] };
        let all = t.objs.list().iter().filter(|&&o| self.obj(o).kind != OKind::Promise && !self.obj(o).dict).copied().collect::<Vec<_>>();
        let gets = |a: &Self, o: Obj| a.is_proxy(o) || a.chain(o).iter().any(|&x| a.obj(x).props.get(&then).is_some_and(|p| p.get.is_some()));
        all.into_iter().filter(|&o| gets(self, o) || self.obj_prop(o, then, o, r).objs.list().iter().any(|&f| self.callable(f))).collect()
    }
    /// Does this call need the library's function for such objects, now or because of what was known before?
    fn adopts(&mut self, name: &str, t: &Ty, r: Reader) -> bool {
        self.library_at(r.0, r.1, name).is_some() || !self.thenables(t, r).is_empty()
    }
    /// Resolves a promise.
    pub(super) fn resolve(&mut self, p: &Ty, x: &Ty, r: Reader) {
        if self.adopts("$fulfill", x, r) {
            let g = self.library(r, "$fulfill");
            self.call_fn(g, &Ty::kinds(UNDEF), &[p.clone(), x.clone()], r);
        } else {
            self.fulfill(p, x, r);
        }
    }
    /// A promise for something.
    fn adopted(&mut self, x: &Ty, r: Reader) -> Ty {
        let g = self.library(r, "$adopt");
        let out = self.call_fn(g, &Ty::kinds(UNDEF), std::slice::from_ref(x), r);
        self.only_objs(&out, |a, o| a.obj(o).kind == OKind::Promise).keep(OBJ)
    }
    fn fulfill(&mut self, p: &Ty, x: &Ty, r: Reader) {
        let t = self.settled(x, r);
        for &o in p.objs.list() {
            if self.obj(o).kind == OKind::Promise {
                self.elem_write(o, &t);
            }
        }
    }
    /// `then` and `catch`. Gives nothing if one of the functions may return an object with a `then` of its own.
    fn then(&mut self, this: &Ty, done: &Ty, failed: &Ty, r: Reader) -> Option<Ty> {
        if self.library_at(r.0, r.1, "$then").or(self.library_at(r.0, r.1, "$catch")).is_some() {
            return None;
        }
        let undef = Ty::kinds(UNDEF);
        let p = self.at(r.0, r.1, 0, OKind::Promise);
        let value = this.objs.list().iter().fold(Ty::none(), |t, &o| t.join(&self.elem_read(o, r)));
        if !value.is_none() {
            let given = self.call_from_runtime(done, &undef, std::slice::from_ref(&value), r);
            if !self.thenables(&given, r).is_empty() {
                return None;
            }
            self.fulfill(&Ty::obj(p), &given, r);
            // Without a function for it, the answer is passed on.
            if !done.only(OBJ) || !done.objs.list().iter().all(|&f| self.callable(f)) {
                self.elem_write(p, &value);
            }
        }
        let e = self.caught(r);
        let given = self.call_from_runtime(failed, &undef, &[e], r);
        if !self.thenables(&given, r).is_empty() {
            return None;
        }
        self.fulfill(&Ty::obj(p), &given, r);
        Some(Ty::obj(p))
    }
    /// Can the program's own code run when an object is made into text or a number, though the front end saw no sign of it?
    pub fn converts(&self) -> bool {
        let runs = |t: &Ty| t.objs.any() || t.objs.list().iter().any(|&f| matches!(self.obj(f).kind, OKind::Function(g) if { let g = &self.p.fns[g as usize]; !g.ours && !self.p.given.contains(&g.pos) }));
        let [methods, said] = [["valueOf", "toString"], ["name", "message"]].map(|all| all.map(|n| self.p.atoms.find(n)));
        !self.p.coercions && self.objs.iter().enumerate().any(|(o, x)| {
            let one = |n: Atom| x.props.get(&n).filter(|p| p.exists);
            let own = methods.into_iter().flatten().filter_map(one).any(|p| p.get.is_some() || runs(&p.cell.ty));
            // The text of an error is made from these.
            let has = |p: Obj, n: Atom| self.obj(p).props.get(&n).is_some_and(|p| p.exists && p.get.is_some());
            own || x.dict && runs(&x.elem.ty) || x.error && said.into_iter().flatten().any(|n| self.chain(o as Obj).iter().any(|&p| has(p, n)))
        })
    }
    /// `[key, value]` arrays for a map or an object's entries.
    fn pair(&mut self, o: Obj, r: Reader) -> Ty {
        let k = self.key_read(o, r);
        let v = if self.obj(o).kind == OKind::Set { k.clone() } else { self.elem_read(o, r) };
        let p = self.at(r.0, r.1, 9, OKind::Array);
        self.array_of(p, &[k, v]);
        Ty::obj(p)
    }
    /// The keys and values in arrays that each hold one of both.
    fn pairs(&mut self, items: &Ty, r: Reader) -> (Ty, Ty) {
        let mut out = (Ty::none(), Ty::none());
        for &p in items.objs.list() {
            let e = self.elems(p, r);
            let t = match self.objs[p as usize].tuple.as_deref_mut() {
                Some([k, v]) => {
                    Self::note(k, r);
                    Self::note(v, r);
                    (k.ty.clone(), v.ty.clone())
                }
                _ => (e.clone(), e),
            };
            out = (out.0.join(&t.0), out.1.join(&t.1));
        }
        out
    }
    /// `JSON.stringify` calls the `toJSON` method of any object that has one.
    fn run_to_json(&mut self, r: Reader) -> bool {
        let (name, texts) = (self.p.atoms.find("toJSON"), self.p.classes.iter().any(|c| c.native == ibex4_abi::NATIVE_TEXT));
        if (name.is_some() || texts) && !self.json.contains(&r) {
            self.json.push(r);
        }
        // An object around a text is written as its text.
        for o in 0..if texts { self.objs.len() as Obj } else { 0 } {
            if self.is_text(o) {
                self.coerce(&Ty::obj(o), r);
            }
        }
        let Some(name) = name else { return false };
        let mut any = false;
        for o in 0..self.objs.len() as Obj {
            // A prototype is one of them once the program holds it.
            let held = |c: u32| self.valued.contains(&c);
            if !matches!(self.obj(o).kind, OKind::Literal | OKind::Instance(_)) && !matches!(self.obj(o).kind, OKind::Proto(c) if held(c)) {
                continue;
            }
            let mut has = false;
            for x in self.climb_all(o, r) {
                let p = self.objs[x as usize].props.entry(name).or_default();
                Self::note(&mut p.cell, r);
                has |= p.exists;
            }
            if has {
                let f = self.obj_prop(o, name, o, r);
                self.call_from_runtime(&f, &Ty::obj(o), &[Ty::string()], r);
                any = true;
            }
        }
        any
    }
    /// An iterator over a collection: values, keys or pairs.
    pub(super) fn iterator(&mut self, o: Obj, what: u8, r: Reader) -> Ty {
        let t = match (self.obj(o).kind, what) {
            (OKind::Array | OKind::Typed(_), 0) => self.elems(o, r),
            (OKind::Array | OKind::Typed(_), 1) => Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64)),
            (OKind::Array | OKind::Typed(_), _) => {
                let e = self.elems(o, r);
                let p = self.at(r.0, r.1, 9, OKind::Array);
                self.array_of(p, &[Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64)), e]);
                Ty::obj(p)
            }
            (OKind::Set, 0) | (_, 1) => self.key_read(o, r),
            (_, 0) => self.elem_read(o, r),
            _ => self.pair(o, r),
        };
        let it = self.at(r.0, r.1, 8, OKind::Iter);
        if !self.obj(it).over.contains(&(o, what)) {
            self.objs[it as usize].over.push((o, what));
        }
        self.elem_write(it, &t);
        Ty::obj(it)
    }
    /// The object for errors that the runtime raises, and for `new Error`.
    pub fn error_object(&mut self, r: Reader) -> Obj {
        let new = self.find_single(OKind::Error).is_none();
        let e = self.single(OKind::Error);
        if new {
            self.objs[e as usize].error = true;
            (0..ibex4_abi::ERRORS.len()).for_each(|k| self.init_error(e, k, &[Ty::string()], r));
        }
        e
    }
    /// What the constructor of a built-in class of errors gives an object.
    pub(super) fn init_error(&mut self, o: Obj, kind: usize, args: &[Ty], r: Reader) {
        let [message, name, stack] = eval::ERROR_PROPS.map(|n| self.atom(n));
        let m = args.first().cloned().unwrap_or(Ty::kinds(UNDEF));
        self.objs[o as usize].bare |= m.may(UNDEF);
        // Whatever its class has under these names counts instead.
        for p in self.climb_all(o, r).split_off(1) {
            for n in [message, name] {
                Self::note(&mut self.objs[p as usize].props.entry(n).or_default().cell, r);
            }
        }
        let has = |l: &mut Self, name: Atom, t: &Ty, hidden: bool, lent: bool| {
            if l.obj(o).error {
                l.born(o, name);
            }
            l.hold(o, name, t);
            l.mark(o, name, hidden, lent);
        };
        has(self, stack, &Ty::string(), true, false);
        if !m.only(UNDEF) {
            has(self, message, &Ty::string(), true, false);
        }
        // Without a message of its own, unless the constructor always assigns one.
        let p = self.obj(o).props.get(&message);
        if self.obj(o).bare && p.is_none_or(|p| p.hidden || !p.assigned) {
            if self.replaces(o, message) {
                self.lose(o, message);
            } else {
                let none = Ty::str(self.atom(""));
                has(self, message, &none, false, true);
            }
        }
        if !self.obj(o).props.get(&name).is_some_and(|p| p.assigned) {
            if self.replaces(o, name) {
                self.lose(o, name);
            } else {
                let class = Ty::str(self.atom(ibex4_abi::ERRORS[kind]));
                has(self, name, &class, false, true);
            }
        }
    }
    /// Notes what caused an error, if its second argument says so.
    pub(super) fn cause(&mut self, e: &Ty, args: &[Ty], r: Reader) {
        // The function runs in all cases if it does in one.
        if let Some(o) = args.get(1).filter(|o| o.may(OBJ) || self.library_at(r.0, r.1, "$cause").is_some()) {
            let g = self.library(r, "$cause");
            self.call_fn(g, &Ty::kinds(UNDEF), &[e.clone(), o.clone()], r);
        }
    }
    /// A new array, made by the call itself. It has holes where one of these has them.
    fn made_from(&mut self, r: Reader, t: &Ty, from: &[Obj]) -> Ty {
        let out = self.made(r, t);
        for &o in from {
            let (holes, gaps) = (self.obj(o).holes, self.obj(o).gaps);
            for &m in out.objs.list() {
                if holes {
                    self.punch(m);
                }
                if gaps {
                    self.gap(m);
                }
            }
        }
        out
    }
    /// A new array, made by the call itself.
    pub(super) fn made(&mut self, r: Reader, t: &Ty) -> Ty {
        let o = self.at(r.0, r.1, 0, OKind::Array);
        self.resize(o);
        self.elem_write(o, t);
        Ty::obj(o)
    }
    pub(super) fn new_builtin(&mut self, b: Bi, args: &[Ty], r: Reader) -> Ty {
        if b.name() == "Proxy" {
            return self.new_proxy(args, r);
        }
        let args: &[Ty] = &if b.name() == "Promise" { args.to_vec() } else { args.iter().map(|t| self.proxies(t).map_or(t.clone(), |x| x.1)).collect() };
        let first = args.first().cloned();
        args.iter().enumerate().filter(|x| converts(b.name(), x.0)).for_each(|x| self.coerce(x.1, r));
        match b.name() {
            "Map" | "Set" | "WeakMap" | "WeakSet" => {
                let kind = match b.name() {
                    "Map" => OKind::Map,
                    "Set" => OKind::Set,
                    "WeakMap" => OKind::WeakMap,
                    _ => OKind::WeakSet,
                };
                let o = self.at(r.0, r.1, 0, kind);
                if let Some(t) = first.filter(|t| !t.only(NULLISH)) {
                    if b.name().ends_with("Set") {
                        let items = self.iterated(&t, r);
                        self.key_write(o, &items);
                    } else {
                        let (k, v) = self.entries(&t, r);
                        self.key_write(o, &k);
                        self.elem_write(o, &v);
                    }
                }
                Ty::obj(o)
            }
            _ if error_kind(b).is_some() => {
                let o = self.error_object(r);
                self.init_error(o, error_kind(b).unwrap() as usize, args, r);
                self.cause(&Ty::obj(o), args, r);
                Ty::obj(o)
            }
            "RegExp" => self.new_regex(args, r),
            "Promise" => {
                let g = self.library(r, "$promise");
                self.call_fn(g, &Ty::kinds(UNDEF), args, r)
            }
            "Function" => self.unsupported(r.0, r.1, "making a function from text"),
            "Object" => {
                let old = first.map_or(Ty::none(), |t| Ty { objs: t.objs.clone(), ..t.keep(OBJ) });
                // The runtime makes it, with nothing in it.
                let o = self.at(r.0, r.1, 0, OKind::Literal);
                self.objs[o as usize].cloned = true;
                old.join(&Ty::obj(o))
            }
            "Array" => {
                let o = self.at(r.0, r.1, 0, OKind::Array);
                match args {
                    [n] if n.may(NUM) => {
                        self.resize(o);
                        self.punch(o);
                        // Anything else is an element.
                        self.elem_write(o, &n.drop(NUM));
                    }
                    _ => self.array_of(o, args),
                }
                Ty::obj(o)
            }
            n => match ibex4_abi::TYPED_NAMES.iter().position(|t| *t == n) {
                Some(k) => {
                    let o = self.at(r.0, r.1, 0, OKind::Typed(k as u8));
                    let any = Num::ints(0.0, ibex4_abi::MAX_LEN as f64);
                    let mut len = Num::NONE;
                    match &first {
                        None => len = Num::constant(0.0),
                        Some(t) => {
                            if t.may(NUM) {
                                len = len.join(&if t.num.int && t.num.lo >= 0.0 { t.num.meet(0.0, ibex4_abi::MAX_LEN as f64) } else { any });
                            }
                            if t.may(!NUM) {
                                len = any;
                                for &b in t.objs.list().iter().filter(|&&b| self.obj(b).kind == OKind::Buffer).collect::<Vec<_>>() {
                                    self.look_at(o, b);
                                }
                                let list = |k: OKind| matches!(k, OKind::Buffer | OKind::Array | OKind::Typed(_) | OKind::Map | OKind::Set | OKind::Iter | OKind::Generator(_));
                                for &p in t.objs.list().iter().filter(|&&p| !list(self.obj(p).kind)).collect::<Vec<_>>() {
                                    self.asked = (OBJ, p);
                                    self.doubt(r, format!("`new {n}` with a plain object"));
                                }
                                let items = self.iterated(&Ty { objs: t.objs.filter(|b| self.obj(b).kind != OKind::Buffer), ..t.keep(OBJ) }, r);
                                self.coerce(&items, r);
                            }
                        }
                    }
                    if first.is_none_or(|t| t.objs.any() || t.may(!OBJ) || t.objs.list().iter().any(|&b| self.obj(b).kind != OKind::Buffer)) {
                        self.owns(o);
                    }
                    self.len_write(o, len);
                    Ty::obj(o)
                }
                None if n == "ArrayBuffer" => Ty::obj(self.at(r.0, r.1, 0, OKind::Buffer)),
                None => {
                    let what = format!("`new {n}`");
                    self.unsupported(r.0, r.1, &what)
                }
            },
        }
    }

    pub(super) fn call_builtin(&mut self, b: Bi, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        if self.p.proxies && [this].into_iter().chain(args).any(|t| self.proxies(t).is_some()) {
            let by = this.objs.list().iter().find_map(|&o| if let OKind::Builtin(b) = self.obj(o).kind { Some(b) } else { None });
            let all: Vec<Ty> = [this].into_iter().chain(args).enumerate().map(|(i, t)| match proxies::takes(b, by, i) {
                proxies::Look::Through => self.bare(t, r),
                _ if b.name().starts_with("console.") => self.bare(t, r),
                proxies::Look::Not => t.clone(),
                _ => self.proxies(t).map_or(t.clone(), |x| x.1),
            }).collect();
            return self.call_known(b, &all[0], &all[1..], r);
        }
        self.call_known(b, this, args, r)
    }
    fn call_known(&mut self, b: Bi, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        let undef = Ty::kinds(UNDEF);
        let a = |i: usize| args.get(i).cloned().unwrap_or(Ty::kinds(UNDEF));
        let index = || Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64));
        let found = || Ty::num(Num::ints(-1.0, ibex4_abi::MAX_LEN as f64));
        let name = b.name();
        // An array's text is made from its elements'.
        if name.starts_with("String#") || matches!(name, "Array#join" | "Array#toString" | "Error#toString") {
            self.coerce(this, r);
        }
        args.iter().enumerate().filter(|x| converts(name, x.0)).for_each(|x| self.coerce(x.1, r));
        let n0 = eval::num_of(&a(0));
        // Methods of arrays, each on every array it can be called on.
        if let Some(m) = name.strip_prefix("Array#") {
            let objs: Vec<Obj> = this.objs.list().iter().copied().filter(|&o| matches!(self.obj(o).kind, OKind::Array | OKind::Typed(_))).collect();
            let mut e = Ty::none();
            for &o in &objs {
                e = e.join(&self.elems(o, r));
            }
            let typed = objs.iter().any(|&o| matches!(self.obj(o).kind, OKind::Typed(_)));
            if typed && Bi::method("Typed", m) != Some(b) {
                let what = format!("`{m}` on a typed array");
                return self.unsupported(r.0, r.1, &what);
            }
            // A callback only hears of positions that the array has.
            let last = objs.iter().map(|&o| self.len_read(o, r).num.hi).fold(1.0, f64::max) - 1.0;
            let (each, own) = ([e.clone(), Ty::num(Num::ints(0.0, last.min(ibex4_abi::MAX_LEN as f64))), this.keep(OBJ)], a(1));
            return match m {
                "push" | "unshift" => {
                    for &o in &objs {
                        self.resize(o);
                        args.iter().for_each(|t| self.elem_write(o, t));
                    }
                    index()
                }
                "pop" | "shift" => {
                    objs.iter().for_each(|&o| self.shrink(o));
                    e.join(&undef)
                }
                "splice" => {
                    for &o in &objs {
                        self.shrink(o);
                        args.iter().skip(2).for_each(|t| self.elem_write(o, t));
                    }
                    self.made_from(r, &e, &objs)
                }
                "slice" => self.made_from(r, &e, &objs),
                "with" => self.made(r, &e.join(&a(1))),
                "toSpliced" => {
                    let e = args.iter().skip(2).fold(e, |e, t| e.join(t));
                    self.made(r, &e)
                }
                "concat" => {
                    let mut all = objs.clone();
                    for t in args {
                        e = e.join(&t.drop(OBJ));
                        for &o in t.objs.list() {
                            let list = self.obj(o).kind == OKind::Array;
                            e = e.join(&if list { self.elems(o, r) } else { Ty::obj(o) });
                            all.extend(list.then_some(o));
                        }
                    }
                    self.made_from(r, &e, &all)
                }
                "reverse" | "fill" => {
                    for &o in &objs {
                        if m == "fill" && self.obj(o).kind == OKind::Array {
                            self.elem_write(o, &a(0));
                        }
                        self.resize(o);
                    }
                    this.keep(OBJ)
                }
                "sort" => {
                    objs.iter().for_each(|&o| self.resize(o));
                    if a(0).may(OBJ) {
                        // What that one sorts itself has none, even if calls that share a copy seem to mix it with others.
                        let inner = r.0 >= self.copies && self.p.fns[r.0 as usize].name == "$sortSome";
                        let some = !inner && (e.may(UNDEF) || self.library_at(r.0, r.1, "$sortSome").is_some());
                        let g = self.library(r, if some { "$sortSome" } else { "$sort" });
                        self.call_fn(g, &undef, &[this.keep(OBJ), a(0).keep(OBJ)], r);
                    }
                    // Without a function it goes by the text of each element.
                    if a(0).may(UNDEF) {
                        self.coerce(&e, r);
                    }
                    this.keep(OBJ)
                }
                "flat" | "flatMap" => {
                    let deep = m == "flat" && (!a(0).only(UNDEF) && a(0).num.single() != Some(1.0) || self.library_at(r.0, r.1, "$flatDeep").is_some());
                    self.in_library(if deep { "flatDeep" } else { m }, this, args, r)
                }
                "reduceRight" if args.len() < 2 => self.in_library("reduceRightOnly", this, args, r),
                "reduceRight" | "findLast" | "findLastIndex" | "toReversed" | "toSorted" => self.in_library(m, this, args, r),
                "copyWithin" => {
                    self.in_library(m, this, args, r);
                    this.keep(OBJ)
                }
                "join" | "toString" => Ty::string(),
                "indexOf" | "lastIndexOf" => found(),
                "includes" => Ty::kinds(BOOL),
                "at" => e.join(&undef),
                "map" if self.library_at(r.0, r.1, "$map").is_some() || objs.iter().any(|&o| self.obj(o).gaps) => {
                    let out = self.in_library(m, this, args, r);
                    out.objs.list().iter().for_each(|&o| self.gap(o));
                    out
                }
                "map" => {
                    let t = self.call_back(&a(0), &own, &each, r);
                    self.made(r, &t)
                }
                "filter" => {
                    self.call_back(&a(0), &own, &each, r);
                    self.made(r, &e)
                }
                "forEach" => {
                    self.call_back(&a(0), &own, &each, r);
                    undef
                }
                "some" | "every" => {
                    self.call_back(&a(0), &own, &each, r);
                    Ty::kinds(BOOL)
                }
                "find" | "findIndex" => {
                    // They go on to where the array ended at first, even if the callback has made it shorter.
                    let mut each = each;
                    if objs.iter().any(|&o| self.obj(o).shrinks) {
                        each[0] = each[0].join(&undef);
                    }
                    self.call_back(&a(0), &own, &each, r);
                    if m == "find" { e.join(&undef) } else { found() }
                }
                "reduce" => {
                    // The accumulator is whatever the callback has returned so far.
                    let o = self.at(r.0, r.1, 7, OKind::Cell);
                    let first = if args.len() > 1 { a(1) } else { e.clone() };
                    self.elem_write(o, &first);
                    let acc = self.elem_read(o, r);
                    let t = self.call_back(&a(0), &undef, &[acc, e, index(), this.keep(OBJ)], r);
                    self.elem_write(o, &t);
                    self.obj(o).elem.ty.clone()
                }
                "values" | "keys" | "entries" => {
                    let what = ["values", "keys", "entries"].iter().position(|x| *x == m).unwrap() as u8;
                    objs.iter().fold(Ty::none(), |t, &o| t.join(&self.iterator(o, what, r)))
                }
                _ => {
                    let what = format!("`{}`", name.replace('#', ".prototype."));
                    self.unsupported(r.0, r.1, &what)
                }
            };
        }
        if let Some(m) = name.strip_prefix("Iterator#") {
            let mode = ["next", "throw", "return"].iter().position(|x| *x == m).unwrap() as u8;
            let ours = |k: OKind| matches!(k, OKind::Generator(_)) || mode == 0 && k == OKind::Iter;
            // The others have only `next`, so no call of the rest gets this far with one.
            let this = &if mode == 0 { this.clone() } else { self.only_objs(this, |a, o| a.obj(o).kind != OKind::Iter) };
            if this.objs.list().is_empty() || !this.objs.list().iter().all(|&o| ours(self.obj(o).kind)) {
                return self.unsupported(r.0, r.1, &format!("`{m}` on this kind of iterator"));
            }
            // Here `this` is one of the things it can be. The call goes through the runtime unless there is no other.
            let g = &self.p.fns[r.0 as usize];
            if g.op(r.1) != &Op::Call || self.generator(self.ty(r.0, g.args(r.1)[1])).is_none() {
                self.enter_from_runtime(this, mode);
            }
            let o = self.at(r.0, r.1, 0, OKind::Literal);
            let sent = if args.is_empty() { undef.clone() } else { a(0) };
            let done = self.advance(this, &sent, mode, r);
            let mut t = if done.may(FALSE) { self.items(this, r) } else { Ty::none() };
            for &o in this.objs.list() {
                t = t.join(&match self.obj(o).kind {
                    OKind::Generator(g) => self.take(o, self.p.fns[g as usize].halves.as_ref().unwrap().result(), r),
                    _ => undef.clone(),
                });
            }
            for (n, t) in [("value", t), ("done", done)] {
                let n = self.atom(n);
                self.born(o, n);
                self.put(o, n, &t);
            }
            return Ty::obj(o);
        }
        if let Some((kind, m)) = [("Map#", OKind::Map), ("Set#", OKind::Set), ("WeakMap#", OKind::WeakMap), ("WeakSet#", OKind::WeakSet)].iter().find_map(|x| Some((x.1, name.strip_prefix(x.0)?))) {
            let map = matches!(kind, OKind::Map | OKind::WeakMap);
            let objs: Vec<Obj> = this.objs.list().iter().copied().filter(|&o| self.obj(o).kind == kind).collect();
            let mut out = Ty::none();
            for &o in &objs {
                out = out.join(&match m {
                    "get" => self.elem_read(o, r).join(&undef),
                    "set" | "add" => {
                        self.key_write(o, &a(0));
                        if map {
                            self.elem_write(o, &a(1));
                        }
                        Ty::obj(o)
                    }
                    "has" | "delete" => Ty::kinds(BOOL),
                    "clear" => undef.clone(),
                    "values" => self.iterator(o, 0, r),
                    "keys" => self.iterator(o, 1, r),
                    "entries" => self.iterator(o, 2, r),
                    _ => self.in_library(if map { "mapEach" } else { "setEach" }, &Ty::obj(o), args, r),
                });
            }
            return out;
        }
        match name {
            "Promise#then" => match self.then(this, &a(0), &a(1), r) {
                Some(t) => t,
                None => self.in_library("then", this, &[a(0), a(1)], r),
            },
            "Promise#catch" => match self.then(this, &undef, &a(0), r) {
                Some(t) => t,
                None => self.in_library("catch", this, &[a(0)], r),
            },
            "Promise#finally" => self.in_library("finally", this, args, r),
            "Promise.all" | "Promise.allSettled" | "Promise.race" | "Promise.withResolvers" => {
                let g = self.library(r, &name.replace("Promise.", "$"));
                self.call_fn(g, &undef, args, r)
            }
            "%adopt" if !self.adopts("$adopt", &a(0), r) => a(0),
            "%adopt" => self.adopted(&a(0), r),
            "Promise.resolve" if self.adopts("$adopt", &a(0), r) => self.adopted(&a(0), r),
            "Promise.resolve" => {
                let t = a(0);
                let ours = t.objs.filter(|o| self.obj(o).kind == OKind::Promise);
                let mut out = ours.list().iter().fold(Ty::none(), |t, &o| t.join(&Ty::obj(o)));
                if ours != t.objs || !t.only(OBJ) {
                    let p = Ty::obj(self.at(r.0, r.1, 0, OKind::Promise));
                    let rest = t.objs.list().iter().filter(|o| !ours.has(**o)).fold(t.drop(OBJ), |t, &o| t.join(&Ty::obj(o)));
                    self.fulfill(&p, &rest, r);
                    out = out.join(&p);
                }
                out
            }
            "Promise.reject" => {
                self.raise(&a(0));
                Ty::obj(self.at(r.0, r.1, 0, OKind::Promise))
            }
            "%pending" => Ty::obj(self.at(r.0, r.1, 0, OKind::Promise)),
            "%target" => a(0).objs.list().iter().filter(|&&o| self.is_proxy(o)).copied().collect::<Vec<_>>().into_iter().fold(Ty::none(), |t, o| t.join(&self.elem_read(o, r))),
            "%handler" => a(0).objs.list().iter().filter(|&&o| self.is_proxy(o)).copied().collect::<Vec<_>>().into_iter().fold(Ty::none(), |t, o| t.join(&self.key_read(o, r))),
            "%trap" => self.call_trap(&a(0), &a(1), &args[2..], r),
            "%fulfill" => {
                self.resolve(&a(0), &a(1), r);
                undef
            }
            "%lock" => Ty::kinds(BOOL),
            "%finish" => {
                // Those that had no `then` when somebody looked come as they are.
                let then = self.atom("then");
                let some = self.thenables(&a(1), r).into_iter().filter(|&o| {
                    let t = self.obj_prop(o, then, o, r);
                    !t.only(OBJ) || t.objs.any() || !t.objs.list().iter().all(|&f| self.callable(f))
                });
                let some = some.fold(Ty::none(), |t, o| t.join(&Ty::obj(o)));
                self.fulfill(&a(0), &a(1), r);
                a(0).objs.list().iter().filter(|&&p| self.obj(p).kind == OKind::Promise).copied().collect::<Vec<_>>().into_iter().for_each(|p| self.elem_write(p, &some));
                undef
            }
            "%reject" | "%fail" => {
                self.raise(&a(1));
                undef
            }
            "%settled" => self.settled(&a(0), r),
            "%fulfilled" => Ty::kinds(BOOL),
            "%filled" => {
                let (o, n) = (self.at(r.0, r.1, 0, OKind::Array), a(0));
                let most = ibex4_abi::MAX_LEN as f64;
                if n.may(NUM) {
                    self.len_write(o, if n.num.int && n.num.lo >= 0.0 { Num::ints(n.num.lo, n.num.hi.min(most)) } else { Num::ints(0.0, most) });
                }
                if n.may(!NUM) {
                    self.len_write(o, Num::constant(1.0));
                }
                self.elem_write(o, &a(1));
                Ty::obj(o)
            }
            "queueMicrotask" => {
                self.call_from_runtime(&a(0), &undef, &[], r);
                undef
            }
            "setTimeout" | "setInterval" => {
                self.call_from_runtime(&a(0), &undef, args.get(2..).unwrap_or(&[]), r);
                Ty::num(Num::ints(1.0, i32::MAX as f64))
            }
            "clearTimeout" | "clearInterval" => undef,
            "Math.floor" | "Math.ceil" | "Math.round" | "Math.trunc" => {
                if n0.lo > n0.hi {
                    return Ty::num(n0);
                }
                let f = |x: f64| match name {
                    "Math.floor" => x.floor(),
                    "Math.ceil" => x.ceil(),
                    "Math.trunc" => x.trunc(),
                    _ => if x.ceil() - 0.5 > x { x.ceil() - 1.0 } else { x.ceil() },
                };
                let nz = n0.nz || (n0.lo < 0.0 && n0.hi > -1.0) || (name != "Math.floor" && n0.lo < 0.0);
                Ty::num(Num { lo: f(n0.lo) + 0.0, hi: f(n0.hi) + 0.0, int: true, nan: n0.nan, nz })
            }
            "Math.abs" => {
                let top = n0.lo.abs().max(n0.hi.abs());
                let low = if n0.has(0.0) { 0.0 } else { n0.lo.abs().min(n0.hi.abs()) };
                Ty::num(if n0.lo > n0.hi { n0 } else { Num { lo: low, hi: top, nz: false, ..n0 } })
            }
            "Math.sqrt" => Ty::num(Num { lo: 0.0, hi: f64::INFINITY, int: false, nan: true, nz: n0.nz }),
            "Math.min" | "Math.max" if !args.is_empty() => {
                let min = name == "Math.min";
                let mut n = n0;
                for t in &args[1..] {
                    let m = eval::num_of(t);
                    let nan = n.nan || m.nan;
                    n = Num {
                        lo: if min { n.lo.min(m.lo) } else { n.lo.max(m.lo) },
                        hi: if min { n.hi.min(m.hi) } else { n.hi.max(m.hi) },
                        int: n.int && m.int,
                        nan,
                        nz: n.nz || m.nz,
                    };
                }
                Ty::num(n)
            }
            "Math.pow" if args.len() > 1 => Ty::num(pow(&n0, &eval::num_of(&args[1]))),
            "Math.imul" => Ty::num(Num::I32),
            "Math.clz32" => Ty::num(Num::ints(0.0, 32.0)),
            "Math.sign" => Ty::num(Num { nan: n0.nan, nz: n0.nz, ..Num::ints(-1.0, 1.0) }),
            "Math.random" => Ty::num(Num { lo: 0.0, hi: 1.0, int: false, nan: false, nz: false }),
            _ if name.starts_with("Math.") => Ty::number(),
            "performance.now" | "Date.now" => Ty::num(Num { lo: 0.0, hi: super::dates::LAST, int: name == "Date.now", nan: false, nz: false }),
            "console.count" | "console.countReset" => {
                self.coerce(&a(0), r);
                undef
            }
            "console.assert" => self.call_builtin(Bi::find("console.warn").unwrap(), this, args.get(1..).unwrap_or(&[]), r),
            "console.groupEnd" => undef,
            "console.log" | "console.info" | "console.debug" | "console.error" | "console.warn" | "console.dir" | "console.group" | "console.groupCollapsed" => {
                self.show_tags(r);
                // A first text with `%` in it says how to print the others.
                let fills = |t: &Ty| t.may(STR) && (t.strs.any() || t.strs.list().iter().any(|&n| self.p.atoms.get(n).contains('%')));
                if args.len() > 1 && fills(&args[0]) {
                    args[1..].iter().for_each(|t| self.coerce(t, r));
                    self.run_to_json(r);
                }
                undef
            }
            _ if name.starts_with("console.") => self.unsupported(r.0, r.1, &format!("`{name}`")),
            "JSON.stringify" if self.may_call(&a(1)) || self.library_at(r.0, r.1, "$stringify").is_some() => {
                let g = self.library(r, "$stringify");
                self.call_fn(g, &undef, &[a(0), a(1), a(2)], r)
            }
            "JSON.stringify" => {
                if self.run_to_json(r) {
                    return Ty::kinds(STR | UNDEF);
                }
                if a(0).may(UNDEF | SYM) || a(0).objs.list().iter().any(|&o| self.callable(o)) { Ty::kinds(STR | UNDEF) } else { Ty::string() }
            }
            "JSON.parse" if self.may_call(&a(1)) || self.library_at(r.0, r.1, "$parse").is_some() => {
                if a(1).objs.any() || a(1).objs.list().iter().any(|&o| self.callable(o) && self.sees_more(o, 2)) {
                    return self.unsupported(r.0, r.1, "`JSON.parse` with a function that uses `this` or a third argument");
                }
                let g = self.library(r, "$parse");
                self.call_fn(g, &undef, &[a(0), a(1)], r)
            }
            "JSON.parse" => {
                let (o, arr) = (self.at(r.0, r.1, 0, OKind::Json), self.at(r.0, r.1, 1, OKind::Array));
                let mut t = Ty::kinds(NULL | BOOL | NUM | STR);
                t.k |= OBJ;
                t.objs = Set::Of([o, arr].into());
                self.resize(arr);
                self.parsed(o, arr, &t);
                t
            }
            "Object.fromEntries" => {
                let o = self.at(r.0, r.1, 0, OKind::Literal);
                let (k, t) = self.entries(&a(0), r);
                let k = self.key(&k, r);
                self.make_dict(o, &t, &open_names(&k));
                if k.may(SYM) {
                    self.set_symbols(o, &k.syms, &t, true, r);
                }
                Ty::obj(o)
            }
            "structuredClone" => a(0),
            "Object.assign" => {
                for t in &args[1.min(args.len())..] {
                    // Names that are positions in a list become its elements.
                    let (to, items) = (a(0), self.at_positions(t, r));
                    if !items.is_none() {
                        self.set_under(&to, &Ty::num(Num::ints(0.0, u32::MAX as f64)), &items, false, None, r);
                    }
                    for &from in t.objs.list() {
                        for (n, x) in self.all_props(from, r) {
                            self.set_under(&to, &Ty::str(n), &x, false, None, r);
                        }
                        for (n, x) in self.symbols_of(from, r) {
                            self.set_under(&to, &Ty::sym(n), &x, false, None, r);
                        }
                        if self.obj(from).symbolic {
                            let x = self.elem_read(from, r);
                            self.set_under(&to, &Ty::kinds(SYM), &x, false, None, r);
                        }
                        if self.obj(from).dict || self.obj(from).kind == OKind::Json {
                            let x = self.elem_read(from, r);
                            let names = Ty { strs: self.obj(from).names.clone(), ..Ty::string() };
                            self.set_under(&to, &names, &x, false, None, r);
                        } else if self.obj(from).numbered {
                            let x = self.elem_read(from, r);
                            self.set_under(&to, &Ty::number(), &x, false, None, r);
                        }
                    }
                }
                a(0)
            }
            "Object.defineProperty" => {
                let k = self.key(&a(1), r);
                self.define(&a(0), &k, &a(2), r)
            }
            "Object.defineProperties" => self.define_all(&a(0), &a(1), r),
            "Error.captureStackTrace" => self.capture_stack(&a(0), r),
            "Object.freeze" => {
                a(0).objs.list().iter().for_each(|&o| self.objs[o as usize].frozen = true);
                a(0)
            }
            "Object.keys" => {
                let text = if a(0).may(STR) { Ty::numeral() } else { Ty::none() };
                let t = a(0).objs.list().iter().fold(text, |t, &o| t.join(&self.key_names(o, r)));
                self.made(r, &t)
            }
            "Object.getOwnPropertySymbols" => {
                let mut t = Ty::none();
                for &o in a(0).objs.list() {
                    t = self.symbols_of(o, r).into_iter().fold(t, |t, (n, _)| t.join(&Ty::sym(n)));
                    if self.obj(o).symbolic {
                        t = t.join(&Ty::kinds(SYM));
                    }
                }
                self.made(r, &t)
            }
            "Symbol" | "Symbol.for" => Ty::kinds(SYM),
            "Symbol.keyFor" => Ty::kinds(STR | UNDEF),
            "Symbol#valueOf" => this.keep(SYM),
            "Object.values" | "Object.entries" => {
                let mut t = Ty::none();
                let mut k = Ty::none();
                for &o in a(0).objs.list() {
                    k = k.join(&self.key_names(o, r));
                    for (_, x) in self.all_props(o, r) {
                        t = t.join(&x);
                    }
                    t = t.join(&self.elems(o, r));
                }
                if a(0).may(STR) {
                    (k, t) = (k.join(&Ty::numeral()), t.join(&Ty::string()));
                }
                if name == "Object.values" {
                    return self.made(r, &t);
                }
                let p = self.at(r.0, r.1, 9, OKind::Array);
                self.array_of(p, &[k, t]);
                self.made(r, &Ty::obj(p))
            }
            "Array.isArray" => {
                let t = a(0);
                let arrays = t.objs.list().iter().filter(|&&o| self.obj(o).kind == OKind::Array || self.is_array_prototype(o)).count();
                if arrays == 0 && !t.objs.any() && !t.is_none() {
                    Ty::boolean(false)
                } else if t.only(OBJ) && arrays == t.objs.list().len() {
                    Ty::boolean(true)
                } else {
                    Ty::kinds(BOOL)
                }
            }
            "Array" | "Object" => self.new_builtin(b, args, r),
            "Function" => self.unsupported(r.0, r.1, "making a function from text"),
            "Array.from" => {
                let g = self.library(r, "$from");
                self.call_fn(g, &undef, &[a(0), a(1), a(2)], r)
            }
            "%iterable" => {
                let g = self.library(r, "$iterable");
                let out = self.call_fn(g, &undef, args, r);
                // What has no way of its own is gone over as it is.
                let (x, name) = (a(0), self.p.iterator.unwrap());
                let own = x.objs.list().iter().any(|&o| self.is_ours(o) && !self.given(o, name, r).is_none());
                if own || x.objs.any() { out } else { x }
            }
            "%points" => {
                let g = self.library(r, "$points");
                self.call_fn(g, &undef, std::slice::from_ref(this), r)
            }
            "%itself" => self.only_objs(this, |a, o| matches!(a.obj(o).kind, OKind::Iter | OKind::Generator(_))).keep(OBJ),
            // The program's own way to go over an object, if it has one.
            "%iterator" => {
                let Some(name) = self.p.iterator else { return undef };
                let x = a(0);
                let mut t = if x.only(OBJ) { Ty::none() } else { Ty::kinds(UNDEF) };
                for &o in x.objs.list() {
                    t = t.join(&if self.is_ours(o) { self.obj_prop(o, name, o, r) } else { Ty::kinds(UNDEF) });
                }
                t
            }
            "%class" => {
                let classes: Vec<u32> = a(0).objs.list().iter().filter_map(|&o| if let OKind::Instance(c) = self.obj(o).kind { Some(c) } else { None }).collect();
                classes.into_iter().fold(Ty::none(), |t, c| t.join(&Ty::obj(self.single(OKind::Class(c)))))
            }
            // Its argument, if that is an object of the program.
            "%own" => {
                let x = a(0);
                let objs = x.objs.filter(|o| self.is_ours(o));
                let mut t = if objs == x.objs && x.only(OBJ) { Ty::none() } else { Ty::kinds(UNDEF) };
                if !objs.list().is_empty() {
                    t = t.join(&Ty { objs, ..Ty::kinds(OBJ) });
                }
                t
            }
            // Its argument, if that is something that can't be iterated.
            "%plain" => {
                let x = a(0);
                let (mut objs, mut listed) = (vec![], x.may(NULLISH | STR));
                for &o in x.objs.list() {
                    let t = match self.obj(o).kind {
                        OKind::Array | OKind::Map | OKind::Set | OKind::Typed(_) | OKind::Iter | OKind::Generator(_) => Ty::kinds(OBJ),
                        _ => self.p.iterator.map_or(Ty::kinds(UNDEF), |n| self.obj_prop(o, n, o, r)),
                    };
                    listed |= !t.only(NULLISH);
                    if t.may(NULLISH) {
                        objs.push(o);
                    }
                }
                let mut t = x.drop(NULLISH | STR);
                if !x.objs.any() {
                    t.objs = x.objs.filter(|o| objs.contains(&o));
                    if objs.is_empty() {
                        t = t.drop(OBJ);
                    }
                }
                if listed || x.objs.any() { t.join(&Ty::kinds(UNDEF)) } else { t }
            }
            "Object.getPrototypeOf" => self.prototype_of(&a(0), r),
            "Function.prototype" => undef,
            "Object.create" if !a(1).only(UNDEF) => self.unsupported(r.0, r.1, "`Object.create` with properties"),
            "Object.create" => self.create(&a(0), r),
            "%bare" => {
                let o = self.at(r.0, r.1, 0, OKind::Json);
                self.objs[o as usize].rootless = true;
                Ty::obj(o)
            }
            "Object.groupBy" | "Map.groupBy" => {
                let g = self.library(r, if name == "Map.groupBy" { "$mapGroupBy" } else { "$groupBy" });
                self.call_fn(g, &undef, &[a(0), a(1)], r)
            }
            "%count" => Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64)),
            _ if name.starts_with("%entries") => {
                let g = self.library(r, &format!("${}", &name[1..]));
                self.call_fn(g, &undef, args, r)
            }
            "Array.of" => {
                let o = self.at(r.0, r.1, 0, OKind::Array);
                self.array_of(o, args);
                Ty::obj(o)
            }
            "Typed#map" | "Typed#filter" | "Typed#toSorted" | "Typed#toReversed" | "Typed#with" => self.in_library(&in_typed(name), this, args, r),
            "TypedArray#from" | "TypedArray#of" => {
                if !this.only(OBJ) || this.objs.any() || !this.objs.list().iter().all(|&o| matches!(self.obj(o).kind, OKind::Builtin(b) if b.typed().is_some())) {
                    return self.unsupported(r.0, r.1, "this function without the class it belongs to");
                }
                self.in_library(&in_typed(name), this, args, r)
            }
            "%like" => {
                let mut out = Ty::none();
                for &o in a(0).objs.list() {
                    if let OKind::Typed(k) = self.obj(o).kind {
                        let n = self.at(r.0, r.1, 20 + k, OKind::Typed(k));
                        self.owns(n);
                        self.len_write(n, a(1).num);
                        out = out.join(&Ty::obj(n));
                    }
                }
                out
            }
            "Function#bind" => {
                let (fns, n) = (this.objs.list().to_vec(), args.len().saturating_sub(1));
                let callable = |a: &Self, o: Obj| matches!(a.obj(o).kind, OKind::Function(_) | OKind::Builtin(_));
                if this.objs.any() || fns.is_empty() || !fns.iter().all(|&o| callable(self, o)) || self.nested > 0 && !this.only(OBJ) {
                    return self.unsupported(r.0, r.1, "`bind` on something other than a function");
                }
                // Most functions can't tell how many arguments they get.
                let simple = |a: &Self, o: Obj| match a.obj(o).kind {
                    OKind::Function(g) => a.p.fns[g as usize].nparams as usize <= n + 6 && !a.p.fns[g as usize].insts.iter().any(|i| matches!(i.op, Op::Rest(_))),
                    _ => false,
                };
                let simply = self.library_at(r.0, r.1, "$bind").is_none();
                let name = if simply && n < 4 && fns.iter().all(|&o| simple(self, o)) { format!("$bind{n}") } else { "$bind".into() };
                let g = self.library(r, &name);
                let all: Vec<Ty> = [this.keep(OBJ), a(0)].into_iter().chain(args.iter().skip(1).cloned()).collect();
                self.call_fn(g, &undef, &all, r)
            }
            "%apply" => {
                self.nested += 1;
                let t = self.call_with_items(&a(0), &a(1), vec![], &a(2), r);
                self.nested -= 1;
                t
            }
            "%call" => {
                let rest: Vec<Ty> = args.iter().skip(2).cloned().collect();
                self.call_back(&a(0), &a(1), &rest, r)
            }
            "Object#toString" => {
                self.read_tags(this, r);
                Ty::string()
            }
            "encodeURI" | "encodeURIComponent" | "decodeURI" | "decodeURIComponent" | "Error#toString" | "Function#toString" | "RegExp#toString" | "Boolean#toString" | "String" | "Symbol#toString" | "Number#toString" | "Number#toFixed" | "Number#toPrecision" | "Number#toExponential" | "String.fromCharCode" | "String.fromCodePoint" => Ty::string(),
            "Number" => Ty::num(if args.is_empty() { Num::constant(0.0) } else { n0 }),
            "Boolean" => Ty::kinds(BOOL),
            "parseInt" => Ty::num(Num { int: true, ..Num::ANY }),
            "parseFloat" => Ty::number(),
            "isNaN" | "isFinite" | "Number.isInteger" | "Number.isSafeInteger" | "Number.isNaN" | "Number.isFinite" | "Object#hasOwnProperty" | "Object#isPrototypeOf" | "Object#propertyIsEnumerable" | "Object.hasOwn" | "Object.is" | "Object.isFrozen" | "Object.isSealed" | "Object.isExtensible" => Ty::kinds(BOOL),
            "RegExp" => self.new_builtin(b, args, r),
            _ if error_kind(b).is_some() => self.new_builtin(b, args, r),
            "RegExp#exec" => self.exec(this, r),
            "String#match" => self.matches(&a(0), r),
            "String#matchAll" => {
                let g = self.library(r, "$matchAll");
                self.call_fn(g, &undef, &[this.keep(STR), a(0)], r)
            }
            "String#search" => found(),
            "String#replace" | "String#replaceAll" => self.replace(name == "String#replaceAll", this, &a(0), &a(1), r),
            "%find" => Ty::kinds(BOOL),
            // A group that isn't there starts at -1.
            "%start" if !a(0).objs.list().iter().all(|&o| self.takes_part(o, a(1).num.lo as usize, r)) => found(),
            "%start" | "%end" => index(),
            "String#charCodeAt" | "String#codePointAt" => {
                let sure = match self.p.fns[r.0 as usize].insts[r.1 as usize].a.as_slice() {
                    &[_, s, i] => {
                        let n = self.ty(r.0, i).num;
                        let inside = self.ty(r.0, i).only(NUM) && n.int && !n.nan && n.lo >= 0.0 && self.below_len(r.0, i, s);
                        inside || n.hi == 0.0 && n.lo == 0.0 && self.ty(r.0, i).only(NUM) && self.is_point(r, s)
                    }
                    _ => false,
                };
                match name == "String#codePointAt" {
                    true => Ty::num(Num::ints(0.0, 1114111.0)).join(&if sure { Ty::none() } else { undef }),
                    false => Ty::num(Num { nan: !sure, ..Num::ints(0.0, 65535.0) }),
                }
            }
            "String#at" => Ty::kinds(STR | UNDEF),
            "String#indexOf" | "String#lastIndexOf" => found(),
            "Number#valueOf" => this.keep(NUM),
            "String#valueOf" | "String#toString" => this.keep(STR),
            "Boolean#valueOf" => this.keep(BOOL),
            "Object#valueOf" => this.drop(NULLISH),
            "String#localeCompare" => {
                if !a(1).only(UNDEF | STR) {
                    return self.unsupported(r.0, r.1, "`localeCompare` with a list of languages");
                }
                // The runtime reads the options.
                for name in ["usage", "localeMatcher", "collation", "numeric", "caseFirst", "sensitivity", "ignorePunctuation"] {
                    let Some(n) = self.p.atoms.find(name) else { continue };
                    for &o in a(2).objs.list() {
                        self.given(o, n, r);
                        if self.obj(o).props.get(&n).is_some_and(|p| p.get.is_some()) {
                            return self.unsupported(r.0, r.1, "`localeCompare` with an option that's a getter");
                        }
                    }
                }
                Ty::num(Num::ints(-1.0, 1.0))
            }
            "String#includes" | "String#startsWith" | "String#endsWith" | "RegExp#test" => Ty::kinds(BOOL),
            // What a pattern's groups match is part of the result.
            "String#split" => self.made(r, &Ty::kinds(if a(0).may(OBJ) { STR | UNDEF } else { STR })),
            _ if name.starts_with("String#") => Ty::string(),
            "Function#call" | "Function#apply" if self.nested > 0 && !this.objs.list().iter().all(|&o| self.has_way_in(o)) => {
                // One of these called by another, which the runtime does.
                for &o in this.objs.list() {
                    if let OKind::Function(g) = self.obj(o).kind {
                        self.fns[g as usize].escapes = true;
                    }
                }
                self.call_builtin(b, this, args, r)
            }
            "Function#call" => {
                let rest: Vec<Ty> = args.iter().skip(1).cloned().collect();
                self.call_back(this, &a(0), &rest, r)
            }
            "Function#apply" => {
                let list = if args.len() < 2 { Ty::kinds(UNDEF) } else { a(1) };
                let odd = !list.only(NULLISH | OBJ) || list.objs.any() || list.objs.list().iter().any(|&o| !matches!(self.obj(o).kind, OKind::Array | OKind::Typed(_)));
                if odd {
                    return self.unsupported(r.0, r.1, "`apply` with something that isn't an array");
                }
                self.nested += 1;
                let t = self.call_with_items(this, &a(0), vec![], &list, r);
                self.nested -= 1;
                t
            }
            "Typed#fill" => this.keep(OBJ),
            "Typed#set" => {
                // Anything with a length and positions will do.
                for &o in a(0).objs.list() {
                    if !matches!(self.obj(o).kind, OKind::Array | OKind::Typed(_)) {
                        let t = self.all_props(o, r).iter().fold(Ty::none(), |t, x| t.join(&x.1));
                        self.coerce(&t, r);
                    }
                }
                undef
            }
            "Typed#subarray" | "Typed#slice" => {
                let mut out = Ty::none();
                for &o in this.objs.list() {
                    if let OKind::Typed(k) = self.obj(o).kind {
                        let n = self.at(r.0, r.1, 20 + k, OKind::Typed(k));
                        self.len_write(n, Num::ints(0.0, ibex4_abi::MAX_LEN as f64));
                        if name == "Typed#subarray" {
                            self.views.insert((n, o));
                            let t = self.buffers_of(o, r);
                            self.key_write(n, &t);
                        } else {
                            self.owns(n);
                        }
                        out = out.join(&Ty::obj(n));
                    }
                }
                out
            }
            "ArrayBuffer.isView" => Ty::kinds(BOOL),
            // Its argument, if that is one.
            "%buffer" => {
                let x = a(0);
                let t = self.only_objs(&x, |a, o| a.obj(o).kind == OKind::Buffer).keep(OBJ);
                if t == x { t } else { t.join(&Ty::kinds(UNDEF)) }
            }
            "%load" => match a(2).num {
                k if k.lo == k.hi => Ty::num(Self::typed_elem(k.lo as u8)),
                _ => Ty::none(),
            },
            "%store" => {
                a(0).objs.list().iter().for_each(|&o| self.elem_write(o, &Ty::num(Self::typed_elem(1))));
                undef
            }
            "ArrayBuffer#slice" => Ty::obj(self.at(r.0, r.1, 0, OKind::Buffer)),
            "%value" => {
                let x = a(0);
                self.coerce(&x, r);
                if x.may(OBJ) { x.drop(OBJ).join(&Ty::any().drop(OBJ | EMPTY)) } else { x }
            }
            _ if name.starts_with("%date") => self.date(name, args),
            _ => match self.stream_builtin(name, this, args, r) {
                Some(t) => t,
                None => self.unsupported(r.0, r.1, &format!("`{}`", name.replace('#', ".prototype."))),
            },
        }
    }
    /// What a call is given in any of the cases in which it's looked at. The compiled code is the same for all, so which
    /// function of the library does what a built-in has to do can't depend on one of them alone.
    pub(super) fn in_any_case(&mut self, args: &[Ty], r: Reader) -> Vec<Ty> {
        let at = (r.0, r.1);
        if r.2 == ALL && !self.in_all.contains_key(&at) {
            return args.to_vec();
        }
        let all = self.in_all.entry(at).or_default();
        let mut grown = args.len() > all.len();
        all.resize(all.len().max(args.len()), Ty::none());
        for (all, t) in all.iter_mut().zip(args) {
            let t = all.join(t);
            grown |= t != *all;
            *all = t;
        }
        let out = all[..args.len()].to_vec();
        if grown {
            self.queue(Work::Inst(r.0, r.1, ALL));
        }
        out
    }
    fn may_call(&self, t: &Ty) -> bool {
        t.objs.any() || t.objs.list().iter().any(|&o| self.callable(o))
    }
    /// Can this function tell what it's called on, or what comes after its first `n` arguments?
    fn sees_more(&self, o: Obj, n: u16) -> bool {
        let OKind::Function(g) = self.obj(o).kind else { return true };
        self.p.fns[g as usize].insts.iter().any(|i| matches!(i.op, Op::This | Op::Rest(_)) || matches!(i.op, Op::Param(k) if k >= n))
    }
    /// An array method written in JavaScript.
    fn in_library(&mut self, method: &str, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        let g = self.library(r, &format!("${method}"));
        let args: Vec<Ty> = [this.keep(OBJ)].into_iter().chain(args.iter().cloned()).collect();
        self.call_fn(g, &Ty::kinds(UNDEF), &args, r)
    }
    /// Is this an object that the program makes, rather than one of the language's lists and the like?
    pub(crate) fn is_ours(&self, o: Obj) -> bool {
        matches!(self.obj(o).kind, OKind::Literal | OKind::Instance(_) | OKind::Class(_) | OKind::Function(_) | OKind::Proto(_) | OKind::Error | OKind::Json)
    }
    /// This call's own copy of a function from the library written in JavaScript, so that its types are exact. All
    /// objects that the call can be for go through one function. Those looked at before it was chosen come again.
    ///
    /// Calls that can be of many functions, those that the runtime makes, and those of what such a copy was given share
    /// one. A copy can have calls of all these kinds itself, so there would be no end to copies otherwise.
    pub(super) fn library(&mut self, r: Reader, name: &str) -> FnId {
        let key = (r.0, r.1, self.p.library[name]);
        if let Some(&g) = self.libs.get(&key) {
            return g;
        }
        let g = &self.p.fns[r.0 as usize];
        let given = matches!(g.op(r.1), Op::Call | Op::New) && !matches!(g.op(g.args(r.1)[0]), Op::Builtin(_));
        let share = self.many || self.nested > 0 || r.0 >= self.copies && given;
        let id = match self.shared.get(&key.2).filter(|_| share) {
            Some(&g) => g,
            None => {
                // Problems inside it are reported where it's called.
                let g = self.copy(key.2, Some(g.insts[r.1 as usize].pos));
                if share {
                    self.shared.insert(key.2, g);
                }
                g
            }
        };
        self.libs.insert(key, id);
        self.queue(Work::Inst(r.0, r.1, ALL));
        id
    }
    /// Copies a function, and those that are written inside it. All of it can be from one place in the program.
    pub(super) fn copy(&mut self, g: FnId, pos: Option<u32>) -> FnId {
        let mut g = self.p.fns[g as usize].clone();
        for i in &mut g.insts {
            i.pos = pos.unwrap_or(i.pos);
            if let Op::Closure(h) = i.op {
                i.op = Op::Closure(self.copy(h, pos));
            }
        }
        self.p.fns.push(g);
        self.fns.push(FnFacts::default());
        self.p.fns.len() as FnId - 1
    }
    pub fn library_at(&self, f: FnId, v: V, name: &str) -> Option<FnId> {
        self.libs.get(&(f, v, *self.p.library.get(name)?)).copied()
    }
    /// The library function that a call of this built-in uses. While types were still growing, it may have seemed that
    /// a simpler one would do, so the one that can do everything comes first.
    pub fn library_for(&self, f: FnId, v: V, b: Bi) -> Option<FnId> {
        let m = b.name().rsplit(['#', '.']).next()?;
        let names = match b.name() {
            "Function#bind" => return ["$bind", "$bind0", "$bind1", "$bind2", "$bind3"].iter().find_map(|n| self.library_at(f, v, n)),
            "Array#sort" => ["$sortSome", "$sort"],
            "Array#flat" => ["$flatDeep", "$flat"],
            "Array#reduceRight" => ["$reduceRightOnly", "$reduceRight"],
            "Array.from" => ["$from"; 2],
            "Object.groupBy" => ["$groupBy"; 2],
            "%iterable" => ["$iterable"; 2],
            "%adopt" | "Promise.resolve" => ["$adopt"; 2],
            "%fulfill" => ["$fulfill"; 2],
            "%points" => ["$points"; 2],
            "Map.groupBy" => ["$mapGroupBy"; 2],
            n if n.starts_with("%entries") => {
                let n = self.p.library.get_key_value(&format!("${}", &n[1..])).unwrap().0;
                [n.as_str(); 2]
            }
            "Promise" => ["$promise"; 2],
            "Map#forEach" => ["$mapEach"; 2],
            "Set#forEach" => ["$setEach"; 2],
            n => {
                let m = if n.starts_with("Typed") { in_typed(n) } else { m.to_string() };
                [self.p.library.get_key_value(&format!("${m}")).map_or("", |k| k.0); 2]
            }
        };
        names.iter().find_map(|n| self.library_at(f, v, n))
    }
}
