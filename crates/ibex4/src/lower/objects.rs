//! Plain objects: making them, and reading and writing their properties.
//!
//! @ref LLP 0038#4-values-and-objects — an access is one load when the property is known to be at home

use super::among::Among;
use super::calls::class_of;
use super::tables::Name;
use super::*;

/// The key of a property that is read or written.
pub(super) enum Key {
    Name(Atom),
    At(V),
    None,
}

/// What reading a property gives, for the objects made at one place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Way {
    /// There since the object was made, and never removed.
    Home(Home),
    /// There when the object was made, or added since. The runtime puts it at home too if there's room.
    Born(Home),
    /// Found on a prototype.
    Known(Known),
    /// Never there, neither on the object nor on anything it inherits from.
    Absent,
    Other,
}

impl<'a> Low<'a> {
    pub(super) fn way(&self, o: Obj, name: Atom) -> Way {
        let x = self.a.obj(o);
        let mine = x.props.get(&name).filter(|p| p.exists);
        // A method of the class or of its instances that nothing replaces.
        if let (OKind::Class(_) | OKind::Proto(_), Some(p)) = (x.kind, mine.filter(|p| p.always && p.get.is_none() && p.set.is_none())) {
            if let Some(k) = constant(self.a, &p.cell.ty) {
                return Way::Known(k);
            }
        }
        if let Some(h) = self.l.fixed(self.a, o, name) {
            return Way::Home(h);
        }
        let own = mine.is_some();
        if own {
            // What an error only inherits is at home too, but storing it takes more than that.
            let later = matches!(x.kind, OKind::Literal | OKind::Instance(_) | OKind::Class(_)) && !x.error && !x.props[&name].lent;
            let born = later || self.l.born(o).contains(&name);
            let plain = x.props[&name].get.is_none() && x.props[&name].set.is_none();
            return match self.l.homes.get(&name) {
                Some(&h) if born && plain => Way::Born(h),
                _ => Way::Other,
            };
        }
        let private = self.a.p.privates.get(&name);
        if self.has_prototype(o, name) {
            return Way::Other;
        }
        if private.is_some_and(|p| p.own() || x.proto.is_none()) {
            return Way::Absent;
        }
        if private.is_none() && self.a.is_open(o, name) || !matches!(x.kind, OKind::Literal | OKind::Instance(_) | OKind::Class(_) | OKind::Proto(_)) {
            return Way::Other;
        }
        self.inherits(o, name)
    }
    /// Is this the `prototype` that a class or a plain function has?
    fn has_prototype(&self, o: Obj, name: Atom) -> bool {
        matches!(self.a.obj(o).kind, OKind::Class(_) | OKind::Function(_)) && self.a.p.atoms.bytes(name) == b"prototype"
    }
    /// What reading a property gives if the object doesn't have it itself.
    fn inherits(&self, o: Obj, name: Atom) -> Way {
        self.inherits_past(o, name, 0)
    }
    /// The same, after so many steps. What stands for several objects can seem to inherit from itself.
    fn inherits_past(&self, o: Obj, name: Atom, steps: u32) -> Way {
        let (x, up) = (self.a.obj(o), self.a.above(o));
        let mut out = vec![];
        for p in up.objs {
            let q = self.a.obj(p);
            let private = self.a.is_private(name);
            out.push(match q.props.get(&name).filter(|q| q.exists) {
                _ if steps > 16 => Way::Other,
                Some(m) if m.always && m.get.is_none() && m.set.is_none() => constant(self.a, &m.cell.ty).map_or(Way::Other, Way::Known),
                Some(_) => Way::Other,
                None if !private && self.a.is_open(p, name) || !matches!(q.kind, OKind::Literal | OKind::Instance(_) | OKind::Class(_) | OKind::Proto(_)) => Way::Other,
                None => self.inherits_past(p, name, steps + 1),
            });
        }
        if up.ends {
            out.push(Way::Absent);
        }
        if up.usual {
            let tagged = Some(name) == self.a.p.tag && self.a.has_tag(o);
            out.push(if matches!(x.kind, OKind::Class(_)) || tagged || crate::infer::inherited(&self.a.p.atoms.get(name)) { Way::Other } else { Way::Absent });
        }
        if out.windows(2).all(|w| w[0] == w[1]) { out.pop().unwrap_or(Way::Other) } else { Way::Other }
    }
    /// The shape numbers of objects as they were made, if they are consecutive.
    fn births(&self, objs: &[Obj]) -> Option<(i64, i64)> {
        let mut n: Vec<i64> = objs.iter().map(|o| self.l.shape.get(o).map(|&n| n as i64)).collect::<Option<_>>()?;
        n.sort();
        n.dedup();
        (!n.is_empty() && n[n.len() - 1] - n[0] + 1 == n.len() as i64).then(|| (n[0], n.len() as i64))
    }
    pub(super) fn shape_of(&mut self, p: V) -> V {
        self.ld(Mt::W, p, abi::H_SHAPE, Alias::Shape, Rep::I32)
    }
    /// The shape of any value, or 0 for a number, and whether it isn't one, if that's not certain.
    pub(super) fn any_shape(&mut self, x: V) -> (V, V, Option<V>) {
        let r = self.conv(x, Rep::Ref);
        let p = self.ptr(r);
        let s = self.shape_of(p);
        if !self.out.rep(x).untyped() {
            return (p, s, None);
        }
        // Where a number seems to point there may be anything.
        let is = self.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
        let none = self.k(shape::FREE as i64, Rep::I32);
        (p, self.sel(is, s, none), Some(is))
    }
    /// The record of a shape, which must be a real one: others would lead out of the cage.
    pub(super) fn record(&mut self, s: V) -> V {
        let (w, vm) = (self.cv(Conv::Zext, s, Rep::Ptr), self.vm());
        self.e(Op::AShl(Alu::Add, abi::SHAPE_SHIFT as u8), &[vm, w], Rep::Ptr)
    }
    pub(super) fn about(&mut self, s: V, what: u32, rep: Rep) -> V {
        let rec = self.record(s);
        self.ld(Mt::W, rec, abi::SHAPES + what, Alias::Frozen, rep)
    }
    /// `typeof` any value.
    pub(super) fn type_name(&mut self, v: V) -> V {
        let x = self.raw(v);
        let (_, s, _) = self.any_shape(x);
        self.about(s, abi::sh::TYPE, Rep::Ref)
    }
    /// Is the property at home in this object, whatever it is? `x` is any value. If this isn't `exact`, it may say no
    /// for an object that has changed since it was made, or that may or may not have it. Also gives its address and its
    /// shape.
    pub(super) fn at_home(&mut self, x: V, objs: &[Obj], name: Atom, h: Home, exact: bool) -> (V, V, V) {
        let (p, s, is) = self.any_shape(x);
        let born: Vec<Obj> = objs.iter().copied().filter(|&o| matches!(self.way(o, name), Way::Home(_) | Way::Born(_))).collect();
        // A literal is born without what's written after a spread.
        let has = |&o: &Obj| self.l.born(o).contains(&name);
        let sure = |&o: &Obj| match self.way(o, name) {
            Way::Home(_) | Way::Born(_) => self.l.stable(self.a, o),
            way => way == Way::Absent,
        };
        let births = self.births(&born).filter(|_| if exact { objs.iter().all(sure) } else { born.iter().all(has) });
        let mut ok = match births {
            Some((lo, n)) => {
                let d = self.aluk(Alu::Sub, s, lo);
                self.cmpk(Cc::Lo, d, n)
            }
            None => {
                // Each shape lists the name that is at home at each offset.
                let have = self.about(s, abi::sh::ROW + h.off, Rep::Ref);
                let k = self.im.atom(&self.a.p.atoms, self.l, name);
                self.cmpk(Cc::Eq, have, k as i64)
            }
        };
        if let Some(is) = is {
            ok = self.e(Op::A(Alu::And), &[is, ok], Rep::Bool);
        }
        (ok, p, s)
    }
    /// How the program writes what this instruction calls or goes over, or 0.
    pub(super) fn said(&mut self) -> V {
        match self.src.said.get(&self.now) {
            Some(&n) if !self.src.ours => self.atom(n),
            _ => self.k(0, Rep::Ref),
        }
    }
    /// Raises the error for a property of null or undefined, when the value can be either.
    pub(super) fn check_nullish(&mut self, v: V, key: Key, set: bool) {
        if !self.ty(v).may(NULLISH) {
            return;
        }
        let ok = self.is_kind(v, !NULLISH);
        if self.out.int(ok) == Some(1) {
            return;
        }
        let bad = self.unless(ok, true);
        let good = self.cur;
        self.start(bad);
        let x = self.raw(v);
        let k = match key {
            Key::Name(n) => {
                let n = self.atom(n);
                self.conv(n, Rep::Loose)
            }
            Key::At(k) => self.raw(k),
            Key::None => self.known(Known::Odd(abi::EMPTY), Rep::Loose),
        };
        if self.from_pattern() {
            // A key that isn't written as one isn't told.
            let hidden = matches!(key, Key::At(k) if !matches!(self.src.op(k), Op::Num(_)));
            let k = if hidden { self.known(Known::Odd(abi::EMPTY), Rep::Loose) } else { k };
            let name = self.said();
            self.rt(Rt::throw_destructure, &[x, k, name]);
        } else {
            let set = self.i(set as i64);
            self.rt(Rt::throw_nullish, &[x, k, set]);
        }
        self.start(good);
    }
    /// Is this the first thing that a pattern reads?
    pub(super) fn from_pattern(&self) -> bool {
        self.src.said.contains_key(&self.now) && matches!(self.src.op(self.now), Op::GetProp(_) | Op::GetElem | Op::ObjRest(_))
    }

    pub(super) fn get_prop(&mut self, v: V, base: V, name: Atom) {
        // A method that each call picks by the object's shape is never read.
        let calls = |i: &Inst| i.op == Op::Call && i.a[0] == v && i.a[1] == base && !i.a[2..].contains(&v);
        if (self.by_shape(v).is_some() || self.by_kind(v).is_some()) && self.src.insts.iter().filter(|i| calls(i)).count() == self.uses[v as usize] as usize {
            self.check_nullish(base, Key::Name(name), false);
            return if self.dead || self.by_shape(v).is_some() || self.at_once(v, name) { } else { self.read_method(v, base, name) };
        }
        self.read_prop(v, base, name)
    }
    pub(super) fn read_prop(&mut self, v: V, base: V, name: Atom) {
        if self.is_record(base) {
            self.check_nullish(base, Key::Name(name), false);
            return if self.dead { } else { self.match_prop(v, base, name) };
        }
        let (t, b) = (self.ty(v), self.ty(base));
        let rep = rep_of(t);
        let solid = b.drop(NULLISH);
        let objs = b.objs.list();
        let is_len = self.a.p.atoms.bytes(name) == b"length";
        let arrays = !objs.is_empty() && objs.iter().all(|&o| matches!(self.a.obj(o).kind, OKind::Array | OKind::Typed(_)));
        let tables = !objs.is_empty() && objs.iter().all(|&o| matches!(self.a.obj(o).kind, OKind::Map | OKind::Set)) && self.a.p.atoms.bytes(name) == b"size";
        if self.about_bytes(v, base, name) || self.get_last(v, base, name) {
            return;
        }
        if matches!(self.src.op(base), Op::Rest(_)) && self.l.sigs[self.f as usize].counted {
            if constant(self.a, t).is_none() {
                let n = self.param(self.out.params.len() - 1);
                self.set(v, n);
            }
            return;
        }
        let ways: Vec<Way> = objs.iter().map(|&o| self.way(o, name)).collect();
        let fixed = !ways.is_empty() && ways.iter().all(|w| matches!(w, Way::Home(_)));
        let easy = is_len && (solid.only(STR) || solid.only(OBJ) && arrays) || solid.only(OBJ) && (fixed || tables);
        let getter = objs.iter().any(|&o| self.has_getter(o, name));
        if easy || constant(self.a, t).is_some() && !getter {
            self.check_nullish(base, Key::Name(name), false);
            if self.dead || constant(self.a, t).is_some() {
                return;
            }
            let r = self.get(base, Rep::Ref);
            let p = self.ptr(r);
            let x = if let (true, Way::Home(h)) = (fixed, ways.first().copied().unwrap_or(Way::Other)) {
                self.ld(h.slot.mt(), p, h.off, Alias::Field(name), h.slot.rep())
            } else if solid.only(STR) {
                self.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32)
            } else if tables {
                self.ld(Mt::W, p, abi::MAP_SIZE, Alias::Keys, Rep::I32)
            } else {
                let c = self.l.class(objs[0]);
                self.ld(Mt::W, p, abi::ARR_LEN, Alias::ArrLen(c), Rep::I32)
            };
            return self.set(v, x);
        }
        let unread = self.val[v as usize] == NONE;
        // Text among other things, as from `+` when one side may be missing, or an array.
        if is_len && b.may(STR) && !solid.only(STR) && unread {
            let ways = self.among(base, Among::Text, None).unwrap();
            return self.read_either(v, base, name, ways);
        }
        if let Some(ways) = if is_len && unread { self.among(base, Among::Array, None) } else { None } {
            return self.read_either(v, base, name, ways);
        }
        let getter = self.accessor(objs, name, false);
        // The objects among other things have a getter that's known, or some of the objects do.
        if getter.is_some() && !solid.only(OBJ) && !b.objs.any() && unread {
            let ways = (self.is_kind(base, OBJ), b.keep(OBJ), b.drop(OBJ));
            return self.read_either(v, base, name, ways);
        }
        if let Some(ways) = if getter.is_none() && unread { self.accessor_among(base, name, false) } else { None } {
            return self.read_either(v, base, name, ways);
        }
        if let (Some((g, at)), true) = (getter, solid.only(OBJ)) {
            self.check_nullish(base, Key::Name(name), false);
            if self.dead {
                return;
            }
            let f = self.beside(base, g, at);
            let x = self.call_fn(g, f, Arg::Src(base), &[]);
            return self.set(v, x);
        }
        // Each of these objects either has the property at home, or doesn't have it at all.
        let homes = ways.iter().find_map(|w| if let Way::Home(h) = w { Some(*h) } else { None });
        if let (Some(h), true) = (homes, solid.only(OBJ) && !b.objs.any() && ways.iter().all(|w| matches!(w, Way::Home(_) | Way::Absent))) {
            self.check_nullish(base, Key::Name(name), false);
            if self.dead {
                return;
            }
            if !t.may(UNDEF) {
                // Those that don't have it never get here.
                let r = self.get(base, Rep::Ref);
                let p = self.ptr(r);
                let y = self.ld(h.slot.mt(), p, h.off, Alias::Field(name), h.slot.rep());
                return self.set(v, y);
            }
            let x = self.raw(base);
            let (ok, p, _) = self.at_home(x, objs, name, h, true);
            let y = self.either(ok, rep, |s| s.ld(h.slot.mt(), p, h.off, Alias::Field(name), h.slot.rep()), |s| s.missing(rep));
            return self.set(v, y);
        }
        if self.from_pattern() {
            self.check_nullish(base, Key::Name(name), false);
            if self.dead {
                return;
            }
        }
        if self.only_dictionaries(base) {
            let x = self.dict_get(base, Name::Is(name), rep);
            return self.set(v, x);
        }
        let x = self.raw(base);
        let any = ways.iter().find_map(|w| if let Way::Home(h) | Way::Born(h) = w { Some(*h) } else { None });
        let n = self.atom(name);
        let home = any.or_else(|| objs.iter().any(|&o| self.a.is_open(o, name)).then(|| self.l.homes.get(&name).copied()).flatten());
        // Nothing that these objects have under this name may fit there.
        let home = home.filter(|h| holds(h.slot, t));
        // Do these objects give nothing when they don't have it themselves?
        let nothing = |&o: &Obj| match self.a.obj(o).kind {
            OKind::Literal | OKind::Instance(_) | OKind::Proto(_) | OKind::Json => self.inherits(o, name) == Way::Absent,
            _ => class_of(self.a.obj(o).kind).is_some(),
        };
        let nothing = t.may(UNDEF) && !b.objs.any() && objs.iter().all(nothing);
        let y = match home {
            Some(h) if nothing => {
                // What isn't at home is either somewhere else or nowhere.
                let (ok, p, shape) = self.at_home(x, objs, name, h, true);
                let mut arms = vec![];
                let lacks = self.unless(ok, !ways.contains(&Way::Absent));
                let y = self.ld(h.slot.mt(), p, h.off, Alias::Field(name), h.slot.rep());
                let y = self.conv(y, rep);
                self.arm(&mut arms, y);
                self.start(lacks);
                let whole = self.about(shape, abi::sh::WHOLE, Rep::I32);
                let whole = self.cmpk(Cc::Ne, whole, 0);
                let elsewhere = self.unless(whole, true);
                let y = self.missing(rep);
                self.arm(&mut arms, y);
                self.start(elsewhere);
                let y = self.elsewhere(base, x, n, rep);
                self.arm(&mut arms, y);
                self.meet(arms, rep)
            }
            Some(h) => {
                let (ok, p, _) = self.at_home(x, objs, name, h, false);
                self.either(ok, rep, |s| s.ld(h.slot.mt(), p, h.off, Alias::Field(name), h.slot.rep()), |s| s.elsewhere(base, x, n, rep))
            }
            None => self.elsewhere(base, x, n, rep),
        };
        self.set(v, y);
    }
    /// Reads a property whose name is one of a few, if the program never uses it for more than calls.
    pub(super) fn get_named(&mut self, v: V, base: V) -> bool {
        let calls = |i: &Inst| i.op == Op::Call && i.a[0] == v && i.a[1] == base && !i.a[2..].contains(&v);
        self.by_name(v).is_some() && self.src.insts.iter().filter(|i| calls(i)).count() == self.uses[v as usize] as usize
    }
    /// Can this be a table, or something whose elements aren't properties?
    fn unusual(&self, base: V, k: V) -> bool {
        let (b, names) = (self.ty(base), self.ty(k));
        !names.only(STR) || names.strs.any() || !b.drop(NULLISH).only(OBJ) || b.objs.any() || self.dictionaries(base)
    }
    /// The object's address, the place in it where a name's home is, and whether the property is there.
    fn place(&mut self, base: V, k: V) -> (V, V, V) {
        let (r, key) = (self.get(base, Rep::Ref), self.get(k, Rep::Ref));
        let (p, q) = (self.ptr(r), self.ptr(key));
        let off = self.ld(Mt::U16, q, abi::STR_HOME, Alias::Frozen, Rep::I32);
        let off = self.cv(Conv::Zext, off, Rep::I64);
        let at = self.e(Op::A(Alu::Add), &[p, off], Rep::Ptr);
        let s = self.shape_of(p);
        let rec = self.record(s);
        let row = self.e(Op::A(Alu::Add), &[rec, off], Rep::Ptr);
        let have = self.ld(Mt::W, row, abi::SHAPES + abi::sh::ROW, Alias::Frozen, Rep::Ref);
        (p, at, self.cmp(Cc::Eq, have, key))
    }
    /// Writes a property whose name is one of a few.
    pub(super) fn set_named(&mut self, base: V, k: V, val: V, define: bool) -> bool {
        if self.unusual(base, k) {
            return false;
        }
        let (b, t, names) = (self.ty(base), self.ty(val), self.ty(k));
        let mut slot = None;
        for n in names.strs.list() {
            let Some(h) = self.l.homes.get(n) else { return false };
            let usable = |&o: &Obj| {
                let x = self.a.obj(o);
                !x.frozen && x.props.get(n).is_some_and(|p| !p.guarded && p.get.is_none() && p.set.is_none())
            };
            if slot.is_some_and(|s| s != h.slot) || !admits(h.slot, t) || !b.objs.list().iter().all(usable) {
                return false;
            }
            slot = Some(h.slot);
        }
        let Some(slot) = slot else { return false };
        self.check_nullish(base, Key::At(k), true);
        if self.dead {
            return true;
        }
        let (p, at, ok) = self.place(base, k);
        let (x, y, z) = (self.raw(base), self.raw(k), self.raw(val));
        self.either(
            ok,
            Rep::None,
            |s| {
                let z = s.conv(z, slot.rep());
                s.st(slot.mt(), at, 0, Alias::Fields, z);
                s.barrier(p, 0, t);
                NONE
            },
            |s| s.rt(if define { Rt::def_elem } else { Rt::set_elem }, &[x, y, z]),
        );
        true
    }
    /// Reads a property whose name is one of a few. The name itself says where its home is.
    pub(super) fn named(&mut self, v: V, base: V, k: V) -> Option<V> {
        let (t, b, names) = (self.ty(v), self.ty(base), self.ty(k));
        if self.unusual(base, k) || constant(self.a, t).is_some() {
            return None;
        }
        let (mut slot, mut sure, mut never) = (None, true, true);
        for n in names.strs.list() {
            let h = self.l.homes.get(n)?;
            if slot.is_some_and(|s| s != h.slot) {
                return None;
            }
            slot = Some(h.slot);
            for &o in b.objs.list() {
                match self.way(o, *n) {
                    Way::Home(_) => {}
                    Way::Absent => sure = false,
                    _ => (sure, never) = (false, false),
                }
            }
        }
        let (slot, rep) = (slot.filter(|&s| holds(s, t))?, rep_of(t));
        self.check_nullish(base, Key::At(k), false);
        if self.dead {
            return Some(NONE);
        }
        let (_, at, ok) = self.place(base, k);
        // Those that don't have a name may never be read under it.
        if sure || never && !t.may(UNDEF) {
            return Some(self.ld(slot.mt(), at, 0, Alias::Fields, slot.rep()));
        }
        let (r, key) = (self.get(base, Rep::Ref), self.get(k, Rep::Ref));
        Some(self.either(
            ok,
            rep,
            |s| s.ld(slot.mt(), at, 0, Alias::Fields, slot.rep()),
            |s| {
                if never {
                    return s.missing(rep);
                }
                let (r, key) = (s.conv(r, Rep::Loose), s.conv(key, Rep::Loose));
                s.rt(Rt::get_elem, &[r, key])
            },
        ))
    }
    fn has_getter(&self, o: Obj, name: Atom) -> bool {
        let (mut all, mut i) = (vec![o], 0);
        while let Some(&x) = all.get(i) {
            i += 1;
            match self.a.obj(x).props.get(&name) {
                Some(p) if p.get.is_some() || p.set.is_some() => return true,
                Some(p) if p.exists && p.always => {}
                _ => {
                    let more: Vec<Obj> = self.a.above(x).objs.into_iter().filter(|p| !all.contains(p)).collect();
                    all.extend(more);
                }
            }
        }
        false
    }
    /// The one getter or setter that all these objects share, if it captures nothing.
    pub(super) fn plain_accessor(&self, objs: &[Obj], name: Atom, set: bool) -> Option<FnId> {
        self.accessor(objs, name, set).filter(|x| x.1.is_none()).map(|x| x.0)
    }
    /// The same, and under which name each object also has it if it does.
    pub(super) fn accessor(&self, objs: &[Obj], name: Atom, set: bool) -> Option<(FnId, Option<Atom>)> {
        let mut one = None;
        for &o in objs {
            let (mut at, mut steps) = (Some(o), 0);
            let f = loop {
                let x = at.filter(|_| steps < 32)?;
                steps += 1;
                match self.a.obj(x).props.get(&name) {
                    // An object's own can be there later than the object, or be replaced.
                    Some(p) if p.get.is_some() || p.set.is_some() => {
                        let t = if set { &p.set } else { &p.get }.as_ref().filter(|_| p.steady() && !self.a.obj(x).cloned)?;
                        break match (constant(self.a, t), t.objs.list()) {
                            (Some(Known::Func(f)), _) => (f, None),
                            (None, &[g]) if x == o && t.only(OBJ) && !t.objs.any() => match self.a.obj(g).kind {
                                OKind::Function(g) => (g, Some(p.beside[set as usize].filter(|&n| matches!(self.way(o, n), Way::Home(_)))?)),
                                _ => return None,
                            },
                            _ => return None,
                        };
                    }
                    Some(p) if p.exists => return None,
                    _ => {
                        let up = self.a.above(x);
                        at = if let ([p], false) = (&up.objs[..], up.usual || up.ends) { Some(*p) } else { None };
                    }
                }
            };
            if one.is_some_and(|g| g != f) {
                return None;
            }
            one = Some(f);
        }
        one
    }
    /// The closure that an object keeps under this name, if the function needs it.
    fn beside(&mut self, base: V, g: FnId, at: Option<Atom>) -> V {
        let Some(n) = at.filter(|_| self.l.sigs[g as usize].env) else { return NONE };
        let (r, h) = (self.get(base, Rep::Ref), self.l.homes[&n]);
        let p = self.ptr(r);
        let f = self.ld(h.slot.mt(), p, h.off, Alias::Field(n), h.slot.rep());
        self.conv(f, Rep::Ref)
    }
    pub(super) fn set_prop(&mut self, base: V, name: Atom, val: V, define: bool) {
        let (b, t) = (self.ty(base), self.ty(val));
        let objs = b.objs.list();
        let solid = b.drop(NULLISH);
        let n = |s: &mut Self| s.atom(name);
        if !define && solid.only(OBJ) && objs.iter().any(|&o| self.has_getter(o, name)) {
            if let Some((g, at)) = self.accessor(objs, name, true) {
                self.check_nullish(base, Key::Name(name), true);
                if !self.dead {
                    let f = self.beside(base, g, at);
                    self.call_fn(g, f, Arg::Src(base), &[Arg::Src(val)]);
                }
                return;
            }
        }
        if let Some((is, x, y)) = if define { None } else { self.accessor_among(base, name, true) } {
            let put = |s: &mut Self, t: Ty| {
                s.with(base, t, |s| s.set_prop(base, name, val, define));
                NONE
            };
            self.either(is, Rep::None, |s| put(s, x), |s| put(s, y));
            return;
        }
        if self.set_last(base, name, val) {
            return;
        }
        let usable = |s: &Self, o: Obj| {
            let x = s.a.obj(o);
            !x.frozen && x.props.get(&name).is_some_and(|p| !p.guarded && p.get.is_none() && p.set.is_none())
        };
        let ways: Vec<Way> = objs.iter().map(|&o| if usable(self, o) { self.way(o, name) } else { Way::Other }).collect();
        if self.only_dictionaries(base) {
            return self.dict_set(base, Name::Is(name), val, define);
        }
        let born = |s: &Self, o: Obj| s.l.born(o).contains(&name);
        let home = ways.iter().find_map(|w| if let Way::Home(h) | Way::Born(h) = w { Some(*h) } else { None }).filter(|h| admits(h.slot, t));
        if let Some(h) = home {
            if solid.only(OBJ) && ways.iter().all(|w| matches!(w, Way::Home(_))) && objs.iter().all(|&o| born(self, o)) {
                self.check_nullish(base, Key::Name(name), true);
                let r = self.get(base, Rep::Ref);
                let x = self.get(val, h.slot.rep());
                let p = self.ptr(r);
                self.st(h.slot.mt(), p, h.off, Alias::Field(name), x);
                return self.barrier(p, 0, t);
            }
            if objs.iter().all(|&o| usable(self, o)) {
                let x = self.raw(base);
                let y = self.raw(val);
                let (ok, p, _) = self.at_home(x, objs, name, h, false);
                let put = |s: &mut Self| {
                    let y = s.conv(y, h.slot.rep());
                    s.st(h.slot.mt(), p, h.off, Alias::Field(name), y);
                    s.barrier(p, 0, t);
                    NONE
                };
                let grows = objs.iter().filter(|&&o| !born(self, o)).count();
                self.either(ok, Rep::None, put, |s| {
                    let n = n(s);
                    if grows == 0 {
                        return s.rt(if define { Rt::def_prop } else { Rt::set_prop }, &[x, n, y]);
                    }
                    // This place remembers which shapes became which others when it added the property.
                    let place = s.im.place();
                    let place = s.k(place as i64, Rep::Ref);
                    let (q, now) = (s.ptr(place), s.shape_of(p));
                    let i = s.aluk(Alu::And, now, abi::STEPS as i64 - 1);
                    let i = s.cv(Conv::Zext, i, Rep::Ptr);
                    let q = s.e(Op::AShl(Alu::Add, 3), &[q, i], Rep::Ptr);
                    let from = s.ld(Mt::W, q, 0, Alias::Meta, Rep::I32);
                    let mut known = s.cmp(Cc::Eq, from, now);
                    if s.out.rep(x).untyped() {
                        let is = s.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
                        known = s.e(Op::A(Alu::And), &[is, known], Rep::Bool);
                    }
                    s.either(
                        known,
                        Rep::None,
                        |s| {
                            let to = s.ld(Mt::W, q, 4, Alias::Meta, Rep::I32);
                            s.st(Mt::W, p, abi::H_SHAPE, Alias::Shape, to);
                            put(s)
                        },
                        |s| {
                            let define = s.k(define as i64, Rep::I32);
                            s.rt(Rt::grow_prop, &[x, n, y, define, place])
                        },
                    )
                });
                return;
            }
        }
        let (x, y) = (self.raw(base), self.raw(val));
        let n = n(self);
        self.rt(if define { Rt::def_prop } else { Rt::set_prop }, &[x, n, y]);
    }

    /// Makes the object that an instruction gives, with these properties.
    pub(super) fn literal(&mut self, v: V, names: &[Atom], a: &[Arg]) {
        let o = self.site(v, 0).unwrap();
        let parts: Vec<(Atom, Arg)> = names.iter().copied().zip(a.iter().copied()).collect();
        self.make(v, o, &parts);
    }
    fn make(&mut self, v: V, o: Obj, parts: &[(Atom, Arg)]) {
        let r = self.made_with(o, parts);
        self.set(v, r);
    }
    pub(super) fn made_with(&mut self, o: Obj, parts: &[(Atom, Arg)]) -> V {
        let n = self.l.shape[&o];
        if n == shape::DICT {
            let p = self.e(Op::Alloc(abi::DICT_SIZE), &[], Rep::Ptr);
            let h = self.k((n as u64 | (abi::NO_TABLE as u64) << 32) as i64, Rep::I64);
            self.st(Mt::D, p, 0, Alias::Shape, h);
            let r = self.conv(p, Rep::Ref);
            for &(name, x) in parts {
                let (n, x) = (self.atom(name), self.arg(x, Rep::Loose));
                self.rt(Rt::def_prop, &[r, n, x]);
            }
            return r;
        }
        let d = &self.l.shapes[(n - shape::FIRST) as usize];
        let born = d.names.clone();
        // Values are ready before the memory is, so nothing can collect while the object is half made.
        let mut vals = vec![];
        for (i, &(name, x)) in parts.iter().enumerate() {
            if parts[i + 1..].iter().any(|p| p.0 == name) {
                continue;
            }
            if born.contains(&name) {
                let h = self.l.homes[&name];
                vals.push((name, h, self.arg(x, h.slot.rep())));
            }
        }
        let p = self.alloc(d.size, n);
        for (name, h, x) in vals {
            self.st(h.slot.mt(), p, h.off, Alias::Field(name), x);
        }
        let r = self.conv(p, Rep::Ref);
        for &(name, x) in parts {
            if !born.contains(&name) {
                let (n, x) = (self.atom(name), self.arg(x, Rep::Loose));
                self.rt(if self.a.is_private(name) { Rt::def_private } else { Rt::def_prop }, &[r, n, x]);
            }
        }
        r
    }
    /// `x instanceof C`. For a class of the program, the shape of `x` says which prototype it has, and which ones count is
    /// known.
    pub(super) fn instance_of(&mut self, x: V, class: V) -> V {
        let (t, of) = (self.ty(x), self.ty(class));
        let which = match self.objs(class) {
            &[o] if of.only(OBJ) && !of.objs.any() => match self.a.obj(o).kind {
                OKind::Class(c) => Some(c),
                OKind::Function(f) => self.a.makers.get(&f).copied().filter(|_| self.a.p.atoms.find("prototype").and_then(|n| self.a.obj(o).props.get(&n)).is_some_and(|p| matches!(constant(self.a, &p.cell.ty), Some(Known::Proto(_))))),
                _ => None,
            },
            _ => None,
        };
        // Objects that say themselves what they inherit from are left to the runtime, and so is what may be one of them.
        let inside = if t.objs.any() { self.l.shapes.iter().any(|d| d.root == Root::Inside) } else { self.objs(x).iter().any(|&o| self.l.root(self.a, o) == Root::Inside) };
        let protos: Option<Vec<u32>> = which.filter(|_| !inside).map(|c| {
            let can = |d: u32| t.objs.any() || self.objs(x).iter().any(|&o| self.l.root(self.a, o) == Root::Class(d));
            let of = self.a.find_single(OKind::Proto(c));
            let is = |d: u32| self.a.find_single(OKind::Proto(d)).is_some_and(|p| of.is_some_and(|q| self.a.chain(p).contains(&q)));
            (0..self.a.p.classes.len() as u32).filter(|&d| is(d) && can(d)).collect()
        });
        let Some(protos) = protos.filter(|p| p.len() <= 4) else {
            let (p, q) = (self.raw(x), self.raw(class));
            return self.rt(Rt::instance_of, &[p, q]);
        };
        if protos.is_empty() || !t.may(OBJ) {
            return self.k(0, Rep::Bool);
        }
        if !t.only(OBJ) {
            let is = self.is_kind(x, OBJ);
            return self.either(is, Rep::Bool, |s| s.with(x, t.keep(OBJ), |s| s.instance_of(x, class)), |s| s.k(0, Rep::Bool));
        }
        let r = self.get(x, Rep::Ref);
        let p = self.ptr(r);
        let s = self.shape_of(p);
        let proto = self.about(s, abi::sh::PROTO, Rep::Ref);
        let mut yes = NONE;
        for d in protos {
            let q = self.proto_object(d);
            let is = self.cmpk(Cc::Eq, proto, q as i64);
            yes = if yes == NONE { is } else { self.e(Op::A(Alu::Or), &[yes, is], Rep::Bool) };
        }
        yes
    }
    /// Reads every property, except some, of an object whose properties are all at home.
    fn copy(&mut self, from: V, skip: &[Atom]) -> Vec<(Atom, Arg)> {
        let r = self.get(from, Rep::Ref);
        let (p, objs) = (self.ptr(r), self.objs(from));
        let names: Vec<Atom> = self.a.obj(objs[0]).props.iter().filter(|(n, p)| p.exists && !skip.contains(n)).map(|p| *p.0).collect();
        let mut out = vec![];
        for n in names {
            let h = self.l.homes[&n];
            let x = self.ld(h.slot.mt(), p, h.off, Alias::Field(n), h.slot.rep());
            let t = objs.iter().fold(Ty::none(), |t, &o| t.join(&self.a.obj(o).props[&n].cell.ty));
            self.learn(x, &t);
            out.push((n, Arg::New(x)));
        }
        out
    }

    pub(super) fn object_op(&mut self, v: V, op: &Op, a: &[V]) {
        match op {
            Op::NewObj(names) => {
                let vals: Vec<Arg> = a.iter().map(|&x| Arg::Src(x)).collect();
                if self.l.whole.contains_key(&self.site(v, 0).unwrap()) {
                    self.parts.insert(v, names.iter().copied().zip(vals).collect());
                    return;
                }
                self.literal(v, names, &vals);
            }
            Op::DefProp(n) if self.parts.contains_key(&a[0]) => self.parts.get_mut(&a[0]).unwrap().push((*n, Arg::Src(a[1]))),
            Op::CopyProps if self.parts.contains_key(&a[0]) => {
                let new = self.copy(a[1], &[]);
                self.parts.get_mut(&a[0]).unwrap().extend(new);
            }
            Op::Made => match self.parts.remove(&a[0]) {
                Some(p) => self.make(v, self.site(a[0], 0).unwrap(), &p),
                None => self.alias(v, a[0]),
            },
            Op::GetProp(n) if self.a.is_private(*n) => self.get_private(v, a[0], *n),
            Op::SetProp(n) | Op::DefProp(n) if self.a.is_private(*n) => self.set_private(a[0], *n, a[1], matches!(op, Op::DefProp(_))),
            // Some of what this can be lacks something that the language has. The runtime stops the program if it's that.
            Op::GetProp(n) if self.a.is_doubtful(self.f, v) => {
                self.check_nullish(a[0], Key::Name(*n), false);
                if !self.dead {
                    let (x, n) = (self.raw(a[0]), self.atom(*n));
                    let x = self.rt(Rt::get_prop, &[x, n]);
                    if constant(self.a, self.ty(v)).is_none() {
                        self.set(v, x);
                    }
                }
            }
            Op::GetProp(n) => self.get_prop(v, a[0], *n),
            Op::SetProp(n) => {
                self.stay(v, a[0], a[1]);
                self.set_prop(a[0], *n, a[1], false);
            }
            Op::DefProp(n) => self.set_prop(a[0], *n, a[1], true),
            Op::DefMethod(n, kind, _) => {
                let (r, n, f, setter) = (self.get(a[0], Rep::Ref), self.atom(*n), self.raw(a[1]), self.i((*kind == 2) as i64));
                self.rt(Rt::def_accessor, &[r, n, f, setter]);
            }
            Op::DelProp(n) => {
                let (x, n) = (self.raw(a[0]), self.atom(*n));
                let y = self.rt(Rt::delete, &[x, n]);
                self.set(v, y);
            }
            Op::DelElem => {
                let (x, k) = (self.raw(a[0]), self.raw(a[1]));
                let y = self.rt(Rt::delete, &[x, k]);
                self.set(v, y);
            }
            Op::CopyProps => {
                let (to, from, z) = (self.get(a[0], Rep::Ref), self.raw(a[1]), self.k(0, Rep::Ref));
                self.rt(Rt::copy_props, &[to, from, z]);
            }
            Op::ObjRest(skip) => {
                self.check_nullish(a[0], Key::None, false);
                if self.dead {
                    return;
                }
                let o = self.site(v, 0).unwrap();
                if self.l.whole.contains_key(&o) {
                    let p = self.copy(a[0], skip);
                    return self.make(v, o, &p);
                }
                let from = self.raw(a[0]);
                let p = self.alloc(self.l.sizes[&o], self.l.shape[&o]);
                let r = self.conv(p, Rep::Ref);
                let list: Vec<u32> = skip.iter().map(|&n| self.im.atom(&self.a.p.atoms, self.l, n)).collect();
                let list = self.im.list(&list);
                let k = self.k(list as i64, Rep::Ref);
                if let Some(&keys) = a.get(1) {
                    let keys = self.get(keys, Rep::Ref);
                    self.rt(Rt::copy_rest, &[r, from, k, keys]);
                } else {
                    self.rt(Rt::copy_props, &[r, from, k]);
                }
                self.set(v, r);
            }
            Op::SuperGet(name) => {
                let (c, fixed) = self.a.class_of(self.f);
                let parent = match self.a.parents[c as usize].ty.objs.list() {
                    &[p] => match self.a.obj(p).kind {
                        OKind::Class(p) => self.a.find_single(if fixed { OKind::Class(p) } else { OKind::Proto(p) }).map(|o| (o, p)),
                        _ => None,
                    },
                    _ => None,
                };
                let Some((proto, p)) = parent else { return self.unsupported("`super.name` with this kind of parent class") };
                if self.has_getter(proto, *name) {
                    let Some(g) = self.plain_accessor(&[proto], *name, false) else { return self.unsupported("`super.name` for a setter") };
                    let x = self.call_fn(g, NONE, Arg::Src(a[0]), &[]);
                    return self.set(v, x);
                }
                if constant(self.a, self.ty(v)).is_some() {
                    return;
                }
                let o = if fixed { self.class_object(p) } else { self.proto_object(p) };
                let (o, n) = (self.k(o as i64, Rep::Ref), self.atom(*name));
                let o = self.conv(o, Rep::Loose);
                let x = self.rt(Rt::get_prop, &[o, n]);
                self.set(v, x);
            }
            _ => unreachable!(),
        }
    }
}

/// Can what's kept this way be of a type?
pub(super) fn holds(s: Slot, t: &Ty) -> bool {
    match s.store {
        abi::Store::I32 | abi::Store::F64 => t.may(NUM),
        abi::Store::Ref => t.may(!NUM),
        abi::Store::Any => true,
    }
}
/// Can a slot hold every value of a type?
pub fn admits(s: Slot, t: &Ty) -> bool {
    match s.store {
        abi::Store::I32 => t.only(NUM) && t.num.fits_i32(),
        abi::Store::F64 => t.only(NUM),
        abi::Store::Ref => !t.may(NUM),
        abi::Store::Any => !s.int || t.num.fits_i32(),
    }
}
