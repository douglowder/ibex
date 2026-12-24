//! What an operation gives when its inputs are known, and the range of what it can give when they aren't.

use crate::ir::*;
use ibex4_abi as abi;

/// The least and greatest value something can have.
pub type R = (i64, i64);

/// A 64-bit pattern as a register of this format holds it.
pub fn norm(rep: Rep, n: i64) -> i64 {
    match rep {
        Rep::I32 => n as i32 as i64,
        Rep::Bool | Rep::Ref => n as u32 as i64,
        _ => n,
    }
}
pub fn full(rep: Rep) -> R {
    match rep {
        Rep::I32 => (i32::MIN as i64, i32::MAX as i64),
        Rep::Bool => (0, 1),
        Rep::Ref => (0, u32::MAX as i64),
        _ => (i64::MIN, i64::MAX),
    }
}

/// Doubles hold every integer up to here.
pub const END: i64 = 1 << 53;
/// Does this ask whether an integer has gone past what doubles hold?
pub fn asks_end(op: &Op) -> bool {
    matches!(op, Op::CmpK(Cc::Gt, Rep::I64, END)) || matches!(op, Op::CmpK(Cc::Lt, Rep::I64, n) if *n == -END)
}
/// An integer that is brought back to the end if it has: the question, the end and the integer.
pub fn brought_back(f: &Func, v: V) -> Option<(V, V, V)> {
    let (&Op::Sel, &[c, n, x]) = (f.op(v), f.args(v)) else { return None };
    let Op::CmpK(_, _, end) = *f.op(c) else { return None };
    (asks_end(f.op(c)) && f.args(c)[0] == x && f.int(n) == Some(end)).then_some((c, n, x))
}

pub fn alu(op: Alu, rep: Rep, a: i64, b: i64) -> Option<i64> {
    let sh = b as u32 & if rep.wide() { 63 } else { 31 };
    Some(if rep.wide() {
        match op {
            Alu::Add => a.wrapping_add(b),
            Alu::Sub => a.wrapping_sub(b),
            Alu::Mul => a.wrapping_mul(b),
            Alu::Div | Alu::Rem if b == 0 => return None,
            Alu::Div => a.wrapping_div(b),
            Alu::Rem => a.wrapping_rem(b),
            Alu::And => a & b,
            Alu::Or => a | b,
            Alu::Xor => a ^ b,
            Alu::Shl => a << sh,
            Alu::Sar => a >> sh,
            Alu::Shr => (a as u64 >> sh) as i64,
            Alu::Ror => a.rotate_right(sh),
            Alu::AndNot => a & !b,
            Alu::OrNot => a | !b,
            Alu::High => (a as u64 as u128 * b as u64 as u128 >> 64) as i64,
        }
    } else {
        let (a, b) = (a as i32, b as i32);
        let n = match op {
            Alu::Add => a.wrapping_add(b),
            Alu::Sub => a.wrapping_sub(b),
            Alu::Mul => a.wrapping_mul(b),
            Alu::Div | Alu::Rem if b == 0 => return None,
            Alu::Div => a.wrapping_div(b),
            Alu::Rem => a.wrapping_rem(b),
            Alu::And => a & b,
            Alu::Or => a | b,
            Alu::Xor => a ^ b,
            Alu::Shl => a << sh,
            Alu::Sar => a >> sh,
            Alu::Shr => (a as u32 >> sh) as i32,
            Alu::Ror => a.rotate_right(sh),
            Alu::AndNot => a & !b,
            Alu::OrNot => a | !b,
            Alu::High => (a as u32 as u64 * b as u32 as u64 >> 32) as i32,
        };
        norm(rep, n as i64)
    })
}
/// Compares integers, or anything else held in an integer register.
pub fn test(c: Cc, rep: Rep, a: i64, b: i64) -> bool {
    let u = |n: i64| if rep.wide() { n as u64 } else { n as u32 as u64 };
    match c {
        Cc::Eq => a == b,
        Cc::Ne => a != b,
        Cc::Lt | Cc::NotGe => a < b,
        Cc::Le | Cc::NotGt => a <= b,
        Cc::Gt | Cc::NotLe => a > b,
        Cc::Ge | Cc::NotLt => a >= b,
        Cc::Lo => u(a) < u(b),
        Cc::Ls => u(a) <= u(b),
        Cc::Hi => u(a) > u(b),
        Cc::Hs => u(a) >= u(b),
        Cc::Has => a & b != 0,
        Cc::Lacks => a & b == 0,
    }
}
pub fn ftest(c: Cc, a: f64, b: f64) -> bool {
    match c {
        Cc::Eq => a == b,
        Cc::Ne => a != b,
        Cc::Lt => a < b,
        Cc::Le => a <= b,
        Cc::Gt => a > b,
        Cc::Ge => a >= b,
        Cc::NotLt => !(a < b),
        Cc::NotLe => !(a <= b),
        Cc::NotGt => !(a > b),
        Cc::NotGe => !(a >= b),
        _ => unreachable!("{c:?} of doubles"),
    }
}
pub fn fpu(op: Fpu, a: f64, b: f64) -> f64 {
    let zero = a == 0.0 && b == 0.0;
    let x = match op {
        Fpu::Add => a + b,
        Fpu::Sub => a - b,
        Fpu::Mul => a * b,
        Fpu::Div => a / b,
        _ if a.is_nan() || b.is_nan() => f64::NAN,
        Fpu::Min if zero => if a.is_sign_negative() { a } else { b },
        Fpu::Max if zero => if a.is_sign_negative() { b } else { a },
        Fpu::Min => a.min(b),
        Fpu::Max => a.max(b),
    };
    if x.is_nan() { f64::NAN } else { x }
}
pub fn fun(op: Fun, a: f64) -> f64 {
    if a.is_nan() {
        return f64::NAN;
    }
    match op {
        Fun::Neg => -a,
        Fun::Abs => a.abs(),
        Fun::Sqrt => if a < 0.0 { f64::NAN } else { a.sqrt() },
        Fun::Floor => a.floor(),
        Fun::Ceil => a.ceil(),
        Fun::Trunc => a.trunc(),
        Fun::Even => a.round_ties_even(),
        Fun::Canon => a,
    }
}
/// `ToInt32`.
pub fn js_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc() % 4294967296.0;
    (if m < 0.0 { m + 4294967296.0 } else { m }) as u64 as u32 as i32
}

/// Which orders of two values a test accepts: less, equal, greater.
pub fn orders(c: Cc) -> Option<u8> {
    Some(match c {
        Cc::Lt => 1,
        Cc::Eq => 2,
        Cc::Le => 3,
        Cc::Gt => 4,
        Cc::Ne => 5,
        Cc::Ge => 6,
        _ => return None,
    })
}
/// Do the ranges of what goes into an operation say something about the result's?
pub fn passes_range(op: &Op) -> bool {
    matches!(op, Op::A(_) | Op::AK(..) | Op::Conv(Conv::Sext | Conv::Zext | Conv::Low) | Op::Sel | Op::Phi | Op::Char)
}
/// The range of a value, by its operation and those of what goes into it, and by what's known from the types.
pub fn op_range(f: &Func, v: V, of: &[R]) -> R {
    let (rep, a) = (f.rep(v), f.args(v));
    let all = full(rep);
    let r = match *f.op(v) {
        Op::I(n) => (n, n),
        Op::A(op) => alu_range(op, rep, of[0], of[1]),
        Op::AK(op, k) => alu_range(op, rep, of[0], (k, k)),
        Op::Conv(Conv::Sext) => of[0],
        Op::Conv(Conv::Zext) => if of[0].0 >= 0 { of[0] } else { (0, u32::MAX as i64) },
        Op::Conv(Conv::Low) if f.rep(a[0]) == Rep::I64 && of[0].0 >= all.0 && of[0].1 <= all.1 => of[0],
        Op::Conv(Conv::Clz) => (0, 32),
        Op::Copy if f.rep(a[0]) == Rep::Bool => (0, 1),
        Op::Sel | Op::Phi => {
            let from = if f.op(v) == &Op::Sel { &of[1..] } else { of };
            from.iter().fold((i64::MAX, i64::MIN), |r, x| (r.0.min(x.0), r.1.max(x.1)))
        }
        Op::Ld(m, ..) | Op::LdX(m, _) => match m {
            Mt::U8 => (0, 255),
            Mt::I8 => (-128, 127),
            Mt::U16 => (0, 65535),
            Mt::I16 => (-32768, 32767),
            _ => all,
        },
        Op::Char => {
            let at = |c: i64| abi::CHARS as i64 + (c << abi::CHAR_SHIFT);
            if of[0].0 >= 0 && of[0].1 < 256 { (at(of[0].0), at(of[0].1)) } else { (at(0), all.1) }
        }
        // An object is never one of the pseudo-objects at the bottom of the cage.
        Op::Short(_) => (40, all.1),
        Op::RefOf if matches!(f.op(super::effect::root(f, v)), Op::Alloc(_)) => (40, all.1),
        _ => all,
    };
    let r = f.range.get(&v).map_or(r, |&(lo, hi)| (r.0.max(lo), r.1.min(hi)));
    if r.0 > r.1 { all } else { r }
}
/// The answer to a comparison, if the ranges settle it.
pub fn decide(c: Cc, a: R, b: R) -> Option<bool> {
    let c = match c {
        // The same as signed when neither can be negative.
        Cc::Lo | Cc::Ls | Cc::Hi | Cc::Hs if a.0 >= 0 && b.0 >= 0 => signed(c),
        Cc::Lo | Cc::Ls if a.1 < 0 && b.0 >= 0 => return Some(false),
        Cc::Hi | Cc::Hs if a.1 < 0 && b.0 >= 0 => return Some(true),
        c => c,
    };
    let can = (a.0 < b.1) as u8 | ((a.0 <= b.1 && b.0 <= a.1) as u8) << 1 | ((a.1 > b.0) as u8) << 2;
    let m = orders(c)?;
    if can & !m == 0 { Some(true) } else if can & m == 0 { Some(false) } else { None }
}
pub fn signed(c: Cc) -> Cc {
    match c {
        Cc::Lo => Cc::Lt,
        Cc::Ls => Cc::Le,
        Cc::Hi => Cc::Gt,
        Cc::Hs => Cc::Ge,
        c => c,
    }
}

pub fn alu_range(op: Alu, rep: Rep, a: R, b: R) -> R {
    let all = full(rep);
    let w = |r: R| (r.0 as i128, r.1 as i128);
    let (x, y) = (w(a), w(b));
    let corners = |f: &dyn Fn(i128, i128) -> i128| {
        let c = [f(x.0, y.0), f(x.0, y.1), f(x.1, y.0), f(x.1, y.1)];
        (*c.iter().min().unwrap(), *c.iter().max().unwrap())
    };
    let one = b.0 == b.1;
    let n = match op {
        Alu::Add => (x.0 + y.0, x.1 + y.1),
        Alu::Sub => (x.0 - y.1, x.1 - y.0),
        Alu::Mul => corners(&|p, q| p.saturating_mul(q)),
        Alu::And if a.0 >= 0 && b.0 >= 0 => (0, x.1.min(y.1)),
        Alu::And if b.0 >= 0 => (0, y.1),
        Alu::And | Alu::AndNot if a.0 >= 0 => (0, x.1),
        Alu::Or | Alu::Xor if a.0 >= 0 && b.0 >= 0 => (if op == Alu::Or { x.0.max(y.0) } else { 0 }, (a.1.max(b.1) as u64 + 1).next_power_of_two() as i128 - 1),
        Alu::Shl if one && (0..32).contains(&b.0) => (x.0 << b.0, x.1 << b.0),
        Alu::Sar if one && (0..64).contains(&b.0) => (x.0 >> b.0, x.1 >> b.0),
        Alu::Shr if one && a.0 >= 0 && (0..64).contains(&b.0) => (x.0 >> b.0, x.1 >> b.0),
        Alu::Shr if one && !rep.wide() && (1..32).contains(&b.0) => (0, u32::MAX as i128 >> b.0),
        Alu::Shr if a.0 >= 0 => (0, x.1),
        Alu::Div if one && b.0 > 0 => (x.0 / y.0, x.1 / y.0),
        Alu::Rem if one && b.0 > 0 => (if a.0 >= 0 { 0 } else { (x.0).max(1 - y.0) }, if a.1 <= 0 { 0 } else { x.1.min(y.0 - 1) }),
        _ => return all,
    };
    if n.0 < all.0 as i128 || n.1 > all.1 as i128 { all } else { (n.0 as i64, n.1 as i64) }
}
