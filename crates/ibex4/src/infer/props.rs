//! Properties: what reading and writing one means for every kind of value, and what an object is known to hold.

use super::regex;
use super::*;

impl Infer {
    pub(crate) fn atom(&mut self, s: &str) -> Atom {
        self.p.atoms.str(s)
    }
    /// The value that has this place in the list of built-in functions.
    pub(super) fn builtin(&mut self, b: Bi) -> Ty {
        Ty::obj(self.single(if b.standard().is_some() { OKind::Standard(b) } else { OKind::Builtin(b) }))
    }
    pub(super) fn method(&mut self, ty: &str, name: Atom) -> Option<Ty> {
        let n = match Some(name) {
            n if n == self.p.iterator => "\0iterator".into(),
            n if n == self.p.async_iterator => "\0asyncIterator".into(),
            _ => self.p.atoms.get(name),
        };
        let b = Bi::method(ty, &n).or_else(|| Bi::find(&format!("Object#{n}")))?;
        Some(Ty::obj(self.single(OKind::Builtin(b))))
    }
    /// What a built-in class has under a name, unless the program gave it something else.
    pub(super) fn of_class(&mut self, b: Bi, name: Atom, r: Reader) -> Option<Ty> {
        let n = self.p.atoms.get(name).to_string();
        if let Some(x) = constant_of(b.name(), &n) {
            return Some(Ty::num(Num::constant(x)));
        }
        if ibex4_abi::STATICS.iter().any(|(c, list)| *c == b.name() && list.split(' ').any(|x| x == n)) {
            return Some(self.unsupported(r.0, r.1, &format!("`{}.{n}`", b.name())));
        }
        Some(self.builtin(Bi::of_class(b.name(), &n)?))
    }
    /// What a kind of value gives for a name that nothing in the program defined.
    pub(super) fn member(&mut self, ty: &str, name: Atom, r: Reader) -> Ty {
        if let Some(t) = self.method(ty, name) {
            return t;
        }
        if Some(name) == self.p.tag {
            return self.tag_of(ty);
        }
        let n = self.p.atoms.get(name);
        if n == "constructor" && !matches!(ty, "Typed" | "Iterator") {
            if let Some(b) = Bi::find(ty) {
                return Ty::obj(self.single(OKind::Builtin(b)));
            }
        }
        if ibex4_abi::has_method(ty, |x| x == n) {
            let (g, what) = (&self.p.fns[r.0 as usize], format!("`{ty}.prototype.{n}`"));
            return match g.op(r.1) {
                Op::GetProp(x) if *x == name => self.doubt(r, what),
                // Reading the method has said it already.
                Op::Call | Op::CallSpread if g.op(g.args(r.1)[0]) == &Op::GetProp(name) => Ty::none(),
                _ => self.unsupported(r.0, r.1, &what),
            };
        }
        Ty::kinds(UNDEF)
    }
    /// How long a string can be.
    pub(super) fn lengths(&self, t: &Ty) -> Num {
        let long = |&a: &Atom| self.p.atoms.get(a).encode_utf16().count() as f64;
        match t.strs.list().iter().map(long).collect::<Vec<_>>() {
            all if t.strs.any() || all.is_empty() => Num::ints(0.0, (1u32 << 29) as f64),
            all => Num::ints(all.iter().copied().fold(f64::INFINITY, f64::min), all.iter().copied().fold(0.0, f64::max)),
        }
    }
    /// Is this a name that no text stands for, so that nothing lists it?
    pub fn is_unlisted(&self, name: Atom) -> bool {
        self.is_private(name) || self.is_symbol(name)
    }
    pub fn is_private(&self, name: Atom) -> bool {
        self.p.privates.contains_key(&name)
    }
    /// Where an object has a private name: itself, or on what it's an instance of. Whoever looks is told when that changes.
    pub(super) fn find_private(&mut self, o: Obj, name: Atom, r: Reader) -> Option<Obj> {
        let own = self.p.privates[&name].own();
        let mut at = Some(o);
        while let Some(x) = at {
            let p = self.objs[x as usize].props.entry(name).or_default();
            Self::note(&mut p.cell, r);
            if p.exists {
                break;
            }
            // Only what a class makes has the private methods that it declares.
            at = self.obj(x).proto.filter(|_| !own);
        }
        at
    }
    /// What reading a property gives, for any kind of base.
    pub(crate) fn get_prop(&mut self, t: &Ty, name: Atom, r: Reader) -> Ty {
        let mut out = Ty::none();
        if self.is_private(name) {
            return t.objs.list().iter().fold(out, |out, &o| out.join(&self.obj_prop(o, name, o, r)));
        }
        let outer = self.asked;
        self.asked = (STR, 0);
        if t.may(STR) {
            let x = match self.p.atoms.bytes(name) {
                b"length" => Ty::num(self.lengths(t)),
                _ if self.p.atoms.is_index(name) => Ty::kinds(STR | UNDEF),
                _ => self.member("String", name, r),
            };
            out = out.join(&x);
        }
        self.asked = (NUM, 0);
        if t.may(NUM) {
            out = out.join(&self.member("Number", name, r));
        }
        self.asked = (SYM, 0);
        if t.may(SYM) {
            let about = self.p.atoms.bytes(name) == b"description";
            out = out.join(&if about { self.descriptions(&t.syms) } else { self.member("Symbol", name, r) });
        }
        self.asked = (BOOL | BIG, 0);
        if t.may(BOOL) {
            out = out.join(&self.member("Boolean", name, r));
        }
        if t.may(BIG) {
            out = out.join(&self.member("Object", name, r));
        }
        for &o in t.objs.list() {
            self.asked = (OBJ, o);
            out = out.join(&self.obj_prop(o, name, o, r));
        }
        self.asked = outer;
        out
    }
    /// What a call of a method calls, with the values that have that under its name. A method is looked up in what it's
    /// called on, so each function sees only what it was found in, and there's none in `undefined`.
    pub(super) fn receivers(&mut self, r: Reader) -> Option<Vec<(Ty, Ty)>> {
        let g = &self.p.fns[r.0 as usize];
        let (f, this) = (g.args(r.1)[0], g.args(r.1)[1]);
        let Op::GetProp(name) = *g.op(f) else { return None };
        let t = self.ty(r.0, this).clone();
        if g.args(f)[0] != this || t.objs.any() {
            return None;
        }
        // What a proxy gives has been asked for already.
        let (some, rest) = self.proxies(&t).unwrap_or((Ty::none(), t.clone()));
        let mut all = if some.is_none() { vec![] } else { vec![(self.ty(r.0, f).clone(), some)] };
        for (k, class) in [(STR, "String"), (NUM, "Number"), (SYM, "Symbol"), (BOOL, "Boolean"), (BIG, "Object")] {
            if t.may(k) && !self.is_private(name) {
                all.extend(self.method(class, name).map(|m| (m, t.keep(k))));
            }
        }
        for &o in rest.objs.list() {
            let m = self.obj_prop(o, name, o, r);
            match all.iter_mut().find(|x| x.0 == m) {
                Some(x) => x.1 = x.1.join(&Ty::obj(o)),
                None => all.push((m, Ty::obj(o))),
            }
        }
        Some(all)
    }
    /// Reads a property of one object. `this` is the object the search started from.
    pub(crate) fn obj_prop(&mut self, o: Obj, name: Atom, this: Obj, r: Reader) -> Ty {
        self.find(o, name, this, r, &mut vec![o])
    }
    /// The same for one that a loop has just listed: it's one of those that can be, unless something deletes it.
    pub(super) fn listed_prop(&mut self, o: Obj, name: Atom, r: Reader) -> Ty {
        let all = self.climb_all(o, r);
        all.iter().for_each(|&x| self.look(x, r));
        let there = |&x: &Obj| {
            let (q, plain) = (self.obj(x), |p: &Prop| p.get.is_none() && p.set.is_none() && !p.removed);
            matches!(q.kind, OKind::Literal | OKind::Instance(_) | OKind::Proto(_)) && !q.error && !q.sheds && q.props.get(&name).is_none_or(plain)
        };
        if !all.iter().all(there) {
            return self.obj_prop(o, name, o, r);
        }
        all.into_iter().fold(Ty::none(), |t, x| {
            let own = self.obj(x).props.get(&name).filter(|p| p.exists && p.listed()).map_or(Ty::none(), |p| p.cell.ty.clone());
            t.join(&own).join(&self.unnamed(x, name, r))
        })
    }
    /// What an object has under a name if it was written under one that wasn't known.
    fn unnamed(&mut self, o: Obj, name: Atom, r: Reader) -> Ty {
        let t = if self.is_named(o, name) { self.under_any(o, name, r) } else { Ty::none() };
        if self.may_get_data(o, name, r) { t.join(&Ty::kinds(adopt::PLAIN)) } else { t }
    }
    /// The same, except in what has been looked at already.
    fn find(&mut self, o: Obj, name: Atom, this: Obj, r: Reader, seen: &mut Vec<Obj>) -> Ty {
        self.effort += 1;
        let kind = self.obj(o).kind;
        if self.is_private(name) {
            // The program throws if there's no such thing.
            let Some(at) = self.find_private(o, name, r) else { return Ty::none() };
            let p = &self.obj(at).props[&name];
            let (t, get) = (p.cell.ty.clone(), p.get.clone());
            return get.map_or(t, |g| self.call_value(&g, &Ty::obj(this), &[], r));
        }
        if let Some(t) = self.about_function(o, name) {
            return t;
        }
        let prototype = self.p.atoms.bytes(name) == b"prototype";
        if let Some(t) = if prototype { self.prototype(o) } else { None } {
            return t;
        }
        let is = |a: &Self, text: &str| a.p.atoms.bytes(name) == text.as_bytes();
        let named = |a: &mut Self, ty: &str| a.member(ty, name, r);
        let class = match kind {
            OKind::Array | OKind::Typed(_) if is(self, "length") => return self.len_read(o, r),
            OKind::Map | OKind::Set if is(self, "size") => return Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64)),
            // Only generators can be told to stop, or to throw.
            OKind::Iter if is(self, "return") || is(self, "throw") => return Ty::kinds(UNDEF),
            OKind::Iter | OKind::Generator(_) => return named(self, "Iterator"),
            OKind::Stream(_) => return named(self, "AsyncGenerator"),
            OKind::Regex => match self.regex_prop(o, name, r) {
                Some(t) => return t,
                None => "RegExp",
            },
            OKind::Typed(_) | OKind::Buffer if let Some(t) = self.about_bytes(o, name, r) => return t,
            OKind::Typed(k) if is(self, "constructor") => return Ty::obj(self.single(OKind::Builtin(Bi::find(ibex4_abi::TYPED_NAMES[k as usize]).unwrap()))),
            OKind::Typed(_) => "Typed",
            OKind::Buffer => "ArrayBuffer",
            OKind::Array => "Array",
            OKind::Map => "Map",
            OKind::Set => "Set",
            OKind::WeakMap => "WeakMap",
            OKind::WeakSet => "WeakSet",
            OKind::Promise => "Promise",
            OKind::Builtin(b) if !self.obj(o).props.get(&name).is_some_and(|p| p.exists) && let Some(t) = self.of_class(b, name, r) => return t,
            OKind::Builtin(_) => "Function",
            OKind::Standard(b) => return self.of_standard(b, name, r),
            _ => "",
        };
        if !class.is_empty() {
            // The program can give these properties too.
            let open = self.is_open(o, name);
            let x = &mut self.objs[o as usize];
            let p = x.props.entry(name).or_default();
            Self::note(&mut p.cell, r);
            let mut out = p.cell.ty.clone();
            if p.exists && p.always {
                return out;
            }
            if open || kind == OKind::Array && self.p.atoms.is_numeric(name) {
                Self::note(&mut x.elem, r);
                out = out.join(&x.elem.ty);
            }
            return out.join(&named(self, class));
        }
        let x = &mut self.objs[o as usize];
        let p = x.props.entry(name).or_default();
        Self::note(&mut p.cell, r);
        if p.exists && p.always && p.get.is_none() {
            return p.cell.ty.clone();
        }
        let (mut out, sure) = (p.cell.ty.clone(), p.there());
        if let Some(g) = p.get.clone() {
            out = out.join(&self.call_accessor(&g, this, &[], r));
            if sure {
                return out;
            }
        }
        out = out.join(&self.unnamed(o, name, r));
        let up = self.climb(o, r);
        for p in up.objs {
            if !seen.contains(&p) {
                seen.push(p);
                out = out.join(&self.find(p, name, this, r, seen));
            }
        }
        if up.ends {
            out = out.join(&Ty::kinds(UNDEF));
        }
        if !up.usual {
            return out;
        }
        if Some(name) == self.p.tag && self.has_tag(o) && matches!(kind, OKind::Proto(_)) {
            return out.join(&Ty::string());
        }
        let sort = if let OKind::Function(g) = kind { self.p.fns[g as usize].sort } else { ibex4_abi::FN_PLAIN };
        let special = matches!(sort, ibex4_abi::FN_ASYNC | ibex4_abi::FN_GENERATOR | ibex4_abi::FN_STREAM);
        out.join(&match self.p.atoms.bytes(name) {
            // It can be any of them.
            b"constructor" if kind == OKind::Error => {
                ibex4_abi::ERRORS.iter().fold(Ty::none(), |t, n| t.join(&Ty::obj(self.single(OKind::Builtin(Bi::find(n).unwrap())))))
            }
            b"constructor" if special => self.doubt(r, "`constructor` of this kind of function".into()),
            // Only generators have one that the program didn't give them.
            b"prototype" if matches!(sort, ibex4_abi::FN_GENERATOR | ibex4_abi::FN_STREAM) => self.doubt(r, "`prototype` of a generator function".into()),
            b"prototype" if matches!(kind, OKind::Function(_)) => Ty::kinds(UNDEF),
            // The runtime stops there.
            _ if self.p.atoms.is_index(name) && self.is_text(this) => Ty::string(),
            _ => {
                let ty = match kind {
                    OKind::Function(_) | OKind::Class(_) => "Function",
                    _ if self.obj(this).error || self.obj(o).error || kind == OKind::Error => "Error",
                    _ => "Object",
                };
                named(self, ty)
            }
        })
    }
    /// Is this what `new String` makes?
    pub(crate) fn is_text(&self, o: Obj) -> bool {
        matches!(self.obj(o).kind, OKind::Instance(c) if self.native_of(c).is_some_and(|c| self.p.classes[c as usize].native == ibex4_abi::NATIVE_TEXT))
    }
    /// Runs a getter or a setter of an object. If its proxy has no function for that, it would have to be told of the proxy.
    fn call_accessor(&mut self, f: &Ty, o: Obj, args: &[Ty], r: Reader) -> Ty {
        if self.is_asker(r.0) {
            return self.unsupported(r.0, r.1, "a getter or a setter of an object behind a `Proxy` without `get` or `set`");
        }
        self.call_value(f, &Ty::obj(o), args, r)
    }
    /// What the program itself gives an object under a name, without the methods that every object has.
    pub(crate) fn given(&mut self, o: Obj, name: Atom, r: Reader) -> Ty {
        let (mut out, mut all, mut i, symbol) = (Ty::none(), vec![o], 0, self.is_symbol(name));
        while let Some(&at) = all.get(i) {
            i += 1;
            let x = &mut self.objs[at as usize];
            let p = x.props.entry(name).or_default();
            Self::note(&mut p.cell, r);
            out = out.join(&p.cell.ty);
            let (sure, get) = (p.exists && p.always || p.get.is_some() && p.there(), p.get.clone());
            if if symbol { x.symbolic } else { x.dict && x.names.has(name) } {
                Self::note(&mut x.elem, r);
                out = out.join(&x.elem.ty);
            }
            if !sure {
                let more: Vec<Obj> = self.climb(at, r).objs.into_iter().filter(|p| !all.contains(p)).collect();
                all.extend(more);
            }
            if let Some(g) = get {
                out = out.join(&self.call_value(&g, &Ty::obj(o), &[], r));
            }
        }
        out
    }
    /// The `name` or `length` that every function has, unless its class defines another.
    pub(super) fn about_function(&mut self, o: Obj, name: Atom) -> Option<Ty> {
        let what = match self.p.atoms.bytes(name) {
            b"name" => "name",
            b"length" => "length",
            _ => return None,
        };
        let f = match self.obj(o).kind {
            OKind::Function(f) => f,
            OKind::Class(c) => self.p.classes[c as usize].ctor,
            OKind::Builtin(b) if what == "name" => return Some(Ty::str(self.atom(b.label()))),
            OKind::Builtin(b) => return Some(Ty::num(Num::constant(ibex4_abi::expects(b.name()) as f64))),
            _ => return None,
        };
        if self.obj(o).props.get(&name).is_some_and(|p| p.exists) {
            return None;
        }
        let g = &self.p.fns[f as usize];
        Some(match what {
            "length" => Ty::num(Num::constant(g.expects as f64)),
            _ if g.nameless => Ty::string(),
            _ => {
                let name = g.name.clone();
                Ty::str(self.atom(&name))
            }
        })
    }
    /// The setter that a store may run, and whether the object may also have a property of its own by this name, which
    /// comes first.
    pub(super) fn setter(&mut self, o: Obj, name: Atom, r: Reader) -> (Option<Ty>, bool) {
        let p = self.objs[o as usize].props.entry(name).or_default();
        Self::note(&mut p.cell, r);
        let own = p.exists && !(p.steady() && (p.get.is_some() || p.set.is_some()));
        if p.set.is_some() || p.exists && !own {
            return (p.set.clone(), own);
        }
        if p.exists && p.always {
            return (None, true);
        }
        let (mut set, mut own, mut all, mut i) = (None, own, vec![o], 0);
        while let Some(&x) = all.get(i) {
            i += 1;
            if x != o {
                let p = self.objs[x as usize].props.entry(name).or_default();
                Self::note(&mut p.cell, r);
                if let Some(s) = p.set.clone() {
                    set = Some(set.unwrap_or(Ty::none()).join(&s));
                    if p.steady() {
                        continue;
                    }
                }
                own |= p.exists;
                if p.exists && p.always {
                    continue;
                }
            }
            let up = self.climb(x, r);
            own |= up.usual || up.ends;
            let more: Vec<Obj> = up.objs.into_iter().filter(|p| !all.contains(p)).collect();
            all.extend(more);
        }
        (set, own)
    }
    pub(crate) fn set_prop(&mut self, o: Obj, name: Atom, t: &Ty, define: bool, r: Reader) {
        if self.is_private(name) && !define {
            let Some(at) = self.find_private(o, name, r) else { return };
            if let Some(s) = self.obj(at).props[&name].set.clone() {
                self.call_value(&s, &Ty::obj(o), std::slice::from_ref(t), r);
            } else if !self.p.privates[&name].method {
                self.put(o, name, t);
            }
            return;
        }
        if let OKind::Standard(_) = self.obj(o).kind {
            let outer = std::mem::replace(&mut self.asked, (OBJ, o));
            self.doubt(r, "changing what a built-in class has for its instances".into());
            self.asked = outer;
            return;
        }
        if self.p.atoms.bytes(name) == b"prototype" {
            // What a function has there without this store may still be read before it.
            self.prototype(o);
            if matches!(self.obj(o).kind, OKind::Function(g) if matches!(self.p.fns[g as usize].sort, ibex4_abi::FN_GENERATOR | ibex4_abi::FN_STREAM)) {
                self.unsupported(r.0, r.1, "changing the `prototype` of a generator function");
                return;
            }
        }
        let t = &self.stays(o, t, r);
        self.note_tag(o, name, t, r);
        if self.obj(o).kind == OKind::Literal {
            self.note_named(o, name, t);
        }
        if !define {
            let (setter, own) = self.setter(o, name, r);
            if let Some(s) = setter {
                self.call_accessor(&s, o, std::slice::from_ref(t), r);
            }
            if !own {
                return;
            }
        }
        if self.p.atoms.bytes(name) == b"length" && self.obj(o).kind == OKind::Array {
            self.coerce(t, r);
            self.punch(o);
            return self.shrink(o);
        }
        if !self.closed(o, name) {
            self.put(o, name, t);
            if self.obj(o).kind == OKind::Array && self.p.atoms.is_numeric(name) {
                // A number names it too.
                self.objs[o as usize].beside = true;
                self.elem_write(o, t);
            }
        }
    }
    /// Is this a property that can't be changed, which the runtime says, or not yet?
    pub(super) fn closed(&self, o: Obj, name: Atom) -> bool {
        let n = self.p.atoms.bytes(name);
        if Some(name) == self.p.tag && self.has_tag(o) {
            return !self.obj(o).props.get(&name).is_some_and(|p| p.exists);
        }
        match self.obj(o).kind {
            OKind::Regex => regex::fixed(n),
            OKind::Typed(_) | OKind::Buffer => n == b"length" && self.obj(o).kind != OKind::Buffer || ibex4_abi::ABOUT_BYTES.iter().any(|x| x.as_bytes() == n),
            OKind::Map | OKind::Set => n == b"size",
            OKind::Builtin(_) => matches!(n, b"name" | b"length" | b"prototype"),
            OKind::Class(_) if n == b"prototype" => true,
            OKind::Instance(_) if self.p.atoms.is_index(name) => self.is_text(o),
            OKind::Standard(_) => true,
            OKind::Function(_) | OKind::Class(_) => matches!(n, b"name" | b"length") && !self.obj(o).props.get(&name).is_some_and(|p| p.exists),
            k => matches!(k, OKind::Iter | OKind::Generator(_) | OKind::Stream(_)),
        }
    }
    /// Records a value for an ordinary property.
    pub(crate) fn put(&mut self, o: Obj, name: Atom, t: &Ty) {
        self.hold(o, name, t);
        if !std::mem::replace(&mut self.objs[o as usize].props[&name].stored, true) {
            self.mark(o, name, false, false);
            let p = &self.obj(o).props[&name];
            if p.get.is_some() || p.set.is_some() {
                self.tell(o, name);
            }
        }
    }
    /// Notes how an error has one of its properties: without its being listed, or only inherited.
    pub(crate) fn mark(&mut self, o: Obj, name: Atom, hidden: bool, lent: bool) {
        let p = self.objs[o as usize].props.entry(name).or_default();
        let old = (p.hidden, p.lent, p.guarded);
        p.hidden |= hidden;
        p.lent |= lent;
        // The first store makes it the object's own.
        p.guarded |= p.lent && p.stored;
        if old != (p.hidden, p.lent, p.guarded) {
            self.tell(o, name);
        }
    }
    /// Something about a property has changed: whoever has looked at it, or at all of them, looks again.
    pub(crate) fn tell(&mut self, o: Obj, name: Atom) {
        let x = &self.objs[o as usize];
        let all = [&x.watch[..], &x.props[&name].cell.readers].concat();
        self.wake(all);
    }
    /// The property may have attributes from now on.
    pub(crate) fn guard(&mut self, o: Obj, name: Atom) {
        if !std::mem::replace(&mut self.objs[o as usize].props.entry(name).or_default().guarded, true) {
            self.tell(o, name);
        }
    }
    /// Adds to what a property may be, without the program writing it.
    pub(crate) fn hold(&mut self, o: Obj, name: Atom, t: &Ty) {
        if self.is_parsed(o) {
            self.note_named(o, name, t);
        }
        let (hidden, open) = (self.is_unlisted(name), !self.is_private(name) && self.obj(o).kind != OKind::Json && self.is_named(o, name));
        let p = self.objs[o as usize].props.entry(name).or_default();
        p.hidden |= hidden;
        let new = !std::mem::replace(&mut p.exists, true);
        let mut c = std::mem::take(&mut p.cell);
        // A name that is only known at run time can be this one.
        let any = open.then(|| t.join(&self.loose(o, name)));
        let grew = self.grow(&mut c, any.as_ref().unwrap_or(t));
        if new {
            self.wake(c.readers.clone());
        }
        self.objs[o as usize].props[&name].cell = c;
        if new || grew {
            let w = self.objs[o as usize].watch.clone();
            self.wake(w);
        }
    }
    /// A property every new object has.
    pub(crate) fn born(&mut self, o: Obj, name: Atom) {
        let private = self.is_unlisted(name);
        let p = self.objs[o as usize].props.entry(name).or_default();
        (p.exists, p.born) = (true, !p.behind);
        p.hidden |= private;
        p.always = !p.lost;
    }
    /// The property may be missing from now on.
    pub(crate) fn lose(&mut self, o: Obj, name: Atom) {
        let p = self.objs[o as usize].props.entry(name).or_default();
        let first = !std::mem::replace(&mut p.lost, true) && (p.get.is_some() || p.set.is_some());
        if std::mem::replace(&mut p.always, false) || first {
            self.tell(o, name);
        }
        // An error shows what it inherits from then on, and only the next store makes the property its own again.
        if self.obj(o).error {
            let class = if let OKind::Instance(c) = self.obj(o).kind { self.error_of(c) } else { None };
            for (n, x) in [("name", ibex4_abi::ERRORS[class.unwrap_or(0) as usize]), ("message", "")] {
                if self.atom(n) == name {
                    let x = Ty::str(self.atom(x));
                    self.hold(o, name, &x);
                    self.guard(o, name);
                }
            }
        }
    }
    /// Something deletes it.
    pub(super) fn remove(&mut self, o: Obj, name: Atom) {
        self.lose(o, name);
        if !std::mem::replace(&mut self.objs[o as usize].props[&name].removed, true) {
            self.tell(o, name);
        }
    }
    pub(super) fn look(&mut self, o: Obj, r: Reader) {
        let x = &mut self.objs[o as usize];
        if let Err(at) = x.watch.binary_search(&r) {
            x.watch.insert(at, r);
        }
    }
    /// Whoever has looked at any property of an object.
    pub(super) fn interested(&self, o: Obj) -> Vec<Reader> {
        let x = self.obj(o);
        x.watch.iter().chain(x.props.values().flat_map(|p| &p.cell.readers)).copied().collect()
    }
    /// Written, or possibly written, under a name known only at run time, which can be any of these.
    pub(crate) fn make_dict(&mut self, o: Obj, t: &Ty, names: &Set) {
        let names = if let Set::But(_) = names { names.clone() } else { Set::Any };
        self.note_written(o, t, &names);
        let x = &mut self.objs[o as usize];
        let all = if x.dict { x.names.join(&names, MAX_STRS) } else { names.clone() };
        if !std::mem::replace(&mut x.dict, true) || x.names != all {
            x.names = all;
            let all = self.interested(o);
            self.wake(all);
        }
        self.fill(o);
        self.quietly(|a| a.elem_write(o, t));
        self.spread(o, t, &names);
    }
    /// Writes to each property whose name can be one that's only known at run time, just as `hold` takes it for one.
    fn spread(&mut self, o: Obj, t: &Ty, names: &Set) {
        let json = self.obj(o).kind == OKind::Json;
        for name in self.obj(o).props.keys().copied().collect::<Vec<_>>() {
            let open = if json { self.p.atoms.is_numeric(name) || self.obj(o).dict } else { self.reaches(o, names, name) };
            if open && self.obj(o).props[&name].exists && !self.is_unlisted(name) {
                self.quietly(|a| a.put(o, name, t));
            }
        }
    }
    /// Is this one of the names in a set, which may be that of all numbers?
    pub(super) fn has_name(&self, names: &Set, n: Atom) -> bool {
        names.has(n) && (names != &Set::Numbers || self.p.atoms.is_numeric(n))
    }
    /// Gets names that aren't copied from something with a shape.
    pub(super) fn fill(&mut self, o: Obj) {
        if !self.copying && !std::mem::replace(&mut self.objs[o as usize].filled, true) {
            let all = self.interested(o);
            self.wake(all);
        }
    }
    /// Written under a number.
    pub(crate) fn number(&mut self, o: Obj, t: &Ty, define: bool, r: Reader) {
        if !std::mem::replace(&mut self.objs[o as usize].numbered, true) {
            let all = self.interested(o);
            self.wake(all);
        }
        self.fill(o);
        self.note_written(o, t, &Set::Numbers);
        self.quietly(|a| a.elem_write(o, t));
        self.spread(o, t, &Set::Numbers);
        if !define {
            self.set_all(o, t, &Set::Numbers, r);
        }
    }
    /// Names under which a store finds a getter or a setter for certain, so that it never gives the object a property.
    pub(super) fn accessors(&mut self, o: Obj, r: Reader) -> Vec<Atom> {
        let (mut at, mut near, mut out) = (o, vec![], vec![]);
        loop {
            self.look(at, r);
            // Nothing nearer has something else there.
            let free = |n: Atom| near.iter().all(|&x| !self.obj(x).props.get(&n).is_some_and(|p| p.exists) && (x == o || !self.is_open(x, n)));
            let known = |n: Atom| !self.is_symbol(n) && !self.is_private(n) && !self.p.atoms.is_numeric(n);
            out.extend(self.obj(at).props.iter().filter(|(n, p)| (p.get.is_some() || p.set.is_some()) && p.steady() && known(**n) && free(**n)).map(|x| *x.0));
            near.push(at);
            let up = self.climb(at, r);
            match up.objs[..] {
                [x] if !up.usual && !up.ends && !near.contains(&x) => at = x,
                _ => return out,
            }
        }
    }
    /// Runs the setters that a store under any of these names can reach.
    pub(super) fn set_all(&mut self, o: Obj, t: &Ty, names: &Set, r: Reader) {
        for p in self.climb_all(o, r) {
            for (name, _) in self.all_props(p, r) {
                if let Some(s) = self.obj(p).props[&name].set.clone().filter(|_| self.has_name(names, name)) {
                    self.call_accessor(&s, o, std::slice::from_ref(t), r);
                }
            }
        }
    }
    /// The name and type of every property that isn't named by a symbol, re-examining the reader when any changes, also
    /// of the others. Private ones are nobody else's business.
    pub(crate) fn all_props(&mut self, o: Obj, r: Reader) -> Vec<(Atom, Ty)> {
        self.all_names(o, r).into_iter().map(|n| (n, self.obj(o).props[&n].cell.ty.clone())).collect()
    }
    /// The same without the types.
    pub(super) fn all_names(&mut self, o: Obj, r: Reader) -> Vec<Atom> {
        self.look(o, r);
        self.obj(o).props.iter().filter(|(n, p)| p.exists && !self.is_unlisted(**n)).map(|x| *x.0).collect()
    }
}
