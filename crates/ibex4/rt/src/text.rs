//! Strings: one byte per character when every character fits, two otherwise. Joining long strings makes a rope,
//! which is written out the first time something looks inside it.

use crate::gc::alloc;
use crate::vm::*;
use alloc::vec::Vec;
use core::cmp::Ordering;
use ibex4_abi::{self as abi, IS_ATOM, NO_HOME, STR_DATA, STR_FROM, STR_HASH, STR_HOME, STR_LEN, STR_LONG, STR_OF, STR_SHARED, shape, str_size};

/// A string's contents.
#[derive(Clone, Copy)]
pub enum Text {
    One(&'static [u8]),
    Two(&'static [u16]),
}
impl Text {
    pub fn len(self) -> usize {
        match self {
            Text::One(s) => s.len(),
            Text::Two(s) => s.len(),
        }
    }
    #[inline]
    pub fn at(self, i: usize) -> u16 {
        match self {
            Text::One(s) => s[i] as u16,
            Text::Two(s) => s[i],
        }
    }
    pub fn part(self, from: usize, to: usize) -> Text {
        match self {
            Text::One(s) => Text::One(&s[from..to]),
            Text::Two(s) => Text::Two(&s[from..to]),
        }
    }
    pub fn iter(self) -> impl DoubleEndedIterator<Item = u16> + Clone {
        (0..self.len()).map(move |i| self.at(i))
    }
    /// The code point at a position, and how many units it takes.
    pub fn point(self, i: usize) -> (u32, usize) {
        let a = self.at(i) as u32;
        if (0xD800..0xDC00).contains(&a) && i + 1 < self.len() {
            let b = self.at(i + 1) as u32;
            if (0xDC00..0xE000).contains(&b) {
                return (0x10000 + ((a - 0xD800) << 10) + (b - 0xDC00), 2);
            }
        }
        (a, 1)
    }
    pub fn utf8(self, out: &mut Vec<u8>) {
        if let Text::One(s) = self {
            if s.is_ascii() {
                return out.extend_from_slice(s);
            }
        }
        let mut i = 0;
        while i < self.len() {
            let (c, n) = self.point(i);
            i += n;
            let c = char::from_u32(c).unwrap_or('\u{FFFD}');
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    /// Where another text comes in this one, which is a string's or a part of one, from a position on.
    pub fn find(self, x: Text, from: usize) -> Option<usize> {
        let (n, m) = (self.len(), x.len());
        if m == 0 {
            return (from <= n).then_some(from);
        }
        if m > n {
            return None;
        }
        if let (Text::One(t), Text::One(x)) = (self, x) {
            return if m == 1 { find_byte(t, x[0], from) } else { find_bytes(t, x, from) };
        }
        let first = x.at(0);
        let Text::Two(t) = self else { return (from..=n - m).find(|&i| self.at(i) == first && self.part(i, i + m).same(x)) };
        let mut i = from;
        while let Some(k) = find_unit(&t[..=n - m], first, i) {
            if m == 1 || self.part(k, k + m).same(x) {
                return Some(k);
            }
            i = k + 1;
        }
        None
    }
    pub fn same(self, x: Text) -> bool {
        match (self, x) {
            (Text::One(a), Text::One(b)) => a == b,
            (Text::Two(a), Text::Two(b)) => a == b,
            _ => self.len() == x.len() && self.iter().eq(x.iter()),
        }
    }
}

/// Are these two bytes or more the same? Most texts are too short for a call to the system's function.
#[inline(always)]
unsafe fn equal(a: *const u8, b: *const u8, n: usize) -> bool {
    macro_rules! last {
        ($t:ty) => {{
            let k = size_of::<$t>();
            let same = |i: usize| unsafe { (a.add(i) as *const $t).read_unaligned() == (b.add(i) as *const $t).read_unaligned() };
            let mut i = 0;
            while i + k < n {
                if !same(i) {
                    return false;
                }
                i += k;
            }
            same(n - k)
        }};
    }
    if n >= 8 { last!(u64) } else if n >= 4 { last!(u32) } else { last!(u16) }
}
/// Four bits for each of the sixteen positions from one on, the lowest of which says whether a certain byte is there and
/// another a bit further on.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn look(t: *const u8, a: core::arch::aarch64::uint8x16_t, more: usize, b: core::arch::aarch64::uint8x16_t) -> u64 {
    use core::arch::aarch64::*;
    unsafe {
        let mut same = vceqq_u8(vld1q_u8(t), a);
        if more > 0 {
            same = vandq_u8(same, vceqq_u8(vld1q_u8(t.add(more)), b));
        }
        vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(same)))) & 0x1111_1111_1111_1111
    }
}
/// Where a text of two bytes or more first comes in another string from a position on: sixteen positions at a time,
/// where both its first and its last byte are right. Like the next function, it reads past the end of the string.
fn find_bytes(t: &[u8], x: &[u8], mut i: usize) -> Option<usize> {
    let (n, m) = (t.len(), x.len());
    #[cfg(target_arch = "aarch64")]
    unsafe {
        use core::arch::aarch64::*;
        let (a, b) = (vdupq_n_u8(x[0]), vdupq_n_u8(x[m - 1]));
        while i + m <= n {
            let mut bits = look(t.as_ptr().add(i), a, m - 1, b);
            while bits != 0 {
                let k = i + bits.trailing_zeros() as usize / 4;
                if k + m > n {
                    return None;
                }
                if equal(t.as_ptr().add(k), x.as_ptr(), m) {
                    return Some(k);
                }
                bits &= bits - 1;
            }
            i += 16;
        }
        return None;
    }
    #[allow(unreachable_code)]
    (i..(n + 1).saturating_sub(m)).find(|&i| t[i..i + m] == *x)
}
/// Where a byte first comes in a string from a position on, looking at sixteen together.
pub fn find_byte(t: &[u8], c: u8, mut i: usize) -> Option<usize> {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        let c = core::arch::aarch64::vdupq_n_u8(c);
        while i < t.len() {
            let bits = look(t.as_ptr().add(i), c, 0, c);
            if bits != 0 {
                let k = i + bits.trailing_zeros() as usize / 4;
                return (k < t.len()).then_some(k);
            }
            i += 16;
        }
        return None;
    }
    #[allow(unreachable_code)]
    (i..t.len()).find(|&i| t[i] == c)
}

/// The same for text with two bytes per character.
pub fn find_unit(t: &[u16], c: u16, mut i: usize) -> Option<usize> {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        use core::arch::aarch64::*;
        let c = vdupq_n_u16(c);
        while i < t.len() {
            let p = t.as_ptr().add(i);
            let [a, b] = [0, 8].map(|k| vmovn_u16(vceqq_u16(vld1q_u16(p.add(k)), c)));
            let bits = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(vcombine_u8(a, b)))));
            if bits != 0 {
                let k = i + bits.trailing_zeros() as usize / 4;
                return (k < t.len()).then_some(k);
            }
            i += 16;
        }
        return None;
    }
    #[allow(unreachable_code)]
    (i..t.len()).find(|&i| t[i] == c)
}
/// Does every character fit into one byte?
fn fits(s: &[u16]) -> bool {
    let (most, rest) = s.as_chunks::<16>();
    most.iter().all(|x| x.iter().fold(0, |a, b| a | b) < 256) && rest.iter().all(|&c| c < 256)
}

/// Collects text whose width isn't known yet.
#[derive(Default)]
pub struct Out {
    pub one: Vec<u8>,
    two: Vec<u16>,
    wide: bool,
}
impl Out {
    /// One that uses memory from before, if nothing else does at the moment.
    pub fn new(vm: Vm) -> Out {
        let (one, two) = core::mem::take(&mut vm.s().scratch);
        Out { one, two, wide: false }
    }
    pub fn push(&mut self, c: u16) {
        if !self.wide && c < 256 {
            return self.one.push(c as u8);
        }
        self.widen();
        self.two.push(c);
    }
    fn widen(&mut self) {
        if !self.wide {
            self.wide = true;
            self.two.reserve(self.one.len() + 16);
            self.two.extend(self.one.iter().map(|&b| b as u16));
            self.one.clear();
        }
    }
    pub fn ascii(&mut self, s: &[u8]) {
        if self.wide {
            self.two.extend(s.iter().map(|&b| b as u16));
        } else {
            self.one.extend_from_slice(s);
        }
    }
    pub fn text(&mut self, t: Text) {
        match t {
            Text::One(s) => self.ascii(s),
            Text::Two(s) => self.units(s),
        }
    }
    pub fn units(&mut self, s: &[u16]) {
        self.widen();
        self.two.extend_from_slice(s);
    }
    pub fn point(&mut self, c: u32) {
        if c < 0x10000 {
            return self.push(c as u16);
        }
        self.push(0xD800 + ((c - 0x10000) >> 10) as u16);
        self.push(0xDC00 + ((c - 0x10000) & 0x3FF) as u16);
    }
    pub fn len(&self) -> usize {
        if self.wide { self.two.len() } else { self.one.len() }
    }
    /// How many columns this takes on a screen.
    pub fn columns(&self) -> usize {
        if self.wide {
            let points = char::decode_utf16(self.two.iter().copied()).map(|c| c.map_or_else(|e| e.unpaired_surrogate() as u32, |c| c as u32));
            crate::locale::columns(points)
        } else {
            crate::locale::columns(self.one.iter().map(|&b| b as u32))
        }
    }
    pub fn join(&mut self, x: Out) {
        if x.wide {
            self.widen();
            self.two.extend_from_slice(&x.two);
        } else {
            self.ascii(&x.one);
        }
    }
    pub fn has(&self, c: u8) -> bool {
        self.one.contains(&c) || self.two.contains(&(c as u16))
    }
    pub fn done(mut self, vm: Vm) -> R {
        let r = if self.wide { new2(vm, &self.two) } else { new1(vm, &self.one) };
        if self.one.capacity().max(2 * self.two.capacity()) <= 1 << 16 {
            self.one.clear();
            self.two.clear();
            vm.s().scratch = (self.one, self.two);
        }
        r
    }
}
/// One string made of several pieces.
pub fn joined(vm: Vm, parts: &[Text]) -> R {
    let n = parts.iter().map(|t| t.len()).sum();
    if n < 2 || parts.iter().any(|t| matches!(t, Text::Two(_))) {
        let mut o = Out::new(vm);
        parts.iter().for_each(|&t| o.text(t));
        return o.done(vm);
    }
    let r = blank(vm, n, false);
    let mut to = vm.at(r + STR_DATA);
    for t in parts {
        if let Text::One(s) = t {
            unsafe {
                core::ptr::copy_nonoverlapping(s.as_ptr(), to, s.len());
                to = to.add(s.len());
            }
        }
    }
    r
}

/// A string object with room for `n` characters, which the caller fills in.
#[inline]
pub fn blank(vm: Vm, n: usize, wide: bool) -> R {
    if n > abi::MAX_LEN as usize {
        crate::sys::die("a string is too long");
    }
    // The rest exist already.
    debug_assert!(n > 1 || wide && n == 1);
    let size = str_size((n << wide as u32) as u32);
    let r = alloc(vm, size);
    head(vm, r, if wide { shape::STR2 } else { shape::STR1 }, n);
    // The padding after the last character.
    if size > STR_LONG {
        vm.set_d(r + size - 16, 0);
    }
    vm.set_d(r + size - 8, 0);
    r
}
/// Everything in a string but its characters, which come next.
#[inline(always)]
pub fn head(vm: Vm, r: R, shape: u32, n: usize) {
    vm.set_d(r, shape as u64);
    vm.set_d(r + STR_LEN, n as u64);
    vm.set_d(r + STR_HOME, ((r + STR_DATA) as u64) << 32);
}
/// Where the characters of a string in one piece are.
#[inline(always)]
pub fn first(vm: Vm, r: R) -> R {
    vm.w(r + STR_FROM)
}
/// Are they those of another string?
#[inline(always)]
pub fn shares(vm: Vm, r: R) -> bool {
    first(vm, r) != r + STR_DATA
}
/// Part of a string, which shares its characters. None if it's short, or little of all that it would keep. Only behind
/// the end of the string there's a zero.
fn shared(vm: Vm, r: R, from: usize, to: usize) -> Option<R> {
    let wide = (vm.shape(r) == shape::STR2) as u32;
    let (of, n) = (if shares(vm, r) { vm.w(r + STR_OF) } else { r }, to - from);
    if n << wide < STR_LONG as usize || n < len(vm, of) / 8 {
        return None;
    }
    let x = alloc(vm, STR_SHARED);
    head(vm, x, vm.shape(r), n);
    vm.set_w(x + STR_FROM, first(vm, r) + ((from as u32) << wide));
    vm.set_d(x + STR_OF, of as u64);
    Some(x)
}
/// Puts a text before another or after it, over and over, until there are `n` characters.
pub fn padded(vm: Vm, s: R, by: R, n: f64, before: bool) -> Res<R> {
    let (t, x) = (view(vm, s), view(vm, by));
    if !(n >= t.len() as f64 + 1.0) || x.len() == 0 {
        return Ok(s);
    }
    if n > abi::MAX_LEN as f64 {
        return vm.range_error("Invalid string length");
    }
    let n = n as usize;
    if n == 1 {
        return Ok(one(vm, x.at(0)));
    }
    let more = n - t.len();
    let (Text::One(t), Text::One(x)) = (t, x) else {
        let mut o = Out::new(vm);
        if !before {
            o.text(t);
        }
        (0..more).for_each(|i| o.push(x.at(i % x.len())));
        if before {
            o.text(t);
        }
        return Ok(o.done(vm));
    };
    let r = blank(vm, n, false);
    let to = vm.at(r + STR_DATA);
    let (first, second) = if before { (more, 0) } else { (0, t.len()) };
    unsafe {
        core::ptr::copy_nonoverlapping(t.as_ptr(), to.add(first), t.len());
        let to = to.add(second);
        if let [c] = *x {
            core::ptr::write_bytes(to, c, more);
            return Ok(r);
        }
        let mut done = x.len().min(more);
        core::ptr::copy_nonoverlapping(x.as_ptr(), to, done);
        // Each time there's twice as much to copy.
        while done < more {
            let k = done.min(more - done);
            core::ptr::copy_nonoverlapping(to, to.add(done), k);
            done += k;
        }
    }
    Ok(r)
}
/// `repeat`.
pub fn repeated(vm: Vm, s: R, n: f64) -> Res<R> {
    let n = crate::num::trunc(n);
    if n < 0.0 || n.is_infinite() {
        return crate::fail::fail(vm, crate::fail::RANGE, &[crate::fail::Say::Text("Invalid count value: "), crate::fail::Say::Value(n.to_bits())]);
    }
    if n == 1.0 { Ok(s) } else { padded(vm, abi::BLANK, s, n * len(vm, s) as f64, true) }
}
pub fn new1(vm: Vm, s: &[u8]) -> R {
    match *s {
        [] => return abi::BLANK,
        [c] => return one(vm, c as u16),
        _ => {}
    }
    let r = blank(vm, s.len(), false);
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), vm.at(r + STR_DATA), s.len()) };
    r
}
/// A string with the first few bytes of a word, more than one and less than eight.
#[inline(always)]
pub fn short(vm: Vm, w: u64, n: usize) -> R {
    let r = alloc(vm, STR_DATA + 8);
    head(vm, r, shape::STR1, n);
    vm.set_d(r + STR_DATA, w & ((1 << (8 * n)) - 1));
    r
}
/// The same for two bytes or more inside another string, where reading whole words can't go wrong.
#[inline]
pub unsafe fn bytes(vm: Vm, from: *const u8, n: usize) -> R {
    let r = blank(vm, n, false);
    let to = vm.at(r + STR_DATA);
    unsafe {
        if n > 48 {
            core::ptr::copy_nonoverlapping(from, to, n);
            return r;
        }
        let mut i = 0;
        while i + 8 <= n {
            (to.add(i) as *mut u64).write((from.add(i) as *const u64).read_unaligned());
            i += 8;
            rarely();
        }
        if i < n {
            let w = (from.add(i) as *const u64).read_unaligned();
            (to.add(i) as *mut u64).write(w & ((1 << (8 * (n - i))) - 1));
        }
    }
    r
}
/// Marks the first of eight characters that JSON can't have in a string as it is: a quote, a backslash or a control
/// character. Marks after that one mean nothing.
#[inline(always)]
pub fn special(w: u64) -> u64 {
    const ONES: u64 = 0x0101_0101_0101_0101;
    let (q, b) = (w ^ ONES * 0x22, w ^ ONES * 0x5C);
    (w.wrapping_sub(ONES * 0x20) & !w | q.wrapping_sub(ONES) & !q | b.wrapping_sub(ONES) & !b) & ONES << 7
}
/// Where the first of these is from a position on, or the length.
pub fn clean(s: &[u8], mut i: usize) -> usize {
    while let Some(w) = s.get(i..i + 8) {
        let m = special(u64::from_le_bytes(w.try_into().unwrap()));
        if m != 0 {
            return i + m.trailing_zeros() as usize / 8;
        }
        i += 8;
    }
    (i..s.len()).find(|&i| s[i] < 0x20 || s[i] == b'"' || s[i] == b'\\').unwrap_or(s.len())
}
/// The same for two bytes per character, where halves of pairs are special as well.
pub fn clean2(s: &[u16], mut i: usize) -> usize {
    let odd = |c: u16| c < 0x20 || c == 0x22 || c == 0x5C || c & 0xF800 == 0xD800;
    while let Some(w) = s[i..].first_chunk::<8>() {
        if w.iter().fold(false, |x, &c| x | odd(c)) {
            break;
        }
        i += 8;
    }
    (i..s.len()).find(|&i| odd(s[i])).unwrap_or(s.len())
}
pub fn new2(vm: Vm, s: &[u16]) -> R {
    if fits(s) {
        match *s {
            [] => return abi::BLANK,
            [c] => return one(vm, c),
            _ => {}
        }
        let r = blank(vm, s.len(), false);
        let to = unsafe { core::slice::from_raw_parts_mut(vm.at(r + STR_DATA), s.len()) };
        to.iter_mut().zip(s).for_each(|(a, &c)| *a = c as u8);
        return r;
    }
    let r = blank(vm, s.len(), true);
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), vm.at(r + STR_DATA) as *mut u16, s.len()) };
    r
}
/// A string from the runtime's own source.
pub fn new(vm: Vm, s: &str) -> R {
    let mut o = Out::new(vm);
    s.chars().for_each(|c| o.point(c as u32));
    o.done(vm)
}
/// The string for one character.
pub fn one(vm: Vm, c: u16) -> R {
    if c >= 256 {
        let r = blank(vm, 1, true);
        vm.set(r + STR_DATA, c);
        return r;
    }
    abi::CHARS + ((c as u32) << abi::CHAR_SHIFT)
}
/// Makes the strings of one byte or none. Those that name properties with a home are listed with it.
pub fn start(vm: Vm, homes: &[u32]) {
    for c in 0..=256u32 {
        let r = abi::CHARS + (c << abi::CHAR_SHIFT);
        let (all, n) = ([c as u8], (c < 256) as usize);
        head(vm, r, shape::STR1, n);
        vm.set_w(r + abi::H_META, abi::META_OLD);
        vm.set_w(r + STR_HASH, abi::hash(&all[..n], false));
        vm.set_w(r + STR_HOME, IS_ATOM | NO_HOME);
        vm.set_d(r + STR_DATA, c as u8 as u64);
    }
    for n in 0..1000 {
        let zeros = (n < 100) as u32 + (n < 10) as u32;
        vm.set_w(abi::DIGITS + 4 * n, (0x303030 + n / 100 + (n / 10 % 10 << 8) + (n % 10 << 16)) | zeros << 27);
    }
    for &h in homes {
        vm.set_w(abi::CHARS + ((h >> abi::CHAR_HOME & 511) << abi::CHAR_SHIFT) + STR_HOME, h & !(511 << abi::CHAR_HOME));
    }
}
pub fn point(vm: Vm, c: u32) -> R {
    if c < 0x10000 {
        return one(vm, c as u16);
    }
    let mut o = Out::default();
    o.point(c);
    o.done(vm)
}
/// Does a string that isn't a rope have a character that takes two code units?
pub fn has_pairs(vm: Vm, r: R) -> bool {
    let Text::Two(s) = view(vm, r) else { return false };
    s.windows(2).any(|w| w[0] >> 10 == 0x36 && w[1] >> 10 == 0x37)
}

#[inline]
pub fn is(vm: Vm, r: R) -> bool {
    matches!(vm.shape(r), shape::STR1 | shape::STR2 | shape::ROPE)
}
pub fn len(vm: Vm, r: R) -> usize {
    vm.w(r + STR_LEN) as usize
}
/// The contents of a string that isn't a rope.
#[inline]
pub fn view(vm: Vm, r: R) -> Text {
    let (p, n) = (vm.at(first(vm, r)), len(vm, r));
    unsafe {
        if vm.shape(r) == shape::STR1 {
            Text::One(core::slice::from_raw_parts(p, n))
        } else {
            debug_assert_eq!(vm.shape(r), shape::STR2);
            Text::Two(core::slice::from_raw_parts(p as *const u16, n))
        }
    }
}
pub fn text(vm: Vm, r: R) -> Text {
    view(vm, flat(vm, r))
}

/// The string itself, or the one a rope is written out to.
#[inline(always)]
pub fn flat(vm: Vm, r: R) -> R {
    if vm.shape(r) != shape::ROPE { r } else { crate::join::write_out(vm, r) }
}
/// The last few characters of a text, which must have as many. Whoever looks at the end of a text again and again while
/// it grows shouldn't have to wait until it's written out, so a rope isn't if its last piece has them all.
pub fn last(vm: Vm, r: R, n: usize) -> Text {
    let mut x = r;
    for _ in 0..8 {
        if vm.shape(x) != shape::ROPE {
            let t = view(vm, x);
            return t.part(t.len() - n, t.len());
        }
        let (a, b) = (vm.w(x + abi::ROPE_LEFT), vm.w(x + abi::ROPE_RIGHT));
        let m = len(vm, x) - len(vm, a);
        x = match vm.shape(b) {
            _ if b == 0 => a,
            _ if m < n => break,
            // A buffer may have the text of longer ropes too.
            shape::ELEM_RAW8 => return Text::One(unsafe { core::slice::from_raw_parts(vm.at(b + abi::ELEM_DATA).add(m - n), n) }),
            shape::ELEM_RAW4 => return Text::Two(unsafe { core::slice::from_raw_parts((vm.at(b + abi::ELEM_DATA) as *const u16).add(m - n), n) }),
            _ => b,
        };
    }
    let t = text(vm, r);
    t.part(t.len() - n, t.len())
}
/// What `slice(from, to)` gives, made by one of the next two.
#[inline(always)]
pub fn slice(vm: Vm, r: R, from: i32, to: i32, make: impl Fn(Vm, R, usize, usize) -> R) -> R {
    let n = len(vm, r) as u32;
    if from as u32 <= to as u32 && to as u32 <= n {
        return make(vm, r, from as usize, to as usize);
    }
    if (-64..0).contains(&from) && from.unsigned_abs() < n && to == i32::MAX {
        return own(vm, last(vm, r, from.unsigned_abs() as usize));
    }
    let place = |i: i32| crate::array::place(i as i64, n) as usize;
    make(vm, r, place(from), place(to))
}
/// The same as `part` for something that only becomes a part of another text. It can do without a zero at its end, so
/// it needn't be the end of a long string to share its characters.
pub fn piece(vm: Vm, r: R, from: usize, to: usize) -> R {
    let r = flat(vm, r);
    let same = from < to && to - from < len(vm, r) && !matches!(view(vm, r), Text::Two(s) if fits(&s[from..to]));
    same.then(|| shared(vm, r, from, to)).flatten().unwrap_or_else(|| part(vm, r, from, to))
}
/// A string for such a piece if nothing was added to it after all.
pub fn whole(vm: Vm, r: R) -> R {
    let end = |x: R| first(vm, x) + (vm.w(x + STR_LEN) << (vm.shape(x) == shape::STR2) as u32);
    if vm.shape(r) == shape::ROPE || !shares(vm, r) || end(r) == end(vm.w(r + STR_OF)) { r } else { own(vm, view(vm, r)) }
}
/// A new string with these characters.
fn own(vm: Vm, t: Text) -> R {
    match t {
        Text::One(s) => new1(vm, s),
        Text::Two(s) => new2(vm, s),
    }
}
/// The characters from one position up to another. Both must be in bounds and in order.
pub fn part(vm: Vm, r: R, from: usize, to: usize) -> R {
    let r = flat(vm, r);
    let (n, last) = (to.saturating_sub(from), to == len(vm, r));
    match view(vm, r) {
        _ if n == 0 => abi::BLANK,
        x if n == x.len() => r,
        Text::One(s) => cut(vm, r, s, from, to),
        Text::Two(s) if last && !fits(&s[from..]) => shared(vm, r, from, to).unwrap_or_else(|| new2(vm, &s[from..])),
        Text::Two(s) => new2(vm, &s[from..to]),
    }
}
/// The same for a flat string with one byte per character, whose characters are given as well.
#[inline]
pub fn cut(vm: Vm, r: R, t: &[u8], from: usize, to: usize) -> R {
    match to - from {
        0 => abi::BLANK,
        1 => one(vm, t[from] as u16),
        n if n == t.len() => r,
        n => {
            if n >= STR_LONG as usize && to == t.len() && let Some(x) = shared(vm, r, from, to) {
                return x;
            }
            let x = blank(vm, n, false);
            copy(vm, x + STR_DATA, first(vm, r) + from as u32, n);
            x
        }
    }
}
/// Copies text in whole words, leaving zeros after it. Reads up to seven bytes past its end.
#[inline]
fn copy(vm: Vm, to: R, from: R, n: usize) {
    if n > 64 {
        return unsafe { core::ptr::copy_nonoverlapping(vm.at(from) as *const u8, vm.at(to), n) };
    }
    let last = (n as u32 - 1) & !7;
    let mut i = 0;
    while i < last {
        vm.set_d(to + i, vm.eight(from + i));
        i += 8;
    }
    vm.set_d(to + last, vm.eight(from + last) & u64::MAX >> (64 - 8 * (n as u32 - last)));
}
pub fn eq(vm: Vm, a: R, b: R) -> bool {
    if a == b {
        return true;
    }
    if len(vm, a) != len(vm, b) || (is_atom(vm, a) && is_atom(vm, b)) {
        return false;
    }
    same(vm, flat(vm, a), flat(vm, b))
}
/// Whether two strings that aren't ropes have the same contents. One with two bytes per character always has a
/// character that needs them, so the same text always has the same form.
#[inline]
pub fn same(vm: Vm, a: R, b: R) -> bool {
    let s = vm.shape(a);
    if s != vm.shape(b) || len(vm, a) != len(vm, b) {
        return false;
    }
    let bytes = vm.w(a + STR_LEN) << (s == shape::STR2) as u32;
    let (a, b) = (first(vm, a), first(vm, b));
    (0..bytes.div_ceil(8)).all(|i| vm.eight(a + 8 * i) == vm.eight(b + 8 * i))
}
pub fn compare(vm: Vm, a: R, b: R) -> Ordering {
    match (text(vm, a), text(vm, b)) {
        (Text::One(a), Text::One(b)) => a.cmp(b),
        (Text::Two(a), Text::Two(b)) => a.cmp(b),
        (a, b) => a.iter().cmp(b.iter()),
    }
}
pub fn hash_text(t: Text) -> u32 {
    match t {
        Text::One(s) => abi::hash(s, false),
        Text::Two(s) => abi::hash(unsafe { core::slice::from_raw_parts(s.as_ptr() as *const u8, s.len() * 2) }, true),
    }
}
/// The hash of a string that isn't a rope.
#[inline]
pub fn hash(vm: Vm, r: R) -> u32 {
    let h = vm.w(r + STR_HASH);
    if h != 0 {
        return h;
    }
    let wide = vm.shape(r) == shape::STR2;
    let (p, bytes) = (first(vm, r), vm.w(r + STR_LEN) << wide as u32);
    let h = abi::hash_end((0..bytes.div_ceil(8)).fold(abi::hash_start(bytes as usize, wide), |h, i| abi::hash_step(h, vm.eight(p + 8 * i))));
    vm.set_w(r + STR_HASH, h);
    h
}

/// Every property name in use, each once, so that names are equal exactly when they're the same object.
#[derive(Default)]
pub struct Atoms {
    slots: Vec<R>,
    n: usize,
}
impl Atoms {
    pub fn each(&self, mut f: impl FnMut(R)) {
        self.slots.iter().filter(|&&r| r != 0).for_each(|&r| f(r));
    }
    fn insert(&mut self, vm: Vm, r: R) {
        if self.n * 2 >= self.slots.len() {
            let old = core::mem::take(&mut self.slots);
            self.slots.resize((old.len() * 2).max(1024), 0);
            for r in old.into_iter().filter(|&r| r != 0) {
                let i = self.place(vm, r);
                self.slots[i] = r;
            }
        }
        let i = self.place(vm, r);
        self.slots[i] = r;
        self.n += 1;
    }
    fn place(&self, vm: Vm, r: R) -> usize {
        let mut i = hash(vm, r) as usize & (self.slots.len() - 1);
        while self.slots[i] != 0 {
            i = (i + 1) & (self.slots.len() - 1);
        }
        i
    }
    fn find(&self, vm: Vm, t: Text, h: u32) -> Option<R> {
        if self.slots.is_empty() {
            return None;
        }
        let mut i = h as usize & (self.slots.len() - 1);
        loop {
            let r = self.slots[i];
            if r == 0 {
                return None;
            }
            if vm.w(r + STR_HASH) == h && view(vm, r).same(t) {
                return Some(r);
            }
            i = (i + 1) & (self.slots.len() - 1);
        }
    }
}
pub fn is_atom(vm: Vm, r: R) -> bool {
    vm.shape(r) != shape::ROPE && vm.w(r + STR_HOME) & IS_ATOM != 0
}
/// The name that a string in one piece is or is like, or 0 if no property has ever had one like that.
#[inline]
pub fn known(vm: Vm, k: R) -> R {
    match vm.w(k + STR_HOME) {
        0 => {
            let a = vm.s().atoms.find(vm, view(vm, k), hash(vm, k)).unwrap_or(0);
            vm.set_w(k + STR_HOME, a >> 1);
            a
        }
        h if h & IS_ATOM != 0 => k,
        h => h << 1,
    }
}
/// Is this a name that no built-in object has? Atoms remember the answer.
#[inline]
pub fn is_ordinary<I: Iterator<Item = &'static str>>(vm: Vm, name: R, all: impl Fn() -> I) -> bool {
    // A string that isn't a name itself may remember which one it's like.
    let h = vm.w(name + STR_HOME);
    let name = if h & IS_ATOM == 0 && h != 0 { h << 1 } else { name };
    let h = vm.w(name + STR_HOME);
    if h & IS_ATOM != 0 && h & abi::ASKED != 0 {
        return h & abi::ORDINARY != 0;
    }
    let usual = &mut vm.s().usual;
    if usual.is_empty() {
        usual.resize((4 * all().count()).next_power_of_two(), 0);
        for n in all() {
            let h = hash_text(Text::One(n.as_bytes()));
            let mut i = h as usize & (usual.len() - 1);
            while usual[i] != 0 && usual[i] != h {
                i = (i + 1) & (usual.len() - 1);
            }
            usual[i] = h;
        }
    }
    let t = hash(vm, name);
    let mut i = t as usize & (usual.len() - 1);
    while usual[i] != 0 && usual[i] != t {
        i = (i + 1) & (usual.len() - 1);
    }
    if usual[i] != 0 && h & IS_ATOM == 0 {
        // There are few names like this one. If it is one itself, others with the same text find the answer there.
        return is_ordinary(vm, atom(vm, name), all);
    }
    let yes = usual[i] == 0 || !all().any(|n| view(vm, name).same(Text::One(n.as_bytes())));
    if h & IS_ATOM != 0 {
        vm.set_w(name + STR_HOME, h | abi::ASKED | if yes { abi::ORDINARY } else { 0 });
    }
    yes
}
/// The one string with these contents that properties are named by. Another with the same text remembers it. A symbol is
/// a name already.
pub fn atom(vm: Vm, r: R) -> R {
    let r = flat(vm, r);
    let h = vm.w(r + STR_HOME);
    if h & IS_ATOM != 0 {
        return r;
    }
    if h != 0 {
        return h << 1;
    }
    let s = vm.s();
    if let Some(a) = s.atoms.find(vm, view(vm, r), hash(vm, r)) {
        // Names are never thrown away.
        vm.set_w(r + STR_HOME, a >> 1);
        return a;
    }
    // A name would keep the string that it shares its characters with.
    let a = match view(vm, r) {
        _ if !shares(vm, r) => r,
        Text::One(s) => new1(vm, s),
        Text::Two(s) => new2(vm, s),
    };
    vm.set_w(r + STR_HOME, a >> 1);
    vm.set_w(a + STR_HOME, IS_ATOM | NO_HOME);
    s.atoms.insert(vm, a);
    s.gc.fresh.push(a);
    a
}
pub fn find_atom(vm: Vm, t: Text) -> Option<R> {
    match t {
        Text::One([]) => Some(abi::BLANK),
        Text::One([c]) => Some(one(vm, *c as u16)),
        _ => vm.s().atoms.find(vm, t, hash_text(t)),
    }
}
/// Is this string known to have the same text as an atom?
pub fn is_name(vm: Vm, r: R, atom: R) -> bool {
    vm.shape(r) != shape::ROPE && vm.w(r + STR_HOME) == atom >> 1
}
pub fn atom_of(vm: Vm, t: Text) -> R {
    if let Some(a) = find_atom(vm, t) {
        return a;
    }
    let r = match t {
        Text::One(s) => new1(vm, s),
        Text::Two(s) => new2(vm, s),
    };
    atom(vm, r)
}
pub fn adopt(vm: Vm, r: R) {
    vm.s().atoms.insert(vm, r);
}

#[inline(never)]
fn own_name(vm: Vm, s: &str) -> R {
    let r = new(vm, s);
    atom(vm, r)
}
macro_rules! names {
    ($($id:ident $s:literal,)*) => {
        /// Strings that the runtime itself uses.
        #[derive(Default)]
        pub struct Names { pub empty: R, pub iterator: R, pub async_iterator: R, pub tag: R, $(pub $id: R,)* }
        impl Names {
            pub fn new(vm: Vm) -> Names {
                let mut n = Names { empty: abi::BLANK, iterator: vm.s().p.iterator, async_iterator: vm.s().p.async_iterator, tag: vm.s().p.tag, ..Default::default() };
                $(n.$id = own_name(vm, $s);)*
                n
            }
        }
    };
}
names! {
    length "length", undefined "undefined", null "null", true_ "true", false_ "false", nan "NaN", infinity "Infinity",
    minus_infinity "-Infinity", number "number", string "string", boolean "boolean", object "object",
    function "function", symbol "symbol", bigint "bigint", message "message", name "name", stack "stack",
    error "Error", type_error "TypeError", range_error "RangeError", reference_error "ReferenceError", size "size",
    constructor "constructor", value "value", get "get", set "set", writable "writable", enumerable "enumerable",
    configurable "configurable", to_json "toJSON", value_of "valueOf", to_string "toString", join "join", index "index",
    input "input", object_text "[object Object]", comma ",", last_index "lastIndex", source "source", flags "flags", then "then",
    groups "groups", indices "indices", global "global", ignore_case "ignoreCase", multiline "multiline",
    dot_all "dotAll", unicode "unicode", unicode_sets "unicodeSets", sticky "sticky", has_indices "hasIndices",
    description "description", object_name "Object", syntax_error "SyntaxError", eval_error "EvalError", uri_error "URIError", has_own "hasOwnProperty", proto "__proto__", prototype "prototype", cause "cause",
    usage "usage", locale_matcher "localeMatcher", collation "collation", numeric "numeric", case_first "caseFirst", sensitivity "sensitivity",
    ignore_punctuation "ignorePunctuation",
}
