//! Frequent operations on strings in one piece, which compiled code calls at once when its types say enough. Most
//! strings are short and have one byte per character. What's less usual is left to the general versions.
//!
//! @ref LLP 0038#8-built-ins — built-ins that compiled code calls directly

use crate::text::{self, Out, Text};
use crate::vm::*;
use crate::{decimal, locale, num};
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use ibex4_abi as abi;

const ONES: u64 = u64::MAX / 255;
const HIGH: u64 = 0x80 * ONES;

/// Eight characters of a string from a position on. There are always enough zeros or other memory after a string.
#[inline(always)]
fn word(s: &[u8], i: usize) -> u64 {
    unsafe { (s.as_ptr().add(i) as *const u64).read_unaligned() }
}
/// The digits at the start of a word: how many there are, up to eight, and what number they make.
#[inline(always)]
fn number(w: u64) -> (u32, u32) {
    let d = w ^ 48 * ONES;
    let other = ((d & !HIGH) + (128 - 10) * ONES | d) & HIGH;
    let n = other.trailing_zeros() / 8;
    if n == 0 {
        return (0, 0);
    }
    // The last digit comes last, with zeros before the first. Then pairs, fours, and all eight are put together.
    let d = d << (64 - 8 * n);
    let d = d * 10 + (d >> 8);
    let (a, b) = (d & 0xFF_0000_00FF, d >> 16 & 0xFF_0000_00FF);
    (n, (a.wrapping_mul(100 + (1_000_000 << 32)).wrapping_add(b.wrapping_mul(1 + (10_000 << 32))) >> 32) as u32)
}
/// The text of a whole number. Programs often need that of the same small ones again.
pub fn whole(vm: Vm, n: i32) -> R {
    let i = n as usize & 1023;
    let (k, r) = vm.s().whole[i];
    if k == n && r != 0 {
        return r;
    }
    let r = num::to_text(vm, n as f64);
    // Making it may have emptied the list.
    vm.s().whole[i] = (n, r);
    r
}
/// The part of a string that `slice` gives.
pub fn part(vm: Vm, s: R, from: i32, to: i32) -> Text {
    let t = text::view(vm, s);
    let [from, to] = [from, to].map(|i| crate::array::place(i as i64, t.len() as u32) as usize);
    t.part(from, to.max(from))
}
/// The code points of a string in one piece, as an array of numbers.
pub fn points(vm: Vm, s: R) -> R {
    let t = text::view(vm, s);
    let (mut n, mut i) = (0, 0);
    while i < t.len() {
        i += t.point(i).1;
        n += 1;
    }
    let a = crate::array::new(vm, abi::shape::ARR_I32, n, n);
    let to = vm.w(a + abi::ARR_STORE);
    i = 0;
    for k in 0..n {
        let (c, m) = t.point(i);
        vm.set_w(to + 4 * k, c);
        i += m;
    }
    a
}
/// Replaces the first of the places where one text comes in another, or all of them.
pub fn put(vm: Vm, s: R, x: R, by: R, all: bool) -> Res<R> {
    let (t, x_, y) = (text::view(vm, s), text::view(vm, x), text::view(vm, by));
    let (Text::One(b), Text::One(from), Text::One(to), true) = (t, x_, y, x_.len() > 0 && y.find(Text::One(b"$"), 0).is_none()) else {
        return crate::regex::replace(vm, s, abi::reference(x), abi::reference(by), all).map(|v| v as R);
    };
    let Some(first) = t.find(x_, 0) else { return Ok(s) };
    let mut places = core::mem::take(&mut vm.s().regexes.cuts);
    places.clear();
    places.push(first as u32);
    while let Some(i) = if all { t.find(x_, *places.last().unwrap() as usize + from.len()) } else { None } {
        places.push(i as u32);
    }
    let n = b.len() + places.len() * to.len() - places.len() * from.len();
    let r = if n > abi::MAX_LEN as usize {
        vm.range_error("Invalid string length")
    } else {
        let mut small = [0u8; 1];
        let r = if n < 2 { 0 } else { text::blank(vm, n, false) };
        let mut at = if n < 2 { small.as_mut_ptr() } else { vm.at(r + abi::STR_DATA) };
        let mut copy = |s: &[u8]| unsafe {
            core::ptr::copy_nonoverlapping(s.as_ptr(), at, s.len());
            at = at.add(s.len());
        };
        let mut i = 0;
        for &p in &places {
            copy(&b[i..p as usize]);
            copy(to);
            i = p as usize + from.len();
        }
        copy(&b[i..]);
        Ok(if n < 2 { text::new1(vm, &small[..n]) } else { r })
    };
    vm.s().regexes.cuts = places;
    r
}
/// The text of a number in another base than ten.
pub fn based(vm: Vm, x: f64, base: u32) -> R {
    let n = x as i64;
    let mut u = n.unsigned_abs();
    if n as f64 != x || u >= 1 << 53 || base == 10 {
        return num::in_base(vm, x, base);
    }
    let (mut b, mut i) = ([0; 56], 56);
    let mut put = |d: u32| {
        i -= 1;
        b[i] = if d < 10 { 48 + d as u8 } else { 87 + d as u8 };
    };
    if base.is_power_of_two() {
        let k = base.trailing_zeros();
        while {
            put(u as u32 & (base - 1));
            u >>= k;
            u > 0
        } {}
    } else {
        while u > u32::MAX as u64 {
            put((u % base as u64) as u32);
            u /= base as u64;
        }
        let mut u = u as u32;
        while {
            put(u % base);
            u /= base;
            u > 0
        } {}
    }
    if n < 0 {
        i -= 1;
        b[i] = b'-';
    }
    text::new1(vm, &b[i..])
}
/// The number that a text begins with. `base` is what `parseInt` was given, or 0.
pub fn parse_int(t: Text, base: i32) -> f64 {
    if let (Text::One(s), false) = (t, t.len() == 0) {
        if base == 0 || base == 10 {
            // Not all of the digits if there are more than seven, and none of `0x`.
            let neg = (s[0] == b'-') as usize;
            let (n, x) = number(word(s, neg));
            if (1..8).contains(&n) && !(base == 0 && x == 0 && s.len() > neg + n as usize && s[neg + n as usize] | 32 == b'x') {
                return if neg != 0 { -(x as f64) } else { x as f64 };
            }
        } else if (2..=36).contains(&base) && (base != 16 || s.len() < 2 || s[1] | 32 != b'x') {
            // Up to ten digits are exact in any base.
            let (mut x, mut n) = (0u64, 0);
            while n < s.len() && let Some(d) = (s[n] as char).to_digit(base as u32) {
                x = x * base as u64 + d as u64;
                n += 1;
                if n > 10 {
                    break;
                }
            }
            if (1..=10).contains(&n) {
                return x as f64;
            }
        }
    }
    let (mut t, mut base) = (num::trim(t, true, false), base);
    let neg = t.len() > 0 && t.at(0) == 45;
    if t.len() > 0 && matches!(t.at(0), 43 | 45) {
        t = t.part(1, t.len());
    }
    if (base == 0 || base == 16) && t.len() > 1 && t.at(0) == 48 && t.at(1) | 32 == 120 {
        t = t.part(2, t.len());
        base = 16;
    }
    let base = if base == 0 { 10 } else { base };
    if !(2..=36).contains(&base) {
        return f64::NAN;
    }
    let x = num::radix(t, base as u32).0;
    if neg { -x } else { x }
}
/// The number that a text is if it has only digits and at most one point: a quotient of two exact numbers is rounded once.
#[inline]
fn digits(t: Text) -> Option<f64> {
    let Text::One(s) = t else { return None };
    let neg = s.first() == Some(&b'-');
    let s = &s[neg as usize..];
    let (n, x) = number(word(s, 0));
    if n as usize == s.len() && n > 0 {
        return Some(if neg { -(x as f64) } else { x as f64 });
    }
    let (mut n, mut i, mut point) = (0u64, 0, usize::MAX);
    while i < s.len() && i < 16 {
        match s[i] {
            c @ 48..=57 => n = 10 * n + (c - 48) as u64,
            b'.' if point == usize::MAX => point = i,
            _ => return None,
        }
        i += 1;
    }
    let whole = point == usize::MAX;
    if i < s.len() || i > 15 || i < 2 - whole as usize {
        return None;
    }
    let x = if whole { n as f64 } else { n as f64 / decimal::SMALL[i - 1 - point] };
    Some(if neg { -x } else { x })
}
/// The number that a whole text stands for.
pub fn number_of(t: Text) -> f64 {
    digits(t).unwrap_or_else(|| num::parse(t))
}
/// The number that a text begins with.
pub fn parse_float(t: Text) -> f64 {
    digits(t).unwrap_or_else(|| num::prefix(num::trim(t, true, false)).map_or(f64::NAN, |x| x.0))
}

/// The text in capital or small letters. If nothing changes, it's the same string.
pub fn cased(vm: Vm, s: R, up: bool) -> R {
    let Text::One(b) = text::view(vm, s) else { return general(vm, s, up) };
    // A bit for every letter that changes, in bytes that are all ASCII. Behind the text are zeros up to a full word.
    let first = if up { b'a' } else { b'A' } as u64;
    let change = |w: u64| (w + (0x80 - first) * ONES ^ w + (0x7F - first - 25) * ONES) & HIGH;
    let from = text::first(vm, s);
    let word = |i: usize| vm.eight(from + i as u32);
    let mut i = 0;
    loop {
        if i >= b.len() {
            return s;
        }
        let w = word(i);
        if w & HIGH != 0 {
            return general(vm, s, up);
        }
        if change(w) != 0 {
            break;
        }
        i += 8;
    }
    if b.len() == 1 {
        return text::one(vm, (b[0] ^ 32) as u16);
    }
    let r = text::blank(vm, b.len(), false);
    let mut any = 0;
    for i in (0..b.len()).step_by(8) {
        let w = word(i);
        any |= w;
        vm.set_d(r + abi::STR_DATA + i as u32, w ^ change(w & !HIGH) >> 2);
    }
    if any & HIGH != 0 { general(vm, s, up) } else { r }
}
#[cold]
fn general(vm: Vm, s: R, up: bool) -> R {
    const SIGMA: char = '\u{3A3}';
    let t = text::view(vm, s);
    let mut o = Out::new(vm);
    // How a sigma looks depends on whether a word ends there, which the library knows.
    let mut all = Vec::new();
    let sigma = !up && t.iter().any(|c| c == SIGMA as u16);
    if sigma {
        t.utf8(&mut all);
    }
    let all = String::from_utf8(all).unwrap_or_default().to_lowercase();
    let mut small = all.chars();
    let mut i = 0;
    while i < t.len() {
        let (c, n) = t.point(i);
        i += n;
        match char::from_u32(c) {
            Some(c) if up => c.to_uppercase().for_each(|c| o.point(c as u32)),
            Some(SIGMA) => o.point(small.next().map_or(0x3C3, |c| c as u32)),
            Some(c) => c.to_lowercase().for_each(|c| {
                o.point(c as u32);
                small.next();
            }),
            None => {
                o.point(c);
                small.next();
            }
        }
    }
    o.done(vm)
}
/// The last place, up to `top`, where a text contains another.
pub fn last(t: Text, x: Text, top: usize) -> i32 {
    if x.len() > t.len() {
        return -1;
    }
    let mut i = top.min(t.len() - x.len()) as isize;
    if let (Text::One(t), Text::One(&[c])) = (t, x) {
        // Eight at a time from the end, with a bit for each that is the one looked for.
        let all = c as u64 * ONES;
        while i >= 7 {
            let w = unsafe { (t.as_ptr().offset(i - 7) as *const u64).read_unaligned() } ^ all;
            let same = !((w & !HIGH) + !HIGH | w | !HIGH);
            if same != 0 {
                return i as i32 - (same.leading_zeros() / 8) as i32;
            }
            i -= 8;
        }
        while i >= 0 && t[i as usize] != c {
            i -= 1;
        }
        return i as i32;
    }
    while i >= 0 && !t.part(i as usize, i as usize + x.len()).same(x) {
        i -= 1;
    }
    i as i32
}
/// The order of two texts for people: usually the first letters that differ decide.
#[inline]
pub fn order(a: Text, b: Text) -> i32 {
    if let (Text::One(x), Text::One(y)) = (a, b) {
        let (mut i, n) = (0, x.len().min(y.len()));
        loop {
            let (v, w) = (word(x, i), word(y, i));
            let at = (v ^ w).trailing_zeros() & !7;
            if at == 64 && i + 8 < n {
                i += 8;
                continue;
            }
            if at == 64 {
                break;
            }
            // The end of a text looks like a character that comes before all others.
            let (c, d) = ((v >> at) as u8, (w >> at) as u8);
            let (p, q) = (locale::weight(c), locale::weight(d));
            i += at as usize / 8;
            if p != q && (p != 0 || i == x.len()) && (q != 0 || i == y.len()) {
                return if p < q { -1 } else { 1 };
            }
            break;
        }
        if x == y {
            return 0;
        }
    }
    match locale::compare(a, b) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}
/// Without the blanks around it. If there are none, it's the same string.
pub fn trimmed(vm: Vm, s: R, start: bool, end: bool) -> R {
    let t = text::view(vm, s);
    if let Text::One(b) = t {
        // Everything above the space and below 0xA0 is no blank.
        let solid = |c: u8| (33..0xA0).contains(&c);
        let (mut i, mut j) = (0, b.len());
        while start && i < j && matches!(b[i], 9..=13 | 32) {
            i += 1;
        }
        while end && i < j && matches!(b[j - 1], 9..=13 | 32) {
            j -= 1;
        }
        if i == j || (!start || solid(b[i])) && (!end || solid(b[j - 1])) {
            return if j - i == b.len() { s } else { text::cut(vm, s, b, i, j) };
        }
    }
    let (from, to) = (t.len() - num::trim(t, true, false).len(), num::trim(t, false, true).len());
    let (from, to) = (if start { from } else { 0 }, if end { to } else { t.len() });
    if to - from.min(to) == t.len() { s } else { text::part(vm, s, from.min(to), to) }
}
