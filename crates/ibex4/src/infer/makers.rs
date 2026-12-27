//! What objects inherit from. The instances of a class have one thing there for good. For those that a plain function
//! makes with `new`, and those that `Object.create` makes, it's a property of their own, under a name that nothing else
//! knows. `undefined` there stands for what every object inherits.
//!
//! @ref LLP 0038#4-values-and-objects — a prototype is an object like any other

use super::*;

/// Where a search goes on that finds nothing in an object itself.
#[derive(Clone, Default, Debug)]
pub(crate) struct Above {
    pub objs: Vec<Obj>,
    /// It may go on with what every object of its kind has.
    pub usual: bool,
    /// It may end there.
    pub ends: bool,
}

impl Infer {
    pub fn above(&self, o: Obj) -> Above {
        let x = self.obj(o);
        if let Some(p) = x.proto {
            return Above { objs: vec![p], usual: false, ends: false };
        }
        match x.props.get(&self.p.above).filter(|p| p.exists) {
            Some(p) => Above { objs: p.cell.ty.objs.list().to_vec(), usual: p.cell.ty.may(UNDEF), ends: false },
            None => Above { objs: vec![], usual: !x.rootless, ends: x.rootless },
        }
    }
    /// The same for an instruction that looks again when there's more.
    pub(super) fn climb(&mut self, o: Obj, r: Reader) -> Above {
        let name = self.p.above;
        if let Some(p) = self.objs[o as usize].props.get_mut(&name) {
            Self::note(&mut p.cell, r);
        }
        self.above(o)
    }
    /// An object, and all that it may inherit from.
    pub fn chain(&self, o: Obj) -> Vec<Obj> {
        let (mut all, mut i) = (vec![o], 0);
        while let Some(&x) = all.get(i) {
            i += 1;
            for p in self.above(x).objs {
                if !all.contains(&p) {
                    all.push(p);
                }
            }
        }
        all
    }
    pub(super) fn climb_all(&mut self, o: Obj, r: Reader) -> Vec<Obj> {
        let all = self.chain(o);
        all.iter().for_each(|&x| drop(self.climb(x, r)));
        all
    }
    /// May something that an error inherits from have a property with this name, in place of what the built-in class has?
    pub fn replaces(&self, o: Obj, name: Atom) -> bool {
        self.chain(o)[1..].iter().any(|&p| self.is_open(p, name) || self.obj(p).props.get(&name).is_some_and(|q| q.exists))
    }

    /// Is this a function that `new` can be used with, though it's no class?
    pub fn makes(&self, f: FnId) -> bool {
        let g = &self.p.fns[f as usize];
        g.kind == FnKind::Plain && g.sort == ibex4_abi::FN_PLAIN
    }
    /// The number of the class that such a function is, from when the program first uses it as one or asks for its
    /// prototype.
    pub(super) fn maker(&mut self, f: FnId) -> u32 {
        if let Some(&c) = self.makers.get(&f) {
            return c;
        }
        let c = self.p.classes.len() as u32;
        let name = self.p.fns[f as usize].name.clone();
        let info = self.p.makers.remove(&f).unwrap_or_else(|| ClassInfo { ctor: f, plain: true, ..ClassInfo::new(self.p.atoms.str(&name)) });
        self.p.classes.push(info);
        self.parents.push(Cell::default());
        self.makers.insert(f, c);
        let (me, proto) = (self.single(OKind::Function(f)), self.single(OKind::Proto(c)));
        let [constructor, prototype] = ["constructor", "prototype"].map(|n| self.atom(n));
        for (o, name, x) in [(proto, constructor, me), (me, prototype, proto)] {
            self.born(o, name);
            self.hold(o, name, &Ty::obj(x));
            self.mark(o, name, true, false);
        }
        c
    }
    /// The program holds the prototype of this class.
    pub(super) fn value(&mut self, c: u32) {
        if self.valued.insert(c) {
            self.wake([&self.json[..], &self.shows].concat());
        }
    }
    /// What `C.prototype` is, unless it's a property like any other.
    pub(super) fn prototype(&mut self, o: Obj) -> Option<Ty> {
        match self.obj(o).kind {
            OKind::Class(c) => {
                self.value(c);
                Some(Ty::obj(self.single(OKind::Proto(c))))
            }
            OKind::Function(f) if self.makes(f) => {
                let c = self.maker(f);
                self.value(c);
                None
            }
            OKind::Builtin(b) if !ibex4_abi::is_class(b.name()) => {
                let name = self.atom("prototype");
                (!self.obj(o).props.get(&name).is_some_and(|p| p.exists)).then(|| Ty::kinds(UNDEF))
            }
            // Others only have what the program gives them, except generators.
            _ => None,
        }
    }
    /// The abstract object for what a plain function makes with `new`.
    pub(super) fn makes_new(&mut self, o: Obj, f: FnId, r: Reader) -> Obj {
        let c = self.maker(f);
        let i = self.instance(c, r);
        let name = self.atom("prototype");
        let t = self.obj_prop(o, name, o, r);
        self.under(i, &t, r);
        i
    }
    /// An object inherits from this, or from what every object does if it's no object.
    pub(super) fn under(&mut self, o: Obj, t: &Ty, r: Reader) {
        let every = OKind::Standard(Bi::prototype("Object").unwrap());
        let up = self.only_objs(t, |a, o| a.obj(o).kind != every).keep(OBJ);
        let t = if *t == up { up } else { up.join(&Ty::kinds(UNDEF)) };
        if t.objs.any() {
            self.unsupported(r.0, r.1, "a prototype that can be anything");
            return;
        }
        let above = self.p.above;
        self.hold(o, above, &t);
    }
    /// `Object.create`. Anything else than an object or `null` is an error.
    pub(super) fn create(&mut self, t: &Ty, r: Reader) -> Ty {
        let mut out = Ty::none();
        if t.may(NULL) {
            let o = self.at(r.0, r.1, 0, OKind::Json);
            self.objs[o as usize].rootless = true;
            out = Ty::obj(o);
        }
        if t.may(OBJ) {
            let (o, above) = (self.at(r.0, r.1, 1, OKind::Literal), self.p.above);
            self.born(o, above);
            self.under(o, &t.keep(OBJ), r);
            out = out.join(&Ty::obj(o));
        }
        out
    }

    /// Does an object inherit from one of these? None if that depends. Going around in a circle, which only what stands
    /// for several objects can, says nothing new.
    pub(super) fn inherits_from(&self, o: Obj, protos: &[Obj]) -> Option<bool> {
        let first = if self.is_proxy(o) { self.behind(&Ty::obj(o)).objs.list().to_vec() } else { vec![o] };
        let (mut seen, mut work, mut yes, mut no) = (vec![], first, false, false);
        while let Some(x) = work.pop() {
            let up = self.above(x);
            no |= up.usual || up.ends;
            for p in up.objs {
                if protos.contains(&p) {
                    yes = true;
                } else if !seen.contains(&p) {
                    seen.push(p);
                    work.push(p);
                }
            }
        }
        if yes && no { None } else { Some(yes) }
    }
    /// What instances of a class or a function inherit from, as the types of its prototypes.
    pub(super) fn protos(&mut self, o: Obj, r: Reader) -> Option<Vec<Obj>> {
        let name = self.atom("prototype");
        let t = match self.obj(o).kind {
            OKind::Class(c) => Ty::obj(self.single(OKind::Proto(c))),
            OKind::Function(f) if self.makes(f) => self.obj_prop(o, name, o, r),
            _ => return None,
        };
        // Everything inherits from some of them, which nothing says.
        let known = !t.objs.any() && !t.objs.list().iter().any(|&p| matches!(self.obj(p).kind, OKind::Standard(_)));
        known.then(|| t.objs.list().to_vec())
    }
}
