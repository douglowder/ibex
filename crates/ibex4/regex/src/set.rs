//! Sets of characters, and which characters differ only by case.

use alloc::vec;
use alloc::vec::Vec;

/// One bit for each of the first 256 characters, then sorted ranges that don't touch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Set {
    pub low: [u32; 8],
    pub high: Vec<(u32, u32)>,
}
pub const LAST: u32 = 0x10FFFF;

impl Set {
    #[inline(always)]
    pub fn has(&self, c: u32) -> bool {
        if c < 256 { self.low[c as usize / 32] >> (c % 32) & 1 != 0 } else { self.above(c) }
    }
    #[inline(never)]
    fn above(&self, c: u32) -> bool {
        let i = self.high.partition_point(|r| r.1 < c);
        i < self.high.len() && self.high[i].0 <= c
    }
    pub fn of(ranges: &[(u32, u32)]) -> Set {
        let mut s = Set::default();
        ranges.iter().for_each(|r| s.add(r.0, r.1));
        s
    }
    pub fn all() -> Set {
        Set::of(&[(0, LAST)])
    }
    pub fn add(&mut self, lo: u32, hi: u32) {
        for c in lo..=hi.min(255) {
            self.low[c as usize / 32] |= 1 << (c % 32);
        }
        if hi < 256 {
            return;
        }
        let (mut lo, mut hi) = (lo.max(256), hi);
        // Joins every range that this one touches.
        let i = self.high.partition_point(|r| r.1 + 1 < lo);
        let j = self.high.partition_point(|r| r.0 <= hi + 1);
        if i < j {
            lo = lo.min(self.high[i].0);
            hi = hi.max(self.high[j - 1].1);
        }
        self.high.splice(i..j, [(lo, hi)]);
    }
    pub fn join(&mut self, o: &Set) {
        self.low.iter_mut().zip(o.low).for_each(|(a, b)| *a |= b);
        o.high.iter().for_each(|r| self.add(r.0, r.1));
    }
    pub fn invert(&mut self) {
        self.low.iter_mut().for_each(|w| *w = !*w);
        let mut out = vec![];
        let mut at = 256;
        for &(lo, hi) in &self.high {
            if lo > at {
                out.push((at, lo - 1));
            }
            at = hi + 1;
        }
        if at <= LAST {
            out.push((at, LAST));
        }
        self.high = out;
    }
    pub fn meets(&self, o: &Set) -> bool {
        self.low.iter().zip(o.low).any(|(a, b)| a & b != 0) || self.high.iter().any(|a| o.high.iter().any(|b| a.0 <= b.1 && b.0 <= a.1))
    }
    /// The only character in the set.
    pub fn single(&self) -> Option<u32> {
        let n: u32 = self.low.iter().map(|w| w.count_ones()).sum();
        match (n, &self.high[..]) {
            (1, []) => self.low.iter().position(|w| *w != 0).map(|i| i as u32 * 32 + self.low[i].trailing_zeros()),
            (0, &[(a, b)]) if a == b => Some(a),
            _ => None,
        }
    }
    /// Adds every character that differs from one in the set only by case.
    pub fn fold(&mut self, unicode: bool) {
        if self.high.is_empty() && self.low[4..].iter().all(|w| *w == 0) {
            // The two blocks of ASCII letters are 32 apart, so one word apart.
            let both = (self.low[2] | self.low[3]) & 0x07FF_FFFE;
            self.low[2] |= both;
            self.low[3] |= both;
            if unicode && self.has('k' as u32) {
                self.add(0x212A, 0x212A);
            }
            if unicode && self.has('s' as u32) {
                self.add(0x17F, 0x17F);
            }
            return;
        }
        // Nothing beyond this has two cases.
        const END: u32 = 0x1F000;
        let mut seen = vec![0u32; END as usize / 32];
        for c in 0..END {
            if self.has(c) {
                let x = canon(c, unicode);
                seen[x as usize / 32] |= 1 << (x % 32);
            }
        }
        for c in 0..END {
            let x = canon(c, unicode);
            if seen[x as usize / 32] >> (x % 32) & 1 != 0 && !self.has(c) {
                self.add(c, c);
            }
        }
    }
}

/// The same for all characters that differ only by case.
pub fn canon(c: u32, unicode: bool) -> u32 {
    if c < 128 {
        let c = c as u8;
        return if unicode { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() } as u32;
    }
    fn one(c: u32, mut it: impl Iterator<Item = char>) -> u32 {
        match (it.next(), it.next()) {
            (Some(x), None) => x as u32,
            _ => c,
        }
    }
    let Some(ch) = char::from_u32(c) else { return c };
    let up = one(c, ch.to_uppercase());
    if !unicode {
        return if up < 128 || c < 0x10000 && up > 0xFFFF { c } else { up };
    }
    // The dotless i only has a counterpart in some languages.
    if c == 0x131 {
        return c;
    }
    char::from_u32(up).map_or(up, |x| one(up, x.to_lowercase()))
}

pub const DIGIT: [(u32, u32); 1] = [(48, 57)];
pub const WORD: [(u32, u32); 4] = [(48, 57), (65, 90), (95, 95), (97, 122)];
pub const SPACE: [(u32, u32); 10] =
    [(9, 13), (32, 32), (0xA0, 0xA0), (0x1680, 0x1680), (0x2000, 0x200A), (0x2028, 0x2029), (0x202F, 0x202F), (0x205F, 0x205F), (0x3000, 0x3000), (0xFEFF, 0xFEFF)];
pub const LINE: [(u32, u32); 3] = [(10, 10), (13, 13), (0x2028, 0x2029)];
