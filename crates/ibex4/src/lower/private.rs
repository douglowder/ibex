//! Private names. Only what a class makes has them. Where it's sure that a value is that, an access is like any other;
//! elsewhere the runtime raises the error.
//!
//! @ref LLP 0038#4-values-and-objects — a private name has a home like any other name

use super::objects::{Key, Way, admits, holds};
use super::*;

impl<'a> Low<'a> {
    /// Does an object have this private name, if that's certain?
    fn has_private(&self, o: Obj, name: Atom) -> Option<bool> {
        let own = self.a.p.privates[&name].own();
        let mut at = Some(o);
        while let Some(x) = at {
            let y = self.a.obj(x);
            if let Some(p) = y.props.get(&name).filter(|p| p.exists) {
                return (x != o || p.always || p.get.is_some() || p.set.is_some()).then_some(true);
            }
            at = y.proto.filter(|_| !own);
        }
        Some(false)
    }
    /// Is a value surely nothing but objects that have it, or null or undefined?
    fn all_have(&self, v: V, name: Atom) -> bool {
        let t = self.ty(v);
        !self.objs(v).is_empty() && t.drop(NULLISH).only(OBJ) && !t.objs.any() && self.objs(v).iter().all(|&o| self.has_private(o, name) == Some(true))
    }
    /// Where the objects have it, if those that have it do so at home.
    fn private_home(&self, objs: &[Obj], name: Atom) -> Option<Home> {
        objs.iter().find_map(|&o| if let Way::Home(h) | Way::Born(h) = self.way(o, name) { Some(h) } else { None })
    }
    pub(super) fn get_private(&mut self, v: V, base: V, name: Atom) {
        let p = &self.a.p.privates[&name];
        let (method, class) = (p.method, p.class);
        let (t, objs) = (self.ty(v), self.objs(base));
        let quiet = constant(self.a, t).is_some() || t.is_none();
        // V8 names the class here. Of what is static it doesn't say whether there was an object at all.
        let key = Key::Name(if method { class } else { name });
        if self.all_have(base, name) && !(method && p.is_static && self.ty(base).may(NULLISH)) {
            let same = objs.iter().all(|&o| matches!(self.way(o, name), Way::Home(_)));
            if let Some(g) = self.plain_accessor(objs, name, false) {
                self.check_nullish(base, key, false);
                if !self.dead {
                    let x = self.call_fn(g, NONE, Arg::Src(base), &[]);
                    self.set(v, x);
                }
                return;
            }
            if constant(self.a, t).is_some() {
                return self.check_nullish(base, key, false);
            }
            if let Some(h) = self.private_home(objs, name).filter(|_| same) {
                self.check_nullish(base, key, false);
                if !self.dead {
                    let r = self.get(base, Rep::Ref);
                    let p = self.ptr(r);
                    let x = self.ld(h.slot.mt(), p, h.off, Alias::Field(name), h.slot.rep());
                    self.set(v, x);
                }
                return;
            }
        }
        let (x, n, c) = (self.raw(base), self.atom(name), self.atom(class));
        // The language's own classes say it their way.
        let own = self.src.native.filter(|_| matches!(self.src.op(base), Op::This)).map(|n| self.atom(n));
        let ask = |s: &mut Self| match own {
            Some(own) => {
                let x = s.conv(x, Rep::Loose);
                s.rt(Rt::throw_receiver, &[x, own])
            }
            None => s.rt(Rt::get_private, &[x, n, c]),
        };
        if quiet {
            ask(self);
            return;
        }
        let y = match self.private_home(objs, name).filter(|h| holds(h.slot, t)) {
            Some(h) => {
                let (ok, p, _) = self.at_home(x, objs, name, h, false);
                self.either(ok, rep_of(t), |s| s.ld(h.slot.mt(), p, h.off, Alias::Field(name), h.slot.rep()), ask)
            }
            None => {
                let y = ask(self);
                if self.dead {
                    return;
                }
                self.conv(y, rep_of(t))
            }
        };
        self.set(v, y);
    }
    pub(super) fn set_private(&mut self, base: V, name: Atom, val: V, define: bool) {
        let p = &self.a.p.privates[&name];
        let (method, class) = (p.method, p.class);
        let (t, objs) = (self.ty(val), self.objs(base));
        let sure = self.all_have(base, name);
        if let Some(g) = self.plain_accessor(objs, name, true).filter(|_| sure && !self.ty(base).may(NULLISH)) {
            self.call_fn(g, NONE, Arg::Src(base), &[Arg::Src(val)]);
            return;
        }
        let home = self.private_home(objs, name).filter(|h| !method && admits(h.slot, t));
        let at_birth = |s: &Self, o: Obj| matches!(s.way(o, name), Way::Home(_)) && s.l.born(o).contains(&name);
        if let Some(h) = home.filter(|_| sure && objs.iter().all(|&o| at_birth(self, o))) {
            self.check_nullish(base, Key::Name(name), true);
            if !self.dead {
                let r = self.get(base, Rep::Ref);
                let x = self.get(val, h.slot.rep());
                let p = self.ptr(r);
                self.st(h.slot.mt(), p, h.off, Alias::Field(name), x);
                self.barrier(p, 0, t);
            }
            return;
        }
        let (x, y, n, c) = (self.raw(base), self.raw(val), self.atom(name), self.atom(class));
        let ask = |s: &mut Self| if define { s.rt(Rt::def_private, &[x, n, y]) } else { s.rt(Rt::set_private, &[x, n, y, c]) };
        let Some(h) = home else {
            ask(self);
            return;
        };
        let (ok, p, _) = self.at_home(x, objs, name, h, false);
        let put = |s: &mut Self| {
            let y = s.conv(y, h.slot.rep());
            s.st(h.slot.mt(), p, h.off, Alias::Field(name), y);
            s.barrier(p, 0, t);
            NONE
        };
        self.either(ok, Rep::None, put, ask);
    }
    /// `#name in o`
    pub(super) fn in_private(&mut self, name: Atom, o: V) -> V {
        let (t, objs) = (self.ty(o), self.objs(o));
        let has: Vec<Option<bool>> = objs.iter().map(|&o| self.has_private(o, name)).collect();
        if let (Some(&Some(b)), true) = (has.first(), t.only(OBJ) && !t.objs.any() && has.iter().all(|h| *h == has[0])) {
            return self.k(b as i64, Rep::Bool);
        }
        let (x, n) = (self.raw(o), self.atom(name));
        let ask = |s: &mut Self| {
            let (n, x) = (s.conv(n, Rep::Loose), s.conv(x, Rep::Loose));
            s.rt(Rt::has, &[n, x])
        };
        let Some(h) = self.private_home(objs, name) else { return ask(self) };
        // Is it either at home or nowhere, for every object that this can be?
        let sure = !t.objs.any() && objs.iter().all(|&o| matches!(self.way(o, name), Way::Home(_) | Way::Absent));
        let (ok, ..) = self.at_home(x, objs, name, h, sure);
        if sure && t.only(OBJ) {
            return ok;
        }
        self.either(ok, Rep::Bool, |s| s.k(1, Rep::Bool), |s| {
            let object = if sure { s.is_kind(o, OBJ) } else { s.k(0, Rep::Bool) };
            s.either(object, Rep::Bool, |s| s.k(0, Rep::Bool), ask)
        })
    }
}
