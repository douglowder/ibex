//! Changes to arrays that may be frozen. A frozen array has something attached to it that says so, so a program that
//! freezes arrays pays for a load and a branch where it changes one of them, and others pay nothing.
use super::*;

impl Low<'_> {
    /// Runs `check` before a change to an array, if types say that it could be frozen and something is attached to it.
    fn unless_frozen(&mut self, v: V, check: impl FnOnce(&mut Self)) {
        let frozen = |o: &Obj| self.a.obj(*o).frozen && self.a.obj(*o).kind == OKind::Array;
        if !self.objs(v).iter().any(frozen) {
            return;
        }
        if !self.ty(v).only(OBJ) {
            return check(self);
        }
        let r = self.get(v, Rep::Ref);
        let p = self.ptr(r);
        let m = self.ld(Mt::W, p, abi::H_META, Alias::Other, Rep::I32);
        let m = self.aluk(Alu::And, m, !7);
        let ok = self.cmpk(Cc::Eq, m, 0);
        self.either(ok, Rep::None, |_| NONE, |s| {
            check(s);
            NONE
        });
    }
    pub(super) fn guard_elem(&mut self, v: V, k: V) {
        self.unless_frozen(v, |s| {
            let (x, k) = (s.raw(v), s.raw(k));
            s.rt(Rt::arr_guard_at, &[x, k]);
        });
    }
    /// The same for a method. `more` is the number of arguments that come after these.
    pub(super) fn guard_call(&mut self, name: &str, this: V, args: &[Arg], more: Option<V>) {
        let Some(k) = name.strip_prefix("Array#").and_then(|m| abi::CHANGES.iter().position(|x| *x == m)) else { return };
        self.unless_frozen(this, |s| {
            let x = s.raw(this);
            let stored = s.store_args(args);
            let n = more.map_or(stored, |m| s.alu(Alu::Add, stored, m));
            let k = s.i(k as i64);
            s.rt(Rt::arr_guard, &[k, x, stored, n]);
        });
    }
}
