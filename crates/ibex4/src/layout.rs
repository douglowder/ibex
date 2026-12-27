//! Where everything lives: a home for each property name, an element format for each group of arrays, slots for
//! globals and captured variables, shape numbers, and each function's machine-level signature.
//!
//! @ref LLP 0038#4-values-and-objects — one home per property name, program-wide

use crate::infer::{AObj, Infer, OKind, Obj, Prop};
use crate::ir::*;
use crate::ty::*;
use ibex4_abi::{self as abi, Store, sh, shape};
use rustc_hash::{FxHashMap, FxHashSet};

/// How a variable, property or element is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub store: Store,
    /// Numbers in an untyped slot are tagged integers rather than doubles.
    pub int: bool,
}
impl Slot {
    pub const ANY: Slot = Slot { store: Store::Any, int: false };
    pub fn of(t: &Ty) -> Slot {
        let store = match t.k {
            0 => Store::Ref,
            NUM if t.num.fits_i32() => Store::I32,
            NUM => Store::F64,
            _ if !t.may(NUM) => Store::Ref,
            _ => Store::Any,
        };
        Slot { store, int: store == Store::Any && t.num.fits_i32() }
    }
    pub fn rep(self) -> Rep {
        match self.store {
            Store::I32 => Rep::I32,
            Store::F64 => Rep::F64,
            Store::Ref => Rep::Ref,
            Store::Any if self.int => Rep::AnyI,
            Store::Any => Rep::Any,
        }
    }
    /// References come first in a closure, then untyped values.
    pub fn turn(self) -> u32 {
        match self.store {
            Store::Ref => 0,
            Store::Any => 1,
            _ => 2,
        }
    }
    pub fn size(self) -> u32 {
        self.store.size()
    }
    /// The shape of an array whose elements are stored this way, and of its storage.
    pub fn array(self) -> u32 {
        match self.store {
            Store::I32 => shape::ARR_I32,
            Store::F64 => shape::ARR_F64,
            Store::Ref => shape::ARR_REF,
            Store::Any if self.int => shape::ARR_ANYI,
            Store::Any => shape::ARR_ANY,
        }
    }
    pub fn storage(self) -> u32 {
        match self.store {
            Store::I32 => shape::ELEM_RAW4,
            Store::F64 => shape::ELEM_RAW8,
            Store::Ref => shape::ELEM_REF,
            Store::Any => shape::ELEM_ANY,
        }
    }
    pub fn mt(self) -> Mt {
        Mt::of(self.store)
    }
}
/// How a value is held in a register, from its type.
pub fn rep_of(t: &Ty) -> Rep {
    match t.k {
        0 => Rep::None,
        _ if t.only(BOOL) => Rep::Bool,
        NUM if t.num.fits_i32() => Rep::I32,
        NUM if t.num.exact_int() && !t.num.nz => Rep::I64,
        NUM => Rep::F64,
        _ if !t.may(NUM) => Rep::Ref,
        _ if t.num.fits_i32() => Rep::AnyI,
        _ => Rep::Any,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Home {
    pub off: u32,
    pub slot: Slot,
}
impl Home {
    /// As the runtime reads it from the name's string.
    pub fn word(self) -> u32 {
        self.off | (self.slot.store as u32) << 16 | (self.slot.int as u32) << 18 | abi::IS_ATOM
    }
}

pub struct ShapeDef {
    pub obj: Obj,
    pub kind: abi::Kind,
    pub size: u32,
    /// Properties at home, in the order the program adds them.
    pub names: Vec<Atom>,
    /// Function or class number.
    pub aux: u32,
    pub root: Root,
}
/// What the objects of a shape inherit from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Root {
    /// What every object of their kind does.
    Usual,
    Nothing,
    /// The prototype of this class, which there is only one of.
    Class(u32),
    /// Each says so itself.
    Inside,
}

#[derive(Clone, Debug, Default)]
pub struct Sig {
    /// The closure object, needed for captured variables.
    pub env: bool,
    pub this: Option<Rep>,
    /// Source parameters that are passed, and how.
    pub params: Vec<(u16, Rep)>,
    /// Arguments from this one on arrive in an array, after the other parameters.
    pub rest: Option<(u16, Obj)>,
    /// The function only asks how many those are, so that is all it gets.
    pub counted: bool,
    pub ret: Rep2,
}
#[derive(Clone, Copy, Debug)]
pub struct Rep2(pub Rep);
impl Default for Rep2 {
    fn default() -> Rep2 {
        Rep2(Rep::None)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GlobalSlot {
    pub off: u32,
    pub slot: Slot,
    /// Something can read it before its declaration has run.
    pub checked: bool,
}

pub struct Layout {
    pub homes: FxHashMap<Atom, Home>,
    /// What the runtime is told about each private name.
    pub privates: FxHashMap<Atom, u32>,
    parent: Vec<u32>,
    pub elems: FxHashMap<u32, Slot>,
    pub shapes: Vec<ShapeDef>,
    pub shape: FxHashMap<Obj, u32>,
    pub sizes: FxHashMap<Obj, u32>,
    /// Objects that are copied together from known properties and made in one go, with those properties' names.
    pub whole: FxHashMap<Obj, Vec<Atom>>,
    /// Matches that are kept as positions, and how many groups of each.
    pub records: crate::records::Records,
    pub globals: Vec<GlobalSlot>,
    pub sigs: Vec<Sig>,
    /// Functions that can be running more than once at a time.
    pub recursive: Vec<bool>,
    /// Generators that have nothing to do when they are told to stop early.
    pub quiet: FxHashSet<FnId>,
    /// Names under which some object has a getter or a setter.
    pub accessors: FxHashSet<Atom>,
    /// Offset and slot of each captured variable in the function's object, and the object's size.
    pub caps: Vec<(Vec<(u32, Slot)>, u32)>,
}

fn round(n: u32, to: u32) -> u32 {
    n.div_ceil(to) * to
}

impl Layout {
    pub fn new(a: &Infer) -> Layout {
        let private = |p: &crate::front::Private| abi::PRIVATE | if p.method { abi::PRIVATE_METHOD } else { 0 } | if p.is_static { abi::PRIVATE_STATIC } else { 0 };
        let mut l = Layout {
            homes: Default::default(),
            privates: a.p.privates.iter().map(|(&n, p)| (n, private(p))).collect(),
            parent: (0..a.objs.len() as u32).collect(),
            elems: Default::default(),
            shapes: vec![],
            shape: Default::default(),
            sizes: Default::default(),
            whole: Default::default(),
            records: crate::records::find(a),
            globals: vec![],
            sigs: vec![],
            recursive: a.recursive(),
            quiet: (0..a.fns.len() as FnId).filter(|&f| a.fns[f as usize].reached && a.quiet(f)).collect(),
            accessors: a.objs.iter().flat_map(|o| &o.props).filter(|(_, p)| p.get.is_some() || p.set.is_some()).map(|p| *p.0).collect(),
            caps: vec![],
        };
        l.group_arrays(a);
        l.place_homes(a);
        l.whole = crate::whole::find(a, &l);
        l.number_shapes(a);
        l.place_globals(a);
        for f in 0..a.fns.len() as FnId {
            l.sigs.push(if a.fns[f as usize].reached { signature(a, f) } else { Sig::default() });
            let mut off = abi::FN_CAPS;
            let mut caps: Vec<(u32, Slot)> = a.fns[f as usize].caps.iter().map(|c| (0, Slot::of(&c.ty))).collect();
            // What the collector has to look at comes first.
            for turn in 0..3 {
                for (at, s) in caps.iter_mut().filter(|c| c.1.turn() == turn) {
                    off = round(off, s.size());
                    *at = off;
                    off += s.size();
                }
            }
            l.caps.push((caps, round(off, 8).max(16)));
        }
        l
    }

    // ----- arrays -----
    pub fn class(&self, o: Obj) -> u32 {
        let mut x = o;
        while self.parent[x as usize] != x {
            x = self.parent[x as usize];
        }
        x
    }
    fn group(&mut self, o: Obj, p: Obj) {
        let (x, y) = (self.class(o), self.class(p));
        self.parent[x.max(y) as usize] = x.min(y);
    }
    fn group_arrays(&mut self, a: &Infer) {
        let grouped = |k: OKind| matches!(k, OKind::Array | OKind::Typed(_) | OKind::Cell);
        for f in &a.fns {
            for t in &f.vals {
                let mut first: Option<Obj> = None;
                for &o in t.objs.list().iter().filter(|&&o| grouped(a.obj(o).kind)) {
                    match first {
                        None => first = Some(o),
                        Some(p) => self.group(o, p),
                    }
                }
            }
        }
        a.views.iter().for_each(|&(v, o)| self.group(v, o));
        let mut ty: FxHashMap<u32, (Ty, bool)> = Default::default();
        for (i, o) in a.objs.iter().enumerate() {
            if !matches!(o.kind, OKind::Array | OKind::Cell) {
                continue;
            }
            let c = self.class(i as Obj);
            // The runtime makes the arrays in parsed JSON, and leaves holes when it grows one.
            let (any, holes) = (o.generic || o.nth == 1, o.holes);
            let e = ty.entry(c).or_insert((Ty::none(), false));
            e.0 = e.0.join(&o.elem.ty);
            e.1 |= holes;
            if any {
                e.0 = Ty::any();
            }
        }
        for (c, (t, holes)) in ty {
            // A hole needs a value that no element can have.
            let t = if holes && t.may(NUM) { t.join(&Ty::kinds(EMPTY)) } else { t };
            self.elems.insert(c, Slot::of(&t));
        }
    }
    /// How the arrays that a value can be store their elements.
    pub fn elem(&self, o: Obj) -> Slot {
        self.elems[&self.class(o)]
    }

    // ----- objects -----
    fn place_homes(&mut self, a: &Infer) {
        struct Name {
            ty: Ty,
            near: FxHashSet<Atom>,
            uses: u32,
            first: u32,
            /// Its object has a queue in the first place.
            queued: bool,
        }
        let mut names: FxHashMap<Atom, Name> = Default::default();
        // If an object is written under any name, those that may be there are only some that happen to be known. No room is
        // kept for many of them.
        let few = |o: &AObj| o.props.values().filter(|p| p.exists).count() <= 16;
        let counts = |o: &AObj, p: &Prop| !o.table() || p.always || few(o);
        for (i, o) in a.objs.iter().enumerate() {
            if !matches!(o.kind, OKind::Literal | OKind::Instance(_) | OKind::Class(_) | OKind::Error | OKind::Json | OKind::Function(_) | OKind::Generator(_) | OKind::Stream(_)) {
                continue;
            }
            // Parsed objects can have any names. The ones the program mentions get homes together.
            let open = o.kind == OKind::Json;
            // A generator doesn't store what is always the same, except where the runtime looks.
            let ours = if let OKind::Generator(g) | OKind::Stream(g) = o.kind { Some((a.p.fns[g as usize].halves.as_ref().unwrap(), a.fns[g as usize].escapes && !a.p.fns[g as usize].halves.as_ref().unwrap().waits)) } else { None };
            let waste = |n: Atom, t: &Ty| ours.is_some_and(|(h, seen)| (t.is_none() || constant(a, t).is_some()) && !(seen && (n == h.value() || n == h.result())));
            // One that only ever has a getter or a setter holds no value. Another may get them after it held one.
            let held = |p: &Prop| p.get.is_none() && p.set.is_none() || p.stored || p.hidden || p.lent;
            // Nor do objects say what they inherit from if their shape does.
            let inside = self.root(a, i as Obj) == Root::Inside;
            let here: Vec<Atom> = o.props.iter().filter(|(n, p)| (p.exists || open) && counts(o, p) && held(p) && !waste(**n, &p.cell.ty) && (inside || **n != a.p.above)).map(|p| *p.0).collect();
            if here.len() > 40 && ours.is_none() {
                continue; // Everything goes to the object's own table.
            }
            for &n in &here {
                let first = names.len() as u32;
                let e = names.entry(n).or_insert_with(|| Name { ty: Ty::none(), near: Default::default(), uses: 0, first, queued: false });
                e.queued |= matches!(o.kind, OKind::Stream(_));
                e.near.extend(here.iter().filter(|&&m| m != n));
                e.uses += 1;
                if !o.dict && !open {
                    e.ty = e.ty.join(&o.props[&n].cell.ty);
                }
            }
        }
        let mut order: Vec<Atom> = names.keys().copied().collect();
        order.sort_by_key(|n| (std::cmp::Reverse(names[n].uses), names[n].first));
        for n in order {
            let x = &names[&n];
            let slot = if x.ty.is_none() { Slot::ANY } else { Slot::of(&x.ty) };
            let size = slot.size();
            let mut off = 8;
            while x.queued && off < abi::STREAM_QUEUE + 4 || x.near.iter().filter_map(|m| self.homes.get(m)).any(|h| h.off < off + size && off < h.off + h.slot.size()) {
                off += size;
            }
            if off + size <= sh::MAX_SIZE {
                self.homes.insert(n, Home { off, slot });
            }
        }
        for (i, o) in a.objs.iter().enumerate() {
            let own = |n: Atom| n != a.p.above || self.root(a, i as Obj) == Root::Inside;
            let ends = o.props.iter().filter(|(n, p)| p.exists && counts(o, p) && own(**n)).filter_map(|(n, _)| self.homes.get(n)).map(|h| h.off + h.slot.size());
            self.sizes.insert(i as Obj, round(ends.max().unwrap_or(16), 8).max(16));
        }
    }
    /// The home of a property on every object made at a place, if it's always there and always at home.
    pub fn fixed(&self, a: &Infer, o: Obj, name: Atom) -> Option<Home> {
        let x = a.obj(o);
        if x.table() || !matches!(x.kind, OKind::Literal | OKind::Instance(_) | OKind::Error | OKind::Class(_)) {
            return None;
        }
        let p = x.props.get(&name)?;
        if !p.exists || !p.always || p.get.is_some() || p.set.is_some() || x.props.len() > 40 && x.props.values().filter(|p| p.exists).count() > 40 {
            return None;
        }
        self.homes.get(&name).copied()
    }
    /// The names of the properties that an object made here has from the start, at home.
    pub fn born(&self, o: Obj) -> &[Atom] {
        self.shape.get(&o).filter(|&&n| n >= shape::FIRST).map_or(&[], |&n| &self.shapes[(n - shape::FIRST) as usize].names)
    }
    /// What the objects that are made at a place inherit from.
    pub fn root(&self, a: &Infer, o: Obj) -> Root {
        let x = a.obj(o);
        if let Some(p) = x.proto {
            return if let OKind::Proto(c) = a.obj(p).kind { Root::Class(c) } else { Root::Usual };
        }
        // Only what a class itself makes has its private methods.
        let brands = |c: u32| {
            let all = a.find_single(OKind::Proto(c)).map_or(vec![], |p| a.chain(p));
            all.iter().any(|&p| a.obj(p).props.iter().any(|(&n, p)| p.exists && n != a.p.above && a.is_private(n)))
        };
        match x.props.get(&a.p.above).filter(|p| p.exists) {
            None if x.rootless => Root::Nothing,
            None => Root::Usual,
            // What the runtime makes always says so.
            _ if x.cloned => Root::Inside,
            Some(p) => match constant(a, &p.cell.ty) {
                Some(Known::Proto(c)) if !brands(c) => Root::Class(c),
                Some(Known::Odd(abi::UNDEF)) => Root::Usual,
                Some(Known::Odd(abi::NULL)) => Root::Nothing,
                _ => Root::Inside,
            },
        }
    }
    /// Is an object made here a table from the start?
    pub fn table(&self, o: Obj) -> bool {
        self.shape.get(&o) == Some(&shape::DICT)
    }
    /// Does every object made here keep the shape it was born with?
    pub fn stable(&self, a: &Infer, o: Obj) -> bool {
        let x = a.obj(o);
        match x.kind {
            OKind::Literal | OKind::Instance(_) | OKind::Function(_) | OKind::Class(_) => {
                // What the runtime adds after the object was made gives it another shape. What an object inherits from
                // never changes, and what a plain function has for its instances shows only once something replaces it.
                let born = self.born(o);
                let still = |n: Atom, p: &Prop| n == a.p.above || matches!(x.kind, OKind::Function(_)) && !p.stored && a.p.atoms.bytes(n) == b"prototype";
                !x.table() && !x.frozen && !x.cloned && x.props.iter().all(|(n, p)| !p.exists || (p.always && !p.guarded && !(p.hidden && p.lent) && born.contains(n)) || still(*n, p))
            }
            _ => false,
        }
    }
    fn number_shapes(&mut self, a: &Infer) {
        // Objects that one switch tells apart get neighbouring numbers, so that the switch is a table.
        let mut order: Vec<Obj> = vec![];
        let mut groups: Vec<Vec<Obj>> = vec![];
        for (i, f) in a.p.fns.iter().enumerate().filter(|(i, _)| a.fns[*i].reached) {
            for b in f.rpo() {
                if let Term::Cases(v, ..) = f.b(b).term {
                    if let Op::GetProp(_) = f.op(v) {
                        groups.push(a.ty(i as FnId, f.args(v)[0]).objs.list().to_vec());
                    }
                }
            }
        }
        groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
        let all = 0..a.objs.len() as Obj;
        let mut seen = vec![false; a.objs.len()];
        for o in groups.into_iter().flatten().chain(all) {
            if !std::mem::replace(&mut seen[o as usize], true) {
                order.push(o);
            }
        }
        for o in order {
            let x = a.obj(o);
            let mut d = ShapeDef { obj: o, kind: abi::Kind::Object, size: self.sizes[&o], names: vec![], aux: 0, root: self.root(a, o) };
            if x.table() && x.filled && a.starts_empty(o) {
                self.shape.insert(o, shape::DICT);
                continue;
            }
            match x.kind {
                OKind::Literal => {
                    match a.p.fns[x.site.0 as usize].op(x.site.1) {
                        _ if self.whole.contains_key(&o) => d.names = self.whole[&o].clone(),
                        Op::NewObj(n) => n.iter().for_each(|n| if !d.names.contains(n) { d.names.push(*n) }),
                        // What an iterator's methods give.
                        Op::Call | Op::Answer(_) if !x.cloned => d.names = ["value", "done"].iter().filter_map(|n| a.p.atoms.find(n)).filter(|n| x.props.get(n).is_some_and(|p| p.always)).collect(),
                        _ => {}
                    }
                    if d.root == Root::Inside && !x.cloned {
                        d.names = vec![a.p.above];
                    }
                }
                OKind::Instance(c) => {
                    d.names = x.props.iter().filter(|(n, p)| p.born && (**n != a.p.above || d.root == Root::Inside)).map(|p| *p.0).collect();
                    // An error that is given a message has it before anything its class adds.
                    let given = |n: &Atom| x.error && x.props[n].hidden;
                    d.names.sort_by_key(|n| !given(n));
                    d.aux = c;
                }
                OKind::Function(f) => {
                    d.kind = abi::Kind::Function;
                    d.aux = f;
                    d.size = 0; // set from the captures
                }
                OKind::Generator(f) | OKind::Stream(f) => {
                    d.kind = if matches!(x.kind, OKind::Stream(_)) { abi::Kind::Stream } else { abi::Kind::Generator };
                    d.aux = f;
                    d.names = a.p.fns[f as usize].halves.as_ref().unwrap().names.clone();
                }
                OKind::Class(c) => {
                    d.kind = abi::Kind::Function;
                    d.aux = a.p.classes[c as usize].ctor;
                    d.names = x.props.iter().filter(|(_, p)| p.born).map(|p| *p.0).collect();
                }
                _ => continue,
            }
            // An object that takes names at run time may hold values that a home can't. Those go to its own table, and
            // what follows them is added when the program runs too, so that its properties are listed in order.
            let good = |n: &Atom| self.homes.get(n).is_some_and(|h| crate::lower::admits(h.slot, &x.props[n].cell.ty));
            if matches!(d.kind, abi::Kind::Generator | abi::Kind::Stream) {
                d.names.retain(good); // Nothing lists these.
            } else {
                let n = d.names.iter().take_while(|n| good(n)).count();
                d.names.truncate(n);
            }
            let mut all: Vec<Home> = d.names.iter().map(|n| self.homes[n]).collect();
            all.sort_by_key(|h| h.off);
            assert!(all.is_sorted_by(|a, b| a.off + a.slot.size() <= b.off), "two properties of one object in the same place");
            self.shape.insert(o, shape::FIRST + self.shapes.len() as u32);
            self.shapes.push(d);
        }
    }

    // ----- variables -----
    fn place_globals(&mut self, a: &Infer) {
        let mut off = abi::GLOBALS;
        for (i, g) in a.globals.iter().enumerate() {
            let checked = a.early.contains(&(i as u32)) && !a.p.globals[i].hoisted;
            let mut t = g.ty.clone();
            if checked {
                t = t.join(&Ty::kinds(EMPTY));
            }
            if !a.p.globals[i].declared {
                t = t.join(&Ty::kinds(UNDEF));
            }
            let slot = Slot::of(&t);
            off = round(off, slot.size());
            self.globals.push(GlobalSlot { off, slot, checked });
            off += slot.size();
        }
    }
}

fn signature(a: &Infer, f: FnId) -> Sig {
    let (g, x) = (&a.p.fns[f as usize], &a.fns[f as usize]);
    let mut s = Sig::default();
    let mut used: Vec<u16> = vec![];
    let forwards = g.insts.iter().any(|i| i.op == Op::SuperForward);
    for b in g.rpo() {
        if !x.live[b as usize] {
            continue;
        }
        for &v in &g.b(b).insts {
            match *g.op(v) {
                Op::Param(i) => used.push(i),
                Op::This => s.this = Some(rep_of(&x.this.ty)).filter(|r| *r != Rep::None && constant(a, &x.this.ty).is_none()),
                Op::Capture(i) if constant(a, &a.fns[a.origin(f) as usize].caps[i as usize].ty).is_none() => s.env = true,
                Op::SelfFn if constant(a, &x.vals[v as usize]).is_none() => s.env |= g.insts.iter().any(|i| i.a.iter().enumerate().any(|(k, &w)| w == v && (k, &i.op) != (0, &Op::Call))) || g.blocks.iter().any(|b| b.term.uses().contains(&v)),
                _ => {}
            }
        }
    }
    if forwards {
        used = (0..g.nparams).collect();
    }
    used.sort();
    used.dedup();
    for i in used {
        let t = &x.params[i as usize].ty;
        if constant(a, t).is_none() && !t.is_none() {
            s.params.push((i, rep_of(t)));
        }
    }
    s.rest = x.rest;
    s.counted = x.rest.is_some() && counts(a, f);
    s.ret = Rep2(if constant(a, &x.ret.ty).is_some() { Rep::None } else { rep_of(&x.ret.ty) });
    s
}

/// Does a function do nothing with its rest parameter, or with `arguments`, but read how long it is?
fn counts(a: &Infer, f: FnId) -> bool {
    let (g, live) = (&a.p.fns[f as usize], &a.fns[f as usize].live);
    if let Some(all) = (0..g.insts.len() as V).find(|&v| matches!(g.op(v), Op::Rest(_))) {
        let length = |v: V| matches!(*g.op(v), Op::GetProp(n) if a.p.atoms.bytes(n) == b"length");
        return g.rpo().into_iter().filter(|&b| live[b as usize]).all(|b| {
            let b = g.b(b);
            b.insts.iter().all(|&v| !g.args(v).contains(&all) || length(v)) && !b.term.uses().contains(&all)
        });
    }
    // A constructor that nobody wrote hands it on.
    let up = a.parents[a.class_of(f).0 as usize].ty.objs.list();
    matches!(up, &[p] if matches!(a.obj(p).kind, OKind::Class(p) if counts(a, a.p.classes[p as usize].ctor)))
}

/// A value that is known without looking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Known {
    Num(f64),
    Str(Atom),
    Sym(Atom),
    /// One of the pseudo-objects.
    Odd(u32),
    Func(FnId),
    Class(u32),
    /// What the instances of a class or a plain function inherit from.
    Proto(u32),
    Builtin(crate::builtins::Bi),
    /// What the instances of a built-in class inherit from.
    Standard(crate::builtins::Bi),
}
pub fn constant(a: &Infer, t: &Ty) -> Option<Known> {
    Some(match t.k {
        UNDEF => Known::Odd(abi::UNDEF),
        NULL => Known::Odd(abi::NULL),
        TRUE => Known::Odd(abi::TRUE),
        FALSE => Known::Odd(abi::FALSE),
        EMPTY => Known::Odd(abi::EMPTY),
        NUM => match t.num {
            Num { nz: true, lo, hi, nan: false, .. } if lo > hi => Known::Num(-0.0),
            n => Known::Num(n.single()?),
        },
        STR => match t.strs.list() {
            &[s] => Known::Str(s),
            _ => return None,
        },
        SYM => match t.syms.list() {
            &[s] => Known::Sym(s),
            _ => return None,
        },
        OBJ => match t.objs.list() {
            &[o] => match a.obj(o).kind {
                OKind::Function(f) if a.is_static(f) => Known::Func(f),
                OKind::Class(c) if a.p.classes[c as usize].once => Known::Class(c),
                OKind::Proto(c) if a.exists_once(o) => Known::Proto(c),
                OKind::Builtin(b) => Known::Builtin(b),
                OKind::Standard(b) => Known::Standard(b),
                _ => return None,
            },
            _ => return None,
        },
        _ => return None,
    })
}
