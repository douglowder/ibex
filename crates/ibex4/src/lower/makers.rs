//! Making objects that inherit from something: the instances of classes and plain functions, and `Object.create`.
//!
//! @ref LLP 0038#4-values-and-objects — a prototype is an object like any other

use super::calls::Args;
use super::*;

impl<'a> Low<'a> {
    /// Is a value one of the objects of this function, whatever has been done to it since it was made?
    pub(super) fn is_closure(&mut self, x: V, g: FnId) -> V {
        let (_, s, _) = self.any_shape(x);
        let rec = self.record(s);
        let kind = self.ld(Mt::U8, rec, abi::SHAPES + abi::sh::KIND, Alias::Frozen, Rep::I32);
        let whose = self.ld(Mt::W, rec, abi::SHAPES + abi::sh::AUX, Alias::Frozen, Rep::I32);
        let (is, same) = (self.cmpk(Cc::Eq, kind, abi::Kind::Function as i64), self.cmpk(Cc::Eq, whose, g as i64));
        self.e(Op::A(Alu::And), &[is, same], Rep::Bool)
    }
    /// A new instance, whose fields hold something valid until the constructor fills them in, and what it inherits from
    /// if it has to say so itself.
    pub(super) fn instance(&mut self, c: u32, above: Option<V>) -> V {
        let n = self.l.shape[&self.a.find_single(OKind::Instance(c)).unwrap()];
        let d = &self.l.shapes[(n - shape::FIRST) as usize];
        let (names, own) = (d.names.clone(), self.a.p.above);
        let p = self.alloc(d.size, n);
        for &name in &names {
            let h = self.l.homes[&name];
            let z = match (above, h.slot.rep()) {
                (Some(x), r) if name == own => self.conv(x, r),
                (_, Rep::F64) => self.f(0.0),
                (_, r) => self.k(0, r),
            };
            self.st(h.slot.mt(), p, h.off, Alias::Field(name), z);
        }
        let r = self.conv(p, Rep::Ref);
        if let Some(x) = above.filter(|_| !names.contains(&own)) {
            let n = self.atom(own);
            self.rt(Rt::def_private, &[r, n, x]);
        }
        r
    }
    /// `new` on a plain function. What it returns counts only if that's an object.
    pub(super) fn new_plain(&mut self, v: V, f: FnId, callee: V, args: Args) {
        let c = self.a.makers[&f];
        let inside = self.l.root(self.a, self.a.find_single(OKind::Instance(c)).unwrap()) == Root::Inside;
        let env = if inside || self.l.sigs[f as usize].env { self.get(callee, Rep::Ref) } else { NONE };
        let above = inside.then(|| self.rt(Rt::above, &[env]));
        let r = self.instance(c, above);
        let x = self.call_with(f, env, Arg::New(r), args, None);
        if self.dead || constant(self.a, self.ty(v)).is_some() {
            return;
        }
        let t = &self.a.fns[f as usize].ret.ty;
        let x = match () {
            _ if !t.may(OBJ) => r,
            _ if t.only(OBJ) => x,
            _ => {
                let is = self.is_kind_of(x, t, OBJ);
                self.either(is, rep_of(self.ty(v)), |_| x, |_| r)
            }
        };
        self.set(v, x);
    }
    /// `Object.create`, if this instruction knows what it makes.
    pub(super) fn create(&mut self, v: V, p: Arg) -> Option<V> {
        let (bare, o) = (self.site(v, 0).is_some(), self.site(v, 1)?);
        let above = self.a.p.above;
        let known = matches!(p, Arg::Src(p) if matches!(constant(self.a, self.ty(p)), Some(Known::Proto(_))));
        let x = if known { NONE } else {
            let x = self.arg(p, Rep::Loose);
            self.rt(Rt::inherit, &[x])
        };
        let inside = self.l.root(self.a, o) == Root::Inside;
        let make = |s: &mut Self| {
            let x = if inside && known { s.arg(p, Rep::Ref) } else { x };
            let part = [(above, Arg::New(x))];
            s.made_with(o, if inside { &part } else { &[] })
        };
        if !bare {
            return Some(make(self));
        }
        let is = self.cmpk(Cc::Ne, x, abi::NULL as i64);
        Some(self.either(is, Rep::Ref, make, |s| s.builtin_call(Bi::find("%bare").unwrap(), Arg::Undef, &[], 0)))
    }
}
