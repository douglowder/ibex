//! Values that can be several things, some of which have a direct way: which it is gets tested first, and each side goes
//! on knowing more about the value.

use super::*;

/// The type of a value that is one of some of its objects, and of one that isn't.
fn part(b: &Ty, these: impl Fn(Obj) -> bool) -> (Ty, Ty) {
    let (mut x, mut y) = (b.keep(OBJ), b.clone());
    x.objs = b.objs.filter(&these);
    y.objs = b.objs.filter(|o| !these(o));
    if y.objs.list().is_empty() {
        y = y.drop(OBJ);
    }
    (x, y)
}

/// Kinds of values that one test tells from all others.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Among {
    Text,
    Number,
    Array,
    Regex,
    Map,
    Set,
}
impl Among {
    const ALL: [Among; 6] = [Among::Text, Among::Array, Among::Regex, Among::Map, Among::Set, Among::Number];
    /// The kind of value that isn't an object.
    fn plain(self) -> Option<u16> {
        match self {
            Among::Text => Some(STR),
            Among::Number => Some(NUM),
            _ => None,
        }
    }
    fn holds(self, k: OKind) -> bool {
        match k {
            OKind::Array => self == Among::Array,
            OKind::Regex => self == Among::Regex,
            OKind::Map => self == Among::Map,
            OKind::Set => self == Among::Set,
            _ => false,
        }
    }
}

impl Low<'_> {
    /// If a value can be one of a kind among other things: whether it is, and its type for either answer. If one of these
    /// objects may have got a property of its own under this name, the answer is no for all that have any.
    pub(super) fn among(&mut self, base: V, what: Among, name: Option<Atom>) -> Option<(V, Ty, Ty)> {
        let b = self.ty(base).clone();
        if let Some(k) = what.plain() {
            return (b.may(k) && !b.only(k)).then(|| (self.is_kind(base, k), b.keep(k), b.drop(k)));
        }
        let ours = |o: Obj| what.holds(self.a.obj(o).kind);
        let first = b.objs.list().iter().copied().find(|&o| ours(o))?;
        let (x, mut y) = part(&b, ours);
        let open = name.is_some_and(|n| x.objs.list().iter().any(|&o| self.a.is_open(o, n)));
        if open {
            y = b;
        } else if y.is_none() {
            return None;
        }
        let shape = match what {
            Among::Regex => shape::REGEX,
            Among::Map => shape::MAP,
            Among::Set => shape::SET,
            // All that one value can be are stored alike.
            _ => self.l.elem(first).array(),
        };
        let v = self.raw(base);
        let (p, s, _) = self.any_shape(v);
        let mut ok = self.cmpk(Cc::Eq, s, shape as i64);
        if open {
            let more = self.ld(Mt::W, p, abi::H_META, Alias::Meta, Rep::Ref);
            let none = self.cmpk(Cc::Lo, more, 8);
            ok = self.e(Op::A(Alu::And), &[ok, none], Rep::Bool);
        }
        Some((ok, x, y))
    }
    /// The method that a property read gives when its object is of some kind, if it can also be something else, such as
    /// a number.
    pub(super) fn by_kind(&self, read: V) -> Option<(Among, Bi)> {
        let Op::GetProp(name) = *self.src.op(read) else { return None };
        if self.by_shape(read).is_some() || constant(self.a, self.ty(read)).is_some() {
            return None;
        }
        let b = self.ty(self.src.args(read)[0]);
        let n = self.a.p.atoms.get(name);
        let solid = b.drop(NULLISH);
        let of = |what: Among| {
            if let Some(k) = what.plain() {
                return if b.may(k) && !solid.only(k) { Bi::method(if k == STR { "String" } else { "Number" }, &n) } else { None };
            }
            let mut objs = b.objs.list().iter().map(|&o| (o, self.a.obj(o))).filter(|x| what.holds(x.1.kind)).peekable();
            let class = super::calls::class_of(objs.peek()?.1.kind)?;
            let (mut open, mut count) = (false, 0);
            for (o, x) in objs {
                if x.props.get(&name).is_some_and(|p| p.exists) {
                    return None;
                }
                (open, count) = (open || self.a.is_open(o, name), count + 1);
            }
            let all = solid.only(OBJ) && count == b.objs.list().len();
            let skip = if open { self.tried.contains(&(read, what)) } else { all };
            if skip { None } else { Bi::method(class, &n) }
        };
        Among::ALL.into_iter().find_map(|what| Some((what, of(what)?)))
    }
    /// If only some of the objects that a value can be have a getter, or a setter, that's known: whether it's one of
    /// those, and its type for either answer. What an object inherits from tells which class it is of.
    pub(super) fn accessor_among(&mut self, base: V, name: Atom, set: bool) -> Option<(V, Ty, Ty)> {
        let b = self.ty(base).clone();
        if !self.l.accessors.contains(&name) {
            return None;
        }
        let of = |o: Obj| self.accessor(&[o], name, set).filter(|f| f.1.is_none()).map(|f| f.0);
        let class = |o: Obj| if let Root::Class(c) = self.l.root(self.a, o) { Some(c) } else { None };
        let objs = b.objs.list();
        let g = objs.iter().find_map(|&o| of(o).filter(|_| class(o).is_some()))?;
        let ours: Vec<Obj> = objs.iter().copied().filter(|&o| of(o) == Some(g) && class(o).is_some()).collect();
        let mut classes: Vec<u32> = ours.iter().filter_map(|&o| class(o)).collect();
        classes.sort();
        classes.dedup();
        if classes.len() > 4 || objs.iter().any(|&o| !ours.contains(&o) && class(o).is_some_and(|c| classes.contains(&c))) {
            return None;
        }
        let (x, y) = part(&b, |o| ours.contains(&o));
        if y.is_none() {
            return None;
        }
        let v = self.raw(base);
        let (_, s, _) = self.any_shape(v);
        let p = self.about(s, abi::sh::PROTO, Rep::I32);
        let mut ok = NONE;
        for c in classes {
            let k = self.proto_object(c);
            let is = self.cmpk(Cc::Eq, p, k as i64);
            ok = if ok == NONE { is } else { self.e(Op::A(Alu::Or), &[ok, is], Rep::Bool) };
        }
        Some((ok, x, y))
    }
    /// Reads `v`, a property of `base`, in the way of either side.
    pub(super) fn read_either(&mut self, v: V, base: V, name: Atom, (is, x, y): (V, Ty, Ty)) {
        let rep = rep_of(self.ty(v));
        let read = |s: &mut Self, t: Ty| {
            s.with(base, t, |s| s.get_prop(v, base, name));
            let x = if s.dead { NONE } else { s.get(v, rep) };
            s.val[v as usize] = NONE;
            x
        };
        let x = self.either(is, rep, |s| read(s, x), |s| read(s, y));
        if !self.dead {
            self.set(v, x);
        }
    }
}
/// Methods that are known for some of what a value can be. The others are asked for theirs.
impl Low<'_> {
    /// Is this method called before anything runs that could change what it is, or that it could change if a getter gives
    /// it? Then it's read as late as that, if at all.
    pub(super) fn at_once(&self, read: V, name: Atom) -> bool {
        let getter = self.l.accessors.contains(&name);
        let plain = |v: &V| !self.ty(*v).may(OBJ | SYM | BIG);
        let after = self.src.b(self.from).insts.iter().skip_while(|&&v| v != read).skip(1);
        for &v in after {
            let quiet = match self.src.op(v) {
                Op::Call if self.src.args(v)[0] == read => return true,
                Op::Num(_) | Op::Str(_) | Op::Sym(_) | Op::Undef | Op::Null | Op::Bool(_) | Op::Builtin(_) | Op::Closure(_) | Op::Refine(_) | Op::Copy | Op::Regex(..) => true,
                Op::GetGlobal(_) | Op::GetCell | Op::NewCell | Op::SetCell | Op::CheckInit(_) | Op::Capture(_) | Op::NewArr => !getter,
                Op::Bin(_) | Op::Un(_) => self.src.args(v).iter().all(plain),
                _ => false,
            };
            if !quiet {
                return false;
            }
        }
        false
    }
    /// Reads such a method where the program does, unless it's known.
    pub(super) fn read_method(&mut self, v: V, base: V, name: Atom) {
        let rep = rep_of(self.ty(v));
        let (what, b) = self.by_kind(v).unwrap();
        let (is, _, rest) = self.among(base, what, Some(name)).unwrap();
        let ask = |s: &mut Self| {
            s.with(base, rest, |s| s.read_prop(v, base, name));
            let x = if s.dead { NONE } else { s.get(v, rep) };
            s.val[v as usize] = NONE;
            x
        };
        let x = self.either(is, rep, |s| s.known(Known::Builtin(b), rep), ask);
        if !self.dead {
            self.set(v, x);
        }
    }
}
