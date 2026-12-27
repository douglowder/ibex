//! Properties whose names are symbols. Nothing lists them, but copies get them, and a key may be one of any of them.
//!
//! @ref LLP 0038#4-values-and-objects — a symbol is a name that no text is equal to

use super::*;

impl Infer {
    pub fn is_symbol(&self, name: Atom) -> bool {
        self.p.atoms.symbol(name).is_some()
    }
    /// May an object have a property that nothing here gave it, because something wrote under a name that wasn't known?
    pub fn is_open(&self, o: Obj, name: Atom) -> bool {
        self.is_named(o, name) || self.gets_data(o, name)
    }
    /// The same if data that's checked doesn't count.
    pub(super) fn is_named(&self, o: Obj, name: Atom) -> bool {
        let x = self.obj(o);
        if self.is_symbol(name) { x.symbolic } else { x.dict && x.names.has(name) || x.kind == OKind::Json || x.numbered && self.p.atoms.is_numeric(name) }
    }
    /// Those of an object's own properties, re-examining the reader when any changes.
    pub(super) fn symbols_of(&mut self, o: Obj, r: Reader) -> Vec<(Atom, Ty)> {
        self.look(o, r);
        let x = self.obj(o);
        x.props.iter().filter(|(n, p)| p.exists && self.is_symbol(**n)).map(|(&n, p)| (n, p.cell.ty.clone())).collect()
    }
    /// Does a copy surely get a property that the object has, and may it?
    pub(super) fn copies(&self, o: Obj, name: Atom) -> (bool, bool) {
        let p = &self.obj(o).props[&name];
        if self.is_symbol(name) { (!p.guarded && !p.lent, true) } else { (p.plain(), p.listed()) }
    }
    /// What an object gives under a key that is one of these symbols.
    pub(super) fn under_symbols(&mut self, o: Obj, k: &Set, r: Reader) -> Ty {
        let mut names = k.list().to_vec();
        let mut out = Ty::none();
        if k.any() {
            // Some built-in classes have a text under one of them.
            out = Ty::kinds(UNDEF | STR);
            for x in self.climb_all(o, r) {
                names.extend(self.symbols_of(x, r).iter().map(|p| p.0));
                if self.obj(x).symbolic {
                    out = out.join(&self.elem_read(x, r));
                }
            }
        }
        names.into_iter().fold(out, |t, n| t.join(&self.obj_prop(o, n, o, r)))
    }
    /// Writes under a key that is one of these symbols.
    pub(super) fn set_symbols(&mut self, o: Obj, k: &Set, x: &Ty, define: bool, r: Reader) {
        if !k.any() {
            return k.list().iter().for_each(|&n| self.set_prop(o, n, x, define, r));
        }
        if !std::mem::replace(&mut self.objs[o as usize].symbolic, true) {
            let all = self.interested(o);
            self.wake(all);
        }
        self.note_written(o, x, &Set::none());
        self.quietly(|a| a.elem_write(o, x));
        for (n, _) in self.symbols_of(o, r) {
            self.put(o, n, x);
        }
        if define {
            return;
        }
        for p in self.climb_all(o, r) {
            for (n, _) in self.symbols_of(p, r) {
                if let Some(s) = self.obj(p).props[&n].set.clone() {
                    self.call_value(&s, &Ty::obj(o), std::slice::from_ref(x), r);
                }
            }
        }
    }
    /// What a built-in class has under `Symbol.toStringTag`.
    pub(super) fn tag_of(&self, class: &str) -> Ty {
        match class {
            "Map" | "Set" | "WeakMap" | "WeakSet" | "Promise" | "Symbol" | "Typed" | "ArrayBuffer" | "Iterator" | "AsyncGenerator" => Ty::string(),
            "Function" => Ty::kinds(STR | UNDEF),
            _ => Ty::kinds(UNDEF),
        }
    }
    /// Does an object have that from the built-in class it belongs to?
    pub fn has_tag(&self, o: Obj) -> bool {
        match self.obj(o).kind {
            OKind::Map | OKind::Set | OKind::WeakMap | OKind::WeakSet | OKind::Typed(_) | OKind::Buffer | OKind::Promise | OKind::Iter | OKind::Generator(_) | OKind::Stream(_) => true,
            OKind::Function(f) => self.p.fns[f as usize].sort != ibex4_abi::FN_PLAIN,
            OKind::Instance(c) | OKind::Proto(c) => self.native_of(c).is_some_and(|c| ibex4_abi::has_tag(self.p.classes[c as usize].native)),
            _ => false,
        }
    }
    /// The text of an object that has no way of its own to be turned into one says what it has there.
    pub(super) fn read_tags(&mut self, t: &Ty, r: Reader) {
        let Some(tag) = self.p.tag else { return };
        for &o in t.objs.list() {
            self.given(o, tag, r);
        }
    }
    /// Whatever is shown shows this too, and so does everything in it.
    pub(super) fn show_tags(&mut self, r: Reader) {
        let Some(tag) = self.p.tag else { return };
        if !self.shows.contains(&r) {
            self.shows.push(r);
        }
        for o in 0..self.objs.len() as Obj {
            if self.inherits(o, tag) {
                self.given(o, tag, r);
            }
        }
    }
    /// What describes one of these symbols.
    pub(super) fn descriptions(&mut self, k: &Set) -> Ty {
        if k.any() {
            return Ty::kinds(STR | UNDEF);
        }
        let texts: Vec<Option<String>> = k.list().iter().map(|&n| self.p.atoms.symbol(n).unwrap().about.clone()).collect();
        texts.into_iter().fold(Ty::none(), |t, about| {
            t.join(&match about {
                Some(s) => Ty::str(self.atom(&s)),
                None => Ty::kinds(UNDEF),
            })
        })
    }
}
