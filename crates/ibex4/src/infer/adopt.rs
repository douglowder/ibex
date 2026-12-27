//! Objects that a program makes again from parsed JSON: `for (const name in data) this[name] = data[name]`.
//!
//! Nothing says what a JSON text holds. So each such object could have anything under any name, and so could whatever is
//! in it, until nearly every type is every type. If that's too much work, there's a second attempt. It takes it that the
//! text holds what the program itself puts into objects of that class: under a name that the program gives them, the same
//! kinds of values all the way down, and under any other nothing but texts, numbers and the like. Compiled code checks
//! that where the loop stores a value (`lower/adopt.rs`), and the program stops if it isn't so.
//!
//! A parsed object that has been checked is known by two names: the one for everything from that text, and its role, which
//! has what the program's own objects in that place have. Whatever the program writes into one of them is in the other.
//!
//! @ref LLP 0038#7-the-compiler — a program whose types can't be told apart gets a check instead of an error

use super::*;
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

/// What a text can hold besides lists and objects.
pub const PLAIN: u16 = NULL | BOOL | NUM | STR;
/// At most so many different sets of names that aren't known.
const EACH: usize = 8;
/// Stands for all names that the program doesn't give objects of a class.
pub const OTHER: Atom = Atom::MAX;

/// Parsed objects or lists in place of those that the program has under a name, or in a list there.
pub struct Role {
    pub name: Atom,
    pub list: bool,
    pub o: Obj,
}
#[derive(Default)]
struct Class {
    made: Vec<Obj>,
    /// Stores that depend on what the program gives them, and for how many of them that's been noted.
    stores: FxHashSet<Reader>,
    known: usize,
    places: Vec<Place>,
    /// The names of what its objects inherit, or those of another class that's made at one of the same places. No text can
    /// give them any of these. With the number of those there were when this was worked out.
    above: FxHashSet<Atom>,
    size: usize,
}
#[derive(Default)]
pub struct Adopt {
    /// Is this the second attempt?
    pub on: bool,
    /// Would one make a difference?
    pub could: bool,
    data: FxHashSet<Obj>,
    /// The stores that are checked.
    pub stores: FxHashSet<Place>,
    /// Other stores that the program stops at if they'd put one parsed object into another.
    pub moves: FxHashSet<Place>,
    /// What each class gets under each name.
    pub gets: IndexMap<(u32, Atom), Ty, FxBuildHasher>,
    pub roles: Vec<Role>,
    classes: IndexMap<u32, Class, FxBuildHasher>,
    /// Instances with names from a text, and copies of them and of parsed data.
    open: FxHashSet<Obj>,
    copies: FxHashSet<Obj>,
    /// What the program itself writes under names and at positions that aren't known, with the names that each can be, and
    /// what under those that are.
    written: FxHashMap<Obj, Vec<(Ty, Set)>>,
    named: FxHashMap<(Obj, Atom), Ty>,
    /// Where constructors of a class put a text of their own into its objects.
    tags: IndexMap<(u32, Atom), FxHashSet<Place>, FxBuildHasher>,
    /// Where it deletes properties under names that aren't known.
    pub shed: FxHashSet<Obj>,
    /// Names under which the program has put parsed objects or lists that are known under another.
    strayed: FxHashSet<(Atom, bool)>,
    /// While something is written that the program doesn't write, and while only what it does counts.
    quiet: bool,
    apart: bool,
    /// Names that something reads from instances with names from a text, although the program doesn't give them any such
    /// property as far as is known, and those for which that's certain.
    asked: indexmap::IndexSet<(u32, Atom), FxBuildHasher>,
    lacking: FxHashSet<(u32, Atom)>,
    /// Nothing changes any more.
    pub done: bool,
}
impl Adopt {
    fn count(&self) -> [usize; 6] {
        [self.stores.len(), self.gets.len(), self.roles.len(), self.open.len(), self.data.len(), self.lacking.len()]
    }
    /// For `Infer::look_again`: all of it that isn't the type of something.
    pub(super) fn digest(&self) -> u64 {
        fn one(what: impl Hash) -> u64 {
            let mut h = FxHasher::default();
            what.hash(&mut h);
            h.finish()
        }
        fn ty(t: &Ty) -> impl Hash + '_ {
            (t.k, t.strs.list(), t.objs.list())
        }
        fn set(s: &Set) -> impl Hash + '_ {
            (std::mem::discriminant(s), s.out(), s.list())
        }
        // Sums don't depend on an order.
        let sum = |all: &mut dyn Iterator<Item = u64>| all.fold(0u64, |a, b| a.wrapping_add(b));
        let sets = [&self.data, &self.open, &self.copies, &self.shed].map(|x| sum(&mut x.iter().map(one)));
        let all = [
            sum(&mut self.written.iter().flat_map(|(o, all)| all.iter().map(move |x| one((o, ty(&x.0), set(&x.1)))))),
            sum(&mut self.named.iter().map(|(k, t)| one((k, ty(t))))),
            sum(&mut self.gets.iter().map(|(k, t)| one((k, ty(t))))),
            sum(&mut self.tags.iter().flat_map(|(k, all)| all.iter().map(move |x| one((k, x))))),
            sum(&mut self.lacking.iter().map(one)),
            sum(&mut self.strayed.iter().map(one)),
            sum(&mut self.stores.iter().map(one)),
            sum(&mut self.moves.iter().map(one)),
            sum(&mut self.roles.iter().map(|x| one((x.name, x.list)))),
        ];
        one((sets, all))
    }
}

impl Infer {
    // ----- what happens to objects -----
    pub(super) fn note_made(&mut self, kind: OKind, o: Obj) {
        if let OKind::Instance(c) = kind {
            self.adopt.classes.entry(c).or_default().made.push(o);
        }
    }
    /// What `JSON.parse` gives: an object and a list, which can hold each other.
    pub(super) fn parsed(&mut self, o: Obj, list: Obj, t: &Ty) {
        self.adopt.data.extend([o, list]);
        self.quietly(|a| {
            a.elem_write(o, t);
            a.elem_write(list, t);
        });
    }
    pub(super) fn quietly(&mut self, run: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.adopt.quiet, true);
        run(self);
        self.adopt.quiet = outer;
    }
    /// The program writes this somewhere in an object, under a name that isn't known.
    pub(super) fn note_written(&mut self, o: Obj, t: &Ty, names: &Set) {
        if self.adopt.on && !self.adopt.quiet && !self.copying {
            self.add_written(o, t, names);
        }
    }
    fn add_written(&mut self, o: Obj, t: &Ty, names: &Set) {
        let all = self.adopt.written.entry(o).or_default();
        let (i, new) = match all.iter().position(|x| x.1 == *names) {
            Some(i) => (i, (all[i].0.join(t), names.clone())),
            None if all.len() < EACH => {
                all.push((Ty::none(), names.clone()));
                (all.len() - 1, (t.clone(), names.clone()))
            }
            None => (0, (all[0].0.join(t), all[0].1.join(names, MAX_STRS))),
        };
        if all[i] != new {
            all[i] = new;
            self.tell_all(o);
        }
    }
    pub(super) fn note_named(&mut self, o: Obj, name: Atom, t: &Ty) {
        if self.adopt.on && !self.adopt.quiet {
            let old = self.adopt.named.entry((o, name)).or_insert(Ty::none());
            let new = old.join(t);
            if *old != new {
                *old = new;
                self.tell_all(o);
            }
        }
    }
    /// Notes `this.type = "rule"` in a constructor.
    pub(super) fn note_tag(&mut self, o: Obj, name: Atom, t: &Ty, r: Reader) {
        let (OKind::Instance(c), true) = (self.obj(o).kind, self.adopt.on && t.may(STR) && !t.strs.any()) else { return };
        let g = &self.p.fns[r.0 as usize];
        if !matches!(g.kind, FnKind::Ctor | FnKind::DerivedCtor) || !matches!(g.op(r.1), Op::SetProp(_) | Op::DefProp(_)) {
            return;
        }
        let mut base = g.args(r.1)[0];
        while matches!(g.op(base), Op::Copy | Op::Refine(..)) {
            base = g.args(base)[0];
        }
        if g.op(base) == &Op::This && self.adopt.tags.entry((c, name)).or_default().insert((r.0, r.1)) {
            let all = self.adopt.classes.get(&c).map_or(vec![], |x| x.stores.iter().copied().collect());
            self.wake(all);
        }
    }
    /// Does a class's own text under a name tell its objects from others? A constructor puts it there after this store
    /// has. Before, it's just what they have if they aren't given anything else.
    fn is_tag(&self, c: u32, name: Atom, r: Reader) -> bool {
        let at = |f: FnId, v: V| self.p.fns[f as usize].insts[v as usize].pos;
        let after = |&(f, v): &Place| if f == r.0 { at(f, v) > at(r.0, r.1) } else { self.p.fns[f as usize].kind == FnKind::DerivedCtor };
        self.adopt.tags.get(&(c, name)).is_some_and(|all| all.iter().any(after))
    }
    /// What's noted here isn't a type that somebody reads. So whoever has looked at the object hears of it.
    fn tell_all(&mut self, o: Obj) {
        let all = self.interested(o);
        self.wake(all);
    }
    /// What an object has under a name if it was written under one that wasn't known, apart from what a text gives it: see
    /// `gets_data`.
    pub(super) fn loose(&self, o: Obj, name: Atom) -> Ty {
        if self.adopt.open.contains(&o) { self.writes(o, Some(name)) } else { self.obj(o).elem.ty.clone() }
    }
    fn writes(&self, o: Obj, name: Option<Atom>) -> Ty {
        let all = self.adopt.written.get(&o).into_iter().flatten().filter(|x| name.is_none_or(|n| self.has_name(&x.1, n)));
        all.fold(Ty::none(), |t, x| t.join(&x.0))
    }
    fn names_given(&self, o: Obj) -> Vec<(Atom, Ty)> {
        self.adopt.named.iter().filter(|x| x.0.0 == o).map(|x| (x.0.1, x.1.clone())).collect()
    }
    pub(super) fn under_any(&mut self, o: Obj, name: Atom, r: Reader) -> Ty {
        self.elem_read(o, r);
        self.loose(o, name)
    }
    /// Can a store under one of these names have written this one, in a table?
    pub(super) fn reaches(&self, o: Obj, names: &Set, name: Atom) -> bool {
        self.is_named(o, name) && (!self.adopt.open.contains(&o) || self.has_name(names, name))
    }
    /// Can a text have given an object a text, a number or the like under a name that the program doesn't give it?
    pub fn gets_data(&self, o: Obj, name: Atom) -> bool {
        let OKind::Instance(c) = self.obj(o).kind else { return false };
        self.adopt.open.contains(&o) && (self.adopt.lacking.contains(&(c, name)) && !self.adopt.apart || self.adopt.done && self.lacks(o, c, name))
    }
    fn lacks(&self, o: Obj, c: u32, name: Atom) -> bool {
        let above = self.adopt.classes[&c].above.contains(&name) || self.chain(o)[1..].iter().any(|&p| self.obj(p).props.get(&name).is_some_and(Self::is_there));
        !self.is_private(name) && !self.is_symbol(name) && !self.p.atoms.is_numeric(name) && self.gives(c, name).is_none() && !above
    }
    /// The same while the program may still turn out to give it one. The reader is looked at again if it doesn't.
    pub(super) fn may_get_data(&mut self, o: Obj, name: Atom, r: Reader) -> bool {
        let OKind::Instance(c) = self.obj(o).kind else { return false };
        if !self.adopt.open.contains(&o) || self.adopt.apart {
            return false;
        }
        self.look(o, r);
        self.adopt.asked.insert((c, name));
        self.gets_data(o, name)
    }
    /// Answers for names that the program hasn't given objects of a class so far. Tells whether there were any.
    fn note_lacking(&mut self) -> bool {
        let all: Vec<(u32, Atom)> = self.adopt.asked.iter().copied().filter(|x| !self.adopt.lacking.contains(x)).collect();
        let mut any = false;
        for (c, name) in all {
            let open: Vec<Obj> = self.adopt.classes[&c].made.iter().copied().filter(|o| self.adopt.open.contains(o)).collect();
            if open.iter().any(|&o| self.lacks(o, c, name)) {
                self.adopt.lacking.insert((c, name));
                let readers = open.iter().flat_map(|&o| self.interested(o)).collect();
                self.wake(readers);
                any = true;
            }
        }
        any
    }
    fn is_there(p: &Prop) -> bool {
        p.exists || p.get.is_some() || p.set.is_some()
    }
    /// The names that an object can have besides those that it's known to have.
    pub(super) fn unknown_names(&self, o: Obj) -> Set {
        let x = self.obj(o);
        let names = match x.kind {
            OKind::Instance(c) if self.adopt.open.contains(&o) => x.names.join(&Set::but(self.adopt.classes[&c].above.iter().copied().collect()), usize::MAX),
            _ => x.names.clone(),
        };
        if x.dict && names.any() { names } else { Set::Any }
    }
    fn note_inherited(&mut self, c: u32) {
        let places = &self.adopt.classes[&c].places;
        let near = self.adopt.classes.values().filter(|x| x.places.iter().any(|p| places.contains(p)));
        let above: FxHashSet<Obj> = near.filter_map(|x| x.made.first()).flat_map(|&o| self.chain(o)[1..].to_vec()).collect();
        let size = above.iter().map(|&p| self.obj(p).props.len() + 1).sum();
        if size == self.adopt.classes[&c].size {
            return;
        }
        let mut names: FxHashSet<Atom> = Bi::all("Object#").map(|n| self.p.atoms.str(n)).collect();
        for &p in &above {
            names.extend(self.obj(p).props.iter().filter(|(n, p)| !self.is_unlisted(**n) && Self::is_there(p)).map(|p| *p.0));
        }
        let x = &mut self.adopt.classes[&c];
        (x.above, x.size) = (names, size);
    }
    /// What the program gives objects of a class under a name.
    fn gives(&self, c: u32, name: Atom) -> Option<Ty> {
        let all = self.adopt.classes.get(&c)?.made.iter().filter_map(|&o| self.obj(o).props.get(&name));
        all.filter(|p| p.exists || p.get.is_some() || p.set.is_some()).fold(None, |t, p| Some(t.unwrap_or(Ty::none()).join(&p.cell.ty)))
    }

    // ----- the stores -----
    /// What a store by name puts into an object. Parsed objects stay where the text had them: else one could have several
    /// roles.
    pub(super) fn stays(&mut self, o: Obj, t: &Ty, r: Reader) -> Ty {
        let moves = |a: &Self| t.objs.list().iter().any(|&x| a.is_parsed(x)) && matches!(a.p.fns[r.0 as usize].op(r.1), Op::SetProp(_) | Op::SetElem);
        if !self.is_parsed(o) || self.obj(o).kind == OKind::Array || !moves(self) {
            return t.clone();
        }
        self.adopt.moves.insert((r.0, r.1));
        let objs = t.objs.filter(|x| !self.is_parsed(x));
        if objs.list().is_empty() { t.drop(OBJ) } else { Ty { objs, ..t.clone() } }
    }
    /// The objects that a loop copies properties from with this store, if some are parsed data or copies of it.
    pub(super) fn copies_data(&mut self, t: &Ty, index: V, val: V, r: Reader) -> Option<Vec<Obj>> {
        let from = cases::copies_from(&self.p.fns[r.0 as usize], index, val)?;
        if !t.objs.list().iter().any(|&o| matches!(self.obj(o).kind, OKind::Instance(_))) {
            return None;
        }
        let all: Vec<Obj> = self.ty(r.0, from).objs.list().iter().copied().filter(|&o| self.obj(o).kind != OKind::Proxy).collect();
        all.iter().for_each(|&o| self.look(o, r));
        if !all.iter().any(|&o| self.is_copy(o)) {
            return None;
        }
        self.adopt.could = true;
        self.adopt.on.then_some(all)
    }
    /// Is this parsed data or a copy of it, whose names aren't known either?
    fn is_copy(&self, o: Obj) -> bool {
        let x = self.obj(o);
        self.is_data(o)
            || self.adopt.copies.contains(&o)
            || x.kind == OKind::Literal && x.dict && x.elem.ty.objs.list().iter().any(|y| self.is_data(*y))
    }
    /// Notes which parsed objects in a type are known under another name than this.
    fn note_strays(&mut self, t: &Ty, name: Atom) {
        for &o in t.objs.list() {
            if self.is_data(o) || self.adopt.roles.iter().any(|x| x.o == o && x.name != name) {
                self.adopt.strayed.insert((name, self.obj(o).kind == OKind::Array));
            }
        }
    }
    /// Can a parsed object have several roles? It has the one for its name, or that of the object it's in if that doesn't
    /// know the name.
    pub fn moved(&self) -> bool {
        let all = &self.adopt.roles;
        let inner = |x: &Role, list: bool| !x.list && self.obj(x.o).elem.ty.objs.list().iter().any(|&o| all.iter().any(|y| y.o == o && y.list == list));
        [false, true].into_iter().any(|list| {
            let of = || all.iter().filter(|x| x.list == list);
            let loose = all.iter().any(|x| inner(x, list));
            loose && of().count() > 1 || of().any(|x| x.name == OTHER) && of().count() > 1 || self.adopt.strayed.iter().any(|&(n, l)| l == list && (loose || of().any(|x| n == OTHER || x.name == n)))
        })
    }
    /// The part of what a loop reads under a name that the program itself has put there. Whatever else there is the check
    /// refuses.
    fn theirs(&mut self, x: &Ty, from: &[Obj], name: Atom, r: Reader) -> Ty {
        let mut out = Ty::none();
        for &o in from {
            let t = if self.is_copy(o) {
                let named = self.adopt.named.get(&(o, name)).cloned().unwrap_or(Ty::none());
                named.join(&self.writes(o, Some(name)))
            } else {
                // What an instance has from a text isn't the program's either.
                self.adopt.apart = true;
                let t = self.listed_prop(o, name, r);
                self.adopt.apart = false;
                t
            };
            self.note_strays(&t, name);
            out = out.join(&self.not_parsed(&t));
        }
        self.among(x, &out)
    }
    fn among(&self, x: &Ty, t: &Ty) -> Ty {
        let t = t.keep(x.k);
        if t.may(OBJ) { t.join(&self.own(x)) } else { t }
    }
    /// Adds the program's own lists in what a loop reads, if a parsed one can be there: the runtime can't tell which it is.
    fn with_lists(&self, t: Ty, x: &Ty) -> Ty {
        let list = |o: Obj| self.obj(o).kind == OKind::Array;
        if !t.objs.list().iter().any(|&o| list(o) && self.is_role(o)) {
            return t;
        }
        let mine = self.own(x).objs.filter(list);
        if mine.list().is_empty() { t } else { t.join(&Ty { objs: mine, ..Ty::kinds(OBJ) }) }
    }
    /// The same under names that aren't known, with those that it can be.
    fn their_writes(&mut self, x: &Ty, from: &[Obj], k: &Ty, r: Reader) -> Vec<(Ty, Set)> {
        // Each name that's known to be there may have a case of its own.
        let (key, cases) = (open_names(k), self.has_others(r));
        let mut out: Vec<(Ty, Set)> = vec![];
        for &o in from {
            self.look(o, r);
            let copy = self.is_copy(o);
            let mut all = if copy || self.adopt.open.contains(&o) { self.adopt.written.get(&o).cloned().unwrap_or_default() } else { vec![(self.named_elem(o, None, &k.strs, true, r), Set::Any)] };
            if !cases && (copy || self.adopt.open.contains(&o)) {
                let props = if copy { self.names_given(o) } else { self.listed_ones(o) };
                all.extend(props.into_iter().filter(|p| self.has_name(&k.strs, p.0)).map(|p| (p.1, Set::Any)));
            }
            for (t, names) in all {
                self.note_strays(&t, OTHER);
                let t = self.among(x, &self.not_parsed(&t));
                let names = match &names {
                    Set::But(b) => key.without(b),
                    Set::Any => key.clone(),
                    _ => names,
                };
                // Those of symbols aren't listed.
                if t.is_none() || !names.any() {
                    continue;
                }
                match out.iter_mut().find(|y| y.1 == names) {
                    Some(y) => y.0 = y.0.join(&t),
                    None => out.push((t, names)),
                }
            }
        }
        out
    }
    /// A type without parsed objects, except those that have a role.
    fn not_parsed(&self, t: &Ty) -> Ty {
        let objs = t.objs.filter(|o| !self.is_data(o));
        if objs.list().is_empty() { t.drop(OBJ) } else { Ty { objs, ..t.clone() } }
    }
    /// The objects in a type that no text gave the program.
    fn own(&self, t: &Ty) -> Ty {
        let objs = t.objs.filter(|o| !self.is_data(o) && !self.is_role(o));
        if objs.list().is_empty() { Ty::none() } else { Ty { objs, ..Ty::kinds(OBJ) } }
    }
    /// What an object gets that's copied from another one. What it has from a text doesn't count as written.
    pub(super) fn note_copied(&mut self, to: Obj, from: Obj, props: &[(Atom, Ty)]) {
        if !self.adopt.on {
            return;
        }
        let copy = self.is_copy(from);
        if copy || self.adopt.open.contains(&from) {
            self.adopt.copies.insert(to);
        }
        for (n, t) in props {
            let t = if copy { self.adopt.named.get(&(from, *n)).cloned() } else { Some(t.clone()) };
            t.into_iter().for_each(|t| self.note_named(to, *n, &t));
        }
        let x = self.obj(from);
        let all = match (copy || self.adopt.open.contains(&from), x.table()) {
            (true, _) => self.adopt.written.get(&from).cloned().unwrap_or_default(),
            (_, true) => vec![(x.elem.ty.clone(), if x.dict { x.names.clone() } else { Set::Numbers })],
            _ => vec![],
        };
        all.iter().for_each(|(t, names)| self.add_written(to, t, names));
    }
    /// Stores what a loop copies from parsed data under one of the names that a key can be.
    pub(super) fn adopt(&mut self, t: &Ty, k: &Ty, x: &Ty, from: &[Obj], at: (V, V), r: Reader) {
        let all = t.objs.list().iter().copied();
        let (mine, others): (Vec<Obj>, Vec<Obj>) = all.partition(|&o| matches!(self.obj(o).kind, OKind::Instance(_)));
        if !others.is_empty() {
            self.set_under(&Ty { objs: Set::Of(others.into()), ..t.clone() }, k, x, false, Some(at), r);
        }
        self.adopt.stores.insert((r.0, r.1));
        let names = self.names_in(k);
        let writes = if names.is_none() { self.their_writes(x, from, k, r) } else { vec![] };
        for o in mine {
            let OKind::Instance(c) = self.obj(o).kind else { unreachable!() };
            self.follow(c, r);
            self.note_inherited(c);
            self.open_to_data(o);
            let above: Vec<Atom> = self.adopt.classes[&c].above.iter().copied().collect();
            for (t, names) in &writes {
                let names = &names.without(&above);
                let y = self.stands_for(t, OTHER, false);
                let y = self.with_lists(t.join(&y), x);
                self.gets(c, OTHER, &y);
                if names == &Set::Numbers { self.number(o, &y, false, r) } else { self.set_any(o, &y, names, r) }
            }
            let list = names.clone().unwrap_or_else(|| {
                let made = &self.adopt.classes[&c].made;
                let all: indexmap::IndexSet<Atom, FxBuildHasher> = made.iter().flat_map(|&o| self.obj(o).props.iter().filter(|(n, p)| p.exists && !self.is_unlisted(**n)).map(|p| *p.0)).collect();
                all.into_iter().filter(|&n| !self.is_symbol(n) && self.has_name(&k.strs, n)).collect()
            });
            for n in list {
                let theirs = match names {
                    Some(_) => self.theirs(x, from, n, r),
                    None => writes.iter().filter(|w| self.has_name(&w.1, n)).fold(Ty::none(), |t, w| t.join(&w.0)),
                };
                let like = self.gives(c, n).unwrap_or(Ty::none()).join(&theirs);
                let y = self.stands_for(&like, n, self.is_tag(c, n, r));
                let y = self.with_lists(theirs.join(&y), x);
                self.gets(c, n, &y);
                if !y.is_none() {
                    self.set_prop(o, n, &y, false, r);
                }
            }
        }
    }
    fn gets(&mut self, c: u32, name: Atom, t: &Ty) {
        if t.is_none() {
            return;
        }
        let old = self.adopt.gets.entry((c, name)).or_insert(Ty::none());
        *old = old.join(t);
    }
    /// Has a store looked at again when the program gives any object of a class something else.
    fn follow(&mut self, c: u32, r: Reader) {
        let x = &mut self.adopt.classes[&c];
        if !x.stores.insert(r) {
            return;
        }
        if !x.places.contains(&(r.0, r.1)) {
            x.places.push((r.0, r.1));
        }
        for o in self.adopt.classes[&c].made[..self.adopt.classes[&c].known].to_vec() {
            self.look(o, r);
        }
    }
    /// The same when there are more objects of a class. Tells whether there were.
    fn follow_new(&mut self) -> bool {
        let mut any = false;
        for i in 0..self.adopt.classes.len() {
            let x = &mut self.adopt.classes[i];
            if x.stores.is_empty() || x.known == x.made.len() {
                continue;
            }
            let (new, stores): (Vec<Obj>, Vec<Reader>) = (x.made[x.known..].to_vec(), x.stores.iter().copied().collect());
            x.known = x.made.len();
            for &o in &new {
                stores.iter().for_each(|&r| self.look(o, r));
            }
            self.wake(stores);
            any = true;
        }
        any
    }
    fn open_to_data(&mut self, o: Obj) {
        if !self.adopt.open.insert(o) {
            return;
        }
        let x = &mut self.objs[o as usize];
        if !std::mem::replace(&mut x.dict, true) {
            x.names = Set::none();
        }
        self.fill(o);
        self.quietly(|a| a.elem_write(o, &Ty::kinds(PLAIN)));
        let all = self.interested(o);
        self.wake(all);
    }

    // ----- roles -----
    fn role(&mut self, name: Atom, list: bool) -> Obj {
        if let Some(x) = self.adopt.roles.iter().find(|x| x.name == name && x.list == list) {
            return x.o;
        }
        let o = self.object(if list { OKind::Array } else { OKind::Json }, self.at);
        self.adopt.roles.push(Role { name, list, o });
        if list {
            self.objs[o as usize].generic = true;
            self.resize(o);
        }
        o
    }
    /// The classes whose objects get something from a text, with what they can have under a name that isn't one of theirs,
    /// and under each of those.
    pub fn checked_types(&self) -> Vec<(u32, Ty, Vec<(Atom, Ty)>)> {
        let x = &self.adopt;
        let gets = |c: u32, n: Atom| x.gets.get(&(c, n)).cloned().unwrap_or(Ty::none());
        let mut out = vec![];
        for (&c, class) in x.classes.iter().filter(|x| !x.1.stores.is_empty()) {
            let made = class.made.iter().flat_map(|&o| self.obj(o).props.iter().filter(|(_, p)| p.exists || p.get.is_some() || p.set.is_some()).map(|p| *p.0));
            let mut names: indexmap::IndexSet<Atom, FxBuildHasher> = made.chain(x.gets.keys().filter(|k| k.0 == c && k.1 != OTHER).map(|k| k.1)).collect();
            names.extend(class.above.iter().copied());
            out.push((c, gets(c, OTHER).join(&Ty::kinds(PLAIN)), names.into_iter().map(|n| (n, gets(c, n))).collect()));
        }
        out
    }
    /// The objects of a class that the program makes.
    pub fn all_made(&self, c: u32) -> &[Obj] {
        self.adopt.classes.get(&c).map_or(&[], |x| &x.made)
    }
    pub fn is_data(&self, o: Obj) -> bool {
        self.adopt.data.contains(&o)
    }
    /// Is this parsed data, by either name?
    pub fn is_parsed(&self, o: Obj) -> bool {
        self.adopt.on && (self.is_data(o) || self.is_role(o))
    }
    fn is_role(&self, o: Obj) -> bool {
        self.adopt.roles.iter().any(|x| x.o == o)
    }
    /// Can parsed data take the place of this object, and is that a list?
    fn likeness(&self, o: Obj) -> Option<bool> {
        match self.obj(o).kind {
            OKind::Array => Some(true),
            OKind::Literal | OKind::Json => Some(false),
            _ => None,
        }
        .filter(|_| !self.is_data(o))
    }
    /// What parsed data has in place of these values, which the program has under a name. A few texts are just examples,
    /// except where they tell objects of a class from others.
    fn stands_for(&mut self, t: &Ty, name: Atom, few: bool) -> Ty {
        let mut out = t.keep(PLAIN);
        for (k, all) in [(NUM, Ty::number()), (STR, Ty::string()), (BOOL, Ty::kinds(BOOL)), (NULLISH, Ty::kinds(NULL))] {
            if t.may(k) && !(k == STR && few && !t.strs.any()) {
                out = out.join(&all);
            }
        }
        for list in [false, true] {
            if t.objs.list().iter().any(|&o| self.likeness(o) == Some(list)) {
                out = out.join(&Ty::obj(self.role(name, list)));
            }
        }
        out
    }
    /// The program's own objects and lists under each name, as far as parsed data can take their place.
    fn likes(&self) -> FxHashMap<Atom, [Vec<Obj>; 2]> {
        let mut out: FxHashMap<Atom, [Vec<Obj>; 2]> = Default::default();
        let mut seen: FxHashSet<(Atom, Obj)> = Default::default();
        let mut work: Vec<(Atom, Obj)> = vec![];
        let add = |n: Atom, t: &Ty, work: &mut Vec<(Atom, Obj)>| work.extend(t.objs.list().iter().map(|&o| (n, o)));
        for (&(c, n), t) in &self.adopt.gets {
            add(n, t, &mut work);
            add(n, &self.gives(c, n).unwrap_or(Ty::none()), &mut work);
        }
        for x in &self.adopt.roles {
            add(x.name, &self.obj(x.o).elem.ty, &mut work);
            self.obj(x.o).props.iter().filter(|_| !x.list).for_each(|(&n, p)| add(n, &p.cell.ty, &mut work));
        }
        while let Some((n, o)) = work.pop() {
            let Some(list) = self.likeness(o).filter(|_| !self.is_role(o)) else { continue };
            if !seen.insert((n, o)) {
                continue;
            }
            out.entry(n).or_default()[list as usize].push(o);
            let x = self.obj(o);
            add(n, &x.elem.ty, &mut work);
            x.tuple.iter().flatten().for_each(|c| add(n, &c.ty, &mut work));
            x.props.iter().filter(|(_, p)| !list && p.exists && p.listed()).for_each(|(&m, p)| add(m, &p.cell.ty, &mut work));
        }
        out
    }
    /// Gives every role what the program's own objects in its place have, and what the program writes into parsed data to
    /// both. Tells whether that changed anything.
    pub(super) fn keep_alike(&mut self) -> bool {
        if self.adopt.stores.is_empty() {
            return false;
        }
        let (before, changed) = (self.adopt.count(), self.changed.take());
        let mut any = self.follow_new();
        let likes = self.likes();
        let mut i = 0;
        while i < self.adopt.roles.len() {
            let Role { name, list, o } = self.adopt.roles[i];
            for x in likes.get(&name).map(|x| x[list as usize].clone()).unwrap_or_default() {
                let t = self.obj(x).tuple.iter().flatten().fold(self.obj(x).elem.ty.clone(), |t, c| t.join(&c.ty));
                // The runtime can't tell a list that the program made from a parsed one. So if one has parsed objects, the
                // other may as well.
                let parsed = if list { t.objs.filter(|o| self.is_data(o)) } else { Set::none() };
                let mut t = self.stands_for(&t, name, false);
                if !parsed.list().is_empty() {
                    t = t.join(&Ty { objs: parsed, ..Ty::kinds(OBJ) });
                }
                self.quietly(|a| a.elem_write(o, &t));
                let props = if list { vec![] } else { self.listed_ones(x) };
                for (n, t) in props {
                    let t = self.stands_for(&t, n, false);
                    any |= self.role_gets(o, n, &t);
                }
            }
            // What the program puts there itself has a role as well.
            let t = self.obj(o).elem.ty.clone();
            let t = self.stands_for(&t, name, false);
            self.quietly(|a| a.elem_write(o, &t.join(&Ty::kinds(if list { 0 } else { PLAIN }))));
            for (n, t) in if list { vec![] } else { self.listed_ones(o) } {
                let t = self.stands_for(&t, n, false);
                any |= self.role_gets(o, n, &t);
            }
            i += 1;
        }
        for list in [false, true] {
            any |= self.link(list);
        }
        any |= self.changed.is_none() && !any && self.note_lacking();
        any |= self.changed.is_some() || before != self.adopt.count();
        self.changed = self.changed.or(changed);
        any
    }
    fn listed_ones(&self, o: Obj) -> Vec<(Atom, Ty)> {
        let plain = |p: &Prop| p.exists && p.listed() && p.get.is_none() && p.set.is_none();
        self.obj(o).props.iter().filter(|(n, p)| plain(p) && !self.is_symbol(**n)).map(|(&n, p)| (n, p.cell.ty.clone())).collect()
    }
    fn role_gets(&mut self, o: Obj, n: Atom, t: &Ty) -> bool {
        let new = !self.obj(o).props.get(&n).is_some_and(|p| p.exists);
        self.quietly(|a| a.hold(o, n, t));
        new
    }
    /// What the program writes into parsed objects, or into parsed lists, is there whichever way it gets to them.
    fn link(&mut self, list: bool) -> bool {
        let data: Vec<Obj> = self.adopt.data.iter().copied().filter(|&o| (self.obj(o).kind == OKind::Array) == list).collect();
        let roles: Vec<(Atom, Obj)> = self.adopt.roles.iter().filter(|x| x.list == list).map(|x| (x.name, x.o)).collect();
        let mut any = false;
        for &o in &data {
            let t = self.writes(o, None);
            self.note_strays(&t, OTHER);
            self.names_given(o).iter().for_each(|(n, t)| self.note_strays(t, *n));
        }
        for &(name, o) in &roles {
            self.note_strays(&self.obj(o).elem.ty.clone(), name);
            for (n, t) in if list { vec![] } else { self.listed_ones(o) } {
                self.note_strays(&t, n);
            }
        }
        let moved = self.moved();
        let (mut elem, mut props): (Ty, Vec<(Atom, Ty)>) = (Ty::none(), vec![]);
        for &o in &data {
            elem = elem.join(&self.writes(o, None));
            props.extend(self.names_given(o));
        }
        for &(_, o) in roles.iter().filter(|_| moved) {
            elem = elem.join(&self.obj(o).elem.ty);
            props.extend(if list { vec![] } else { self.listed_ones(o) });
        }
        for &(_, o) in &roles {
            for (n, t) in &props {
                any |= self.role_gets(o, *n, t);
            }
            if !elem.is_none() {
                self.quietly(|a| if list { a.elem_write(o, &elem) } else { a.make_dict(o, &elem, &Set::Any) });
            }
        }
        // What has a role is parsed data to begin with. Reading that by name can give `undefined` anyway.
        for &(_, o) in &roles {
            let (all, props) = (self.writes(o, None), self.names_given(o));
            for &d in &data {
                let own = props.iter().fold(all.drop(OBJ), |t, p| t.join(&p.1.drop(OBJ))).join(&self.own(&all));
                self.quietly(|a| a.elem_write(d, &own));
                for (n, t) in &props {
                    let t = self.own(t);
                    any |= !t.is_none() && self.role_gets(d, *n, &t);
                }
            }
        }
        // The same goes for everything else about them.
        let all: Vec<Obj> = data.iter().copied().chain(roles.iter().map(|x| x.1)).collect();
        let flags = |x: &AObj| [x.numbered, x.symbolic, x.holes, x.gaps, x.shrinks, x.beside, x.frozen];
        let on = all.iter().fold([false; 7], |on, &o| std::array::from_fn(|i| on[i] || flags(self.obj(o))[i]));
        let (loses, one) = (data.iter().any(|o| self.adopt.shed.contains(o)), roles.iter().any(|x| self.obj(x.1).sheds));
        for &o in &all {
            let sheds = self.obj(o).sheds || loses || one && (moved || data.contains(&o));
            let new = flags(self.obj(o)) != on || self.obj(o).sheds != sheds;
            let x = &mut self.objs[o as usize];
            [x.numbered, x.symbolic, x.holes, x.gaps, x.shrinks, x.beside, x.frozen] = on;
            x.sheds = sheds;
            if new {
                let all = self.interested(o);
                self.wake(all);
                any = true;
            }
            if self.obj(o).props.iter().any(|(_, p)| p.get.is_some() || p.set.is_some()) {
                let (f, v) = *self.adopt.stores.iter().min().unwrap();
                self.unsupported(f, v, "making objects of a class from parsed JSON that the program gives getters or setters");
            }
        }
        any
    }
}
