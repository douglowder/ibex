//! The type each operation gives, and what it does to memory.

use super::*;

/// `ToNumber`, as a range.
pub fn num_of(t: &Ty) -> Num {
    let mut n = t.num;
    if t.may(UNDEF | EMPTY) {
        n = n.join(&Num::constant(f64::NAN));
    }
    if t.may(NULL | FALSE) {
        n = n.join(&Num::constant(0.0));
    }
    if t.may(TRUE) {
        n = n.join(&Num::constant(1.0));
    }
    if t.may(STR | OBJ) {
        n = Num::ANY;
    }
    n
}

/// Where a value came from, looking through renames.
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Root {
    Value(V),
    Global(u32),
}

/// How many names a computed one can stand for as if each had been written out.
const FEW: usize = 8;

impl Infer {
    pub fn root(&self, f: FnId, mut v: V) -> Root {
        let g = &self.p.fns[f as usize];
        while let Op::Refine(_) | Op::CheckInit(_) = g.op(v) {
            v = g.args(v)[0];
        }
        match g.op(v) {
            Op::GetGlobal(n) if self.p.globals[*n as usize].constant => Root::Global(*n),
            _ => Root::Value(v),
        }
    }
    /// Is this certainly one of the characters that a loop over a string gives? None of those is empty.
    pub fn is_point(&mut self, r: Reader, v: V) -> bool {
        let Root::Value(x) = self.root(r.0, v) else { return false };
        let g = &self.p.fns[r.0 as usize];
        let yes = g.op(x) == &Op::IterValue && self.ty(r.0, g.args(x)[0]).only(STR);
        if yes {
            self.points.push(r);
        }
        yes
    }
    /// Is this index known to be less than the object's length, because the program compared them? Either may be a
    /// constant away from what was compared.
    pub fn below_len(&self, f: FnId, i: V, o: V) -> bool {
        let g = &self.p.fns[f as usize];
        let number = |v: V| if let Op::Num(n) = g.op(v) { Some(n.get()).filter(|n| n.fract() == 0.0 && n.abs() < 1e9) } else { None };
        // Another value, and what is added to it.
        let sum = |v: V| match (g.op(v), g.args(v)) {
            (Op::Bin(BinOp::Add), &[x, y]) => number(y).map(|n| (x, n)).or(number(x).map(|n| (y, n))),
            (Op::Bin(BinOp::Sub), &[x, y]) => number(y).map(|n| (x, -n)),
            _ => None,
        };
        let is_len = |n: V| {
            let Root::Value(n) = self.root(f, n) else { return false };
            matches!(g.op(n), Op::GetProp(a) if self.p.atoms.bytes(*a) == b"length") && self.root(f, g.args(n)[0]) == self.root(f, o)
        };
        let from_len = |n: V| if is_len(n) { Some(0.0) } else { sum(n).filter(|x| is_len(x.0)).map(|x| x.1) };
        // How much can be added to a value that a comparison was made for.
        let room = |v: V| {
            let (Op::Refine(k), a) = (g.op(v), g.args(v)) else { return None };
            let (k, p, n) = if let Rk::Plus(k) = k { (&**k, number(a[1])?, a[2]) } else { (k, 0.0, *a.get(1)?) };
            let less = match k { Rk::Lt => 0.0, Rk::Le => 1.0, _ => return None };
            Some(p - from_len(n)? - less)
        };
        let known = |mut v: V, add: f64| loop {
            match g.op(v) {
                _ if room(v).is_some_and(|n| add <= n) => return Ok(()),
                Op::Refine(_) => v = g.args(v)[0],
                _ => return Err(v),
            }
        };
        let (mut at, mut add) = (known(i, 0.0), 0.0);
        if let Some((x, n)) = at.err().and_then(sum) {
            (at, add) = (known(x, n), n);
        }
        at.is_ok() || at.is_err_and(|v| g.op(v) == &Op::Phi && !g.args(v).is_empty() && g.args(v).iter().all(|&x| known(x, add).is_ok()))
    }
    /// Is this element certainly there?
    pub fn in_bounds(&self, f: FnId, o: Obj, base: V, index: V) -> bool {
        let (x, k) = (self.obj(o), self.ty(f, index));
        if !k.only(NUM) || !k.num.int || k.num.nan || k.num.lo < 0.0 {
            return false;
        }
        x.len.ty.num.lo > k.num.hi || (!x.shrinks && self.below_len(f, index, base))
    }
    /// Positions no longer have their own types, but the length is unchanged.
    fn blur(&mut self, o: Obj) {
        if let Some(t) = self.objs[o as usize].tuple.take() {
            t.into_iter().for_each(|c| self.wake(c.readers));
            let r = self.objs[o as usize].elem.readers.clone();
            self.wake(r);
        }
    }
    pub(super) fn punch(&mut self, o: Obj) {
        if !std::mem::replace(&mut self.objs[o as usize].holes, true) {
            let r = self.objs[o as usize].elem.readers.clone();
            self.wake(r);
        }
    }
    /// The program surely leaves holes in it.
    pub(super) fn gap(&mut self, o: Obj) {
        if !std::mem::replace(&mut self.objs[o as usize].gaps, true) {
            let r = self.objs[o as usize].elem.readers.clone();
            self.wake(r);
        }
    }
    pub(super) fn shrink(&mut self, o: Obj) {
        self.resize(o);
        if !std::mem::replace(&mut self.objs[o as usize].shrinks, true) {
            let r = self.objs[o as usize].elem.readers.clone();
            self.wake(r);
        }
    }
    /// Is this a position where an array surely has an element?
    fn sure_index(&mut self, f: FnId, index: V, base: V, r: Reader) -> bool {
        let t = self.ty(f, base).clone();
        t.only(OBJ)
            && t.objs.list().iter().all(|&o| {
                self.elem_read(o, r);
                let x = self.obj(o);
                matches!(x.kind, OKind::Array | OKind::Typed(_)) && !x.holes && self.inside(f, o, base, index, r)
            })
    }
    /// The type of a typed array's elements.
    pub fn typed_elem(kind: u8) -> Num {
        match kind {
            0 => Num::ints(-128.0, 127.0),
            1 | 2 => Num::ints(0.0, 255.0),
            3 => Num::ints(-32768.0, 32767.0),
            4 => Num::ints(0.0, 65535.0),
            5 => Num::I32,
            6 => Num::ints(0.0, u32::MAX as f64),
            _ => Num::ANY,
        }
    }
    /// Every element, whatever its position.
    pub(super) fn elems(&mut self, o: Obj, r: Reader) -> Ty {
        let t = match self.obj(o).kind {
            OKind::Typed(k) => return Ty::num(Self::typed_elem(k)),
            _ => self.elem_read(o, r),
        };
        if self.obj(o).holes { t.join(&Ty::kinds(UNDEF)) } else { t }
    }

    fn get_elem(&mut self, f: FnId, v: V, base: V, index: V) -> Ty {
        let (t, k) = (self.ty(f, base).clone(), self.ty(f, index).clone());
        let r = (f, v);
        let mut out = Ty::none();
        if t.is_none() || k.is_none() {
            return out;
        }
        self.coerce(&k, r);
        let (plain, some) = (t.drop(OBJ | NULLISH), Ty::kinds(STR | UNDEF));
        let names = self.names_in(&k);
        if k.may(NUM) && !plain.is_none() {
            out = if plain.only(STR) && (self.below_len(f, index, base) || self.in_text(&plain, &k)) { Ty::string() } else { some.clone() };
        }
        if k.may(!NUM) && !plain.is_none() {
            out = out.join(&match &names {
                Some(names) => names.iter().fold(Ty::none(), |x, &n| x.join(&self.get_prop(&plain, n, r))),
                None => some.join(&Ty::number()),
            });
        }
        for &o in t.objs.list() {
            let kind = self.obj(o).kind;
            if k.may(NUM) {
                out = out.join(&match kind {
                    OKind::Array | OKind::Typed(_) => {
                        let (one, inside) = (k.num.single(), self.inside(f, o, base, index, r));
                        let x = &mut self.objs[o as usize];
                        if let (Some(t), Some(i)) = (&mut x.tuple, one) {
                            let i = if i.fract() == 0.0 && i >= 0.0 { i as usize } else { usize::MAX };
                            Self::note(&mut x.elem, r); // in case positions stop being tracked
                            match t.get_mut(i) {
                                Some(c) => {
                                    Self::note(c, r);
                                    let t = c.ty.clone();
                                    if x.holes { t.join(&Ty::kinds(UNDEF)) } else { t }
                                }
                                // It was compared with the length, so this array is too short to be the one read here.
                                None if inside => Ty::none(),
                                None => Ty::kinds(UNDEF),
                            }
                        } else {
                            let e = self.elems(o, r);
                            if inside || self.p.fns[f as usize].ours { e } else { e.join(&Ty::kinds(UNDEF)) }
                        }
                    }
                    _ => self.named_elem(o, None, names.is_some(), r),
                });
            }
            if k.may(!NUM) {
                out = out.join(&match kind {
                    OKind::Array | OKind::Typed(_) if names.is_none() => {
                        let t = self.elems(o, r).join(&Ty::kinds(UNDEF | NUM));
                        self.all_props(o, r).iter().fold(t, |t, p| t.join(&p.1))
                    }
                    _ => self.named_elem(o, names.as_deref(), false, r),
                });
            }
        }
        out
    }
    /// The names of properties that a key can be when it isn't a number, if they are a few known ones.
    pub(super) fn names_in(&mut self, k: &Ty) -> Option<Vec<Atom>> {
        if !k.few_names() {
            return None;
        }
        let mut names = k.strs.list().to_vec();
        for (kind, text) in [(UNDEF, "undefined"), (NULL, "null"), (TRUE, "true"), (FALSE, "false")] {
            if k.may(kind) {
                names.push(self.atom(text));
            }
        }
        Some(names)
    }
    pub fn starts_empty(&self, o: Obj) -> bool {
        let x = self.obj(o);
        x.kind == OKind::Literal && matches!(self.p.fns[x.site.0 as usize].op(x.site.1), Op::NewObj(n) if n.is_empty())
    }
    /// Is there certainly a character at this position, as far as it's a number, in each of a few known strings?
    pub fn in_text(&self, t: &Ty, k: &Ty) -> bool {
        let n = &k.num;
        let long = |&a: &Atom| String::from_utf8_lossy(self.p.atoms.bytes(a)).encode_utf16().count() as f64;
        t.only(STR) && !t.strs.any() && n.int && !n.nan && n.lo >= 0.0 && t.strs.list().iter().map(long).fold(f64::INFINITY, f64::min) > n.hi
    }
    /// Can a plain object have nothing whose name is a number?
    pub fn no_numbers(&self, o: Obj) -> bool {
        let mut at = Some(o);
        while let Some(x) = at.map(|x| self.obj(x)) {
            let plain = matches!(x.kind, OKind::Literal | OKind::Instance(_) | OKind::Class(_));
            if !plain || x.dict || x.props.iter().any(|(&n, p)| (p.exists || p.get.is_some() || p.set.is_some()) && self.p.atoms.is_numeric(n)) {
                return false;
            }
            at = x.proto;
        }
        true
    }
    /// A property under a name known only at run time, or one of a few names. `index` says the name is a number.
    /// Built-in methods aren't among them: the runtime refuses to look those up by a name that isn't known here.
    fn named_elem(&mut self, o: Obj, names: Option<&[Atom]>, index: bool, r: Reader) -> Ty {
        let kind = self.obj(o).kind;
        if let Some(names) = names {
            let list = matches!(kind, OKind::Array | OKind::Typed(_));
            return names.iter().fold(Ty::none(), |t, &n| {
                t.join(&if list && self.p.atoms.is_index(n) { self.elems(o, r).join(&Ty::kinds(UNDEF)) } else { self.obj_prop(o, n, o, r) })
            });
        }
        // Any property, or one that every object inherits, or nothing.
        let mut out = self.elem_read(o, r).join(&Ty::kinds(UNDEF));
        let mut from = Some(o);
        while let Some(p) = from {
            for (name, _) in self.all_props(p, r) {
                if !index || self.p.atoms.is_numeric(name) {
                    out = out.join(&self.obj_prop(o, name, o, r));
                }
            }
            from = self.obj(p).proto;
        }
        if index {
            return out;
        }
        out = match kind {
            OKind::Function(_) | OKind::Class(_) | OKind::Builtin(_) => out.join(&Ty::string()).join(&Ty::number()),
            OKind::Regex => out.join(&Ty::string()).join(&Ty::number()).join(&Ty::kinds(BOOL)),
            OKind::Map | OKind::Set => out.join(&Ty::number()),
            _ => out,
        };
        for name in ["toString", "hasOwnProperty"] {
            let a = self.atom(name);
            out = out.join(&self.method("Object", a).unwrap());
        }
        out
    }
    fn set_elem(&mut self, f: FnId, v: V, base: V, index: V, val: V, define: bool) {
        let (t, k, x) = (self.ty(f, base).clone(), self.ty(f, index).clone(), self.ty(f, val).clone());
        if k.is_none() || x.is_none() {
            return;
        }
        self.coerce(&k, (f, v));
        if t.objs.list().iter().any(|&o| matches!(self.obj(o).kind, OKind::Typed(_))) {
            self.coerce(&x, (f, v));
        }
        self.set_under(&t, &k, &x, define, Some((base, index)), (f, v));
    }
    /// Writes a value under any of the names that a key can be. `at` tells which values the object and the key are.
    pub(super) fn set_under(&mut self, t: &Ty, k: &Ty, x: &Ty, define: bool, at: Option<(V, V)>, r: Reader) {
        let names = self.names_in(k);
        for &o in t.objs.list() {
            let kind = self.obj(o).kind;
            let list = matches!(kind, OKind::Array | OKind::Typed(_));
            if kind == OKind::Array && k.may(NUM) {
                let inside = at.is_some_and(|(base, index)| self.inside(r.0, o, base, index, r));
                self.objs[o as usize].beside |= !k.num.position() && !inside;
                let n = self.obj(o).tuple.as_ref().map(|t| t.len());
                match (n, k.num.single()) {
                    (Some(n), Some(i)) if i >= 0.0 && i.fract() == 0.0 && (i as usize) < n => {
                        let mut c = std::mem::take(&mut self.objs[o as usize].tuple.as_mut().unwrap()[i as usize]);
                        self.grow(&mut c, x);
                        self.objs[o as usize].tuple.as_mut().unwrap()[i as usize] = c;
                    }
                    _ if self.p.fns[r.0 as usize].ours || inside => self.blur(o),
                    _ => {
                        self.resize(o);
                        self.punch(o);
                    }
                }
                self.elem_write(o, x);
            }
            match &names {
                // An object that starts with nothing and gets many names is better off as a table.
                Some(names) if list || !k.may(NUM) && (names.len() <= FEW || !self.starts_empty(o)) => {
                    for &n in names {
                        if !list || !self.p.atoms.is_index(n) {
                            // A name that isn't a position is a property like any other.
                            self.set_prop(o, n, x, define, r);
                        } else if kind == OKind::Array {
                            self.resize(o);
                            self.punch(o);
                            self.elem_write(o, x);
                        }
                    }
                }
                _ => {
                    if kind == OKind::Array {
                        // The name can be `length`.
                        self.objs[o as usize].beside = true;
                        self.resize(o);
                        self.punch(o);
                        self.shrink(o);
                    }
                    if define { self.make_dict(o, x) } else { self.set_any(o, x, r) }
                }
            }
        }
    }
    /// What a copy finds at the positions of lists and texts, which it gives their numbers as names.
    pub(super) fn at_positions(&mut self, from: &Ty, r: Reader) -> Ty {
        let text = from.may(STR) && (from.strs.any() || from.strs.list().iter().any(|&a| !self.p.atoms.bytes(a).is_empty()));
        let lists: Vec<Obj> = from.objs.list().iter().copied().filter(|&o| matches!(self.obj(o).kind, OKind::Array | OKind::Typed(_))).collect();
        lists.into_iter().fold(if text { Ty::string() } else { Ty::none() }, |t, o| t.join(&self.elems(o, r).drop(EMPTY)))
    }
    fn copy_props(&mut self, to: Obj, from: &Ty, skip: &[Atom], r: Reader) {
        let (srcs, items) = (from.objs.list().to_vec(), self.at_positions(from, r));
        if !items.is_none() {
            self.make_dict(to, &items);
        }
        // Whatever isn't an object has no properties with other names.
        let mut every: Option<Vec<Atom>> = if from.only(OBJ) { None } else { Some(vec![]) };
        let mut all = vec![];
        for &s in &srcs {
            let props = self.all_props(s, r);
            let has = |n: &Atom| &self.obj(s).props[n];
            let here: Vec<Atom> = props.iter().map(|p| p.0).filter(|n| has(n).always && has(n).plain()).collect();
            every = Some(match every {
                None => here,
                Some(e) => e.into_iter().filter(|n| here.contains(n)).collect(),
            });
            all.extend(props.into_iter().filter(|p| self.obj(s).props[&p.0].listed()));
            if self.obj(s).dict || self.obj(s).kind == OKind::Json {
                let t = self.elem_read(s, r);
                self.make_dict(to, &t);
            }
        }
        if let Some(name) = self.p.iterator {
            // This one is copied, though nothing lists it.
            for &s in &srcs {
                if let Some(t) = self.obj(s).props.get(&name).filter(|p| p.exists).map(|p| p.cell.ty.clone()) {
                    all.push((name, t));
                }
            }
        }
        let every = every.unwrap_or_default();
        for (name, t) in all {
            if skip.contains(&name) {
                continue;
            }
            let had = self.obj(to).props.get(&name).is_some_and(|p| p.exists);
            if every.contains(&name) && !had {
                self.born(to, name);
            }
            self.put(to, name, &t);
            if !every.contains(&name) && !had && !self.written(to, name) {
                self.lose(to, name);
            }
        }
        // Something that was always there may not be, now that there are more sources.
        for (name, p) in self.obj(to).props.clone() {
            let has = |q: &Prop| q.exists && (q.listed() || Some(name) == self.p.iterator);
            let copied = !self.is_private(name) && srcs.iter().any(|&s| self.obj(s).props.get(&name).is_some_and(has));
            if copied && p.always && !every.contains(&name) && !skip.contains(&name) && !self.written(to, name) {
                self.lose(to, name);
            }
        }
    }
    /// Does the object literal itself write this name?
    fn written(&self, o: Obj, name: Atom) -> bool {
        let (f, v) = self.obj(o).site;
        let f = &self.p.fns[f as usize];
        matches!(f.op(v), Op::NewObj(n) if n.contains(&name)) || f.insts.iter().any(|i| i.op == Op::DefProp(name) && i.a[0] == v)
    }

    pub(super) fn eval(&mut self, f: FnId, v: V) -> Ty {
        let inst = self.p.fns[f as usize].insts[v as usize].clone();
        let a = &inst.a;
        let r: Reader = (f, v);
        let arg = |x: &Self, i: usize| x.ty(f, a[i]).clone();
        // Nothing flows until every operand has a value, except where noted.
        let strict = !matches!(inst.op, Op::Phi | Op::Call | Op::CallSpread | Op::New | Op::NewSpread | Op::Closure(_) | Op::Class(_) | Op::SuperCall | Op::SuperSpread);
        if strict && a.iter().any(|&x| self.ty(f, x).is_none()) {
            return Ty::none();
        }
        match inst.op {
            Op::Num(n) => Ty::num(Num::constant(n.get())),
            Op::Str(s) => Ty::str(s),
            Op::Undef => Ty::kinds(UNDEF),
            Op::Null => Ty::kinds(NULL),
            Op::Bool(b) => Ty::boolean(b),
            Op::Empty => Ty::kinds(EMPTY),
            Op::Phi => {
                let b = self.fns[f as usize].block_of[v as usize];
                let preds = self.p.fns[f as usize].b(b).preds.clone();
                let mut t = Ty::none();
                for (&x, &p) in a.iter().zip(&preds) {
                    if self.fns[f as usize].edges.contains(&(p, b)) {
                        t = t.join(self.ty(f, x));
                    }
                }
                t
            }
            Op::Copy => arg(self, 0),
            Op::Refine(k) => {
                let t = arg(self, 0);
                let mut o = a.get(1).map(|&x| self.ty(f, x).clone());
                if let Rk::Plus(j) | Rk::Minus(j) | Rk::From(j) = &k {
                    let (p, q) = (o.unwrap(), self.ty(f, a[2]).clone());
                    if t.is_none() || p.is_none() || q.is_none() {
                        return Ty::none();
                    }
                    if !(t.only(NUM) && t.num.int && p.only(NUM) && q.only(NUM)) {
                        return t;
                    }
                    let Some(n) = refine::apart(&k, &p.num, &q.num) else { return t };
                    o = Some(Ty::num(n));
                    return self.refine(&t, j, o, r);
                }
                self.refine(&t, &k, o, r)
            }
            Op::Param(i) => {
                let c = &mut self.fns[f as usize].params[i as usize];
                Self::note(c, r);
                c.ty.clone()
            }
            Op::This => {
                let c = &mut self.fns[f as usize].this;
                Self::note(c, r);
                c.ty.clone()
            }
            Op::SelfFn => Ty::obj(self.single(OKind::Function(f))),
            Op::Rest(n) => {
                let o = self.at(f, v, 0, OKind::Array);
                if self.fns[f as usize].rest.replace((n, o)).is_none() {
                    self.resize(o);
                    let c = self.fns[f as usize].callers.clone();
                    self.wake(c);
                }
                Ty::obj(o)
            }
            Op::SlotStore(n) => {
                let t = arg(self, 0);
                let mut c = std::mem::take(&mut self.fns[f as usize].slots[n as usize]);
                self.grow(&mut c, &t);
                self.fns[f as usize].slots[n as usize] = c;
                Ty::none()
            }
            Op::SlotLoad(n) => {
                let c = &mut self.fns[f as usize].slots[n as usize];
                Self::note(c, r);
                c.ty.clone()
            }
            Op::Caught => self.caught(r),
            Op::GetGlobal(g) => {
                let c = &mut self.globals[g as usize];
                Self::note(c, r);
                let t = c.ty.clone();
                if self.p.globals[g as usize].constant { t } else { t.join(&self.unset_global(g)) }
            }
            Op::SetGlobal(g) | Op::InitGlobal(g) => {
                let t = arg(self, 0);
                let mut c = std::mem::take(&mut self.globals[g as usize]);
                self.grow(&mut c, &t);
                self.globals[g as usize] = c;
                Ty::none()
            }
            Op::NewCell => {
                let o = self.at(f, v, 0, OKind::Cell);
                let t = arg(self, 0);
                self.elem_write(o, &t);
                Ty::obj(o)
            }
            Op::GetCell => {
                let mut t = Ty::none();
                for &o in arg(self, 0).objs.list() {
                    t = t.join(&self.elem_read(o, r));
                }
                t
            }
            Op::SetCell => {
                let t = arg(self, 1);
                for &o in arg(self, 0).objs.list() {
                    self.elem_write(o, &t);
                }
                Ty::none()
            }
            Op::CheckInit(_) => arg(self, 0).drop(EMPTY),
            Op::Capture(i) => {
                let c = &mut self.fns[f as usize].caps;
                if c.len() <= i as usize {
                    c.resize_with(i as usize + 1, Cell::default);
                }
                Self::note(&mut c[i as usize], r);
                c[i as usize].ty.clone()
            }
            Op::Closure(g) => {
                let t: Vec<Ty> = a.iter().map(|&x| self.ty(f, x).clone()).collect();
                self.capture(g, &t);
                self.fns[g as usize].once = self.once(f, v);
                Ty::obj(self.single(OKind::Function(g)))
            }
            Op::Class(c) => {
                self.p.classes[c as usize].once = self.once(f, v);
                self.class(f, c, a)
            }
            Op::ForInHas => Ty::kinds(BOOL),
            Op::DefMethod(name, kind, beside) => {
                let t = arg(self, 1);
                for &o in arg(self, 0).objs.list() {
                    self.own_accessor(o, name, kind, &t, r);
                    self.objs[o as usize].props[&name].beside[kind as usize - 1] = beside;
                }
                Ty::none()
            }
            Op::NewObj(names) => {
                let o = self.at(f, v, 0, OKind::Literal);
                for (i, &n) in names.iter().enumerate() {
                    self.born(o, n);
                    let t = arg(self, i);
                    self.put(o, n, &t);
                }
                Ty::obj(o)
            }
            Op::CopyProps => {
                let from = arg(self, 1);
                for &o in arg(self, 0).objs.list() {
                    self.copy_props(o, &from, &[], r);
                }
                Ty::none()
            }
            Op::ObjRest(skip) => {
                let o = self.at(f, v, 0, OKind::Literal);
                let from = arg(self, 0);
                self.copy_props(o, &from, &skip, r);
                if a.len() > 1 {
                    let k = arg(self, 1).objs.list().iter().fold(Ty::none(), |k, &a| k.join(&self.elems(a, r)));
                    self.lose_any(o, &k, r);
                }
                Ty::obj(o)
            }
            Op::GetProp(name) => {
                let t = arg(self, 0);
                self.get_prop(&t, name, r)
            }
            Op::SetProp(name) | Op::DefProp(name) => {
                let (o, t) = (arg(self, 0), arg(self, 1));
                // Only what is certain to be wrong is refused here. The rest is checked when it runs.
                if !self.is_private(name) && o.only(OBJ) && !o.objs.list().is_empty() && o.objs.list().iter().all(|&o| self.closed(o, name) && matches!(self.obj(o).kind, OKind::Iter | OKind::Generator(_) | OKind::Builtin(_))) {
                    let what = format!("a property `{}` on a built-in object", self.p.atoms.get(name));
                    self.unsupported(f, v, &what);
                }
                // Nothing sees an object literal before all of it is there.
                let literal = matches!(inst.op, Op::DefProp(_)) && matches!(self.p.fns[f as usize].op(a[0]), Op::NewObj(_));
                for &o in o.objs.list() {
                    if literal {
                        self.born(o, name);
                    } else if matches!(inst.op, Op::DefProp(_)) && self.obj(o).error && matches!(&self.p.atoms.get(name)[..], "message" | "stack") {
                        self.guard(o, name);
                    }
                    self.set_prop(o, name, &t, matches!(inst.op, Op::DefProp(_)), r);
                }
                Ty::none()
            }
            Op::Made => arg(self, 0),
            Op::SuperGet(name) => {
                let (c, fixed) = self.class_of(f);
                let mut out = Ty::none();
                Self::note(&mut self.parents[c as usize], r);
                for &p in self.parents[c as usize].ty.clone().objs.list() {
                    if let OKind::Class(p) = self.obj(p).kind {
                        let proto = self.single(if fixed { OKind::Class(p) } else { OKind::Proto(p) });
                        for &o in arg(self, 0).objs.list() {
                            out = out.join(&self.obj_prop(proto, name, o, r));
                        }
                    }
                }
                out
            }
            Op::GetElem => self.get_elem(f, v, a[0], a[1]),
            Op::SetElem | Op::DefElem => {
                self.set_elem(f, v, a[0], a[1], a[2], inst.op == Op::DefElem);
                Ty::none()
            }
            Op::DelProp(name) => {
                for &o in arg(self, 0).objs.list() {
                    self.lose(o, name);
                }
                Ty::kinds(BOOL)
            }
            Op::DelElem => {
                let k = arg(self, 1);
                self.coerce(&k, r);
                for &o in arg(self, 0).objs.list() {
                    if self.obj(o).kind == OKind::Array {
                        self.resize(o);
                        self.punch(o);
                        self.gap(o);
                    }
                    self.lose_any(o, &k, r);
                }
                Ty::kinds(BOOL)
            }
            Op::NewArr => {
                let o = self.at(f, v, 0, OKind::Array);
                let t: Vec<Ty> = a.iter().map(|&x| self.ty(f, x).clone()).collect();
                self.array_of(o, &t);
                Ty::obj(o)
            }
            Op::ArrPush => {
                let t = arg(self, 1);
                for &o in arg(self, 0).objs.list() {
                    self.resize(o);
                    self.elem_write(o, &t);
                }
                Ty::none()
            }
            Op::ArrSpread => {
                let from = arg(self, 1);
                let t = self.iterated(&from, r);
                for &o in arg(self, 0).objs.list() {
                    self.resize(o);
                    self.elem_write(o, &t);
                }
                Ty::none()
            }
            Op::Bin(op) => {
                let (x, y) = (arg(self, 0), arg(self, 1));
                if !matches!(op, BinOp::SEq | BinOp::SNe | BinOp::InstanceOf) {
                    self.coerce(&x, r);
                    self.coerce(&y, r);
                }
                if op == BinOp::In && self.sure_index(f, a[0], a[1], r) {
                    return Ty::boolean(true);
                }
                if let (BinOp::Add, Some(t)) = (op, self.known_sum(&x, &y)) {
                    return t;
                }
                self.binary(op, &x, &y)
            }
            Op::Un(op) => {
                let t = arg(self, 0);
                if !matches!(op, UnOp::Not | UnOp::TypeOf) {
                    self.coerce(&t, r);
                }
                self.unary(op, &t)
            }
            Op::Call => {
                let args: Vec<Ty> = a[2..].iter().map(|&x| self.ty(f, x).clone()).collect();
                if args.iter().any(|t| t.is_none()) {
                    return Ty::none();
                }
                let this = arg(self, 1);
                let g = arg(self, 0);
                if let Some(t) = self.known_call(&g, &this, &args, r) {
                    return t;
                }
                // A method is looked up in the object it's called on, so each function sees only the objects it
                // was found in. There's no method in `undefined`, so by now it's something else.
                let g = &self.p.fns[f as usize];
                if let Op::GetProp(name) = *g.op(a[0]) {
                    let own = this.drop(NULLISH);
                    if g.args(a[0])[0] == a[1] && own.only(OBJ) && !own.objs.any() {
                        let mut out = Ty::none();
                        for &o in own.objs.list() {
                            let m = self.obj_prop(o, name, o, r);
                            out = out.join(&self.call_value(&m, &Ty::obj(o), &args, r));
                        }
                        return out;
                    }
                }
                let t = arg(self, 0);
                self.call_value(&t, &this, &args, r)
            }
            Op::Items => {
                // What comes after this has something to go over.
                let t = Some(arg(self, 0).drop(NULLISH)).filter(|t| !t.is_none()).unwrap_or(arg(self, 0));
                if self.only_arrays(&t) {
                    return t;
                }
                let items = self.iterated(&t, r);
                let arr = self.at(f, v, 0, OKind::Array);
                self.resize(arr);
                self.elem_write(arr, &items);
                Ty::obj(arr)
            }
            Op::CallSpread => {
                let n = a.len() - 1;
                let first: Vec<Ty> = a[2..n].iter().map(|&x| self.ty(f, x).clone()).collect();
                let (g, this, list) = (arg(self, 0), arg(self, 1), arg(self, n));
                if list.is_none() || first.iter().any(|t| t.is_none()) {
                    return Ty::none();
                }
                self.call_with_items(&g, &this, first, &list, r)
            }
            Op::New => {
                let args: Vec<Ty> = a[1..].iter().map(|&x| self.ty(f, x).clone()).collect();
                if args.iter().any(|t| t.is_none()) {
                    return Ty::none();
                }
                let mut out = Ty::none();
                for &o in arg(self, 0).objs.list() {
                    out = out.join(&match self.obj(o).kind {
                        OKind::Class(c) => {
                            let i = self.instance(c, r);
                            let t = self.call_fn(self.p.classes[c as usize].ctor, &Ty::obj(i), &args, r);
                            t.keep(OBJ).join(&Ty::obj(i))
                        }
                        OKind::Builtin(b) => self.new_builtin(b, &args, r),
                        OKind::Function(_) => self.unsupported(f, v, "`new` on a plain function"),
                        _ => Ty::none(),
                    });
                }
                out
            }
            Op::NewSpread => {
                let n = a.len() - 1;
                let (first, list) = (a[1..n].iter().map(|&x| self.ty(f, x).clone()).collect::<Vec<Ty>>(), arg(self, n));
                if list.is_none() || first.iter().any(|t| t.is_none()) {
                    return Ty::none();
                }
                let mut out = Ty::none();
                for &o in arg(self, 0).objs.list() {
                    out = out.join(&match self.obj(o).kind {
                        OKind::Class(c) => {
                            let i = self.instance(c, r);
                            let t = self.call_fn_with_items(self.p.classes[c as usize].ctor, &Ty::obj(i), first.clone(), &list, r);
                            t.keep(OBJ).join(&Ty::obj(i))
                        }
                        OKind::Builtin(_) => self.unsupported(f, v, "`new` on a built-in class with a spread argument"),
                        OKind::Function(_) => self.unsupported(f, v, "`new` on a plain function"),
                        _ => Ty::none(),
                    });
                }
                out
            }
            Op::SuperCall | Op::SuperForward | Op::SuperSpread => {
                let c = self.class_of(f).0;
                let this = arg(self, 0);
                let more = if inst.op == Op::SuperSpread { Some(arg(self, a.len() - 1)) } else { None };
                Self::note(&mut self.parents[c as usize], r);
                let parents = self.parents[c as usize].ty.clone();
                if parents.objs.list().len() > 1 && parents.objs.list().iter().any(|&p| matches!(self.obj(p).kind, OKind::Builtin(_))) {
                    return self.unsupported(f, v, "a class with several possible parents, one of them built in");
                }
                for &p in parents.objs.list() {
                    let g = match self.obj(p).kind {
                        OKind::Class(p) => Some(self.p.classes[p as usize].ctor),
                        OKind::Builtin(b) if error_kind(b).is_some() => None,
                        _ => {
                            self.unsupported(f, v, "extending something other than `Error` or a class in the program");
                            continue;
                        }
                    };
                    let args: Vec<Ty> = if inst.op != Op::SuperForward {
                        a[1..a.len() - more.is_some() as usize].iter().map(|&x| self.ty(f, x).clone()).collect()
                    } else {
                        // Takes as many arguments as the parent does, and passes them on.
                        let n = g.map_or(2, |g| {
                            self.reach(g);
                            self.p.fns[g as usize].nparams
                        });
                        let n = n.max(self.p.fns[f as usize].nparams);
                        self.p.fns[f as usize].nparams = n;
                        let x = &mut self.fns[f as usize];
                        if x.params.len() < n as usize {
                            x.params.resize_with(n as usize, Cell::default);
                            let c = x.callers.clone();
                            self.wake(c);
                        }
                        // What its rest parameter takes is collected before this function runs.
                        if let Some(rest) = g.and_then(|g| self.fns[g as usize].rest) {
                            if self.fns[f as usize].rest.replace(rest).is_none() {
                                let c = self.fns[f as usize].callers.clone();
                                self.wake(c);
                            }
                        }
                        self.fns[f as usize].params.iter_mut().map(|c| {
                            Self::note(c, r);
                            c.ty.clone()
                        }).collect()
                    };
                    if args.iter().any(|t| t.is_none()) || more.as_ref().is_some_and(|t| t.is_none()) {
                        return Ty::none();
                    }
                    let mut args = args;
                    if let (Some(list), None) = (&more, g) {
                        let each = list.objs.list().iter().fold(Ty::kinds(UNDEF), |t, &o| t.join(&self.elems(o, r)));
                        args.resize(args.len() + 2, each);
                    }
                    match g {
                        Some(g) if more.is_some() => drop(self.call_fn_with_items(g, &this, args, more.as_ref().unwrap(), r)),
                        Some(g) => drop(self.call_fn(g, &this, &args, r)),
                        None => {
                            args.first().into_iter().for_each(|m| self.coerce(m, r));
                            let kind = parents.objs.list().iter().find_map(|&p| if let OKind::Builtin(b) = self.obj(p).kind { error_kind(b) } else { None });
                            this.objs.list().iter().for_each(|&o| self.init_error(o, kind.unwrap() as usize, &args));
                            self.cause(&this, &args, r);
                        }
                    }
                }
                this
            }
            Op::Builtin(b) => Ty::obj(self.single(OKind::Builtin(b))),
            Op::NoName(_) => Ty::none(),
            Op::Regex(s, g) => {
                let p = self.p.pattern(s, g).ok();
                self.regex(r, p)
            }
            Op::IterInit => {
                let t = arg(self, 0);
                // Arrays are walked by position, and so are strings, as arrays of their characters. If the value
                // may also be a collection, everything goes through an iterator. Anything else throws.
                let arrays: Vec<Obj> = t.objs.list().iter().copied().filter(|&o| matches!(self.obj(o).kind, OKind::Array | OKind::Typed(_))).collect();
                let mut out = Ty::none();
                for &o in t.objs.list() {
                    out = out.join(&match self.obj(o).kind {
                        OKind::Iter | OKind::Generator(_) => Ty::obj(o),
                        k @ (OKind::Map | OKind::Set) => self.iterator(o, if k == OKind::Map { 2 } else { 0 }, r),
                        _ => continue,
                    });
                }
                if out.is_none() {
                    if t.may(STR) {
                        let o = self.at(f, v, 0, OKind::Array);
                        self.resize(o);
                        self.elem_write(o, &Ty::string());
                        out = Ty::obj(o);
                    }
                    return arrays.iter().fold(out, |t, &o| t.join(&Ty::obj(o)));
                }
                if !arrays.is_empty() || t.may(STR) {
                    let it = self.at(f, v, 8, OKind::Iter);
                    self.objs[it as usize].over = vec![(NO_OBJ, 0)];
                    for o in arrays {
                        let e = self.elems(o, r);
                        self.elem_write(it, &e);
                    }
                    if t.may(STR) {
                        self.elem_write(it, &Ty::string());
                    }
                    out = out.join(&Ty::obj(it));
                }
                out
            }
            Op::IterDone => {
                let sent = a.get(2).map_or(Ty::kinds(UNDEF), |&x| self.ty(f, x).clone());
                self.advance(&arg(self, 0), &sent, 0, r)
            }
            Op::IterThrow | Op::IterReturn => {
                let (t, sent) = (arg(self, 0), arg(self, 1));
                let ours = t.objs.filter(|o| matches!(self.obj(o).kind, OKind::Generator(_)));
                let other = ours != t.objs || !t.only(OBJ);
                let mode = if inst.op == Op::IterThrow { 1 } else { 2 };
                if other {
                    // The runtime does it for all of them.
                    self.enter_from_runtime(&t, mode);
                }
                let out = self.advance(&Ty { objs: ours, ..Ty::kinds(OBJ) }, &sent, mode, r);
                if other && inst.op == Op::IterReturn { out.join(&Ty::boolean(true)) } else { out }
            }
            Op::IterClose | Op::IterFail => {
                let t = arg(self, 0);
                self.finish(&t, r);
                Ty::none()
            }
            Op::IterResult => {
                let t = arg(self, 0);
                t.objs.list().iter().fold(Ty::none(), |out, &o| out.join(&match self.obj(o).kind {
                    OKind::Generator(g) => self.take(o, self.p.fns[g as usize].halves.as_ref().unwrap().result(), r),
                    _ => arg(self, 1),
                })).join(&if t.only(OBJ) { Ty::none() } else { arg(self, 1) })
            }
            Op::IterValue => {
                let t = arg(self, 0);
                if !t.only(STR) {
                    let readers = std::mem::take(&mut self.points);
                    self.wake(readers);
                }
                self.items(&t, r)
            }
            Op::Frame(names) => {
                let g = self.p.fns[f as usize].halves.clone().unwrap();
                let o = self.single(OKind::Generator(g.resume));
                g.names.iter().for_each(|&n| self.born(o, n));
                for (i, &n) in names.iter().enumerate() {
                    let t = arg(self, i);
                    self.put(o, n, &t);
                }
                Ty::obj(o)
            }
            Op::Keep(n) => {
                let t = arg(self, 1);
                for &o in arg(self, 0).objs.list() {
                    self.put(o, n, &t);
                }
                Ty::none()
            }
            Op::Take(n) => arg(self, 0).objs.list().iter().fold(Ty::none(), |t, &o| t.join(&self.take(o, n, r))),
            Op::Begin | Op::Fail => {
                let g = self.p.fns[f as usize].halves.clone().unwrap();
                for &o in arg(self, 0).objs.list() {
                    // Whether anyone can see that it's running is worked out later.
                    self.put(o, g.state(), &Ty::num(Num::ints(g.done as f64, g.done as f64 + 1.0)));
                }
                Ty::none()
            }
            Op::IterTake => {
                let t = arg(self, 0);
                if t.only(OBJ) && t.objs.list().iter().all(|&o| self.obj(o).kind == OKind::Array) {
                    return self.get_elem(f, v, a[0], a[1]);
                }
                self.advance(&t, &Ty::kinds(UNDEF), 0, r);
                self.items(&t, r).join(&Ty::kinds(UNDEF))
            }
            Op::IterRest => {
                let t = arg(self, 0);
                let t = self.iterated(&t, r);
                let o = self.at(f, v, 0, OKind::Array);
                self.resize(o);
                self.elem_write(o, &t);
                Ty::obj(o)
            }
            Op::ForInKeys => {
                let arr = self.at(f, v, 0, OKind::Array);
                self.resize(arr);
                for &o in arg(self, 0).objs.list() {
                    let t = self.key_names(o, r);
                    self.elem_write(arr, &t);
                }
                if arg(self, 0).may(STR) {
                    self.elem_write(arr, &Ty::string());
                }
                Ty::obj(arr)
            }
            Op::Ready => Ty::kinds(BOOL),
            Op::Settled => {
                let t = arg(self, 0);
                self.settled(&t, r)
            }
            Op::Park(n) => {
                let t = arg(self, 1);
                let t = self.settled(&t, r);
                for &o in arg(self, 0).objs.list() {
                    let mut c = std::mem::take(&mut self.objs[o as usize].props.entry(n).or_default().cell);
                    self.grow(&mut c, &t);
                    self.objs[o as usize].props[&n].cell = c;
                }
                // The runtime goes on with it, and `Sent` knows better than the parameter what it gets.
                self.fns[f as usize].escapes = true;
                self.param(f, 1, &Ty::any());
                self.param(f, 2, &Ty::num(Num::ints(1.0, 2.0)));
                Ty::none()
            }
            Op::Sent(n) => arg(self, 0).objs.list().iter().fold(Ty::none(), |t, &o| t.join(&self.take(o, n, r))),
            Op::Step => {
                let g = self.p.fns[f as usize].halves.clone().unwrap();
                // The program's own code can go on at once, because its caller has nothing left to do.
                let how = if f == 0 { Ty::num(Num::constant(1.0)) } else { arg(self, 1) };
                self.call_fn(g.resume, &Ty::kinds(UNDEF), &[arg(self, 0), Ty::kinds(UNDEF), how], r)
            }
            Op::May => Ty::num(Num::ints(0.0, ibex4_abi::vm::DEEPEST as f64)),
            Op::NewPromise => Ty::obj(self.at(f, v, 0, OKind::Promise)),
            Op::Resolve => {
                let (p, x) = (arg(self, 0), arg(self, 1));
                self.fulfill(&p, &x, r);
                Ty::none()
            }
            Op::Reject => {
                let t = arg(self, 1);
                self.raise(&t);
                Ty::none()
            }
            _ => Ty::none(),
        }
    }
    /// What a variable that isn't constant holds before anything is assigned.
    fn unset_global(&self, g: u32) -> Ty {
        let declared = !self.p.globals[g as usize].name.is_empty() && self.p.globals[g as usize].declared;
        if declared { Ty::none() } else { Ty::kinds(UNDEF) }
    }
    /// The names a loop over an object's properties can see.
    pub(super) fn key_names(&mut self, o: Obj, r: Reader) -> Ty {
        if self.obj(o).dict || self.obj(o).kind == OKind::Json || matches!(self.obj(o).kind, OKind::Array | OKind::Typed(_)) {
            let _ = self.all_props(o, r);
            return Ty::string();
        }
        self.all_props(o, r).into_iter().fold(Ty::none(), |t, (n, _)| t.join(&Ty::str(n)))
    }
    pub fn class_of(&self, f: FnId) -> (u32, bool) {
        self.p.fns[f as usize].class.expect("only code in a class can use `super`")
    }
    fn capture(&mut self, g: FnId, t: &[Ty]) {
        for (i, t) in t.iter().enumerate() {
            if self.fns[g as usize].caps.len() <= i {
                self.fns[g as usize].caps.resize_with(i + 1, Cell::default);
            }
            let mut c = std::mem::take(&mut self.fns[g as usize].caps[i]);
            self.grow(&mut c, t);
            self.fns[g as usize].caps[i] = c;
        }
    }
    fn accessor(&mut self, o: Obj, name: Atom, kind: u8, t: &Ty) {
        if kind == 0 {
            self.born(o, name);
            return self.put(o, name, t);
        }
        let p = self.objs[o as usize].props.entry(name).or_default();
        p.exists = true;
        let slot = if kind == 1 { &mut p.get } else { &mut p.set };
        let new = slot.clone().unwrap_or(Ty::none()).join(t);
        if slot.as_ref() != Some(&new) {
            *slot = Some(new);
            self.tell(o, name);
        }
    }
    /// Gives an object itself a getter (1) or a setter (2).
    pub(super) fn own_accessor(&mut self, o: Obj, name: Atom, kind: u8, t: &Ty, r: Reader) {
        // Whatever goes over the properties sees what the getter gives.
        let x = if kind == 1 { self.call_from_runtime(t, &Ty::obj(o), &[], r) } else { Ty::kinds(UNDEF) };
        for &g in t.objs.list() {
            if let OKind::Function(g) = self.obj(g).kind {
                self.fns[g as usize].escapes = true;
            }
        }
        self.accessor(o, name, kind, t);
        // Something under a name that isn't known here can take its place.
        if self.obj(o).dict { self.put(o, name, &x) } else { self.hold(o, name, &x) }
    }
    /// A store under a name that may be any runs any setter.
    pub(super) fn set_any(&mut self, o: Obj, t: &Ty, r: Reader) {
        self.make_dict(o, t);
        let mut at = Some(o);
        while let Some(p) = at {
            for (name, _) in self.all_props(p, r) {
                if let Some(s) = self.obj(p).props[&name].set.clone() {
                    self.call_value(&s, &Ty::obj(o), std::slice::from_ref(t), r);
                }
            }
            at = self.obj(p).proto;
        }
    }
    fn class(&mut self, f: FnId, c: u32, a: &[V]) -> Ty {
        let info = &self.p.classes[c as usize];
        let (ctor, nctor) = (info.ctor, info.ctor_caps as usize);
        let methods: Vec<(Atom, u8, bool, FnId, usize)> = info.methods.iter().map(|m| (m.name, m.kind, m.is_static, m.f, m.caps as usize)).collect();
        let t: Vec<Ty> = a.iter().map(|&x| self.ty(f, x).clone()).collect();
        let mut at = 0;
        let (cls, proto) = (self.single(OKind::Class(c)), self.single(OKind::Proto(c)));
        if info_parent(&self.p, c) {
            let mut p = std::mem::take(&mut self.parents[c as usize]);
            self.grow(&mut p, &t[0]);
            self.parents[c as usize] = p;
            at = 1;
            for &p in t[0].objs.list() {
                if let OKind::Class(p) = self.obj(p).kind {
                    self.objs[cls as usize].proto = Some(self.single(OKind::Class(p)));
                    let up = self.single(OKind::Proto(p));
                    self.objs[proto as usize].proto = Some(up);
                }
            }
        }
        for n in self.p.classes[c as usize].statics.clone() {
            self.born(cls, n);
        }
        let once = self.p.classes[c as usize].once;
        self.fns[ctor as usize].once = once;
        self.capture(ctor, &t[at..at + nctor]);
        at += nctor;
        for (name, kind, is_static, g, n) in methods {
            self.fns[g as usize].once = once;
            self.capture(g, &t[at..at + n]);
            at += n;
            let m = Ty::obj(self.single(OKind::Function(g)));
            self.accessor(if is_static { cls } else { proto }, name, kind, &m);
        }
        let name = self.atom("constructor");
        self.accessor(proto, name, 0, &Ty::obj(cls));
        self.mark(proto, name, true, false);
        Ty::obj(cls)
    }
    /// The abstract object for a class's instances, with the properties they're born with.
    pub(crate) fn instance(&mut self, c: u32, r: Reader) -> Obj {
        let new = self.find_single(OKind::Instance(c)).is_none();
        let o = self.single(OKind::Instance(c));
        if new {
            self.objs[o as usize].site = r;
            let proto = self.single(OKind::Proto(c));
            self.objs[o as usize].proto = Some(proto);
            // A parent runs first. If it lets anything see the object, only its own properties are sure to be there.
            let mut chain = vec![c];
            while self.p.classes[*chain.last().unwrap() as usize].has_parent {
                let p = &self.parents[*chain.last().unwrap() as usize].ty;
                match p.objs.list() {
                    &[p] => match self.obj(p).kind {
                        OKind::Class(p) => chain.push(p),
                        OKind::Builtin(b) => {
                            self.objs[o as usize].error = error_kind(b).is_some();
                            break;
                        }
                        _ => break,
                    },
                    _ => break,
                }
            }
            // Each with whether it comes after some that only some objects have.
            let mut born: Vec<(Atom, bool)> = vec![];
            let (mut mixed, mut early) = (false, vec![]);
            let [message, _, stack] = ERROR_PROPS.map(|n| self.atom(n));
            let error = self.obj(o).error;
            // Fields that take the place of what an error has. Only the runtime can tell where those are.
            let fields = |n: Atom| error && (n == message || n == stack) && chain.iter().any(|&c| self.p.classes[c as usize].fields.contains(&n));
            let replaced: Vec<Atom> = [message, stack].into_iter().filter(|&n| fields(n)).collect();
            for c in chain.into_iter().rev() {
                let c = &self.p.classes[c as usize];
                let mut now = mixed;
                mixed |= c.mixed;
                for &n in c.born.iter() {
                    if born.iter().any(|p| p.0 == n) {
                        continue;
                    }
                    // Read by the constructor of a parent, for which it isn't there yet.
                    if early.contains(&n) || replaced.contains(&n) {
                        (now, mixed) = (true, true);
                        continue;
                    }
                    born.push((n, now || c.late.contains(&n)));
                }
                if !c.clean {
                    break;
                }
                early.extend(&c.early);
            }
            // What the built-in class gives an error comes first, except what the program's own classes always assign.
            for n in ERROR_PROPS.iter().rev().filter(|_| self.obj(o).error).collect::<Vec<_>>() {
                let a = self.atom(n);
                if *n == "stack" || !born.iter().any(|p| p.0 == a) {
                    self.mark(o, a, false, false);
                }
            }
            let mut after = false;
            for (n, late) in born {
                if late && !self.is_private(n) {
                    self.late.push((o, n));
                }
                if after {
                    self.after.push((o, n));
                }
                after |= error && n == message;
                self.born(o, n);
                self.objs[o as usize].props[&n].assigned = true;
            }
        }
        o
    }

    pub(super) fn binary(&mut self, op: BinOp, x: &Ty, y: &Ty) -> Ty {
        use BinOp::*;
        let numeric = |n: Num| if x.may(BIG) || y.may(BIG) { Ty::num(n).join(&Ty::kinds(BIG)) } else { Ty::num(n) };
        let (a, b) = (num_of(x), num_of(y));
        match op {
            Add => {
                let stringy = STR | OBJ;
                let mut t = if x.only(STR) || y.only(STR) { Ty::none() } else { numeric(add(&a, &b)) };
                if x.may(stringy) || y.may(stringy) {
                    t = t.join(&Ty::string());
                }
                t
            }
            Sub => numeric(sub(&a, &b)),
            Mul => numeric(mul(&a, &b)),
            Div => numeric(div(&a, &b)),
            Mod => numeric(rem(&a, &b)),
            Exp => numeric(Num::ANY),
            And => numeric(bits('&', &a, &b)),
            Or => numeric(bits('|', &a, &b)),
            Xor => numeric(bits('^', &a, &b)),
            Shl => numeric(shift('<', &a, &b)),
            Shr => numeric(shift('>', &a, &b)),
            Ushr => numeric(shift('u', &a, &b)),
            Lt | Le | Gt | Ge => {
                if !x.only(NUM) || !y.only(NUM) || a.nan || b.nan {
                    return Ty::kinds(BOOL);
                }
                let known = match op {
                    Lt => (a.hi < b.lo, a.lo >= b.hi),
                    Le => (a.hi <= b.lo, a.lo > b.hi),
                    Gt => (a.lo > b.hi, a.hi <= b.lo),
                    _ => (a.lo >= b.hi, a.hi < b.lo),
                };
                match known {
                    (true, _) => Ty::boolean(true),
                    (_, true) => Ty::boolean(false),
                    _ => Ty::kinds(BOOL),
                }
            }
            SEq | SNe | Eq | Ne => {
                let strict = matches!(op, SEq | SNe);
                let same = if strict {
                    same(x, y)
                } else if x.only(NULLISH) || y.only(NULLISH) {
                    // Only null and undefined equal each other loosely.
                    let other = if x.only(NULLISH) { y } else { x };
                    if other.only(NULLISH) { Some(true) } else if !other.may(NULLISH) { Some(false) } else { None }
                } else if x.k == y.k {
                    same(x, y)
                } else {
                    None
                };
                match same {
                    Some(s) => Ty::boolean(s == matches!(op, SEq | Eq)),
                    None => Ty::kinds(BOOL),
                }
            }
            In | InstanceOf => Ty::kinds(BOOL),
        }
    }
    /// Whatever property this key names may be missing from now on.
    fn lose_any(&mut self, o: Obj, k: &Ty, r: Reader) {
        for (n, _) in self.all_props(o, r) {
            if !k.may(STR) || k.strs.has(n) {
                self.lose(o, n);
            }
        }
    }
    pub(super) fn unary(&mut self, op: UnOp, t: &Ty) -> Ty {
        let n = num_of(t);
        let big = |x: Ty| if t.may(BIG) { x.join(&Ty::kinds(BIG)) } else { x };
        match op {
            UnOp::Neg => big(Ty::num(neg(&n))),
            UnOp::Plus => Ty::num(n),
            UnOp::ToNumeric => big(Ty::num(n)),
            UnOp::Inc => big(Ty::num(add(&n, &Num::constant(1.0)))),
            UnOp::Dec => big(Ty::num(sub(&n, &Num::constant(1.0)))),
            UnOp::BitNot => big(Ty::num({
                let n = to_i32(&n);
                Num::ints(-1.0 - n.hi, -1.0 - n.lo)
            })),
            UnOp::Not => match t.truth() {
                Some(b) => Ty::boolean(!b),
                None => Ty::kinds(BOOL),
            },
            UnOp::TypeOf => {
                let mut out = Ty::none();
                let calls = t.objs.list().iter().filter(|&&o| self.callable(o)).count();
                let mut names = vec![];
                for (k, n) in [(UNDEF, "undefined"), (NULL, "object"), (BOOL, "boolean"), (NUM, "number"), (STR, "string"), (SYM, "symbol"), (BIG, "bigint")] {
                    if t.may(k) {
                        names.push(n);
                    }
                }
                if calls > 0 || t.objs.any() {
                    names.push("function");
                }
                if calls < t.objs.list().len() || t.objs.any() {
                    names.push("object");
                }
                for n in names {
                    let a = self.atom(n);
                    out = out.join(&Ty::str(a));
                }
                out
            }
            UnOp::ToStr => if t.only(STR) { t.clone() } else { Ty::string() },
            UnOp::ToKey => if t.may(OBJ) { t.drop(OBJ).join(&Ty::string()) } else { t.clone() },
        }
    }
}
/// Every error object has these, though they aren't listed.
pub const ERROR_PROPS: [&str; 3] = ["message", "name", "stack"];
/// Which of the runtime's kinds of error a built-in constructor makes.
pub fn error_kind(b: Bi) -> Option<i64> {
    ibex4_abi::ERRORS.iter().position(|n| *n == b.name()).map(|i| i as i64)
}
fn info_parent(p: &Program, c: u32) -> bool {
    p.classes[c as usize].has_parent
}
/// Are two values always equal, or never?
fn same(x: &Ty, y: &Ty) -> Option<bool> {
    let both = x.k & y.k;
    let nums = both & NUM != 0 && x.num.lo <= y.num.hi && y.num.lo <= x.num.hi;
    let strs = both & STR != 0 && (x.strs.any() || y.strs.any() || x.strs.list().iter().any(|&a| y.strs.has(a)));
    let objs = both & OBJ != 0 && (x.objs.any() || y.objs.any() || x.objs.list().iter().any(|&a| y.objs.has(a)));
    if both & (UNDEF | NULL | BOOL | SYM | BIG | EMPTY) == 0 && !nums && !strs && !objs {
        return Some(false);
    }
    let one = |t: &Ty| match t.k {
        UNDEF | NULL | TRUE | FALSE => true,
        NUM => t.num.single().is_some_and(|n| !n.is_nan()),
        STR => !t.strs.any() && t.strs.list().len() == 1,
        _ => false,
    };
    if x.k == y.k && one(x) && one(y) { Some(true) } else { None }
}
