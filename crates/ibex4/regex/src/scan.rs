//! Finds the first character of a set in text with one byte per character, sixteen at a time.

use crate::set::Set;
use alloc::vec::Vec;

#[derive(Clone, Debug)]
#[repr(transparent)]
pub struct Scan {
    /// By the low half of a character, a bit for each value of the high half: up to 7, and from 8 on.
    rows: [[u8; 16]; 2],
}
impl Scan {
    pub fn new(s: &Set) -> Scan {
        let mut rows = [[0; 16]; 2];
        for (i, &w) in s.low.iter().enumerate() {
            let mut left = w;
            while left != 0 {
                let c = 32 * i + left.trailing_zeros() as usize;
                rows[c >> 7][c & 15] |= 1 << (c >> 4 & 7);
                left &= left - 1;
            }
        }
        Scan { rows }
    }
    /// As it is in memory.
    pub fn bytes(&self) -> Vec<u8> {
        self.rows.as_flattened().to_vec()
    }
    #[inline(always)]
    pub fn has(&self, c: u8) -> bool {
        self.rows[c as usize >> 7][c as usize & 15] >> (c >> 4 & 7) & 1 != 0
    }
    /// The first place from `i` on.
    #[inline]
    pub fn find(&self, t: &[u8], i: usize) -> Option<usize> {
        match t.get(i) {
            None => None,
            Some(&c) if self.has(c) => Some(i),
            _ => self.look(t, i),
        }
    }
    #[cfg(not(target_arch = "aarch64"))]
    fn look(&self, t: &[u8], i: usize) -> Option<usize> {
        t[i..].iter().position(|&c| self.has(c)).map(|n| i + n)
    }
    #[cfg(target_arch = "aarch64")]
    fn look(&self, t: &[u8], i: usize) -> Option<usize> {
        let whole = i + (t.len() - i & !15);
        if let Some(i) = unsafe { self.find_in(&t[..whole], i) } {
            return Some(i);
        }
        let mut rest = [0; 16];
        rest[..t.len() - whole].copy_from_slice(&t[whole..]);
        unsafe { self.find_in(&rest[..t.len() - whole], 0) }.map(|n| whole + n)
    }
    /// The same for text that has 15 more bytes after it, whatever they are.
    #[cfg(not(target_arch = "aarch64"))]
    pub unsafe fn find_in(&self, t: &[u8], i: usize) -> Option<usize> {
        self.find(t, i)
    }
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub unsafe fn find_in(&self, t: &[u8], mut i: usize) -> Option<usize> {
        while i < t.len() {
            let m = unsafe { self.sixteen(t.as_ptr().add(i)) };
            if m != 0 {
                return Some(i + m.trailing_zeros() as usize / 4).filter(|&i| i < t.len());
            }
            i += 16;
        }
        None
    }
    /// Which of sixteen characters are in the set, as four bits for each.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn sixteen(&self, at: *const u8) -> u64 {
        use core::arch::aarch64::*;
        unsafe {
            let [a, b] = [0, 1].map(|k| vld1q_u8(self.rows[k].as_ptr()));
            let bits = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
            let x = vld1q_u8(at);
            let low = vandq_u8(x, vdupq_n_u8(15));
            let row = vbslq_u8(vcgeq_u8(x, vdupq_n_u8(128)), vqtbl1q_u8(b, low), vqtbl1q_u8(a, low));
            let yes = vtstq_u8(row, vqtbl1q_u8(bits, vshrq_n_u8::<4>(x)));
            vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(yes))))
        }
    }
    /// The first place from `i` on that has another character, or the end.
    #[inline]
    pub fn end(&self, t: &[u8], mut i: usize) -> usize {
        #[cfg(target_arch = "aarch64")]
        while i + 16 <= t.len() {
            let m = !unsafe { self.sixteen(t.as_ptr().add(i)) };
            if m != 0 {
                return i + m.trailing_zeros() as usize / 4;
            }
            i += 16;
        }
        while i < t.len() && self.has(t[i]) {
            i += 1;
        }
        i
    }
    /// The same for text that has 15 more bytes after it, whatever they are.
    #[inline(always)]
    pub unsafe fn past(&self, t: &[u8], mut i: usize) -> usize {
        // Most runs are short.
        for _ in 0..2 {
            if i >= t.len() || !self.has(t[i]) {
                return i;
            }
            i += 1;
        }
        #[cfg(target_arch = "aarch64")]
        while i < t.len() {
            let m = !unsafe { self.sixteen(t.as_ptr().add(i)) };
            if m != 0 {
                return (i + m.trailing_zeros() as usize / 4).min(t.len());
            }
            i += 16;
        }
        while i < t.len() && self.has(t[i]) {
            i += 1;
        }
        i.min(t.len())
    }
    /// A bit for each of 64 characters: is it in the set?
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn bits(&self, at: *const u8) -> u64 {
        use core::arch::aarch64::*;
        unsafe {
            let [a, b] = [0, 1].map(|k| vld1q_u8(self.rows[k].as_ptr()));
            let bits = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
            let half = vdupq_n_u8(15);
            gather([0, 16, 32, 48].map(|i| {
                let x = vld1q_u8(at.add(i));
                let low = vandq_u8(x, half);
                let row = vbslq_u8(vcgeq_u8(x, vdupq_n_u8(128)), vqtbl1q_u8(b, low), vqtbl1q_u8(a, low));
                vtstq_u8(row, vqtbl1q_u8(bits, vshrq_n_u8::<4>(x)))
            }))
        }
    }
    #[cfg(not(target_arch = "aarch64"))]
    unsafe fn bits(&self, at: *const u8) -> u64 {
        (0..64).fold(0, |m, i| m | (self.has(unsafe { *at.add(i) }) as u64) << i)
    }
    /// Lists where each stretch of these characters begins and ends, or each one of them if `whole` isn't set. The text
    /// has 63 more bytes after it, whatever they are.
    pub unsafe fn marks(&self, t: &[u8], whole: bool, out: &mut Vec<u32>) {
        unsafe { marks(t, whole, |at| self.bits(at), out) }
    }
}
/// The same for a single character.
pub unsafe fn marks_of(c: u8, t: &[u8], out: &mut Vec<u32>) {
    #[cfg(target_arch = "aarch64")]
    let bits = |at: *const u8| unsafe {
        use core::arch::aarch64::*;
        gather([0, 16, 32, 48].map(|i| vceqq_u8(vld1q_u8(at.add(i)), vdupq_n_u8(c))))
    };
    #[cfg(not(target_arch = "aarch64"))]
    let bits = |at: *const u8| (0..64).fold(0, |m, i| m | ((unsafe { *at.add(i) } == c) as u64) << i);
    unsafe { marks(t, false, bits, out) }
}
#[inline(always)]
unsafe fn marks(t: &[u8], whole: bool, bits: impl Fn(*const u8) -> u64, out: &mut Vec<u32>) {
    let (mut i, mut last) = (0, 0);
    while i < t.len() {
        let n = t.len() - i;
        let m = unsafe { bits(t.as_ptr().add(i)) } & if n < 64 { !(u64::MAX << n) } else { u64::MAX };
        // A bit wherever it's not the same as one character before.
        let mut e = if whole { m ^ (m << 1 | last) } else { m };
        last = m >> 63;
        out.reserve(128);
        while e != 0 {
            let at = i as u32 + e.trailing_zeros();
            e &= e - 1;
            // There's room for all of them.
            unsafe {
                let n = out.len();
                out.as_mut_ptr().add(n).write(at);
                out.as_mut_ptr().add(n + 1).write(at + 1);
                out.set_len(n + 2 - whole as usize);
            }
        }
        i += 64;
    }
    if whole && out.len() % 2 == 1 {
        out.push(t.len() as u32);
    }
}
/// One bit for each of 64 bytes, all of whose bits are the same.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn gather(x: [core::arch::aarch64::uint8x16_t; 4]) -> u64 {
    use core::arch::aarch64::*;
    unsafe {
        let each = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
        let [a, b, c, d] = x.map(|x| vandq_u8(x, each));
        let y = vpaddq_u8(vpaddq_u8(a, b), vpaddq_u8(c, d));
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(y, y)))
    }
}
