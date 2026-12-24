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
                        // A string built at run time can equal a constant without being the same object.
                        Const::Str(_) if t.strs.any() => Ty::string(),
                        Const::Str(a) => Ty::str(a),
                    });
                }
                out
            }
            Out(list) => list.iter().fold(t.clone(), |t, &c| without(&t, c)),
            Prop(name, k) => {
                let mut t = t.drop(NULLISH);
                let list: Vec<Obj> = t.objs.list().to_vec();
                let mut keep = vec![];
                for o in list {
                    let x = &mut self.objs[o as usize];
                    let p = x.props.entry(*name).or_default();
                    Self::note(&mut p.cell, r);
                    if !p.exists || !p.always || p.get.is_some() || x.dict {
                        keep.push(o);
                        continue;
                    }
                    let own = p.cell.ty.clone();
                    if own.is_none() || !self.refine(&own, k, None, r).is_none() {
                        keep.push(o);
                    }
                }
                t.objs = t.objs.filter(|o| keep.contains(&o));
                if keep.is_empty() { t.drop(OBJ) } else { t }
            }
            Plus(_) | Minus(_) | From(_) => unreachable!("worked out from the parts before"),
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
                if t.may(OBJ) && !o.objs.any() {
                    t.objs = if t.objs.any() { o.objs.clone() } else { t.objs.filter(|x| o.objs.has(x)) };
                    if t.objs.list().is_empty() {
                        t = t.drop(OBJ);
                    }
                }
                t
            }
            IsArray => self.only_objs(&t.keep(OBJ), |a, o| a.obj(o).kind == OKind::Array),
            NotArray => self.only_objs(t, |a, o| a.obj(o).kind != OKind::Array),
            Callable => self.only_objs(&t.keep(OBJ), |a, o| a.callable(o)),
            NotCallable => self.only_objs(t, |a, o| !a.callable(o)),
            Object => self.only_objs(&t.keep(NULL | OBJ), |a, o| !a.callable(o)),
            NotObject => self.only_objs(&t.drop(NULL), |a, o| a.callable(o)),
            IsInstance | NotInstance => {
                let o = other.unwrap();
                let classes: Vec<u32> = o.objs.list().iter().filter_map(|&c| if let OKind::Class(c) = self.obj(c).kind { Some(c) } else { None }).collect();
                if classes.is_empty() || o.objs.any() || classes.len() != o.objs.list().len() {
                    return t.clone();
                }
                if *k == IsInstance {
                    self.only_objs(&t.keep(OBJ), |a, o| a.instance_of(o, &classes))
                } else if classes.len() == 1 {
                    self.only_objs(t, |a, o| !a.instance_of(o, &classes))
                } else {
                    t.clone()
                }
            }
        }
    }
    fn only_objs(&self, t: &Ty, keep: impl Fn(&Infer, Obj) -> bool) -> Ty {
        let mut t = t.clone();
        t.objs = t.objs.filter(|o| keep(self, o));
        if !t.objs.any() && t.objs.list().is_empty() { t.drop(OBJ) } else { t }
    }
    pub fn callable(&self, o: Obj) -> bool {
        matches!(self.obj(o).kind, OKind::Function(_) | OKind::Class(_) | OKind::Builtin(_))
    }
    /// Is every object made here an instance of one of these classes, by its prototype chain?
    pub fn instance_of(&self, o: Obj, classes: &[u32]) -> bool {
        let mut at = self.obj(o).proto;
        while let Some(p) = at {
            if matches!(self.obj(p).kind, OKind::Proto(c) if classes.contains(&c)) {
                return true;
            }
            at = self.obj(p).proto;
        }
        false
    }
}
