//! Rules that turn a computation into a simpler one with the same value.

use super::fold;
use super::value::Values;
use crate::image::code;
use crate::ir::*;
use ibex4_abi as abi;
use smallvec::smallvec;

pub enum Step {
    /// Nothing simpler is known.
    Keep,
    /// An existing value.
    Is(V),
    /// Another computation, to be simplified in turn.
    Now(Op, Args),
}
use Step::*;

/// The largest integer below which doubles and integers agree.
const EXACT: f64 = 9007199254740992.0;

fn commutes(op: Alu) -> bool {
    matches!(op, Alu::Add | Alu::Mul | Alu::And | Alu::Or | Alu::Xor)
}
/// Does the low half of the result only depend on the low halves of the operands?
fn narrows(op: Alu) -> bool {
    matches!(op, Alu::Add | Alu::Sub | Alu::Mul | Alu::And | Alu::Or | Alu::Xor | Alu::AndNot | Alu::OrNot)
}
/// The same test of integers, which are never NaN.
fn ordered(c: Cc) -> Cc {
    match c {
        Cc::NotLt => Cc::Ge,
        Cc::NotLe => Cc::Gt,
        Cc::NotGt => Cc::Le,
        Cc::NotGe => Cc::Lt,
        c => c,
    }
}
pub fn bits_tag(k: i64) -> Tag {
    match k as u64 & abi::TAG_REF {
        t if t == abi::TAG_REF => Tag::Ref,
        t if t == abi::TAG_INT => Tag::Int,
        _ => Tag::Double,
    }
}

impl<'a> Values<'a> {
    fn bool(&mut self, b: bool) -> Step {
        Is(self.int(b as i64, Rep::Bool))
    }
    fn float(&self, v: V) -> Option<f64> {
        if let Op::Num(x) = self.f.op(v) { Some(x.get()) } else { None }
    }
    /// The argument of a one-argument operation.
    fn under(&self, v: V, op: &Op) -> Option<V> {
        (self.f.op(v) == op).then(|| self.f.args(v)[0])
    }
    fn conv(&self, v: V, c: Conv) -> Option<V> {
        self.under(v, &Op::Conv(c))
    }
    /// The whole numbers or references that these untyped values hold.
    fn boxed(&self, x: V, y: V) -> Option<(V, V)> {
        let of = |v: V| match *self.f.op(v) {
            Op::AK(Alu::Or, k) if k as u32 == 0 && bits_tag(k) != Tag::Double => self.conv(self.f.args(v)[0], Conv::Zext).filter(|&w| matches!(self.f.rep(w), Rep::I32 | Rep::Ref)),
            _ => None,
        };
        Some((of(x)?, of(y)?))
    }
    /// Is this a 32-bit integer in a wide register, so that its low half is there for nothing?
    fn widened(&self, v: V) -> bool {
        match *self.f.op(v) {
            Op::Conv(Conv::Sext | Conv::Zext) => self.f.rep(self.f.args(v)[0]) == Rep::I32,
            ref op => op.constant(),
        }
    }

    pub fn simplify(&mut self, op: &Op, a: &Args, rep: Rep) -> Step {
        match *op {
            Op::Copy => {
                if self.f.rep(a[0]) == rep {
                    return Is(a[0]);
                }
                match *self.f.op(a[0]) {
                    // The lower half of a wide integer can be a copy too, so this may have to wrap around.
                    Op::I(n) if !rep.float() => Is(self.int(n, rep)),
                    Op::Copy => Now(Op::Copy, smallvec![self.f.args(a[0])[0]]),
                    _ => Keep,
                }
            }
            Op::A(k) => self.alu(k, a[0], a[1], rep),
            Op::AK(k, n) => self.aluk(k, n, a[0], rep),
            Op::Cmp(c, r) if r.float() => self.fcmp(c, a[0], a[1]),
            Op::Cmp(c @ (Cc::Eq | Cc::Ne), Rep::Ref) if [a[0], a[1]].iter().all(|&x| self.f.op(x) == &Op::Char) => {
                Now(Op::Cmp(c, Rep::I32), smallvec![self.f.args(a[0])[0], self.f.args(a[1])[0]])
            }
            Op::Cmp(c @ (Cc::Eq | Cc::Ne), r) if r.untyped() && self.boxed(a[0], a[1]).is_some() => match self.boxed(a[0], a[1]) {
                Some((x, y)) if self.f.rep(x) == self.f.rep(y) => Now(Op::Cmp(c, self.f.rep(x)), smallvec![x, y]),
                _ => self.bool(c == Cc::Ne),
            },
            Op::Cmp(c, r) => {
                let (x, y) = (a[0], a[1]);
                // See LLP 0038.021 §3 — equality after a successful tag test.
                if self.intcmp && matches!(c, Cc::Eq | Cc::Ne) && r == Rep::AnyI && !self.f.b(self.b).cold {
                    for (a, b) in [(x, y), (y, x)] {
                        let Some(w) = super::intphi::word(self.f, b) else { continue };
                        if self.f.rep(a) == Rep::AnyI && self.is_tagged(a, Tag::Int) {
                            let i = self.e(Op::Conv(Conv::Low), &[a], Rep::I32);
                            return Now(Op::Cmp(c, Rep::I32), smallvec![i, w]);
                        }
                    }
                }
                match (self.f.int(x), self.f.int(y)) {
                    (Some(p), Some(q)) => self.bool(fold::test(c, r, p, q)),
                    (_, Some(q)) => Now(Op::CmpK(c, r, q), smallvec![x]),
                    (Some(p), _) => Now(Op::CmpK(c.swap(), r, p), smallvec![y]),
                    _ if x == y => self.bool(fold::test(c, r, 0, 0)),
                    _ => match self.compare(c, x, y) {
                        Some(b) => self.bool(b),
                        None if x > y => Now(Op::Cmp(c.swap(), r), smallvec![y, x]),
                        None => Keep,
                    },
                }
            }
            Op::CmpK(c, r, k) => self.cmpk(c, r, k, a[0]),
            Op::Not => self.not(a[0]),
            Op::Tag(t) => {
                let x = a[0];
                let have = self.tag_of(x, 0);
                match (have, self.f.rep(x), t) {
                    (Some(h), ..) => self.bool(h == t),
                    (_, Rep::Any, Tag::Int) | (_, Rep::AnyI, Tag::Double) => self.bool(false),
                    _ if self.f.op(x) == &Op::Copy => Now(Op::Tag(t), self.f.insts[x as usize].a.clone()),
                    _ if self.instead(x, t).is_some() => Now(Op::Tag(t), smallvec![self.instead(x, t).unwrap()]),
                    _ if self.f.op(x) == &Op::Phi => {
                        let p = self.meet(x, Rep::Bool, |s, x| s.tag_of(x, 0).map(|h| s.int((h == t) as i64, Rep::Bool)));
                        p.map_or(Keep, Is)
                    }
                    _ => Keep,
                }
            }
            Op::Sel => self.sel(a[0], a[1], a[2], rep),
            Op::Conv(c) => self.convert(c, a[0], rep),
            Op::F1(k) => {
                let x = a[0];
                if let Some(n) = self.float(x) {
                    return Is(self.num(fold::fun(k, n)));
                }
                let whole = matches!(self.f.op(x), Op::Conv(Conv::I2F | Conv::L2F) | Op::F1(Fun::Floor | Fun::Ceil | Fun::Trunc | Fun::Even));
                match k {
                    Fun::Canon if self.clean(x, 0) => Is(x),
                    Fun::Floor | Fun::Ceil | Fun::Trunc | Fun::Even if whole => Is(x),
                    Fun::Neg => self.under(x, &Op::F1(Fun::Neg)).map_or(Keep, Is),
                    Fun::Abs => self.under(x, &Op::F1(Fun::Neg)).map_or(Keep, |y| Now(Op::F1(Fun::Abs), smallvec![y])),
                    _ => Keep,
                }
            }
            Op::FA(k) => self.fpu(k, a[0], a[1]),
            Op::Char => match self.f.int(a[0]) {
                Some(c) if (0..256).contains(&c) => Is(self.int(abi::CHARS as i64 + (c << abi::CHAR_SHIFT), rep)),
                _ => Keep,
            },
            Op::Code => {
                let of = |s: &mut Self, r: V| match *s.f.op(r) {
                    Op::Char => Some(s.f.args(r)[0]),
                    Op::I(at) => Some(s.int(code(at).unwrap_or(1 << 20), Rep::I32)),
                    Op::Short(_) => Some(s.int(1 << 20, Rep::I32)),
                    _ => None,
                };
                let c = match self.f.op(a[0]) {
                    Op::Phi => self.meet(a[0], Rep::I32, of),
                    _ => of(self, a[0]),
                };
                c.map_or(Keep, Is)
            }
            Op::PtrOf => match *self.f.op(a[0]) {
                Op::RefOf => Is(self.f.args(a[0])[0]),
                Op::AK(Alu::Add, k) if (-4096..1 << 24).contains(&k) => {
                    let r = self.f.args(a[0])[0];
                    let p = self.e(Op::PtrOf, &[r], Rep::Ptr);
                    Now(Op::AK(Alu::Add, k), smallvec![p])
                }
                _ => Keep,
            },
            Op::RefOf => match *self.f.op(a[0]) {
                Op::PtrOf => Is(self.f.args(a[0])[0]),
                Op::AK(Alu::Add, k) if (-4096..1 << 24).contains(&k) => {
                    let p = self.f.args(a[0])[0];
                    let r = self.e(Op::RefOf, &[p], Rep::Ref);
                    Now(Op::AK(Alu::Add, k), smallvec![r])
                }
                _ => Keep,
            },
            _ => Keep,
        }
    }

    /// Two comparisons of one value with constants, both or either of which must hold, as one comparison.
    fn between(&mut self, k: Alu, x: V, y: V) -> Option<Step> {
        // `x < a || x > b` is the opposite of `x >= a && x <= b`.
        let flip = |c: Cc| if k == Alu::Or { c.negate(false) } else { c };
        let (Op::CmpK(c, r, p), Op::CmpK(d, s, q)) = (self.f.op(x).clone(), self.f.op(y).clone()) else { return None };
        let v = self.f.args(x)[0];
        if r != s || r.float() || r.untyped() || v != self.f.args(y)[0] {
            return None;
        }
        let have = self.range(v);
        let side = |c: Cc, k: i64| match c {
            Cc::Ge => Some((k, i64::MAX)),
            Cc::Gt => Some((k.checked_add(1)?, i64::MAX)),
            Cc::Le => Some((i64::MIN, k)),
            Cc::Lt => Some((i64::MIN, k.checked_sub(1)?)),
            Cc::Ls if k >= 0 => Some((0, k)),
            Cc::Lo if k > 0 => Some((0, k - 1)),
            Cc::Eq => Some((k, k)),
            _ => None,
        };
        let (a, b) = (side(flip(c), p)?, side(flip(d), q)?);
        let (lo, hi) = (a.0.max(b.0).max(have.0), a.1.min(b.1).min(have.1));
        if lo > hi {
            return Some(self.bool(k == Alu::Or));
        }
        if hi as i128 - lo as i128 > i32::MAX as i128 {
            return None;
        }
        let t = self.e(Op::AK(Alu::Add, fold::norm(r, lo.wrapping_neg())), &[v], r);
        Some(Now(Op::CmpK(if k == Alu::Or { Cc::Hi } else { Cc::Ls }, r, hi - lo), smallvec![t]))
    }
    /// Bits shifted to both sides that belong together: `x << n | x >>> 32 - n`. The amounts may also be computed, as
    /// long as nothing goes wrong when they're zero.
    fn rotation(&self, k: Alu, left: V, right: V, rep: Rep) -> Option<Step> {
        let bits = if rep.wide() { 64 } else { 32 };
        let (a, b) = (self.f.args(left), self.f.args(right));
        let rest = |v: V, of: V| matches!(*self.f.op(v), Op::A(Alu::Sub)) && self.f.args(v)[1] == of && self.f.int(self.f.args(v)[0]).is_some_and(|n| n % bits == 0);
        match (self.f.op(left), self.f.op(right)) {
            (&Op::AK(Alu::Shl, n), &Op::AK(Alu::Shr, m)) if a == b && n > 0 && m > 0 && n + m == bits && self.f.rep(a[0]) == rep => Some(Now(Op::AK(Alu::Ror, m), smallvec![a[0]])),
            (Op::A(Alu::Shl), Op::A(Alu::Shr)) if k == Alu::Or && a[0] == b[0] && self.f.rep(a[0]) == rep && self.f.rep(b[1]) == rep && (rest(a[1], b[1]) || rest(b[1], a[1])) => {
                Some(Now(Op::A(Alu::Ror), smallvec![a[0], b[1]]))
            }
            _ => None,
        }
    }
    fn alu(&mut self, k: Alu, x: V, y: V, rep: Rep) -> Step {
        let zero = |s: &mut Self| Is(s.int(0, rep));
        if rep == Rep::Bool && matches!(k, Alu::And | Alu::Or) {
            if let Some(s) = self.between(k, x, y) {
                return s;
            }
        }
        match (self.f.int(x), self.f.int(y)) {
            (Some(p), Some(q)) => fold::alu(k, rep, p, q).map_or(Keep, |n| Is(self.int(n, rep))),
            (_, Some(q)) => Now(Op::AK(k, q), smallvec![x]),
            (Some(p), _) if commutes(k) => Now(Op::AK(k, p), smallvec![y]),
            (Some(0), _) if matches!(k, Alu::Shl | Alu::Sar | Alu::Shr | Alu::Ror | Alu::AndNot) => zero(self),
            _ if x == y && matches!(k, Alu::Sub | Alu::Xor | Alu::AndNot) => zero(self),
            _ if x == y && k == Alu::OrNot => Is(self.int(-1, rep)),
            _ if x == y && matches!(k, Alu::And | Alu::Or) && self.f.rep(x) == rep => Is(x),
            _ if x > y && commutes(k) => Now(Op::A(k), smallvec![y, x]),
            _ if matches!(rep, Rep::I32 | Rep::I64) => {
                if let (Alu::Or | Alu::Xor | Alu::Add, Some(s)) = (k, self.rotation(k, x, y, rep).or_else(|| self.rotation(k, y, x, rep))) {
                    return s;
                }
                let flips = match k { Alu::And => Alu::AndNot, Alu::Or => Alu::OrNot, _ => return Keep };
                let turned = |v: V| Some(self.f.args(v).first().copied()?).filter(|&z| matches!(self.f.op(v), Op::AK(Alu::Xor, -1)) && self.f.rep(z) == rep);
                match (turned(x), turned(y)) {
                    (_, Some(z)) => Now(Op::A(flips), smallvec![x, z]),
                    (Some(z), _) => Now(Op::A(flips), smallvec![y, z]),
                    _ => Keep,
                }
            }
            _ => Keep,
        }
    }
    fn aluk(&mut self, k: Alu, n: i64, x: V, rep: Rep) -> Step {
        let same = |s: &Self| if s.f.rep(x) == rep { Is(x) } else { Now(Op::Copy, smallvec![x]) };
        if let Some(p) = self.f.int(x) {
            return fold::alu(k, rep, p, n).map_or(Keep, |n| Is(self.int(n, rep)));
        }
        let wide = rep.wide();
        let sh = n as u32 & if wide { 63 } else { 31 };
        // The operation this one applies to, when both work on the same kind of register.
        let inner = match *self.f.op(x) {
            Op::AK(j, m) if self.f.rep(x) == rep && self.f.rep(self.f.args(x)[0]) == rep => Some((j, m, self.f.args(x)[0])),
            _ => None,
        };
        match (k, n) {
            (Alu::Sub, _) if n != i64::MIN => return Now(Op::AK(Alu::Add, if wide { -n } else { -n as i32 as i64 }), smallvec![x]),
            (Alu::Add | Alu::Or | Alu::Xor, 0) | (Alu::Mul | Alu::Div, 1) => return same(self),
            (Alu::Shl | Alu::Sar | Alu::Shr | Alu::Ror, _) if sh == 0 => return same(self),
            (Alu::AndNot, _) => return Now(Op::AK(Alu::And, !n), smallvec![x]),
            (Alu::OrNot, _) => return Now(Op::AK(Alu::Or, !n), smallvec![x]),
            (Alu::Mul | Alu::And, 0) | (Alu::Rem, 1) => return Is(self.int(0, rep)),
            (Alu::And, -1) => return same(self),
            (Alu::Or, 1) if rep == Rep::Bool => return self.bool(true),
            (Alu::Mul, _) if n > 1 && n & (n - 1) == 0 => return Now(Op::AK(Alu::Shl, n.trailing_zeros() as i64), smallvec![x]),
            // A value that was taken apart after a test had said what it is, and is put together again.
            (Alu::Or, _) if n as u32 == 0 && bits_tag(n) != Tag::Double => {
                let whole = self.conv(x, Conv::Zext).and_then(|w| self.conv(w, Conv::Low)).filter(|&y| self.f.rep(y) == rep);
                if let Some(y) = whole.filter(|&y| self.is_tagged(y, bits_tag(n))) {
                    return Is(y);
                }
            }
            _ => {}
        }
        if let Some((j, m, y)) = inner {
            let both = match (k, j) {
                (Alu::Add, Alu::Add) => Some(if wide { n.wrapping_add(m) } else { (n as i32).wrapping_add(m as i32) as i64 }),
                (Alu::Mul, Alu::Mul) => fold::alu(k, rep, n, m),
                (Alu::And, Alu::And) => Some(n & m),
                (Alu::Or, Alu::Or) => Some(n | m),
                (Alu::Ror, Alu::Ror) => Some((n + m) & if wide { 63 } else { 31 }),
                (Alu::Shl | Alu::Sar | Alu::Shr, _) if j == k => {
                    let t = m as u32 & if wide { 63 } else { 31 };
                    if sh + t <= if wide { 63 } else { 31 } { Some((sh + t) as i64) } else { None }
                }
                _ => None,
            };
            if let Some(n) = both {
                return Now(Op::AK(k, n), smallvec![y]);
            }
        }
        let r = self.range(x);
        let two = n > 0 && n & (n - 1) == 0;
        match k {
            Alu::And if n > 0 && r.0 >= 0 && r.1 <= n && (n + 1) & n == 0 => same(self),
            Alu::Rem if n > 0 && r.0 >= 0 && r.1 < n => same(self),
            Alu::Rem if two && r.0 >= 0 => Now(Op::AK(Alu::And, n - 1), smallvec![x]),
            Alu::Div if two && r.0 >= 0 => Now(Op::AK(Alu::Shr, n.trailing_zeros() as i64), smallvec![x]),
            _ => Keep,
        }
    }

    fn cmpk(&mut self, c: Cc, r: Rep, k: i64, x: V) -> Step {
        if let Some(p) = self.f.int(x) {
            return self.bool(fold::test(c, r, p, k));
        }
        if !r.float() {
            let have = self.range(x);
            if let Some(b) = fold::decide(c, have, (k, k)) {
                return self.bool(b);
            }
        }
        let a = self.f.insts[x as usize].a.clone();
        let is_bool = |s: &Self, v: V| s.f.rep(v) == Rep::Bool;
        if is_bool(self, x) && matches!((c, k), (Cc::Eq | Cc::Ne, 0 | 1)) {
            return if (c == Cc::Eq) == (k == 1) { Is(x) } else { Now(Op::Not, smallvec![x]) };
        }
        let even = matches!(c, Cc::Eq | Cc::Ne);
        let unsigned = matches!(c, Cc::Lo | Cc::Ls | Cc::Hi | Cc::Hs);
        let small = (0..=i32::MAX as i64).contains(&k);
        match self.f.op(x).clone() {
            Op::Copy if is_bool(self, a[0]) && r == Rep::I32 && even && (0..=1).contains(&k) => Now(Op::CmpK(c, Rep::Bool, k), a),
            Op::Conv(Conv::Zext) if small && (even || unsigned || self.range(a[0]).0 >= 0) => Now(Op::CmpK(c, self.f.rep(a[0]), k), a),
            Op::Conv(Conv::Sext) if small || k as i32 as i64 == k && !unsigned => Now(Op::CmpK(c, self.f.rep(a[0]), k), a),
            Op::AK(Alu::Add, n) if even && self.f.rep(a[0]) == r => {
                let m = if r.wide() { k.wrapping_sub(n) } else { fold::norm(r, k - n) };
                Now(Op::CmpK(c, r, m), a)
            }
            Op::AK(Alu::Or, t) if even && r.untyped() && t as u32 == 0 => {
                if bits_tag(t) != bits_tag(k) {
                    return self.bool(c == Cc::Ne);
                }
                match self.conv(a[0], Conv::Zext) {
                    Some(y) => {
                        let q = self.f.rep(y);
                        Now(Op::CmpK(c, q, if q == Rep::I32 { k as i32 as i64 } else { k as u32 as i64 }), smallvec![y])
                    }
                    None => Keep,
                }
            }
            Op::Conv(Conv::F2Bits) if even && bits_tag(k) != Tag::Double => self.bool(c == Cc::Ne),
            // The sign of a double made from an integer, which is never minus zero.
            Op::Conv(Conv::F2Bits) if c == Cc::Lt && k == 0 && matches!(self.f.op(a[0]), Op::Conv(Conv::I2F | Conv::L2F)) => {
                let n = self.f.args(a[0])[0];
                Now(Op::CmpK(c, self.f.rep(n), 0), smallvec![n])
            }
            Op::Char if even => match code(k) {
                Some(n) => Now(Op::CmpK(c, Rep::I32, n), a),
                None => self.bool(c == Cc::Ne),
            },
            Op::Sel => match (self.f.int(a[1]), self.f.int(a[2])) {
                (Some(p), Some(q)) => match (fold::test(c, r, p, k), fold::test(c, r, q, k)) {
                    (true, false) => Is(a[0]),
                    (false, true) => Now(Op::Not, smallvec![a[0]]),
                    (b, _) => self.bool(b),
                },
                _ => Keep,
            },
            Op::Phi => {
                let p = self.meet(x, Rep::Bool, |s, x| s.f.int(x).map(|p| s.int(fold::test(c, r, p, k) as i64, Rep::Bool)));
                p.map_or(Keep, Is)
            }
            _ => Keep,
        }
    }
    fn not(&mut self, x: V) -> Step {
        let a = self.f.insts[x as usize].a.clone();
        match *self.f.op(x) {
            Op::I(n) => self.bool(n == 0),
            Op::Not => Is(a[0]),
            Op::Cmp(c, r) => Now(Op::Cmp(c.negate(r.float()), r), a),
            Op::CmpK(c, r, k) => Now(Op::CmpK(c.negate(r.float()), r, k), a),
            Op::Tag(t) => match (self.f.rep(a[0]), t) {
                (Rep::Any, Tag::Ref) => Now(Op::Tag(Tag::Double), a),
                (Rep::Any, Tag::Double) => Now(Op::Tag(Tag::Ref), a),
                (Rep::AnyI, Tag::Ref) => Now(Op::Tag(Tag::Int), a),
                (Rep::AnyI, Tag::Int) => Now(Op::Tag(Tag::Ref), a),
                _ => Keep,
            },
            Op::Phi => {
                let p = self.meet(x, Rep::Bool, |s, x| s.f.int(x).map(|n| s.int(1 - n, Rep::Bool)));
                p.map_or(Keep, Is)
            }
            _ => Keep,
        }
    }
    fn sel(&mut self, c: V, x: V, y: V, rep: Rep) -> Step {
        if x == y {
            return Is(x);
        }
        if let Some(b) = self.known(c) {
            return Is(if b { x } else { y });
        }
        // Zero in place of zero.
        if self.f.int(x) == Some(0) && self.f.op(c) == &Op::A(Alu::And) {
            let same = |n: V| n == y || matches!(self.f.op(y), Op::Conv(Conv::Sext | Conv::Zext)) && self.f.args(y)[0] == n;
            if self.f.args(c).iter().any(|&c| matches!(self.f.op(c), Op::CmpK(Cc::Eq, _, 0)) && same(self.f.args(c)[0])) {
                return Is(y);
            }
        }
        if let Some(d) = self.under(c, &Op::Not) {
            return Now(Op::Sel, smallvec![d, y, x]);
        }
        if rep == Rep::Bool {
            return match (self.f.int(x), self.f.int(y)) {
                (Some(1), Some(_)) => Is(c),
                (Some(_), Some(_)) => Now(Op::Not, smallvec![c]),
                (Some(1), _) => Now(Op::A(Alu::Or), smallvec![c, y]),
                (_, Some(0)) => Now(Op::A(Alu::And), smallvec![c, x]),
                (Some(_), _) => {
                    let n = self.e(Op::Not, &[c], Rep::Bool);
                    Now(Op::A(Alu::And), smallvec![n, y])
                }
                (_, Some(_)) => {
                    let n = self.e(Op::Not, &[c], Rep::Bool);
                    Now(Op::A(Alu::Or), smallvec![n, x])
                }
                _ => Keep,
            };
        }
        // Choose before converting.
        if let (Some(p), Some(q)) = (self.whole(x), self.whole(y)) {
            if self.f.op(p).constant() != self.f.op(q).constant() || !self.f.op(p).constant() {
                let s = self.e(Op::Sel, &[c, p, q], Rep::I32);
                return Now(Op::Conv(Conv::I2F), smallvec![s]);
            }
        }
        // One of two numbers that would be brought back to where doubles end: that can wait until one is chosen.
        for (v, other, yes) in [(x, y, true), (y, x, false)] {
            if let Some((past, end, w)) = fold::brought_back(self.f, v) {
                if self.exact(other) {
                    let (p, q) = if yes { (w, other) } else { (other, w) };
                    let one = self.e(Op::Sel, &[c, p, q], rep);
                    let past = self.e(self.f.op(past).clone(), &[one], Rep::Bool);
                    return Now(Op::Sel, smallvec![past, end, one]);
                }
            }
        }
        if let Rep::I32 | Rep::I64 = rep {
            // Something added or nothing: then the sum itself doesn't have to wait for the choice.
            for (sum, old, yes) in [(x, y, true), (y, x, false)] {
                let a = self.f.insts[sum as usize].a.clone();
                let (op, more) = match *self.f.op(sum) {
                    Op::A(op @ (Alu::Add | Alu::Or | Alu::Xor)) if a[1] == old => (op, a[0]),
                    Op::A(op @ (Alu::Add | Alu::Sub | Alu::Or | Alu::Xor)) if a[0] == old => (op, a[1]),
                    Op::AK(Alu::Add, 1) if a[0] == old => (Alu::Add, self.int(1, rep)),
                    _ => continue,
                };
                let none = self.int(0, rep);
                let (p, q) = if yes { (more, none) } else { (none, more) };
                let s = self.e(Op::Sel, &[c, p, q], rep);
                return Now(Op::A(op), smallvec![old, s]);
            }
            // The answer itself, as a number.
            if let (Some(p @ (0 | 1)), Some(q @ (0 | 1))) = (self.f.int(x), self.f.int(y)) {
                let c = if p > q { c } else { self.e(Op::Not, &[c], Rep::Bool) };
                if rep == Rep::I32 {
                    return Now(Op::Copy, smallvec![c]);
                }
                let n = self.e(Op::Copy, &[c], Rep::I32);
                return Now(Op::Conv(Conv::Zext), smallvec![n]);
            }
        }
        Keep
    }
    /// The 32-bit integer that a double was made from.
    fn whole(&mut self, v: V) -> Option<V> {
        match self.float(v) {
            Some(n) if n == n as i32 as f64 && !(n == 0.0 && n.is_sign_negative()) => Some(self.int(n as i64, Rep::I32)),
            Some(_) => None,
            None => self.conv(v, Conv::I2F),
        }
    }

    /// A whole number as a double, if `v` is that, except that it can be minus zero in place of zero.
    fn for_zero(&self, v: V) -> Option<V> {
        let (Op::Sel, &[c, zero, x]) = (self.f.op(v), self.f.args(v)) else { return None };
        let (Op::Num(z), Op::A(Alu::And), Op::Conv(Conv::I2F | Conv::L2F)) = (self.f.op(zero), self.f.op(c), self.f.op(x)) else { return None };
        let n = self.f.args(x)[0];
        let is = self.f.args(c).iter().any(|&c| matches!(self.f.op(c), Op::CmpK(Cc::Eq, _, 0)) && self.f.args(c)[0] == n);
        (z.get() == 0.0 && is).then_some(x)
    }
    fn fcmp(&mut self, c: Cc, x: V, y: V) -> Step {
        match (self.float(x), self.float(y)) {
            (Some(p), Some(q)) => return self.bool(fold::ftest(c, p, q)),
            (Some(n), _) | (_, Some(n)) if n.is_nan() => return self.bool(fold::ftest(c, n, n)),
            (Some(_), _) => return Now(Op::Cmp(c.swap(), Rep::F64), smallvec![y, x]),
            _ => {}
        }
        let i = |s: &Self, v: V| match s.f.op(v) {
            Op::Conv(Conv::I2F) => Some((s.f.args(v)[0], Rep::I32)),
            Op::Conv(Conv::L2F) => Some((s.f.args(v)[0], Rep::I64)),
            _ => None,
        };
        // A test doesn't care which zero it is.
        for (k, v) in [x, y].into_iter().enumerate() {
            if let Some(z) = self.for_zero(v) {
                return Now(Op::Cmp(c, Rep::F64), if k == 0 { smallvec![z, y] } else { smallvec![x, z] });
            }
        }
        // Nor which NaN.
        for (k, v) in [x, y].into_iter().enumerate() {
            if let Some(z) = self.under(v, &Op::F1(Fun::Canon)) {
                return Now(Op::Cmp(c, Rep::F64), if k == 0 { smallvec![z, y] } else { smallvec![x, z] });
            }
        }
        if let (Cc::Eq | Cc::Ne, Some(0.0)) = (c, self.float(y)) {
            // Zero is zero with either sign.
            let minus = |v: V, w: V| self.under(v, &Op::F1(Fun::Neg)) == Some(w);
            let z = match (self.f.op(x), self.f.args(x)) {
                (Op::F1(Fun::Neg | Fun::Abs), &[z]) => Some(z),
                (Op::Sel, &[_, p, q]) if minus(p, q) => Some(q),
                (Op::Sel, &[_, p, q]) if minus(q, p) => Some(p),
                _ => None,
            };
            if let Some(z) = z {
                return Now(Op::Cmp(c, Rep::F64), smallvec![z, y]);
            }
        }
        let Some((p, r)) = i(self, x) else { return Keep };
        let c = ordered(c);
        if let Some(n) = self.float(y) {
            let (lo, hi) = if r == Rep::I32 { (i32::MIN as f64, i32::MAX as f64) } else { (-EXACT, EXACT) };
            if n.fract() != 0.0 && n.abs() < EXACT {
                // Between two integers.
                return match c {
                    Cc::Eq | Cc::Ne => self.bool(c == Cc::Ne),
                    Cc::Lt | Cc::Le => Now(Op::Cmp(Cc::Le, Rep::F64), smallvec![x, self.num(n.floor())]),
                    _ => Now(Op::Cmp(Cc::Ge, Rep::F64), smallvec![x, self.num(n.ceil())]),
                };
            }
            if n < lo || n > hi {
                return if r == Rep::I32 { self.bool(fold::ftest(c, 0.0, n)) } else { Keep };
            }
            // The next integer after the largest is rounded to it.
            if n.abs() == EXACT && !self.exact(p) {
                return Keep;
            }
            return Now(Op::CmpK(c, r, n as i64), smallvec![p]);
        }
        let Some((q, s)) = i(self, y) else { return Keep };
        if r == Rep::I64 && !self.exact(p) || s == Rep::I64 && !self.exact(q) {
            return Keep;
        }
        if r == s {
            return Now(Op::Cmp(c, r), smallvec![p, q]);
        }
        let mut long = |v: V, r: Rep| if r == Rep::I32 { self.e(Op::Conv(Conv::Sext), &[v], Rep::I64) } else { v };
        let (p, q) = (long(p, r), long(q, s));
        Now(Op::Cmp(c, Rep::I64), smallvec![p, q])
    }
    fn fpu(&mut self, k: Fpu, x: V, y: V) -> Step {
        let (p, q) = (self.float(x), self.float(y));
        if let (Some(p), Some(q)) = (p, q) {
            return Is(self.num(fold::fpu(k, p, q)));
        }
        let swaps = matches!(k, Fpu::Add | Fpu::Mul);
        if swaps && (p.is_some() || q.is_none() && x > y) {
            return Now(Op::FA(k), smallvec![y, x]);
        }
        if let Some(n) = q {
            // The calculation may be all that makes an ordinary NaN of one that could be mistaken for a tagged value.
            let same = !self.f.odd_nans || self.clean(x, 0);
            match k {
                Fpu::Sub if same && n == 0.0 && !n.is_sign_negative() => return Is(x),
                Fpu::Add if same && n == 0.0 && n.is_sign_negative() => return Is(x),
                Fpu::Mul | Fpu::Div if same && n == 1.0 => return Is(x),
                Fpu::Mul if n == 2.0 => return Now(Op::FA(Fpu::Add), smallvec![x, x]),
                // Dividing by a power of two is multiplying by another.
                Fpu::Div if n.to_bits() << 12 == 0 && n.is_normal() && n.recip().is_normal() => return Now(Op::FA(Fpu::Mul), smallvec![x, self.num(n.recip())]),
                _ => {}
            }
        }
        // Sums of integers are exact, and never give negative zero.
        if matches!(k, Fpu::Add | Fpu::Sub) {
            if let (Some(p), Some(q)) = (self.long(x), self.long(y)) {
                let s = self.e(Op::A(if k == Fpu::Add { Alu::Add } else { Alu::Sub }), &[p, q], Rep::I64);
                return Now(Op::Conv(Conv::L2F), smallvec![s]);
            }
        }
        Keep
    }
    /// A double as the 64-bit integer it was made from, if doubles hold that exactly.
    fn long(&mut self, v: V) -> Option<V> {
        if let Some(n) = self.float(v) {
            return (n.fract() == 0.0 && n.abs() < EXACT && !(n == 0.0 && n.is_sign_negative())).then(|| self.int(n as i64, Rep::I64));
        }
        if let Some(i) = self.conv(v, Conv::I2F) {
            return Some(self.e(Op::Conv(Conv::Sext), &[i], Rep::I64));
        }
        let w = self.conv(v, Conv::L2F)?;
        self.exact(w).then_some(w)
    }
    /// Is this 64-bit integer certainly one that a double holds without rounding?
    fn exact(&mut self, v: V) -> bool {
        let r = self.range(v);
        r.0 >= -(EXACT as i64) && r.1 <= EXACT as i64
    }
    /// Is this certainly not one of the NaNs that could be mistaken for a tagged value?
    fn clean(&self, v: V, depth: u32) -> bool {
        match self.f.op(v) {
            Op::F1(Fun::Neg | Fun::Abs) => !self.f.odd_nans,
            Op::Num(n) => !n.get().is_nan() || n.0 == f64::NAN.to_bits(),
            Op::FA(_) | Op::F1(_) | Op::Conv(Conv::I2F | Conv::L2F) | Op::CallFn(_) | Op::CallRt(_) | Op::Param(_) => true,
            Op::Ld(_, _, al) => !matches!(al, Alias::Elem(_)),
            Op::Sel => depth < 3 && self.f.args(v)[1..].iter().all(|&x| self.clean(x, depth + 1)),
            _ => false,
        }
    }
    /// The value behind one that is `undefined` instead where that's missing. Both or neither are of this kind.
    fn instead(&self, v: V, t: Tag) -> Option<V> {
        let (Op::Sel, &[c, m, x]) = (self.f.op(v), self.f.args(v)) else { return None };
        let Op::CmpK(Cc::Eq, r, k) = *self.f.op(c) else { return None };
        (r.untyped() && self.f.args(c)[0] == x && bits_tag(k) != t && self.tag_of(m, 0).is_some_and(|h| h != t)).then_some(x)
    }
    /// The kind of thing an untyped value holds, if that's plain from how it was made.
    /// Has a test already said that a value has this tag?
    fn is_tagged(&mut self, x: V, t: Tag) -> bool {
        let other = match (self.f.rep(x), t) {
            (Rep::Any, Tag::Ref) => Some(Tag::Double),
            (Rep::AnyI, Tag::Ref) => Some(Tag::Int),
            (Rep::AnyI, Tag::Int) => Some(Tag::Ref),
            _ => None,
        };
        [(Some(t), true), (other, false)].into_iter().any(|(t, yes)| {
            let tests = t.and_then(|t| self.table.get(&(Op::Tag(t), smallvec![x], Rep::Bool))).cloned();
            tests.into_iter().flatten().any(|v| self.known(v) == Some(yes))
        })
    }
    fn tag_of(&self, v: V, depth: u32) -> Option<Tag> {
        let a = self.f.args(v);
        match *self.f.op(v) {
            Op::I(k) => Some(bits_tag(k)),
            Op::Conv(Conv::F2Bits) => Some(Tag::Double),
            Op::Copy => self.tag_of(a[0], depth),
            Op::AK(Alu::Or, k) if k as u32 == 0 && self.conv(a[0], Conv::Zext).is_some() => Some(bits_tag(k)),
            Op::Sel if depth < 3 => {
                let t = self.tag_of(a[1], depth + 1)?;
                (self.tag_of(a[2], depth + 1) == Some(t)).then_some(t)
            }
            _ => None,
        }
    }

    fn convert(&mut self, c: Conv, x: V, rep: Rep) -> Step {
        let a = self.f.insts[x as usize].a.clone();
        let op = self.f.op(x).clone();
        let as_rep = |s: &Self, v: V| if s.f.rep(v) == rep { Is(v) } else { Now(Op::Copy, smallvec![v]) };
        if let Op::I(n) = op {
            return match c {
                Conv::I2F => Is(self.num(n as i32 as f64)),
                Conv::L2F => Is(self.num(n as f64)),
                Conv::Sext => Is(self.int(n as i32 as i64, rep)),
                Conv::Zext => Is(self.int(n as u32 as i64, rep)),
                Conv::Low => Is(self.int(n, rep)),
                Conv::Bits2F => Is(self.num(f64::from_bits(n as u64))),
                Conv::Clz => Is(self.int((n as u32).leading_zeros() as i64, rep)),
                Conv::Rev => Is(self.int(n.swap_bytes(), rep)),
                _ => Keep,
            };
        }
        if let Op::Num(n) = op {
            let n = n.get();
            return match c {
                Conv::F2I => Is(self.int(n as i32 as i64, rep)),
                Conv::F2L => Is(self.int(n as i64, rep)),
                Conv::JsI32 => Is(self.int(fold::js_i32(n) as i64, rep)),
                Conv::F2Bits => Is(self.int(n.to_bits() as i64, rep)),
                _ => Keep,
            };
        }
        match (c, op) {
            // A remainder that is minus zero in place of zero.
            (Conv::F2I | Conv::F2L | Conv::JsI32, Op::Sel) => match self.for_zero(x).map(|x| self.f.args(x)[0]) {
                Some(n) if self.f.rep(n) == rep => Is(n),
                Some(n) if self.f.rep(n) == Rep::I32 && rep == Rep::I64 => Now(Op::Conv(Conv::Sext), smallvec![n]),
                _ => Keep,
            },
            (Conv::Bits2F, Op::Conv(Conv::F2Bits)) => Is(a[0]),
            (Conv::Bits2F | Conv::Low, Op::Copy) if self.f.rep(a[0]).untyped() => Now(Op::Conv(c), a),
            (Conv::Bits2F, Op::Phi) => {
                let p = self.meet(x, Rep::F64, |s, x| match s.f.op(x) {
                    Op::Conv(Conv::F2Bits) => Some(s.f.args(x)[0]),
                    &Op::I(k) => Some(s.num(f64::from_bits(k as u64))),
                    _ => None,
                });
                p.map_or(Keep, Is)
            }
            (Conv::F2Bits, Op::Conv(Conv::Bits2F)) => as_rep(self, a[0]),
            (Conv::Low, Op::Conv(Conv::Zext | Conv::Sext)) => as_rep(self, a[0]),
            // The upper half is already clear.
            (Conv::Low, _) if self.f.rep(x) == Rep::I64 && self.range(x).0 >= 0 && self.range(x).1 <= u32::MAX as i64 => Now(Op::Copy, smallvec![x]),
            (Conv::Low, Op::AK(Alu::Or, k)) if k as u32 == 0 => Now(Op::Conv(Conv::Low), a),
            // Of a wide result only the low half is wanted, and that depends on nothing but the low halves.
            (Conv::Low, Op::A(k)) if narrows(k) && self.f.rep(x) == Rep::I64 && a.iter().all(|&y| self.widened(y)) => {
                let (p, q) = (self.e(Op::Conv(Conv::Low), &[a[0]], rep), self.e(Op::Conv(Conv::Low), &[a[1]], rep));
                Now(Op::A(k), smallvec![p, q])
            }
            (Conv::Low, Op::AK(k, n)) if (narrows(k) || k == Alu::Shl && (0..32).contains(&n)) && self.f.rep(x) == Rep::I64 && self.widened(a[0]) => {
                let p = self.e(Op::Conv(Conv::Low), &[a[0]], rep);
                Now(Op::AK(k, fold::norm(rep, n)), smallvec![p])
            }
            (Conv::Low, Op::Phi) => {
                let p = self.meet(x, rep, |s, x| match *s.f.op(x) {
                    Op::I(k) => Some(s.int(k, rep)),
                    Op::AK(Alu::Or, k) if k as u32 == 0 => s.conv(s.f.args(x)[0], Conv::Zext).filter(|&y| s.f.rep(y) == rep),
                    _ => None,
                });
                p.map_or(Keep, Is)
            }
            (Conv::Sext, _) if self.f.rep(x) == Rep::I32 && self.range(x).0 >= 0 => Now(Op::Conv(Conv::Zext), smallvec![x]),
            (Conv::Sext | Conv::Zext, Op::Conv(Conv::Low) | Op::Copy) if self.f.rep(a[0]) == Rep::I64 && self.f.rep(x) == Rep::I32 => {
                let r = self.range(a[0]);
                if r.0 >= if c == Conv::Sext { i32::MIN as i64 } else { 0 } && r.1 <= i32::MAX as i64 { as_rep(self, a[0]) } else { Keep }
            }
            (Conv::L2F, Op::Conv(Conv::Sext)) => Now(Op::Conv(Conv::I2F), a),
            (Conv::L2F, Op::Conv(Conv::Zext)) if self.f.rep(a[0]) == Rep::I32 && self.range(a[0]).0 >= 0 => Now(Op::Conv(Conv::I2F), a),
            (Conv::F2I | Conv::JsI32, Op::Conv(Conv::I2F)) => Is(a[0]),
            (Conv::F2I, Op::Conv(Conv::L2F)) => Now(Op::Conv(Conv::Low), a),
            (Conv::JsI32, Op::Conv(Conv::L2F)) if self.exact(a[0]) => Now(Op::Conv(Conv::Low), a),
            (Conv::F2L, Op::Conv(Conv::I2F)) => Now(Op::Conv(Conv::Sext), a),
            (Conv::F2L, Op::Conv(Conv::L2F)) if self.exact(a[0]) => Is(a[0]),
            (Conv::F2I | Conv::JsI32 | Conv::F2L, Op::F1(Fun::Canon | Fun::Trunc)) => Now(Op::Conv(c), a),
            (Conv::F2I | Conv::JsI32, Op::Phi) => {
                let p = self.meet(x, rep, |s, x| match s.float(x) {
                    Some(n) => Some(s.int(crate::lower::js_int(n) as i64, Rep::I32)),
                    None => s.conv(x, Conv::I2F),
                });
                p.map_or(Keep, Is)
            }
            _ => Keep,
        }
    }
}
