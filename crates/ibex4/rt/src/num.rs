//! Numbers to text and back.

use crate::decimal::{self, Tens};
use crate::text::{self, Text};
use crate::vm::*;
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicPtr, Ordering};

static TENS: AtomicPtr<Tens> = AtomicPtr::new(core::ptr::null_mut());
/// Powers of ten, worked out when the first number needs them.
#[inline(always)]
pub fn tens() -> &'static Tens {
    let t = TENS.load(Ordering::Acquire);
    if t.is_null() { first_tens() } else { unsafe { &*t } }
}
#[cold]
#[inline(never)]
fn first_tens() -> &'static Tens {
    let t = Box::into_raw(Box::new(Tens::new()));
    TENS.store(t, Ordering::Release);
    unsafe { &*t }
}
/// How many bytes there must be for `put`.
pub const ROOM: usize = 40;
/// Writes a number as JavaScript does, and gives how long that is.
#[inline(always)]
pub unsafe fn put(x: f64, to: *mut u8) -> usize {
    unsafe {
        let n = x as i64;
        if x == n as f64 && n.unsigned_abs() < 1_000_000_000_000_000 {
            return int(n, to);
        }
        real(x, to)
    }
}
/// How many characters `int` writes.
#[inline(always)]
pub fn width(n: i32) -> usize {
    (n < 0) as usize + decimal::count(n.unsigned_abs() as u64)
}
#[inline(always)]
pub unsafe fn int(n: i64, to: *mut u8) -> usize {
    unsafe {
        *to = b'-';
        let neg = (n < 0) as usize;
        neg + decimal::put(n.unsigned_abs(), to.add(neg))
    }
}
#[inline(never)]
unsafe fn real(x: f64, to: *mut u8) -> usize {
    unsafe {
        *to = b'-';
        let neg = (x < 0.0) as usize;
        let word: &[u8] = if x.is_nan() {
            b"NaN"
        } else if x.is_infinite() {
            b"Infinity"
        } else {
            return neg + decimal::write(tens(), x.abs(), to.add(neg));
        };
        core::ptr::copy_nonoverlapping(word.as_ptr(), to.add(neg), word.len());
        neg + word.len()
    }
}
/// The text of one number.
pub struct Buf {
    b: [u8; ROOM],
    n: usize,
}
impl Buf {
    pub fn of(x: f64) -> Buf {
        let mut b = Buf { b: [0; ROOM], n: 0 };
        b.n = unsafe { put(x, b.b.as_mut_ptr()) };
        b
    }
    pub fn get(&self) -> &[u8] {
        &self.b[..self.n]
    }
}
pub fn to_text(vm: Vm, x: f64) -> R {
    let n = x as i32;
    if (0..256).contains(&n) && n as f64 == x {
        let s = vm.s();
        if s.small[n as usize] == 0 {
            let r = text::new1(vm, Buf::of(x).get());
            s.small[n as usize] = r;
            s.gc.fresh.push(r);
        }
        return s.small[n as usize];
    }
    text::new1(vm, Buf::of(x).get())
}

pub fn is_space(c: u16) -> bool {
    matches!(c, 9..=13 | 32 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF)
}
pub fn trim(t: Text, start: bool, end: bool) -> Text {
    let (mut a, mut b) = (0, t.len());
    while start && a < b && is_space(t.at(a)) {
        a += 1;
    }
    while end && a < b && is_space(t.at(b - 1)) {
        b -= 1;
    }
    t.part(a, b)
}
/// The longest prefix that is a decimal number: its value and its length.
pub fn prefix(t: Text) -> Option<(f64, usize)> {
    let c = |i: usize| if i < t.len() { t.at(i) } else { 0 };
    let sign = (c(0) == 43 || c(0) == 45) as usize;
    let t = t.part(sign, t.len());
    let (x, n) = if t.len() >= 8 && t.part(0, 8).same(Text::One(b"Infinity")) {
        (f64::INFINITY, 8)
    } else {
        match t {
            Text::One(s) => decimal::read(tens(), s)?,
            Text::Two(_) => decimal::read(tens(), &t.iter().map_while(|c| u8::try_from(c).ok()).collect::<Vec<u8>>())?,
        }
    };
    Some((if c(0) == 45 { -x } else { x }, n + sign))
}
/// `Number(text)`.
pub fn parse(t: Text) -> f64 {
    let t = trim(t, true, true);
    if t.len() == 0 {
        return 0.0;
    }
    if t.len() > 2 && t.at(0) == 48 {
        let base = match t.at(1) | 32 {
            120 => 16,
            111 => 8,
            98 => 2,
            _ => 0,
        };
        if base != 0 {
            let r = radix(t.part(2, t.len()), base);
            return if r.1 == t.len() - 2 { r.0 } else { f64::NAN };
        }
    }
    match prefix(t) {
        Some((x, n)) if n == t.len() => x,
        _ => f64::NAN,
    }
}
/// The square root of the sum of all squares. For more than two numbers it adds them up as the engines do, scaled by the
/// largest one and with what each addition loses taken into account, so that the last digits agree.
pub fn hypot(all: &[f64]) -> f64 {
    match *all {
        [x] => return x.abs(),
        [x, y] => return unsafe { crate::sys::hypot(x, y) },
        _ => {}
    }
    if all.iter().any(|x| x.is_infinite()) {
        return f64::INFINITY;
    }
    if all.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    let most = all.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
    if most == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0, 0.0);
    for x in all {
        let y = x.abs() / most;
        let y = y * y - lost;
        let next = sum + y;
        lost = (next - sum) - y;
        sum = next;
    }
    crate::builtin::round_to(sum, 2) * most
}
/// Digits in some base: their value, and how many there are.
pub fn radix(t: Text, base: u32) -> (f64, usize) {
    let digits = t.iter().map_while(|c| char::from_u32(c as u32).and_then(|c| c.to_digit(base)));
    let n = digits.clone().count();
    if n == 0 {
        return (f64::NAN, 0);
    }
    if base == 10 {
        return (prefix(t.part(0, n)).map_or(f64::NAN, |x| x.0), n);
    }
    if base.is_power_of_two() {
        // The first 64 bits, of which the lowest also tells whether a later one is set, and how many bits follow.
        let k = base.trailing_zeros();
        let (mut w, mut more) = (0u64, 0u64);
        for d in digits {
            if more == 0 && w >> (64 - k) == 0 {
                w = w << k | d as u64;
            } else {
                w |= (d != 0) as u64;
                more += k as u64;
            }
        }
        return (w as f64 * f64::from_bits((1023 + more.min(1024)) << 52), n);
    }
    // Several digits at a time, as many as V8 takes, since each step rounds.
    let (mut x, mut part, mut times) = (0.0, 0u32, 1u32);
    let step = |x: f64, times: u32, part: u32| crate::builtin::less(part as f64, x, -(times as f64));
    for d in digits.skip_while(|&d| d == 0) {
        if times * base > u32::MAX / 36 {
            x = step(x, times, part);
            (part, times) = (0, 1);
        }
        (part, times) = (part * base + d, times * base);
    }
    (step(x, times, part), n)
}
/// The exact digits of a positive number, rounded to a certain number of them, and how many come before the point.
/// JavaScript rounds a half up here.
fn round(x: f64, keep: impl Fn(i32) -> i32) -> (Vec<u8>, i32) {
    let (mut d, mut n) = decimal::expand(x);
    let k = keep(n);
    if k < 0 {
        return (Vec::new(), n);
    }
    let k = k as usize;
    let up = d.get(k).is_some_and(|&c| c >= b'5');
    d.resize(k, b'0');
    if up {
        while d.last() == Some(&b'9') {
            d.pop();
        }
        match d.last_mut() {
            Some(c) => *c += 1,
            None => {
                d.push(b'1');
                n += 1;
            }
        }
        d.resize(k.max(1), b'0');
    }
    (d, n)
}
/// `toFixed`.
pub fn fixed(vm: Vm, x: f64, places: usize) -> R {
    if x.abs() >= 1e21 || x.is_nan() {
        return to_text(vm, x);
    }
    let mut b = [b'0'; 64];
    if let Some(r) = fixed_exactly(x, places, &mut b) {
        return text::new1(vm, &b[r]);
    }
    let (d, n) = round(x.abs(), |n| n + places as i32);
    text::new1(vm, &plain(x < 0.0, &d, n, places))
}
/// The same if the number without its point takes no more than 64 bits. Gives what part of the buffer it fills.
fn fixed_exactly(x: f64, places: usize, b: &mut [u8; 64]) -> Option<core::ops::Range<usize>> {
    let (m, q) = decimal::parts(x.abs());
    if places > 22 || q > 0 {
        return None;
    }
    // At most 126 bits, of which the last are after the point. Halves are rounded up.
    let w = m as u128 * 10u128.pow(places as u32);
    let n = match -q as u32 {
        0 => w,
        k if k < 128 => (w >> k) + (w >> (k - 1) & 1),
        _ => 0,
    };
    let n = u64::try_from(n).ok()?;
    // There are zeros in front for numbers below 1.
    let from = places + 2;
    let end = from + unsafe { decimal::put(n, b.as_mut_ptr().add(from)) };
    let start = from.min(end - places - 1);
    let dot = end - places;
    if places == 0 {
        let start = start - (x < 0.0) as usize;
        if x < 0.0 {
            b[start] = b'-';
        }
        return Some(start..end);
    }
    b.copy_within(start..dot, start - 1);
    b[dot - 1] = b'.';
    let start = start - 1 - (x < 0.0) as usize;
    if x < 0.0 {
        b[start] = b'-';
    }
    Some(start..end)
}
/// Digits written out with a certain number of decimals.
fn plain(neg: bool, d: &[u8], n: i32, places: usize) -> Vec<u8> {
    let digit = |i: i32| if i < 0 { b'0' } else { d.get(i as usize).copied().unwrap_or(b'0') };
    let mut o = Vec::new();
    if neg {
        o.push(b'-');
    }
    o.extend((n.min(1) - 1..n.max(0)).filter(|&i| i >= 0 || n < 1 && i == n.min(1) - 1).map(digit));
    if places > 0 {
        o.push(b'.');
        o.extend((n..n + places as i32).map(digit));
    }
    o
}
/// `toPrecision`, or with `raised` always with an exponent, as `toExponential` does. Without a number of digits, as
/// many as it takes.
pub fn precise(vm: Vm, x: f64, digits: Option<usize>, raised: bool) -> R {
    if !x.is_finite() {
        return to_text(vm, x);
    }
    let (d, n) = match digits {
        _ if x == 0.0 => (alloc::vec![b'0'; digits.unwrap_or(1)], 1),
        Some(k) => round(x.abs(), |_| k as i32),
        None => {
            let ((w, e), mut b) = (decimal::shortest(tens(), x.abs()), [0; 24]);
            let k = unsafe { decimal::put(w, b.as_mut_ptr()) };
            let last = b[..k].iter().rposition(|&c| c != b'0').unwrap();
            (b[..=last].to_vec(), k as i32 + e)
        }
    };
    // Rounding up can have added a digit.
    let d = &d[..digits.unwrap_or(d.len())];
    let k = d.len() as i32;
    if !raised && (-5..=k).contains(&n) {
        return text::new1(vm, &plain(x < 0.0, d, n, (k - n) as usize));
    }
    let mut o = Vec::new();
    if x < 0.0 {
        o.push(b'-');
    }
    o.push(d[0]);
    if k > 1 {
        o.push(b'.');
        o.extend(&d[1..]);
    }
    o.extend(if n < 1 { b"e-" } else { b"e+" });
    o.extend(Buf::of((n - 1).abs() as f64).get());
    text::new1(vm, &o)
}
/// `toString(base)`.
pub fn in_base(vm: Vm, x: f64, base: u32) -> R {
    if base == 10 || !x.is_finite() {
        return to_text(vm, x);
    }
    let digit = |d: u32| char::from_digit(d, base).unwrap() as u8;
    let mut whole = trunc(x.abs());
    let mut part = x.abs() - whole;
    // Enough digits after the point to tell this number from its neighbours.
    let mut delta = (0.5 * (f64::from_bits(x.abs().to_bits() + 1) - x.abs())).max(f64::from_bits(1));
    let mut after: Vec<u32> = Vec::new();
    while part >= delta {
        (part, delta) = (part * base as f64, delta * base as f64);
        let d = part as u32;
        part -= d as f64;
        after.push(d);
        if (part > 0.5 || part == 0.5 && d & 1 != 0) && part + delta > 1.0 {
            // Round up, carrying as far as needed.
            while after.last() == Some(&(base - 1)) {
                after.pop();
            }
            match after.last_mut() {
                Some(d) => *d += 1,
                None => whole += 1.0,
            }
            break;
        }
    }
    // The whole part in pieces of 32 bits, the lowest first, which are divided by the base until nothing is left.
    let mut big: Vec<u32> = Vec::new();
    while whole >= 1.0 {
        let high = trunc(whole / (1u64 << 32) as f64);
        big.push((whole - high * (1u64 << 32) as f64) as u32);
        whole = high;
    }
    let mut s = Vec::new();
    while !big.is_empty() || s.is_empty() {
        let d = big.iter_mut().rev().fold(0, |rest, w| {
            let n = rest << 32 | *w as u64;
            *w = (n / base as u64) as u32;
            n % base as u64
        });
        s.push(digit(d as u32));
        while big.last() == Some(&0) {
            big.pop();
        }
    }
    if x < 0.0 {
        s.push(b'-');
    }
    s.reverse();
    if !after.is_empty() {
        s.push(b'.');
        s.extend(after.iter().map(|&d| digit(d)));
    }
    text::new1(vm, &s)
}
pub fn trunc(x: f64) -> f64 {
    let r: f64;
    unsafe { core::arch::asm!("frintz {0:d}, {1:d}", out(vreg) r, in(vreg) x, options(pure, nomem, nostack)) };
    r
}
/// `ToInt32`.
pub fn int32(x: f64) -> i32 {
    let r: i32;
    unsafe { core::arch::asm!("fjcvtzs {0:w}, {1:d}", out(reg) r, in(vreg) x, options(pure, nomem, nostack)) };
    r
}
/// `ToIntegerOrInfinity`, limited to what fits.
pub fn integer(x: f64) -> i64 {
    if x.is_nan() { 0 } else { x as i64 }
}
