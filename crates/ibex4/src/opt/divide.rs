//! Divides by constants without dividing, which takes the processor more than twice as long as this.
//!
//! `x / m` is `x * k >> s`, where `k` is `2^s / m` rounded up, if `s` is large enough for all that `x` can be. For a
//! negative `x` that is one too low, because it rounds down.

use super::sums::range;
use crate::ir::*;
use smallvec::smallvec;

/// `k` and `s` for dividing numbers up to `most`, with products that fit in so many bits.
fn factor(m: u64, most: u64, shifts: std::ops::Range<u32>, bits: u32) -> Option<(u64, u32)> {
    shifts.into_iter().find_map(|s| {
        let k = (1u128 << s).div_ceil(m as u128);
        let over = k * m as u128 - (1 << s);
        (over * (most as u128) < 1 << s && k.checked_mul(most as u128)? >> bits == 0 && k >> 64 == 0).then_some((k as u64, s))
    })
}
/// The number that turns multiplication by an odd one back.
fn inverse(m: u32) -> u32 {
    // Each round gets twice as many bits right.
    (0..5).fold(m, |x, _| x.wrapping_mul(2u32.wrapping_sub(m.wrapping_mul(x))))
}

// See LLP 0038.022 §3 — the success edge must dominate this comparison.
fn array_index(f: &Func, d: &Dom, mut b: B, x: V) -> bool {
    while b != 0 {
        let p = d.idom[b as usize];
        if p == NO_BLOCK || p == b { break; }
        if f.b(b).preds.as_slice() == [p] && let Term::Br(c, yes, no) = f.b(p).term && yes == b && no != b {
            let len = match *f.op(c) {
                Op::Cmp(Cc::Hi, Rep::I32) if f.args(c)[1] == x => Some(f.args(c)[0]),
                Op::Cmp(Cc::Lo, Rep::I32) if f.args(c)[0] == x => Some(f.args(c)[1]),
                _ => None,
            };
            if len.is_some_and(|n| super::subscripts::length(f, n)) { return true; }
        }
        b = p;
    }
    false
}

pub fn run(f: &mut Func, bitrem: bool) {
    let mut dom = None;
    let n = uses(f);
    for b in f.rpo() {
        for v in std::mem::take(&mut f.bm(b).insts) {
            multiple(f, b, v, &n, bitrem, &mut dom);
            f.bm(b).insts.push(v);
        }
    }
    sweep(f);
    for b in f.rpo() {
        for v in std::mem::take(&mut f.bm(b).insts) {
            divide(f, b, v);
            f.bm(b).insts.push(v);
        }
    }
}

/// Whether `m` divides `x` can be told from `x` times the inverse of `m`: for multiples that's the quotient, and so at
/// most the largest number divided by `m`. For all others it's more.
fn multiple(f: &mut Func, b: B, v: V, n: &[u32], bitrem: bool, dom: &mut Option<Dom>) {
    let &Op::CmpK(c @ (Cc::Eq | Cc::Ne), Rep::I32, want) = f.op(v) else { return };
    let r = f.args(v)[0];
    let (&Op::AK(Alu::Rem, m), 1) = (f.op(r), n[r as usize]) else { return };
    // See LLP 0038.019 §8 — a positive remainder forces a positive dividend.
    if want != 0 && (want < 0 || want >= m || m > i32::MAX as i64 || m & 1 == 0) {
        return;
    }
    let (x, pos) = (f.args(r)[0], f.insts[v as usize].pos);
    let twos = m.trailing_zeros();
    let low = range(f, x, &mut 24).0;
    if m < 3 || m >> twos == 1 || low < 0 && twos > 0 {
        return;
    }
    let small = |n: u32| n as i32 as i64;
    // The low product for 3q + r starts at 0, 0xaaaaaaab or 0x55555556, then adds q.
    // With x below 2^30, only remainder one sets bit 31 and only two sets bit 30.
    if bitrem && m == 3 && matches!(want, 1 | 2) && ibex4_abi::MAX_LEN <= 1 << 30
        && f.rep(x) == Rep::I32 && !f.b(b).cold && array_index(f, dom.get_or_insert_with(|| Dom::new(f)), b, x) {
        let q = f.push(b, Op::AK(Alu::Mul, small(inverse(3))), &[x], Rep::I32, pos);
        let bit = f.push(b, Op::AK(Alu::And, small(1 << (32 - want))), &[q], Rep::I32, pos);
        let test = if c == Cc::Eq { Cc::Ne } else { Cc::Eq };
        (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::CmpK(test, Rep::I32, 0), smallvec![bit]);
        return;
    }
    let mut e = |op: Op, x: V| f.push(b, op, &[x], Rep::I32, pos);
    let x = if want == 0 { x } else { e(Op::AK(Alu::Add, -want), x) };
    let mut q = e(Op::AK(Alu::Mul, small(inverse(m as u32 >> twos))), x);
    let mut most = u32::MAX / m as u32;
    if twos > 0 {
        q = e(Op::AK(Alu::Ror, twos as i64), q);
    }
    if want > 0 {
        // The accepted words are exactly want + q*m through INT_MAX. Subtraction wraps in I32.
        most = ((i32::MAX as i64 - want) / m) as u32;
    } else if low < 0 {
        // Quotients on both sides of zero.
        most = i32::MAX as u32 / m as u32;
        q = e(Op::AK(Alu::Add, most as i64), q);
        most *= 2;
    }
    (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::CmpK(if c == Cc::Eq { Cc::Ls } else { Cc::Hi }, Rep::I32, small(most)), smallvec![q]);
}

fn divide(f: &mut Func, b: B, v: V) {
    let &Op::AK(k @ (Alu::Div | Alu::Rem), m) = f.op(v) else { return };
    let (x, rep, pos) = (f.args(v)[0], f.rep(v), f.insts[v as usize].pos);
    let ((lo, hi), all) = (range(f, x, &mut 24), range(f, v, &mut 24));
    if m < 2 || !matches!(rep, Rep::I32 | Rep::I64) {
        return;
    }
    let most = lo.unsigned_abs().max(hi.unsigned_abs());
    let mut e = |op: Op, a: &[V], rep: Rep| f.push(b, op, a, rep, pos);
    if lo >= 0 && hi < 2 * m && m & (m - 1) != 0 {
        // It fits in once or not at all, as in `(i + 1) % n`.
        let less = e(Op::CmpK(Cc::Lt, rep, m), &[x], Rep::Bool);
        let (yes, no) = if k == Alu::Rem { (x, e(Op::AK(Alu::Add, -m), &[x], rep)) } else { (e(Op::I(0), &[], rep), e(Op::I(1), &[], rep)) };
        (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::Sel, smallvec![less, yes, no]);
        f.range.insert(v, all);
        return;
    }
    let q = if m & (m - 1) == 0 {
        let (n, bits) = (m.trailing_zeros() as i64, if rep.wide() { 64 } else { 32 });
        let mut up = x;
        if lo < 0 {
            // Negative numbers are rounded up: this adds `m - 1` to them.
            let sign = if n == 1 { x } else { e(Op::AK(Alu::Sar, bits - 1), &[x], rep) };
            let add = e(Op::AK(Alu::Shr, bits - n), &[sign], rep);
            up = e(Op::A(Alu::Add), &[x, add], rep);
        }
        e(Op::AK(Alu::Sar, n), &[up], rep)
    } else if let Some((k, s)) = factor(m as u64, most, 0..63, 63) {
        let z = if rep.wide() { x } else { e(Op::Conv(if lo < 0 { Conv::Sext } else { Conv::Zext }), &[x], Rep::I64) };
        let p = e(Op::AK(Alu::Mul, k as i64), &[z], Rep::I64);
        let mut q = e(Op::AK(Alu::Sar, s as i64), &[p], Rep::I64);
        if lo < 0 {
            let sign = e(Op::AK(Alu::Sar, 63), &[z], Rep::I64);
            q = e(Op::A(Alu::Sub), &[q, sign], Rep::I64);
        }
        if rep.wide() { q } else { e(Op::Conv(Conv::Low), &[q], rep) }
    } else if let (Some((k, s)), true) = (factor(m as u64, most, 64..127, 127), lo >= 0) {
        let k = e(Op::I(k as i64), &[], Rep::I64);
        let p = e(Op::A(Alu::High), &[x, k], Rep::I64);
        e(Op::AK(Alu::Shr, s as i64 - 64), &[p], Rep::I64)
    } else {
        return;
    };
    f.range.insert(q, (lo / m, hi / m));
    if k == Alu::Div {
        (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::Copy, smallvec![q]);
        return;
    }
    let t = f.push(b, Op::AK(Alu::Mul, m), &[q], rep, pos);
    (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::A(Alu::Sub), smallvec![x, t]);
    f.range.insert(v, all);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divides_like_division() {
        let mut seed = 1u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            seed >> 11
        };
        for round in 0..20_000u64 {
            let m = if round < 3000 { round + 3 } else { next() >> (round % 50) }.max(3);
            if m & (m - 1) == 0 {
                continue;
            }
            for most in [m, 255, i32::MAX as u64, 1 << 31, 1 << 53, next()] {
                let near = [0, 1, m - 1, m, m + 1, 2 * m - 1, most / m * m, (most / m * m).saturating_sub(1), most, most - 1, next() % most];
                for x in near.into_iter().filter(|&x| x <= most) {
                    if let Some((k, s)) = factor(m, most, 0..63, 63) {
                        assert_eq!(x.wrapping_mul(k) >> s, x / m, "{x} / {m}, up to {most}");
                        let down = (-(x as i64)).wrapping_mul(k as i64) >> s;
                        assert_eq!(down + (x > 0) as i64, -((x / m) as i64), "-{x} / {m}, up to {most}");
                    }
                    if let Some((k, s)) = factor(m, most, 64..127, 127) {
                        assert_eq!((x as u128 * k as u128 >> 64) as u64 >> (s - 64), x / m, "{x} / {m}, up to {most}");
                    } else {
                        assert!(most > 1 << 53 || m > 1 << 53, "nothing for {m}, up to {most}");
                    }
                }
            }
        }
    }
    #[test]
    fn inverses_turn_products_back() {
        for m in (1..200_000u32).step_by(2).chain([u32::MAX, 0x7FFF_FFFF, 0x5555_5555]) {
            assert_eq!(m.wrapping_mul(inverse(m)), 1);
        }
    }
}
