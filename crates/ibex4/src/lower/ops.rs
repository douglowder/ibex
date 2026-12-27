//! Arithmetic, comparison and conversion.

use super::*;

const TAG_UNDEF: i64 = (abi::TAG_REF | abi::UNDEF as u64) as i64;
const TAG_NULL: i64 = (abi::TAG_REF | abi::NULL as u64) as i64;

impl<'a> Low<'a> {
    /// `ToNumber`, as a double.
    pub(super) fn to_f64(&mut self, v: V) -> V {
        let t = self.ty(v);
        if let Some(k) = constant(self.a, t) {
            match k {
                Known::Num(n) => return self.f(n),
                Known::Odd(o) => return self.f(match o { abi::UNDEF => f64::NAN, abi::TRUE => 1.0, _ => 0.0 }),
                _ => {}
            }
        }
        let x = self.raw(v);
        if t.only(NUM | BOOL) && !matches!(self.out.rep(x), Rep::Ref | Rep::Any | Rep::AnyI | Rep::Loose) || t.only(NUM) {
            return self.conv(x, Rep::F64);
        }
        if t.only(BOOL) {
            let b = self.conv(x, Rep::Bool);
            return self.conv(b, Rep::F64);
        }
        if t.only(NUM | UNDEF) && self.out.rep(x) == Rep::Any {
            // A tagged reference is already a NaN; arithmetic turns it into the ordinary one.
            let f = self.cv(Conv::Bits2F, x, Rep::F64);
            return self.e(Op::F1(Fun::Canon), &[f], Rep::F64);
        }
        let l = self.conv(x, Rep::Loose);
        if t.only(STR) {
            let r = self.flat_str(v);
            return self.rt(Rt::parse_num, &[r]);
        }
        if !t.may(NUM) {
            return self.rt(Rt::to_number, &[l]);
        }
        let r = self.e(Op::Tag(Tag::Ref), &[l], Rep::Bool);
        let ok = self.e(Op::Not, &[r], Rep::Bool);
        self.either(ok, Rep::F64, |s| s.conv(l, Rep::F64), |s| s.rt(Rt::to_number, &[l]))
    }
    /// `ToInt32`.
    pub(super) fn to_i32(&mut self, v: V) -> V {
        let t = self.ty(v);
        if let Some(Known::Num(n)) = constant(self.a, t) {
            return self.i(js_int(n) as i64);
        }
        if t.only(NUM) {
            // A quotient that is about to be truncated is an integer division.
            if let Op::Bin(BinOp::Div) = self.src.op(v) {
                let (a, b) = (self.src.args(v)[0], self.src.args(v)[1]);
                let (x, y) = (self.ty(a), self.ty(b));
                if x.only(NUM) && y.only(NUM) && x.num.fits_i32() && y.num.fits_i32() && !y.num.has(0.0) && !(x.num.lo == I32_MIN && y.num.has(-1.0)) {
                    let (a, b) = (self.get(a, Rep::I32), self.get(b, Rep::I32));
                    return self.alu(Alu::Div, a, b);
                }
            }
            let x = self.raw(v);
            return match self.out.rep(x) {
                Rep::I32 => x,
                Rep::Bool | Rep::I64 | Rep::AnyI => self.conv(x, Rep::I32),
                _ => {
                    let f = self.conv(x, Rep::F64);
                    self.f_to_i32(f, &t.num)
                }
            };
        }
        if t.only(BOOL) {
            let b = self.get(v, Rep::Bool);
            return self.conv(b, Rep::I32);
        }
        let f = self.to_f64(v);
        self.f_to_i32(f, &crate::infer::num_of(t))
    }
    fn f_to_i32(&mut self, f: V, n: &Num) -> V {
        if !n.nan && n.lo >= I32_MIN && n.hi <= I32_MAX {
            return self.cv(Conv::F2I, f, Rep::I32);
        }
        if !n.nan && n.lo >= -EXACT && n.hi <= EXACT {
            let l = self.cv(Conv::F2L, f, Rep::I64);
            return self.cv(Conv::Low, l, Rep::I32);
        }
        self.cv(Conv::JsI32, f, Rep::I32)
    }
    pub(super) fn to_str(&mut self, v: V) -> V {
        let t = self.ty(v);
        if let Some(Known::Odd(o)) = constant(self.a, t) {
            return self.text(match o { abi::UNDEF => "undefined", abi::NULL => "null", abi::TRUE => "true", _ => "false" });
        }
        if t.only(STR) {
            return self.get(v, Rep::Ref);
        }
        if t.only(BOOL) {
            let b = self.get(v, Rep::Bool);
            let (y, n) = (self.text("true"), self.text("false"));
            return self.sel(b, y, n);
        }
        // What is text already needs no conversion. A number is written straight into the text that it becomes part of.
        if t.may(STR) && (!t.may(NUM) || t.may(OBJ | BIG | SYM)) {
            return self.unless_text(v, Self::to_str);
        }
        let (t, x) = (t.clone(), self.raw(v));
        if t.may(OBJ | BIG | SYM) {
            return self.rt(Rt::to_str, &[x]);
        }
        let x = match self.out.rep(x) {
            Rep::I32 => x,
            Rep::I64 | Rep::F64 => self.conv(x, Rep::F64),
            _ => self.conv(x, Rep::Loose),
        };
        self.e(Op::Join, &[x], Rep::Ref)
    }
    /// The text of an operand of `+`. Unlike in a template, an object's value counts first.
    fn plus_str(&mut self, v: V) -> V {
        if !self.ty(v).may(OBJ) || !(self.a.p.coercions || self.a.p.conversions) {
            return self.to_str(v);
        }
        if self.ty(v).may(STR) {
            return self.unless_text(v, Self::plus_str);
        }
        let x = self.raw(v);
        self.rt(Rt::plus_str, &[x])
    }
    /// A string as it is, and anything else converted.
    pub(super) fn unless_text(&mut self, v: V, other: impl FnOnce(&mut Self, V) -> V) -> V {
        let t = self.ty(v).clone();
        let yes = self.is_kind(v, STR);
        self.either(yes, Rep::Ref, |s| s.with(v, t.keep(STR), |s| s.get(v, Rep::Ref)), |s| s.with(v, t.drop(STR), |s| other(s, v)))
    }
    /// The branch-ready truth of a value.
    pub(super) fn truthy(&mut self, v: V) -> V {
        let t = self.ty(v);
        if let Some(b) = t.truth() {
            return self.k(b as i64, Rep::Bool);
        }
        let x = self.raw(v);
        self.truth_of(x, t)
    }
    pub(super) fn truth_of(&mut self, x: V, t: &Ty) -> V {
        if let Some(b) = t.truth() {
            return self.k(b as i64, Rep::Bool);
        }
        match self.out.rep(x) {
            Rep::Bool => x,
            Rep::I32 | Rep::I64 => self.cmpk(Cc::Ne, x, 0),
            Rep::F64 => {
                let z = self.f(0.0);
                if t.num.nan {
                    let a = self.e(Op::F1(Fun::Abs), &[x], Rep::F64);
                    return self.cmp(Cc::Gt, a, z);
                }
                self.cmp(Cc::Ne, x, z)
            }
            Rep::Ref => {
                if t.only(BOOL | NULLISH) {
                    return self.cmpk(Cc::Eq, x, abi::TRUE as i64);
                }
                if t.may(BIG) {
                    return self.rt(Rt::truthy, &[x]);
                }
                // Everything past the first pseudo-objects is true but the empty string, which exists only once.
                let some = if t.may(STR) { self.cmpk(Cc::Ne, x, abi::BLANK as i64) } else { self.k(1, Rep::Bool) };
                if !t.may(FALSE | NULLISH) {
                    return some;
                }
                let top = if t.may(FALSE) { abi::FALSE } else { abi::UNDEF };
                let real = self.cmpk(Cc::Hi, x, top as i64);
                self.alu(Alu::And, real, some)
            }
            _ if t.may(BIG) => self.rt(Rt::truthy, &[x]),
            _ => {
                let is = self.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
                let num = self.unless(is, false);
                let mut arms = vec![];
                let r = self.conv(x, Rep::Ref);
                let y = self.truth_of(r, &t.drop(NUM));
                self.arm(&mut arms, y);
                self.start(num);
                let f = self.conv(x, Rep::F64);
                let y = self.truth_of(f, &t.keep(NUM));
                self.arm(&mut arms, y);
                self.meet(arms, Rep::Bool)
            }
        }
    }
    /// Is a value one of these kinds?
    pub(super) fn is_kind(&mut self, v: V, mask: u16) -> V {
        let t = self.ty(v);
        let mask = mask & t.k;
        if mask == t.k || mask == 0 {
            return self.k((mask != 0) as i64, Rep::Bool);
        }
        let x = self.raw(v);
        self.is_kind_of(x, t, mask)
    }
    /// The same for a value that isn't the source's, of this type. It can be some of these kinds, but not only those.
    pub(super) fn is_kind_of(&mut self, x: V, t: &Ty, mask: u16) -> V {
        let r = self.out.rep(x);
        if r.untyped() {
            if mask == NUM || t.k & !mask == NUM {
                let is = self.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
                return if mask == NUM { self.e(Op::Not, &[is], Rep::Bool) } else { is };
            }
            if mask & (NUM | STR | OBJ | SYM | BIG) == 0 {
                return self.odd(x, t, mask);
            }
            if t.k & !mask & (NUM | STR | OBJ | SYM | BIG) == 0 {
                let n = self.odd(x, t, t.k & !mask);
                return self.e(Op::Not, &[n], Rep::Bool);
            }
            // Numbers first, then as a reference.
            let is = self.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
            let num = self.unless(is, false);
            let mut arms = vec![];
            let y = self.conv(x, Rep::Ref);
            let y = self.ref_kind(y, t.k & !NUM, mask & !NUM);
            self.arm(&mut arms, y);
            self.start(num);
            let y = self.k((mask & NUM != 0) as i64, Rep::Bool);
            self.arm(&mut arms, y);
            return self.meet(arms, Rep::Bool);
        }
        let y = self.conv(x, Rep::Ref);
        self.ref_kind(y, t.k, mask)
    }
    /// Tests an untyped value for pseudo-objects only.
    fn odd(&mut self, x: V, t: &Ty, mask: u16) -> V {
        let one = |k| match k { UNDEF => TAG_UNDEF, NULL => TAG_NULL, TRUE => (abi::TAG_REF | abi::TRUE as u64) as i64, FALSE => (abi::TAG_REF | abi::FALSE as u64) as i64, _ => (abi::TAG_REF | abi::EMPTY as u64) as i64 };
        if mask.count_ones() == 1 {
            return self.cmpk(Cc::Eq, x, one(mask));
        }
        if t.k & NUM != 0 && mask & NUM == 0 {
            // As offsets from the first tagged reference, the pseudo-objects are the smallest numbers.
            let w = self.e(Op::Copy, &[x], Rep::I64);
            let d = self.aluk(Alu::Sub, w, abi::TAG_REF as i64);
            if mask == t.k & (UNDEF | NULL | BOOL) {
                return self.cmpk(Cc::Lo, d, 40);
            }
            if mask == NULLISH || (mask & t.k) == (t.k & NULLISH) {
                return self.cmpk(Cc::Ls, d, abi::UNDEF as i64);
            }
        }
        let r = self.conv(x, Rep::Ref);
        self.ref_kind(r, t.k & !NUM, mask)
    }
    fn ref_kind(&mut self, x: V, all: u16, mask: u16) -> V {
        if mask & all == all {
            return self.k(1, Rep::Bool);
        }
        if mask & all == 0 {
            return self.k(0, Rep::Bool);
        }
        let odd = UNDEF | NULL | TRUE | FALSE | EMPTY;
        let addr = |k: u16| match k { NULL => abi::NULL, UNDEF => abi::UNDEF, FALSE => abi::FALSE, TRUE => abi::TRUE, _ => abi::EMPTY } as i64;
        let (yes, no) = (mask & all, all & !mask);
        if yes.count_ones() == 1 && yes & odd != 0 {
            return self.cmpk(Cc::Eq, x, addr(yes));
        }
        if no.count_ones() == 1 && no & odd != 0 {
            return self.cmpk(Cc::Ne, x, addr(no));
        }
        if yes & !odd == 0 && yes == all & odd {
            return self.cmpk(Cc::Lo, x, 40);
        }
        if no & !odd == 0 && no == all & odd {
            return self.cmpk(Cc::Hs, x, 40);
        }
        if yes == all & NULLISH {
            return self.cmpk(Cc::Ls, x, abi::UNDEF as i64);
        }
        if no == all & NULLISH {
            return self.cmpk(Cc::Hi, x, abi::UNDEF as i64);
        }
        // The first shape numbers are in the order of the kinds.
        let p = self.ptr(x);
        let s = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Shape, Rep::I32);
        let mut out = None;
        for (k, lo, hi) in [(NULL, 1, 1), (UNDEF, 2, 2), (FALSE, 3, 3), (TRUE, 4, 4), (EMPTY, 5, 5), (STR, 6, 8), (SYM, 9, 9), (BIG, 10, 10), (OBJ, 12, 1 << 30)] {
            if yes & k == 0 {
                continue;
            }
            let d = self.aluk(Alu::Sub, s, lo);
            let c = self.cmpk(Cc::Ls, d, hi - lo);
            out = Some(match out {
                None => c,
                Some(o) => self.e(Op::A(Alu::Or), &[o, c], Rep::Bool),
            });
        }
        out.unwrap()
    }

    // ----- unary -----
    pub(super) fn unary(&mut self, v: V, op: UnOp, a: V) {
        let (t, x) = (self.ty(v), self.ty(a));
        if constant(self.a, t).is_some() && !x.may(OBJ | BIG) {
            return;
        }
        let r = match op {
            UnOp::ToNumeric | UnOp::Plus => {
                if x.only(NUM) {
                    return self.alias(v, a);
                }
                let f = self.to_f64(a);
                self.conv(f, rep_of(t))
            }
            UnOp::Neg | UnOp::Inc | UnOp::Dec => {
                let r = self.sum_in(rep_of(t), &[a]);
                if matches!(r, Rep::I32 | Rep::I64) && x.only(NUM) && x.num.exact_int() {
                    let y = self.get(a, r);
                    match op {
                        UnOp::Neg => {
                            let z = self.k(0, r);
                            self.alu(Alu::Sub, z, y)
                        }
                        _ => {
                            let one = if op == UnOp::Inc { 1 } else { -1 };
                            let z = self.aluk(Alu::Add, y, one);
                            self.rounded(Alu::Add, z, &x.num, &Num::constant(one as f64))
                        }
                    }
                } else {
                    let y = self.to_f64(a);
                    let f = match op {
                        UnOp::Neg => self.e(Op::F1(Fun::Neg), &[y], Rep::F64),
                        _ => {
                            let one = self.f(if op == UnOp::Inc { 1.0 } else { -1.0 });
                            self.fpu(Fpu::Add, y, one)
                        }
                    };
                    self.conv(f, r)
                }
            }
            UnOp::BitNot => {
                let y = self.to_i32(a);
                self.aluk(Alu::Xor, y, -1)
            }
            UnOp::Not => {
                let y = self.truthy(a);
                self.e(Op::Not, &[y], Rep::Bool)
            }
            UnOp::TypeOf => {
                self.type_name(a)
            }
            UnOp::ToStr => self.to_str(a),
            UnOp::ToKey if !x.may(OBJ) => return self.alias(v, a),
            // An object turns into text before anything else happens.
            UnOp::ToKey => {
                let (is, y, r) = (self.is_kind(a, OBJ), self.raw(a), rep_of(t));
                let text = |s: &mut Self| {
                    let y = s.rt(Rt::to_key, &[y]);
                    s.conv(y, r)
                };
                self.either(is, r, text, |s| s.conv(y, r))
            }
        };
        self.set(v, r);
    }

    // ----- binary -----
    pub(super) fn binary(&mut self, v: V, op: BinOp, a: V, b: V) {
        use BinOp::*;
        let t = self.ty(v);
        let (x, y) = (self.ty(a), self.ty(b));
        let plain = !x.may(OBJ | BIG) && !y.may(OBJ | BIG);
        if constant(self.a, t).is_some() && plain {
            return;
        }
        let r = match op {
            Add if x.only(STR) || y.only(STR) => {
                let (p, q) = (self.plus_str(a), self.plus_str(b));
                self.concat(p, q)
            }
            Add if x.may(STR | OBJ | BIG) || y.may(STR | OBJ | BIG) => {
                let (p, q) = (self.raw(a), self.raw(b));
                if !x.may(NUM) || !y.may(NUM) {
                    let r = self.rt(Rt::add, &[p, q]);
                    return self.set_as(v, r, t);
                }
                // Whatever the types allow, it's mostly numbers.
                let (m, n) = (self.is_kind(a, NUM), self.is_kind(b, NUM));
                let ok = self.e(Op::A(Alu::And), &[m, n], Rep::Bool);
                let (m, n, sum) = (x.keep(NUM), y.keep(NUM), t.keep(NUM));
                self.either(ok, rep_of(t), |s| s.with(a, m, |s| s.with(b, n, |s| s.arith(&sum, op, a, b))), |s| s.rt(Rt::add, &[p, q]))
            }
            Add | Sub | Mul => self.arith(t, op, a, b),
            Div => {
                let (p, q) = (self.to_f64(a), self.to_f64(b));
                let f = self.fpu(Fpu::Div, p, q);
                self.conv(f, rep_of(t))
            }
            Mod => self.modulo(t, a, b),
            Exp => {
                let (p, q) = (self.to_f64(a), self.to_f64(b));
                self.power(p, q)
            }
            And | Or | Xor | Shl | Shr | Ushr => {
                let (p, q) = (self.to_i32(a), self.to_i32(b));
                let k = match op { And => Alu::And, Or => Alu::Or, Xor => Alu::Xor, Shl => Alu::Shl, Shr => Alu::Sar, _ => Alu::Shr };
                let r = match self.out.int(q) {
                    Some(n) if matches!(op, Shl | Shr | Ushr) => self.aluk(k, p, n & 31),
                    Some(n) => self.aluk(k, p, n),
                    None => self.alu(k, p, q),
                };
                if op == Ushr && rep_of(t) != Rep::I32 {
                    let w = self.cv(Conv::Zext, r, Rep::I64);
                    self.conv(w, rep_of(t))
                } else {
                    r
                }
            }
            Lt | Le | Gt | Ge => self.relation(op, a, b),
            SEq | SNe | Eq | Ne => {
                let e = self.equal(a, b, matches!(op, SEq | SNe));
                if matches!(op, SNe | Ne) { self.e(Op::Not, &[e], Rep::Bool) } else { e }
            }
            In => self.is_in(a, b),
            InstanceOf => self.instance_of(a, b),
        };
        self.set(v, r);
    }
    fn set_as(&mut self, v: V, r: V, t: &Ty) {
        let r = self.conv(r, rep_of(t));
        self.set(v, r);
    }
    /// The format for a sum. If a number comes as a double, two conversions would cost more than the addition.
    fn sum_in(&mut self, r: Rep, of: &[V]) -> Rep {
        let double = of.iter().any(|&v| {
            let x = self.raw(v);
            matches!(self.out.rep(x), Rep::F64 | Rep::Any | Rep::Loose)
        });
        if r == Rep::I64 && double { Rep::F64 } else { r }
    }
    /// A sum or product of whole numbers, `z`, with the one integer past `EXACT` that it can reach brought back.
    fn rounded(&mut self, k: Alu, mut z: V, x: &Num, y: &Num) -> V {
        let ends = |n: &Num| [n.lo as i128, n.hi as i128];
        let all = ends(x).into_iter().flat_map(|p| ends(y).map(|q| match k { Alu::Add => p + q, Alu::Sub => p - q, _ => p * q }));
        let (lo, hi) = all.fold((0, 0), |r: (i128, i128), n| (r.0.min(n), r.1.max(n)));
        let end = EXACT as i64;
        for (past, c, n) in [(hi > end as i128, Cc::Gt, end), (lo < -end as i128, Cc::Lt, -end)] {
            if past && self.out.rep(z) == Rep::I64 {
                let (c, n) = (self.cmpk(c, z, n), self.k(n, Rep::I64));
                z = self.sel(c, n, z);
            }
        }
        z
    }
    fn arith(&mut self, t: &Ty, op: BinOp, a: V, b: V) -> V {
        let r = self.sum_in(rep_of(t), &[a, b]);
        let (x, y) = (self.ty(a), self.ty(b));
        let ints = x.only(NUM) && y.only(NUM) && x.num.exact_int() && y.num.exact_int();
        let k = match op { BinOp::Add => Alu::Add, BinOp::Sub => Alu::Sub, _ => Alu::Mul };
        if ints && matches!(r, Rep::I32 | Rep::I64) {
            let w = if r == Rep::I32 && x.num.fits_i32() && y.num.fits_i32() { Rep::I32 } else { Rep::I64 };
            let (p, q) = (self.get(a, w), self.get(b, w));
            let z = match (self.out.int(p), self.out.int(q)) {
                (_, Some(n)) => self.aluk(k, p, n),
                (Some(n), _) if k != Alu::Sub => self.aluk(k, q, n),
                _ => self.alu(k, p, q),
            };
            let z = self.rounded(k, z, &x.num, &y.num);
            return self.conv(z, r);
        }
        let (p, q) = (self.to_f64(a), self.to_f64(b));
        let k = match op { BinOp::Add => Fpu::Add, BinOp::Sub => Fpu::Sub, _ => Fpu::Mul };
        let z = self.fpu(k, p, q);
        self.conv(z, r)
    }
    fn modulo(&mut self, t: &Ty, a: V, b: V) -> V {
        let r = rep_of(t);
        let (x, y) = (self.ty(a), self.ty(b));
        // See LLP 0038.015 §3 — missing reads yield NaN. The other path knows the index is an integer.
        if self.intrem && r == Rep::F64 && x.k == (NUM | UNDEF) && x.num.fits_i32() && y.only(NUM) && y.num.fits_i32() && y.num.lo > 0.0 {
            let v = self.raw(a);
            if self.out.rep(v) == Rep::AnyI {
                let present = self.e(Op::Tag(Tag::Int), &[v], Rep::Bool);
                return self.either(present, r, |s| s.integer_remainder(a, b, r), |s| s.f(f64::NAN));
            }
        }
        let safe = y.only(NUM) && y.num.exact_int() && !y.num.has(0.0) && !y.num.nz && x.only(NUM) && x.num.exact_int() && !x.num.nz;
        if safe && matches!(r, Rep::I32 | Rep::I64 | Rep::F64) {
            return self.integer_remainder(a, b, r);
        }
        let (p, q) = (self.to_f64(a), self.to_f64(b));
        let f = self.fmod(p, q, x.num.lo >= 0.0 && !x.num.nz, y.num.lo >= 0.0);
        self.conv(f, r)
    }
    /// The arguments are integers and the divisor is nonzero. Preserve the sign of a zero result.
    fn integer_remainder(&mut self, a: V, b: V, r: Rep) -> V {
        let (x, y) = (self.ty(a), self.ty(b));
        let w = if x.num.fits_i32() && y.num.fits_i32() { Rep::I32 } else { Rep::I64 };
        let (p, q) = (self.get(a, w), self.get(b, w));
        let z = match self.out.int(q) {
            Some(n) if n > 0 && n & (n - 1) == 0 && x.num.lo >= 0.0 => self.aluk(Alu::And, p, n - 1),
            Some(n) => self.aluk(Alu::Rem, p, n),
            _ => self.alu(Alu::Rem, p, q),
        };
        if r != Rep::F64 {
            return self.conv(z, r);
        }
        // The remainder of something negative is never zero, only minus zero.
        let (f, none, neg, minus) = (self.conv(z, r), self.cmpk(Cc::Eq, z, 0), self.cmpk(Cc::Lt, p, 0), self.f(-0.0));
        let c = self.e(Op::A(Alu::And), &[none, neg], Rep::Bool);
        self.sel(c, minus, f)
    }
    /// Remainder of doubles. The quotient is a whole number `n`, and `x - n * y`, rounded once, is exact if `n` is the
    /// right one, and outside of what a remainder can be if it isn't.
    fn fmod(&mut self, p: V, q: V, up: bool, over: bool) -> V {
        let x = if up { p } else { self.e(Op::F1(Fun::Abs), &[p], Rep::F64) };
        let y = if over { q } else { self.e(Op::F1(Fun::Abs), &[q], Rep::F64) };
        let scale = match self.out.op(q) {
            Op::Num(d) if self.estimate => remainder_scale(d.get()),
            _ => None,
        };
        let n = if let Some(k) = scale {
            let k = self.f(k);
            self.fpu(Fpu::Mul, x, k)
        } else {
            self.fpu(Fpu::Div, x, y)
        };
        let n = self.e(Op::F1(Fun::Trunc), &[n], Rep::F64);
        let (r, zero) = (self.e(Op::MSub, &[n, y, x], Rep::F64), self.f(0.0));
        let done = |s: &mut Self| {
            if up {
                return r;
            }
            let bits = s.cv(Conv::F2Bits, p, Rep::I64);
            let (neg, minus) = (s.cmpk(Cc::Lt, bits, 0), s.e(Op::F1(Fun::Neg), &[r], Rep::F64));
            s.sel(neg, minus, r)
        };
        // Dividing by a power of two rounds nothing.
        if let Op::Num(k) = self.out.op(q) {
            let k = k.get();
            if k >= 1.0 && k < 1e300 && k.to_bits() << 12 == 0 {
                return done(self);
            }
        }
        let (more, less) = (self.cmp(Cc::Ge, r, zero), self.cmp(Cc::Lt, r, y));
        let ok = self.e(Op::A(Alu::And), &[more, less], Rep::Bool);
        self.either(ok, Rep::F64, done, |s| s.rt(Rt::fmod, &[p, q]))
    }
    /// Powers. The square is what every system gives, and so is the cube computed in twice the precision.
    pub(super) fn power(&mut self, x: V, y: V) -> V {
        let k = match self.out.op(y) {
            Op::Num(k) => k.get(),
            _ => f64::NAN,
        };
        if k == 2.0 {
            return self.fpu(Fpu::Mul, x, x);
        }
        if k == -1.0 {
            let one = self.f(1.0);
            return self.fpu(Fpu::Div, one, x);
        }
        // Powers of 2, 4, 8 and so on have no digits to work out.
        if let (Op::Num(b), Op::Conv(Conv::I2F)) = (self.out.op(x), self.out.op(y)) {
            let (b, i) = (b.get(), self.out.args(y)[0]);
            let n = b.log2() as i64;
            if (2.0..=1024.0).contains(&b) && b.to_bits() << 12 == 0 {
                let up = self.aluk(Alu::Add, i, 1022 / n);
                let ok = self.cmpk(Cc::Ls, up, 2 * (1022 / n));
                return self.either(
                    ok,
                    Rep::F64,
                    |s| {
                        let e = s.aluk(Alu::Mul, i, n);
                        let e = s.aluk(Alu::Add, e, 1023);
                        let e = s.cv(Conv::Zext, e, Rep::I64);
                        let e = s.aluk(Alu::Shl, e, 52);
                        s.cv(Conv::Bits2F, e, Rep::F64)
                    },
                    |s| s.rt(Rt::pow, &[x, y]),
                );
            }
        }
        if k != 3.0 {
            return self.rt(Rt::pow, &[x, y]);
        }
        let square = self.fpu(Fpu::Mul, x, x);
        let (lo, hi) = (self.f(1e-90), self.f(1e90));
        let (more, less) = (self.cmp(Cc::Gt, square, lo), self.cmp(Cc::Lt, square, hi));
        let ok = self.e(Op::A(Alu::And), &[more, less], Rep::Bool);
        let cube = |s: &mut Self| {
            // What rounding added to the square, times `x`.
            let d = s.e(Op::MSub, &[x, x, square], Rep::F64);
            let d = s.fpu(Fpu::Mul, d, x);
            let r = s.e(Op::MSub, &[square, x, d], Rep::F64);
            s.e(Op::F1(Fun::Neg), &[r], Rep::F64)
        };
        self.either(ok, Rep::F64, cube, |s| s.rt(Rt::pow, &[x, y]))
    }
    /// The widest format that holds both operands' numbers.
    fn common(&self, x: &Ty, y: &Ty) -> Rep {
        let i = |t: &Ty| t.num.exact_int() && !t.num.nz || t.num.exact_int();
        if x.num.fits_i32() && y.num.fits_i32() { Rep::I32 } else if i(x) && i(y) { Rep::I64 } else { Rep::F64 }
    }
    fn relation(&mut self, op: BinOp, a: V, b: V) -> V {
        let (x, y) = (self.ty(a), self.ty(b));
        let c = match op { BinOp::Lt => Cc::Lt, BinOp::Le => Cc::Le, BinOp::Gt => Cc::Gt, _ => Cc::Ge };
        if x.only(STR) && y.only(STR) {
            let (p, q) = (self.get(a, Rep::Ref), self.get(b, Rep::Ref));
            return self.order(c, p, q);
        }
        for (v, w) in [(a, b), (b, a)] {
            let (s, t) = (self.ty(v), self.ty(w));
            if t.only(STR) && s.may(STR) && s.only(STR | UNDEF) {
                // Nothing is in order with undefined.
                let is = self.is_kind(v, STR);
                let (p, q) = (self.raw(a), self.raw(b));
                return self.either(
                    is,
                    Rep::Bool,
                    |s| {
                        let (p, q) = (s.conv(p, Rep::Ref), s.conv(q, Rep::Ref));
                        s.order(c, p, q)
                    },
                    |s| s.k(0, Rep::Bool),
                );
            }
        }
        if !x.may(OBJ | BIG) && !y.may(OBJ | BIG) && !(x.may(STR) && y.may(STR)) {
            if x.only(NUM) && y.only(NUM) {
                let r = self.common(x, y);
                let (p, q) = (self.get(a, r), self.get(b, r));
                return match self.out.int(q) {
                    Some(n) => self.cmpk(c, p, n),
                    None => self.cmp(c, p, q),
                };
            }
            let (p, q) = (self.to_f64(a), self.to_f64(b));
            return self.cmp(c, p, q);
        }
        let (p, q) = (self.raw(a), self.raw(b));
        let any = |s: &mut Self| {
            let k = s.i(c as i64 - Cc::Lt as i64);
            s.rt(Rt::compare, &[p, q, k])
        };
        // Often two strings, though the types say that one may be missing.
        let texts = |s: &mut Self| {
            if !x.may(STR) || !y.may(STR) {
                return any(s);
            }
            let (m, n) = (s.is_kind(a, STR), s.is_kind(b, STR));
            let both = s.e(Op::A(Alu::And), &[m, n], Rep::Bool);
            let order = |s: &mut Self| {
                let (p, q) = (s.conv(p, Rep::Ref), s.conv(q, Rep::Ref));
                s.order(c, p, q)
            };
            s.either(both, Rep::Bool, order, any)
        };
        if !x.may(NUM) || !y.may(NUM) {
            return texts(self);
        }
        // Nearly always two numbers.
        let (m, n) = (self.is_kind(a, NUM), self.is_kind(b, NUM));
        let both = self.e(Op::A(Alu::And), &[m, n], Rep::Bool);
        let numbers = |s: &mut Self| {
            let (p, q) = (s.conv(p, Rep::F64), s.conv(q, Rep::F64));
            s.cmp(c, p, q)
        };
        self.either(both, Rep::Bool, numbers, texts)
    }

    // ----- equality -----
    fn equal(&mut self, a: V, b: V, strict: bool) -> V {
        let (x, y) = (self.ty(a), self.ty(b));
        // `typeof v === 'number'` tests the kind directly.
        for (p, q) in [(a, b), (b, a)] {
            if let (Op::Un(UnOp::TypeOf), Some(Known::Str(s))) = (self.src.op(p), constant(self.a, self.ty(q))) {
                let v = self.src.args(p)[0];
                let t = self.ty(v);
                let callable = t.objs.any() || t.objs.list().iter().any(|&o| self.a.callable(o));
                let plain = t.objs.any() || t.objs.list().iter().any(|&o| !self.a.callable(o));
                let mask = match self.a.p.atoms.get(s).as_str() {
                    "undefined" => UNDEF,
                    "boolean" => BOOL,
                    "number" => NUM,
                    "string" => STR,
                    "symbol" => SYM,
                    "bigint" => BIG,
                    "object" if !callable => NULL | OBJ,
                    "function" if !plain => OBJ,
                    // The name itself tells functions from other objects.
                    "object" | "function" => {
                        let (m, n) = (self.type_name(v), self.atom(s));
                        return self.cmp(Cc::Eq, m, n);
                    }
                    _ => 0,
                };
                return self.is_kind(v, mask);
            }
        }
        if x.only(NUM) && y.only(NUM) {
            let r = self.common(x, y);
            let (p, q) = (self.get(a, r), self.get(b, r));
            return match self.out.int(q) {
                Some(n) => self.cmpk(Cc::Eq, p, n),
                None => self.cmp(Cc::Eq, p, q),
            };
        }
        if x.only(BOOL) && y.only(BOOL) {
            let (p, q) = (self.get(a, Rep::Bool), self.get(b, Rep::Bool));
            return self.cmp(Cc::Eq, p, q);
        }
        if x.only(STR) && y.only(STR) {
            return self.same_text(a, b);
        }
        for (p, q) in [(a, b), (b, a)] {
            let t = self.ty(q);
            // Against null or undefined.
            if t.only(NULLISH) {
                let mask = if strict { t.k } else { NULLISH };
                if strict && t.k == NULLISH {
                    break;
                }
                return self.is_kind(p, mask);
            }
            // Against a boolean, which nothing else is identical to.
            if strict && matches!(t.k, TRUE | FALSE) {
                return self.is_kind(p, t.k);
            }
        }
        if strict || x.only(OBJ | NULLISH) && y.only(OBJ | NULLISH) && !(x.may(NULLISH) && y.may(NULLISH)) {
            return self.identical(a, b);
        }
        let (p, q) = (self.raw(a), self.raw(b));
        self.rt(Rt::loose_eq, &[p, q])
    }
    // ----- switch -----
    pub(super) fn cases(&mut self, v: V, cases: &[(Const, B)], default: Option<B>) {
        let default = default.map(|b| self.entry[&b]);
        let cases: Vec<(Const, B)> = cases.iter().map(|c| (c.0, self.entry[&c.1])).collect();
        // When every case that remains is certain, the last one needs no test.
        if cases.is_empty() || (cases.len() == 1 && default.is_none()) {
            return match cases.first().map(|c| c.1).or(default) {
                Some(b) => self.go(b),
                None => self.stop(),
            };
        }
        if self.shape_switch(v, &cases, default) {
            return;
        }
        self.value_switch(v, &cases, default);
    }
    /// Chooses by a value that is always one of these strings.
    pub(super) fn name_switch(&mut self, v: V, cases: &[(Const, B)]) {
        if !self.shape_switch(v, cases, None) {
            self.value_switch(v, cases, None);
        }
    }
    fn value_switch(&mut self, v: V, cases: &[(Const, B)], default: Option<B>) {
        let t = self.ty(v);
        if t.only(NUM) && t.num.int && cases.iter().all(|c| matches!(c.0, Const::Num(n) if n.get().abs() < 1e9 && n.get().fract() == 0.0)) {
            let mut k: Vec<(i64, B)> = vec![];
            for (c, b) in cases {
                let Const::Num(n) = *c else { unreachable!() };
                if !k.iter().any(|x| x.0 == n.get() as i64) {
                    k.push((n.get() as i64, *b));
                }
            }
            if rep_of(t) == Rep::I32 {
                let x = self.get(v, Rep::I32);
                return self.int_switch(x, k, default, (t.num.lo as i64, t.num.hi as i64));
            }
        }
        let mut cases = cases.to_vec();
        if self.char_switch(v, &mut cases, default) && cases.is_empty() {
            return;
        }
        // One test after another.
        for (i, (c, b)) in cases.iter().enumerate() {
            if i + 1 == cases.len() && default.is_none() {
                return self.go(*b);
            }
            let is = self.is_const(v, *c);
            let next = self.block(false);
            self.end(Term::Br(is, *b, next));
            self.start(next);
        }
        match default {
            Some(b) => self.go(b),
            None => self.stop(),
        }
    }
    /// A switch on a property that is a different constant for each kind of object is a switch on the object's
    /// shape, which is already at hand.
    ///
    /// @ref LLP 0038#4-values-and-objects — a tag test and a shape test are one load and one jump
    fn shape_switch(&mut self, v: V, cases: &[(Const, B)], default: Option<B>) -> bool {
        let Op::GetProp(name) = *self.src.op(v) else { return false };
        let base = self.src.args(v)[0];
        let objs = self.objs(base);
        let mut k = vec![];
        for &o in objs {
            let Some(p) = self.a.obj(o).props.get(&name) else { return false };
            let (Some(Known::Str(s)), Some(&n)) = (constant(self.a, &p.cell.ty), self.l.shape.get(&o)) else { return false };
            if !self.l.born(o).contains(&name) {
                return false;
            }
            match cases.iter().find(|c| c.0 == Const::Str(s)).map(|c| c.1).or(default) {
                Some(b) => k.push((n as i64, b)),
                None => return false,
            }
        }
        if objs.len() < 2 {
            return false;
        }
        let stable = self.ty(base).only(OBJ) && objs.iter().all(|&o| self.l.stable(self.a, o));
        let r = self.raw(base);
        let r = self.conv(r, Rep::Ref);
        let p = self.ptr(r);
        let s = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Shape, Rep::I32);
        if stable {
            let (lo, hi) = (k.iter().map(|c| c.0).min().unwrap(), k.iter().map(|c| c.0).max().unwrap());
            self.int_switch(s, k, None, (lo, hi));
            return true;
        }
        // An object that has changed since it was made has a different shape, and is told apart by the value.
        let other = self.block(true);
        self.int_switch(s, k, Some(other), (0, 1 << 30));
        self.start(other);
        self.value_switch(v, cases, default);
        true
    }
    pub(super) fn is_const(&mut self, v: V, c: Const) -> V {
        let t = self.ty(v);
        match c {
            Const::Undef => self.is_kind(v, UNDEF),
            Const::Null => self.is_kind(v, NULL),
            Const::Bool(b) => self.is_kind(v, if b { TRUE } else { FALSE }),
            Const::Num(n) => {
                let x = self.raw(v);
                if t.only(NUM) {
                    if matches!(self.out.rep(x), Rep::I32 | Rep::I64) {
                        return self.cmpk(Cc::Eq, x, n.get() as i64);
                    }
                    let (x, k) = (self.conv(x, Rep::F64), self.f(n.get()));
                    return self.cmp(Cc::Eq, x, k);
                }
                let k = self.f(n.get());
                self.rt(Rt::strict_eq, &[x, k])
            }
            Const::Str(s) => {
                if t.only(STR) {
                    let x = self.get(v, Rep::Ref);
                    if t.strs.any() {
                        return self.is_text(x, s);
                    }
                    let k = self.im.atom(&self.a.p.atoms, self.l, s);
                    return self.cmpk(Cc::Eq, x, k as i64);
                }
                let is = self.is_kind(v, STR);
                let no = self.unless(is, false);
                let mut arms = vec![];
                let x = self.raw(v);
                let x = self.conv(x, Rep::Ref);
                let e = if t.strs.any() {
                    self.is_text(x, s)
                } else {
                    let k = self.im.atom(&self.a.p.atoms, self.l, s);
                    self.cmpk(Cc::Eq, x, k as i64)
                };
                self.arm(&mut arms, e);
                self.start(no);
                let z = self.k(0, Rep::Bool);
                self.arm(&mut arms, z);
                self.meet(arms, Rep::Bool)
            }
        }
    }
    /// Chooses by number: a table when the numbers are close together, comparisons when there are few.
    pub(super) fn int_switch(&mut self, x: V, mut k: Vec<(i64, B)>, default: Option<B>, range: (i64, i64)) {
        k.sort_by_key(|c| c.0);
        let (lo, hi) = (k[0].0, k[k.len() - 1].0);
        let mut targets: Vec<B> = k.iter().map(|c| c.1).chain(default).collect();
        targets.sort();
        targets.dedup();
        if targets.len() == 1 {
            return self.go(targets[0]);
        }
        let span = hi - lo + 1;
        if targets.len() > 3 && span <= 8 * k.len() as i64 {
            let d = default;
            // Numbers between the cases that can't happen go to any case at all.
            let gap = d.unwrap_or(k[0].1);
            let mut table = vec![gap; span as usize];
            for (n, b) in &k {
                table[(n - lo) as usize] = *b;
            }
            let sure = range.0 >= lo && range.1 <= hi || d.is_none();
            return self.end(Term::Table(x, lo, table, if sure { None } else { d }));
        }
        // Runs of consecutive numbers with one target need one test each.
        let mut runs: Vec<(i64, i64, B)> = vec![];
        for (n, b) in k {
            match runs.last_mut() {
                Some(r) if r.2 == b && r.1 + 1 == n => r.1 = n,
                _ => runs.push((n, n, b)),
            }
        }
        let n = runs.len();
        for (i, (lo, hi, to)) in runs.into_iter().enumerate() {
            if i + 1 == n && default.is_none() {
                return self.go(to);
            }
            let c = if lo == hi {
                self.cmpk(Cc::Eq, x, lo)
            } else {
                let d = self.aluk(Alu::Sub, x, lo);
                self.cmpk(Cc::Ls, d, hi - lo)
            };
            let next = self.block(false);
            self.end(Term::Br(c, to, next));
            self.start(next);
        }
        self.go(default.unwrap());
    }
}

pub fn js_int(n: f64) -> i32 {
    if !n.is_finite() {
        return 0;
    }
    let m = n.trunc() % 4294967296.0;
    (if m < 0.0 { m + 4294967296.0 } else { m }) as u64 as u32 as i32
}

// See LLP 0038.017 §5 — only for a checked, fused remainder.
// At a representable integer quotient a relative deficit of at most 2^-54 rounds back
// to that integer. Never round up the reciprocal. A zero error leaves powers of two alone.
fn remainder_scale(d: f64) -> Option<f64> {
    if !(3.0..=i32::MAX as f64).contains(&d) || d.trunc() != d {
        return None;
    }
    let k = d.recip();
    let error = k.mul_add(d, -1.0);
    (-0.25 * f64::EPSILON..0.0).contains(&error).then_some(k)
}
