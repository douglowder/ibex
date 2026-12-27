//! What a test proves about a value's type.

use super::*;

/// Could the value equal this constant?
pub fn admits(t: &Ty, c: Const) -> bool {
    match c {
        Const::Undef => t.may(UNDEF),
        Const::Null => t.may(NULL),
        Const::Bool(b) => t.may(if b { TRUE } else { FALSE }),
        Const::Num(n) => t.may(NUM) && t.num.has(n.get()) && (n.get().fract() == 0.0 || !t.num.int),
        Const::Str(a) => t.may(STR) && t.strs.has(a),
    }
}
/// The type without this constant.
pub fn without(t: &Ty, c: Const) -> Ty {
    match c {
        Const::Undef => t.drop(UNDEF),
        Const::Null => t.drop(NULL),
        Const::Bool(b) => t.drop(if b { TRUE } else { FALSE }),
        Const::Num(n) if t.may(NUM) && t.num.int => {
            let (n, mut m) = (n.get(), t.num);
            if n == 0.0 {
                m.nz = false;
            }
            if m.lo == n {
                m.lo += 1.0;
            } else if m.hi == n {
                m.hi -= 1.0;
            }
            t.with_num(if m.lo > m.hi { Num { nan: m.nan, ..Num::NONE } } else { m })
        }
        Const::Num(_) => t.clone(),
        Const::Str(a) => {
            let mut t = t.clone();
            t.strs = t.strs.filter(|x| x != a);
            if !t.strs.any() && t.strs.list().is_empty() { t.drop(STR) } else { t }
        }
    }
}

/// If `x` plus `p` (or minus, or `p` minus `x`) is compared with `o`: what `x` itself is compared with. This only
/// answers for whole numbers, and leaves an end open if it isn't small enough for doubles to be exact.
pub fn apart(k: &Rk, p: &Num, o: &Num) -> Option<Num> {
    let (lo, hi) = match k {
        Rk::Plus(_) => (o.lo - p.hi, o.hi - p.lo),
        Rk::Minus(_) => (o.lo + p.lo, o.hi + p.hi),
        _ => (p.lo - o.hi, p.hi - o.lo),
    };
    const SAFE: f64 = (1u64 << 50) as f64;
    let small = |x: f64| x.abs() <= SAFE;
    let ends = match k {
        Rk::Plus(_) => (small(o.lo) && small(p.hi), small(o.hi) && small(p.lo)),
        Rk::Minus(_) => (small(o.lo) && small(p.lo), small(o.hi) && small(p.hi)),
        _ => (small(p.lo) && small(o.hi), small(p.hi) && small(o.lo)),
    };
    let new = Num { lo: if ends.0 { lo } else { f64::NEG_INFINITY }, hi: if ends.1 { hi } else { f64::INFINITY }, int: true, nan: p.nan || o.nan, nz: false };
    (p.int && o.int).then_some(new)
}

impl Infer {
    pub(super) fn refine(&mut self, t: &Ty, k: &Rk, other: Option<Ty>, r: Reader) -> Ty {
        use Rk::*;
        match k {
            Truthy => {
                let t = t.drop(UNDEF | NULL | FALSE);
                if !t.may(NUM) {
                    return t;
                }
                let mut n = Num { nan: false, nz: false, ..t.num };
                if n.int && n.lo == 0.0 {
                    n.lo = 1.0;
                }
                if n.int && n.hi == 0.0 {
                    n.hi = -1.0;
                }
                t.with_num(if n.lo > n.hi { Num::NONE } else { n })
            }
            Falsy => {
                let t = t.drop(TRUE | OBJ | SYM);
                if !t.may(NUM) {
                    return t;
                }
                let z = if t.num.has(0.0) { Num { nz: t.num.nz, ..Num::constant(0.0) } } else { Num::NONE };
                t.with_num(Num { nan: t.num.nan, ..z })
            }
            Is(m) => t.keep(*m),
            Not(m) => t.drop(*m),
            In(list) => {
                let mut out = Ty::none();
                for &c in list.iter().filter(|&&c| admits(t, c)) {
                    out = out.join(&match c {
                        Const::Undef => Ty::kinds(UNDEF),
                        Const::Null => Ty::kinds(NULL),
                        Const::Bool(b) => Ty::boolean(b),
                        Const::Num(n) => Ty::num(Num { nz: t.num.nz && n.get() == 0.0, ..Num::constant(n.get()) }),
                        // A string built at run time can equal a constant without being the same object. If there's only
                        // one, it takes the place of the value.
                        Const::Str(_) if t.strs.any() && list.len() > 1 => Ty::string(),
                        Const::Str(a) => Ty::str(a),
                    });
                }
                out
            }
            Out(list) => {
                let mut t = list.iter().fold(t.clone(), |t, &c| without(&t, c));
                if t.may(STR) && t.strs.any() {
                    let names = list.iter().filter_map(|&c| if let Const::Str(a) = c { Some(a) } else { None });
                    t.strs = t.strs.without(&names.filter(|&a| !self.p.atoms.is_numeric(a)).collect::<Vec<_>>());
                }
                t
            }
            Prop(name, k) => {
                let mut t = t.drop(NULLISH);
                let list: Vec<Obj> = t.objs.list().to_vec();
                let mut keep = vec![];
                for o in list {
                    let open = self.is_open(o, *name);
                    let x = &mut self.objs[o as usize];
                    let p = x.props.entry(*name).or_default();
                    Self::note(&mut p.cell, r);
                    let (always, plain) = (p.exists && p.always, matches!(x.kind, OKind::Literal | OKind::Instance(_)) && !x.error);
                    // If it isn't there, that's what the test has seen, or something that the object inherits.
                    let gets = |a: &mut Self| a.climb_all(o, r).iter().any(|&x| a.obj(x).props.get(name).is_some_and(|p| p.get.is_some()));
                    if p.get.is_some() || open || x.symbolic || !always && (!plain || gets(self)) {
                        keep.push(o);
                        continue;
                    }
                    let own = if always { self.objs[o as usize].props[name].cell.ty.clone() } else { self.obj_prop(o, *name, o, r) };
                    if own.is_none() || !self.refine(&own, k, None, r).is_none() {
                        keep.push(o);
                    }
                }
                t.objs = t.objs.filter(|o| keep.contains(&o));
                if keep.is_empty() { t.drop(OBJ) } else { t }
            }
            Plus(_) | Minus(_) | From(_) => unreachable!("worked out from the parts before"),
            Lists => {
                let (t, k) = (t.keep(STR | OBJ), other.unwrap());
                let list: Vec<Obj> = t.objs.list().iter().copied().filter(|&o| self.lists(o, &k, r)).collect();
                self.only_objs(&t, |_, o| list.contains(&o))
            }
            Index => t.with_num(t.num.meet(0.0, (ibex4_abi::MAX_LEN - 1) as f64)),
            Lt | Le | Gt | Ge | NotLt | NotLe | NotGt | NotGe => {
                let o = other.unwrap();
                if o.is_none() {
                    return Ty::none();
                }
                if !t.only(NUM) || !o.only(NUM) {
                    return t.clone();
                }
                let negative = matches!(k, NotLt | NotLe | NotGt | NotGe);
                if negative && (t.num.nan || o.num.nan) {
                    return t.clone();
                }
                let step = if t.num.int && o.num.int { 1.0 } else { 0.0 };
                let (lo, hi) = match k {
                    Lt | NotGe => (f64::NEG_INFINITY, o.num.hi - step),
                    Le | NotGt => (f64::NEG_INFINITY, o.num.hi),
                    Gt | NotLe => (o.num.lo + step, f64::INFINITY),
                    _ => (o.num.lo, f64::INFINITY),
                };
                let mut n = t.num.meet(lo, hi);
                n.nan = false;
                t.with_num(if n.lo > n.hi { Num::NONE } else { n })
            }
            Same => {
                let o = other.unwrap();
                let mut t = t.keep(o.k);
                if t.may(NUM) {
                    let mut n = t.num.meet(o.num.lo, o.num.hi);
                    n.nan = false;
                    n.int |= o.num.int;
                    t = t.with_num(if n.lo > n.hi { Num::NONE } else { n });
                }
                if t.may(SYM) && !o.syms.any() {
                    t.syms = if t.syms.any() { o.syms.clone() } else { t.syms.filter(|x| o.syms.has(x)) };
                    if t.syms.list().is_empty() {
                        t = t.drop(SYM);
                    }
                }
                if t.may(OBJ) && !o.objs.any() {
                    t.objs = if t.objs.any() { o.objs.clone() } else { t.objs.filter(|x| o.objs.has(x)) };
                    if t.objs.list().is_empty() {
                        t = t.drop(OBJ);
                    }
                }
                t
            }
            IsArray => self.only_objs(&t.keep(OBJ), |a, o| a.obj(o).kind == OKind::Array || a.is_array_prototype(o)),
            NotArray => self.only_objs(t, |a, o| a.obj(o).kind != OKind::Array && !a.is_array_prototype(o)),
            Callable => self.only_objs(&t.keep(OBJ), |a, o| a.callable(o)),
            NotCallable => self.only_objs(t, |a, o| !a.callable(o)),
            Object => self.only_objs(&t.keep(NULL | OBJ), |a, o| !a.callable(o)),
            NotObject => self.only_objs(&t.drop(NULL), |a, o| a.callable(o)),
            IsInstance | NotInstance => {
                let o = other.unwrap();
                let classes = o.objs.list().to_vec();
                let protos: Option<Vec<Vec<Obj>>> = classes.iter().map(|&c| self.protos(c, r)).collect();
                let Some(protos) = protos.map(|p| p.concat()).filter(|_| !classes.is_empty() && !o.objs.any()) else { return t.clone() };
                for &o in self.bare(t, r).objs.list() {
                    self.climb_all(o, r);
                }
                if *k == IsInstance {
                    self.only_objs(&t.keep(OBJ), |a, o| a.inherits_from(o, &protos) != Some(false))
                } else if protos.len() == 1 && o.only(OBJ) && self.exists_once(protos[0]) {
                    // It has been that all along.
                    self.only_objs(t, |a, o| a.inherits_from(o, &protos) != Some(true))
                } else {
                    t.clone()
                }
            }
        }
    }
    pub(super) fn only_objs(&self, t: &Ty, keep: impl Fn(&Infer, Obj) -> bool) -> Ty {
        let mut t = t.clone();
        t.objs = t.objs.filter(|o| keep(self, o));
        if !t.objs.any() && t.objs.list().is_empty() { t.drop(OBJ) } else { t }
    }
    pub fn callable(&self, o: Obj) -> bool {
        matches!(self.obj(o).kind, OKind::Function(_) | OKind::Class(_) | OKind::Builtin(_))
    }
}
