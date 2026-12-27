//! Properties made from descriptors, and those that the runtime gives an object besides.

use super::*;

impl Infer {
    /// The objects among these, and what they inherit from, have a property with this name.
    fn describes(&mut self, how: &Ty, name: Atom, r: Reader) -> Option<bool> {
        let mut has = false;
        for &d in how.objs.list() {
            for p in self.climb_all(d, r) {
                if self.is_open(p, name) {
                    return None;
                }
                has |= self.all_props(p, r).iter().any(|x| x.0 == name);
            }
        }
        Some(has)
    }
    /// `Object.defineProperty`: any of the names may get what any of the descriptors says.
    pub(super) fn define(&mut self, t: &Ty, k: &Ty, how: &Ty, r: Reader) -> Ty {
        let [value, get, set] = ["value", "get", "set"].map(|n| self.atom(n));
        let (Some(gets), Some(sets)) = (self.describes(how, get, r), self.describes(how, set, r)) else {
            return self.unsupported(r.0, r.1, "`Object.defineProperty` with a descriptor whose names aren't known");
        };
        let (mut x, mut fns, mut plain) = (Ty::none(), [Ty::none(), Ty::none()], false);
        for &d in how.objs.list() {
            // These say what kind of property it becomes. Asking for them can run a getter.
            for n in ["enumerable", "configurable", "writable"] {
                let n = self.atom(n);
                self.obj_prop(d, n, d, r);
            }
            let one = Ty::obj(d);
            let mut accessor = false;
            for (n, f) in [(get, 0), (set, 1)].into_iter().filter(|x| [gets, sets][x.1]) {
                if self.describes(&one, n, r) == Some(true) {
                    fns[f] = fns[f].join(&self.obj_prop(d, n, d, r));
                    accessor = true;
                }
            }
            plain |= !accessor;
            x = x.join(&self.obj_prop(d, value, d, r).drop(0));
        }
        let accessor = fns.iter().any(|f| !f.is_none());
        let known = self.names_in(k).filter(|_| !k.may(NUM));
        if accessor && known.is_none() {
            return self.unsupported(r.0, r.1, "defining a getter or a setter under a name that isn't known");
        }
        let Some(names) = known else {
            for &o in t.objs.list() {
                // Any of its properties may be read-only now.
                self.objs[o as usize].frozen = true;
                if k.only(NUM) { self.number(o, &x, true, r) } else { self.make_dict(o, &x, &open_names(k)) }
                if k.may(SYM) {
                    self.set_symbols(o, &k.syms, &x, true, r);
                }
            }
            return t.clone();
        };
        for &o in t.objs.list() {
            for &n in &names {
                for (kind, f) in [(1, &fns[0]), (2, &fns[1])].into_iter().filter(|_| accessor) {
                    if !std::mem::replace(&mut self.objs[o as usize].props.entry(n).or_default().late, true) {
                        self.tell(o, n);
                    }
                    self.own_accessor(o, n, kind, f, r);
                }
                if plain || !accessor {
                    self.set_prop(o, n, &x, true, r);
                }
                self.guard(o, n);
            }
        }
        t.clone()
    }
    /// `Object.defineProperties`: each name gets what its own descriptor says.
    pub(super) fn define_all(&mut self, t: &Ty, all: &Ty, r: Reader) -> Ty {
        for &d in all.objs.list() {
            if self.obj(d).dict || self.obj(d).numbered || self.obj(d).symbolic || self.obj(d).kind != OKind::Literal {
                // Under names that aren't known.
                let k = self.key_names(d, r).join(&if self.obj(d).symbolic { Ty::kinds(SYM) } else { Ty::none() });
                let mut how = self.elems(d, r);
                for (_, x) in self.all_props(d, r).into_iter().chain(self.symbols_of(d, r)) {
                    how = how.join(&x);
                }
                self.define(t, &k, &how, r);
                continue;
            }
            for (n, how) in self.all_props(d, r) {
                self.define(t, &Ty::str(n), &how, r);
            }
            for (n, how) in self.symbols_of(d, r) {
                self.define(t, &Ty::sym(n), &how, r);
            }
        }
        t.clone()
    }
    /// `Error.captureStackTrace`: the text starts with what the object says about itself as an error.
    pub(super) fn capture_stack(&mut self, t: &Ty, r: Reader) -> Ty {
        let [name, message, stack] = ["name", "message", "stack"].map(|n| self.atom(n));
        for &o in t.objs.list() {
            for n in [name, message] {
                let x = self.obj_prop(o, n, o, r);
                self.coerce(&x, r);
            }
            self.set_prop(o, stack, &Ty::string(), true, r);
            self.guard(o, stack);
        }
        Ty::kinds(UNDEF)
    }
}
