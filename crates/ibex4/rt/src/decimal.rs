//! Doubles to decimal digits and back. Both directions multiply by a power of ten that is known to 128 bits, which
//! settles every case but the longest inputs. Those are compared exactly.
//!
//! The digits come from Raffaello Giulietti's Schubfach, and reading from Daniel Lemire's method.

use alloc::vec::Vec;

const LOW: i32 = -342;
const HIGH: i32 = 324;

/// The first 128 bits of the powers of ten, rounded down.
pub struct Tens(Vec<u128>);
impl Tens {
    /// Works them out from each other with 256 bits, which is quicker than it is to load a table from disk.
    pub fn new() -> Tens {
        let mut t = Vec::with_capacity((HIGH - LOW + 1) as usize);
        let top = |x: &[u64; 4]| (x[3] as u128) << 64 | x[2] as u128;
        let one = [0, 0, 0, 1 << 63];
        let mut x = one;
        for _ in LOW..0 {
            // A fifth, scaled so that the first bit is set again.
            let k = if x[3] >= 0xA << 60 { 2 } else { 3 };
            let mut rest = x[3] >> (64 - k);
            for i in (0..4).rev() {
                let w = x[i] << k | if i > 0 { x[i - 1] >> (64 - k) } else { 0 };
                let r = w % 5 + rest;
                x[i] = rest * 0x3333_3333_3333_3333 + w / 5 + r / 5;
                rest = r % 5;
            }
            t.push(top(&x));
        }
        t.reverse();
        x = one;
        t.push(top(&x));
        for _ in 0..HIGH {
            let mut over = 0;
            for w in &mut x {
                let p = *w as u128 * 5 + over as u128;
                (*w, over) = (p as u64, (p >> 64) as u64);
            }
            let k = if over >= 4 { 3 } else { 2 };
            for i in 0..4 {
                x[i] = x[i] >> k | if i < 3 { x[i + 1] } else { over } << (64 - k);
            }
            t.push(top(&x));
        }
        Tens(t)
    }
    fn floor(&self, k: i32) -> u128 {
        self.0[(k - LOW) as usize]
    }
    fn ceil(&self, k: i32) -> u128 {
        self.floor(k) + !(0..56).contains(&k) as u128
    }
}

/// The fewest digits that read back as `x`, which must be positive and finite, and the power of ten they count. Of
/// several choices it gives the closest, and of two that are equally close the even one. Zeros at the end can be
/// among the digits.
#[inline]
pub fn shortest(t: &Tens, x: f64) -> (u64, i32) {
    let bits = x.to_bits();
    let (frac, exp) = (bits & ((1 << 52) - 1), (bits >> 52) as i32);
    if frac != 0 && exp != 0 {
        // With `x` in units of a power of ten that is less than the distance to its neighbours, but not ten times
        // less, the answer is a multiple of ten if one is close enough, and otherwise the closest whole number.
        let (c, q) = (1 << 52 | frac, exp - 1075);
        let k = (q * 1_262_611) >> 22;
        let h = q + ((-k * 1_741_647) >> 19) + 1;
        let g = t.floor(-k);
        let (high, low) = (((g >> 64) as u64) as u128 * (c << h) as u128, ((g as u64) as u128 * (c << h) as u128) >> 64);
        let v = high + low;
        let (whole, part) = ((v >> 64) as u64, v as u64);
        // How far it is from the multiple of ten below, and half the distance to a neighbour: four bits before the
        // point, and 60 after it.
        let digit = whole % 10;
        let (over, half) = (digit << 60 | part >> 4, (g >> 64) as u64 >> (5 - h));
        const TEN: u64 = 10 << 60;
        const MIDDLE: u64 = 1 << 63;
        // All of this is a little less than exact, which matters only when two of them are nearly the same.
        if over.abs_diff(half) > 8 && (over + half).abs_diff(TEN) > 8 && part.abs_diff(MIDDLE) > 8 {
            let up = over + half > TEN;
            let near = whole - digit + if up { 10 } else { 0 };
            return (if over < half || up { near } else { whole + (part > MIDDLE) as u64 }, k);
        }
    }
    exactly(t, frac, exp)
}
/// The same without shortcuts.
#[cold]
#[inline(never)]
fn exactly(t: &Tens, frac: u64, exp: i32) -> (u64, i32) {
    let (c, q) = if exp != 0 { (1 << 52 | frac, exp - 1075) } else { (frac, -1074) };
    if (-52..=0).contains(&q) && c.trailing_zeros() as i32 >= -q {
        return (c >> -q, 0);
    }
    let odd = c & 1;
    // The number below a power of two is only half as far away.
    let near = (frac == 0 && exp > 1) as u64;
    let k = (q * 1_262_611 - if near != 0 { 524_031 } else { 0 }) >> 22;
    let h = q + ((-k * 1_741_647) >> 19) + 1;
    let g = t.ceil(-k);
    // A product's upper bits, with the last one set if anything below was.
    let odd_part = |c: u64| {
        let (low, high) = ((g as u64 as u128 * c as u128) >> 64, (g >> 64) * c as u128);
        let y = high + low;
        (y >> 64) as u64 | (y as u64 > 1) as u64
    };
    let lower = odd_part((4 * c - 2 + near) << h) + odd;
    let v = odd_part((4 * c) << h);
    let upper = odd_part((4 * c + 2) << h) - odd;
    let s = v / 4;
    if s >= 10 {
        let p = s / 10;
        let (down, up) = (lower <= 40 * p, 40 * p + 40 <= upper);
        if down != up {
            return (p + up as u64, k + 1);
        }
    }
    let (down, up) = (lower <= 4 * s, 4 * s + 4 <= upper);
    if down != up {
        return (s + up as u64, k);
    }
    let mid = 4 * s + 2;
    (s + (v > mid || v == mid && s & 1 != 0) as u64, k)
}

/// Eight digits, the first in the lowest byte.
#[inline(always)]
fn eight(n: u32) -> u64 {
    let x = (n / 10_000) as u64 | ((n % 10_000) as u64) << 32;
    let high = ((x * 10_486) >> 20) & 0x7F_0000_007F;
    let x = high | (x - 100 * high) << 16;
    let high = ((x * 103) >> 10) & 0x000F_000F_000F_000F;
    high | (x - 10 * high) << 8
}
const ZEROS: u64 = 0x3030_3030_3030_3030;
const E8: u64 = 100_000_000;
const E16: u64 = E8 * E8;
/// The powers of ten that fit.
const WHOLE: [u64; 20] = {
    let mut t = [1; 20];
    let mut i = 1;
    while i < 20 {
        t[i] = t[i - 1] * 10;
        i += 1;
    }
    t
};
/// How many digits a number has.
#[inline(always)]
pub fn count(n: u64) -> usize {
    // Close to the number of bits times log 2, and one too few when that rounds down past a power of ten.
    let k = (64 - (n | 1).leading_zeros() as usize) * 1233 >> 12;
    k + (n >= WHOLE[k]) as usize + (n == 0) as usize
}
#[inline(always)]
unsafe fn word(to: *mut u8, at: usize, w: u64) {
    unsafe { (to.add(at) as *mut u64).write_unaligned(w) };
}
/// The numbers below a hundred as two characters.
static PAIRS: [[u8; 2]; 100] = {
    let mut t = [[0; 2]; 100];
    let mut i = 0;
    while i < 100 {
        t[i] = [b'0' + (i / 10) as u8, b'0' + (i % 10) as u8];
        i += 1;
    }
    t
};
/// Writes a number's digits, and gives how many there are. There must be room for 24.
#[inline(always)]
pub unsafe fn put(n: u64, to: *mut u8) -> usize {
    if n >= 10_000 {
        return unsafe { long(n, to) };
    }
    let n = n as u32;
    let k = 1 + (n > 9) as usize + (n > 99) as usize + (n > 999) as usize;
    let (high, low) = (n / 100, n % 100);
    unsafe {
        let w = (PAIRS.as_ptr().add(high as usize) as *const u16).read() as u32 | ((PAIRS.as_ptr().add(low as usize) as *const u16).read() as u32) << 16;
        (to as *mut u32).write_unaligned(w >> (32 - 8 * k));
    }
    k
}
#[inline(never)]
unsafe fn long(n: u64, to: *mut u8) -> usize {
    unsafe {
        if n < E8 {
            let k = count(n);
            word(to, 0, (eight(n as u32) | ZEROS) >> (64 - 8 * k));
            return k;
        }
        let k = if n < E16 { put(n / E8, to) } else { put(n / E16, to) + 8 };
        if n >= E16 {
            word(to, k - 8, eight((n / E8 % E8) as u32) | ZEROS);
        }
        word(to, k, eight((n % E8) as u32) | ZEROS);
        k + 8
    }
}
/// Writes a number below 10^16 with all of its 16 digits, and gives how many there are up to the last that isn't zero.
#[inline(always)]
unsafe fn sixteen(n: u64, to: *mut u8) -> usize {
    use core::arch::aarch64::*;
    let (a, b) = (n / E8, n % E8);
    unsafe {
        // Halves of eight digits, then of four, of two and of one. Each step divides by multiplying, and puts the
        // quotient in the upper half of its lane and the rest in the lower.
        let x = vcreate_s32(a | b << 32);
        let q = vshr_n_s32::<9>(vqdmulh_n_s32(x, 109_951_163));
        let x = vmovl_u16(vreinterpret_u16_s32(vmla_n_s32(x, q, (1 << 16) - 10_000)));
        let x = vreinterpretq_s32_u32(x);
        let q = vqdmulhq_n_s32(x, 21_475_328);
        let x = vreinterpretq_s16_s32(vmlaq_n_s32(x, q, (1 << 16) - 100));
        let q = vqdmulhq_n_s16(x, 3296);
        let x = vrev64q_u8(vreinterpretq_u8_s16(vmlaq_n_s16(x, q, (1 << 8) - 10)));
        vst1q_u8(to, vorrq_u8(x, vdupq_n_u8(b'0')));
        // Four bits for each digit.
        let some = vshrn_n_u16::<4>(vreinterpretq_u16_u8(vtstq_u8(x, x)));
        16 - vget_lane_u64::<0>(vreinterpret_u64_u8(some)).leading_zeros() as usize / 4
    }
}
/// Writes a positive finite number as JavaScript does, and gives how long that is. There must be room for 36.
#[inline]
pub unsafe fn write(t: &Tens, x: f64, to: *mut u8) -> usize {
    unsafe {
        // If a number with up to 15 digits reads back as `x`, there's no other. Most have a few decimals at most.
        let m = (x * 1e6 + 0.5) as u64;
        if m < WHOLE[15] && m as f64 / 1e6 == x {
            let at = put(m / 1_000_000, to);
            let w = eight((m % 1_000_000) as u32 * 100);
            *to.add(at) = b'.';
            word(to, at + 1, w | ZEROS);
            // A whole number has no point.
            return if w == 0 { at } else { at + 9 - w.leading_zeros() as usize / 8 };
        }
        let (d, e) = shortest(t, x);
        let k = count(d);
        // How many digits come before the point.
        let n = k as i32 + e;
        if e < 0 && n > 0 {
            let p = WHOLE[-e as usize];
            let at = put(d / p, to);
            let rest = d % p;
            if rest == 0 {
                return at;
            }
            *to.add(at) = b'.';
            return at + 1 + sixteen(rest * WHOLE[(16 + e) as usize], to.add(at + 1));
        }
        let d = d * WHOLE[17 - k];
        let (first, rest) = (b'0' + (d / E16) as u8, d % E16);
        if n > 21 || n < -5 {
            *to = first;
            *to.add(1) = b'.';
            let k = sixteen(rest, to.add(2));
            let k = if k == 0 { 1 } else { k + 2 };
            *to.add(k) = b'e';
            *to.add(k + 1) = if n > 0 { b'+' } else { b'-' };
            return k + 2 + put((n - 1).unsigned_abs() as u64, to.add(k + 2));
        }
        if n > 0 {
            word(to, 16, ZEROS);
            *to = first;
            sixteen(rest, to.add(1));
            return n as usize;
        }
        word(to, 0, ZEROS & !0xFF00 | (b'.' as u64) << 8);
        let at = (2 - n) as usize;
        *to.add(at) = first;
        at + 1 + sixteen(rest, to.add(at + 1))
    }
}

pub const SMALL: [f64; 23] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22];

/// Takes in digits from position `i` on, and gives the position after them.
#[inline]
fn digits(s: &[u8], mut i: usize, w: &mut u64) -> usize {
    while let Some(b) = s.get(i..i + 8) {
        let x = u64::from_le_bytes(b.try_into().unwrap());
        let d = x.wrapping_sub(ZEROS);
        if (x.wrapping_add(0x4646_4646_4646_4646) | d) & 0x8080_8080_8080_8080 != 0 {
            break;
        }
        // Pairs of digits, then pairs of those, and so on.
        let d = d * 10 + (d >> 8);
        let n = ((d & 0xFF_0000_00FF).wrapping_mul(0x000F_4240_0000_0064).wrapping_add((d >> 16 & 0xFF_0000_00FF).wrapping_mul(0x0000_2710_0000_0001))) >> 32;
        *w = w.wrapping_mul(100_000_000).wrapping_add(n as u32 as u64);
        i += 8;
    }
    while let Some(&c @ b'0'..=b'9') = s.get(i) {
        *w = w.wrapping_mul(10).wrapping_add((c - b'0') as u64);
        i += 1;
    }
    i
}
/// Reads the longest prefix that is a decimal number without a sign. Gives its value and its length.
pub fn read(t: &Tens, s: &[u8]) -> Option<(f64, usize)> {
    let mut w = 0;
    let ints = digits(s, 0, &mut w);
    go_on(t, s, ints, w)
}
/// The same after the digits before the point, of which there are `ints`, and which make `w`.
pub fn go_on(t: &Tens, s: &[u8], ints: usize, mut w: u64) -> Option<(f64, usize)> {
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let (mut end, mut e) = (ints, 0i64);
    if at(ints) == b'.' {
        let j = digits(s, ints + 1, &mut w);
        if j > ints + 1 || ints > 0 {
            (end, e) = (j, (ints + 1) as i64 - j as i64);
        }
    }
    let mut count = end - (end > ints) as usize;
    if count == 0 {
        return None;
    }
    let body = &s[..end];
    if at(end) | 32 == b'e' {
        let neg = at(end + 1) == b'-';
        let from = end + 1 + (neg || at(end + 1) == b'+') as usize;
        let mut j = from;
        let mut x = 0i64;
        while at(j).is_ascii_digit() {
            x = (x * 10 + (at(j) - b'0') as i64).min(1 << 40);
            j += 1;
        }
        if j > from {
            (e, end) = (e + if neg { -x } else { x }, j);
        }
    }
    if count > 19 {
        // Zeros at the start don't count.
        count -= body.iter().filter(|&&c| c != b'.').take_while(|&&c| c == b'0').count();
    }
    if count <= 19 {
        return Some((value(t, w, e), end));
    }
    // The first 19 digits, and whether what follows can matter.
    w = 0;
    body.iter().filter(|&&c| c != b'.').skip_while(|&&c| c == b'0').take(19).for_each(|&c| w = w * 10 + (c - b'0') as u64);
    let f = e + count as i64 - 19;
    let (low, high) = (value(t, w, f), value(t, w + 1, f));
    Some((if low == high { low } else { exact(body, e, low) }, end))
}
/// The double closest to `w` times ten to the power `e`.
fn value(t: &Tens, w: u64, e: i64) -> f64 {
    if w <= 1 << 53 && (-22..=22).contains(&e) {
        let (x, p) = (w as f64, SMALL[e.unsigned_abs() as usize]);
        return if e < 0 { x / p } else { x * p };
    }
    if w == 0 || e < LOW as i64 {
        return 0.0;
    }
    if e > 308 {
        return f64::INFINITY;
    }
    let e = e as i32;
    let lz = w.leading_zeros();
    let w = (w << lz) as u128;
    let g = t.floor(e) + (-27..0).contains(&e) as u128;
    let mut p = w * (g >> 64);
    if (p >> 64) & 0x1FF == 0x1FF {
        p = p.wrapping_add((w * (g as u64 as u128)) >> 64);
    }
    let (high, low) = ((p >> 64) as u64, p as u64);
    let up = (high >> 63) as i32;
    let mut m = high >> (up + 9);
    let mut power = ((217_706 * e) >> 16) + 63 + up - lz as i32 + 1023;
    if power <= 0 {
        if power <= -63 {
            return 0.0;
        }
        m >>= 1 - power;
        return f64::from_bits((m + (m & 1)) >> 1);
    }
    // Exactly between two doubles, the even one is right.
    if low <= 1 && (-4..=23).contains(&e) && m & 3 == 1 && m << (up + 9) == high {
        m &= !1;
    }
    m = (m + (m & 1)) >> 1;
    if m >= 2 << 52 {
        (m, power) = (1 << 52, power + 1);
    }
    if power >= 0x7FF { f64::INFINITY } else { f64::from_bits((power as u64) << 52 | m & ((1 << 52) - 1)) }
}
/// Settles which double is closest to a number with many digits, the last of which counts tens to the power `e`. It
/// isn't below `x`.
fn exact(body: &[u8], mut e: i64, mut x: f64) -> f64 {
    let mut d = Big::default();
    let mut n = 0;
    let mut list = body.iter().filter(|&&c| c != b'.').skip_while(|&&c| c == b'0').peekable();
    // No number halfway between two doubles has this many digits, so all that counts is whether there's more.
    while let (Some(&&c), true) = (list.peek(), n < 800) {
        d.scale(10, (c - b'0') as u32);
        list.next();
        n += 1;
    }
    let left = list.clone().count();
    if left > 0 {
        d.scale(10, list.any(|&c| c != b'0') as u32);
        e += left as i64 - 1;
    }
    loop {
        let (m, q) = parts(x);
        let (mut a, mut b) = (d.clone(), Big::from(2 * m + 1));
        if e < 0 { b.tens(-e as u32) } else { a.tens(e as u32) };
        if q > 0 { b.shift(q as u32 - 1) } else { a.shift((1 - q) as u32) };
        match a.cmp(&b) {
            core::cmp::Ordering::Less => return x,
            core::cmp::Ordering::Equal if m & 1 == 0 => return x,
            _ => x = f64::from_bits(x.to_bits() + 1),
        }
    }
}
/// A double as a whole number times a power of two.
pub fn parts(x: f64) -> (u64, i32) {
    let (frac, exp) = (x.to_bits() & ((1 << 52) - 1), (x.to_bits() >> 52 & 0x7FF) as i32);
    if exp == 0 { (frac, -1074) } else { (1 << 52 | frac, exp - 1075) }
}
/// Every digit of a finite number that isn't negative, and how many of them come before the point.
pub fn expand(x: f64) -> (Vec<u8>, i32) {
    let (mut m, mut q) = parts(x);
    let z = if m == 0 { 0 } else { m.trailing_zeros() as i32 };
    (m, q) = (m >> z, if m == 0 { 0 } else { q + z });
    let mut b = Big::from(m);
    if q > 0 {
        b.shift(q as u32);
    } else {
        (0..-q).for_each(|_| b.scale(5, 0));
    }
    let d = b.digits();
    let n = d.len() as i32 + q.min(0);
    (d, n)
}

/// A whole number of any size, lowest digits first, without zeros at the end.
#[derive(Clone, Default, PartialEq, Eq)]
struct Big(Vec<u32>);
impl Big {
    fn from(n: u64) -> Big {
        let mut b = Big::default();
        b.scale(1, (n >> 32) as u32);
        b.shift(32);
        b.scale(1, n as u32);
        b
    }
    fn scale(&mut self, by: u32, add: u32) {
        let mut over = add as u64;
        for w in &mut self.0 {
            over += *w as u64 * by as u64;
            *w = over as u32;
            over >>= 32;
        }
        if over > 0 {
            self.0.push(over as u32);
        }
    }
    fn tens(&mut self, n: u32) {
        (0..n / 9).for_each(|_| self.scale(1_000_000_000, 0));
        self.scale(10u32.pow(n % 9), 0);
    }
    fn shift(&mut self, n: u32) {
        self.scale(1 << (n % 32), 0);
        if !self.0.is_empty() {
            self.0.splice(0..0, core::iter::repeat_n(0, n as usize / 32));
        }
    }
    fn cmp(&self, o: &Big) -> core::cmp::Ordering {
        self.0.len().cmp(&o.0.len()).then_with(|| self.0.iter().rev().cmp(o.0.iter().rev()))
    }
    fn digits(mut self) -> Vec<u8> {
        let mut out = Vec::new();
        while !self.0.is_empty() {
            let mut rest = 0u64;
            for w in self.0.iter_mut().rev() {
                rest = rest << 32 | *w as u64;
                *w = (rest / 1_000_000_000) as u32;
                rest %= 1_000_000_000;
            }
            while self.0.last() == Some(&0) {
                self.0.pop();
            }
            for _ in 0..9 {
                out.push(b'0' + (rest % 10) as u8);
                rest /= 10;
            }
        }
        while out.last() == Some(&b'0') {
            out.pop();
        }
        out.reverse();
        out
    }
}
