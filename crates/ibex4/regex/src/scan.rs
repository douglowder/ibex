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
        unsafe { self.those(core::arch::aarch64::vld1q_u8(at)) }
    }
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn those(&self, x: core::arch::aarch64::uint8x16_t) -> u64 {
        use core::arch::aarch64::*;
        unsafe {
            let [a, b] = [0, 1].map(|k| vld1q_u8(self.rows[k].as_ptr()));
            let bits = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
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
/// The same for text with two bytes per character. In memory, the rows for those up to 255 come first, then how many
/// ranges there are above, and these.
pub struct Wide<'a> {
    low: &'a Scan,
    high: &'a [[u32; 2]],
}
impl Wide<'_> {
    pub fn bytes(s: &Set) -> Vec<u8> {
        let high: Vec<[u32; 2]> = s.high.iter().filter(|r| r.0 <= 0xFFFF).map(|r| [r.0, r.1.min(0xFFFF)]).collect();
        let mut out = Scan::new(s).bytes();
        out.extend((high.len() as u32).to_le_bytes());
        out.extend(high.iter().flatten().flat_map(|w| w.to_le_bytes()));
        out
    }
    pub unsafe fn at(p: *const u8) -> Self {
        unsafe {
            let n = (p.add(32) as *const u32).read() as usize;
            Wide { low: &*(p as *const Scan), high: core::slice::from_raw_parts(p.add(36) as *const [u32; 2], n) }
        }
    }
    fn has(&self, c: u16) -> bool {
        if c < 256 { self.low.has(c as u8) } else { self.far(c) }
    }
    /// Is it one of those above 255?
    pub fn far(&self, c: u16) -> bool {
        self.high.iter().any(|r| r[0] <= c as u32 && c as u32 <= r[1])
    }
    /// The first place from `i` on, for text that has 15 more characters after it, whatever they are.
    #[cfg(not(target_arch = "aarch64"))]
    pub unsafe fn find_in(&self, t: &[u16], i: usize) -> Option<usize> {
        t.get(i..)?.iter().position(|&c| self.has(c)).map(|n| i + n)
    }
    #[cfg(target_arch = "aarch64")]
    pub unsafe fn find_in(&self, t: &[u16], mut i: usize) -> Option<usize> {
        use core::arch::aarch64::*;
        while i < t.len() {
            let (low, far) = unsafe {
                let p = t.as_ptr().add(i);
                let [a, b] = [0, 8].map(|k| vld1q_u16(p.add(k)));
                let [x, y] = [a, b].map(|x| vcgtq_u16(x, vdupq_n_u16(255)));
                let far = vcombine_u8(vmovn_u16(x), vmovn_u16(y));
                let low = self.low.those(vcombine_u8(vqmovn_u16(a), vqmovn_u16(b)));
                (low, vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(far)))))
            };
            // Four bits for each. Those above 255 count as 255 in the first.
            let mut m = low & !far | if self.high.is_empty() { 0 } else { far };
            while m != 0 {
                let n = m.trailing_zeros() as usize / 4;
                if i + n >= t.len() {
                    return None;
                }
                if self.has(t[i + n]) {
                    return Some(i + n);
                }
                m &= !(15 << (4 * n));
            }
            i += 16;
        }
        None
    }
}
/// The same as `Scan::marks` for a single character.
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
