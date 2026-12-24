//! A small hash table from pairs of numbers to numbers.

use alloc::vec::Vec;

#[derive(Default)]
pub struct Pairs {
    slots: Vec<(u64, u32)>,
    n: usize,
}
fn spot(k: u64, len: usize) -> usize {
    (k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize & (len - 1)
}
impl Pairs {
    pub fn key(a: u32, b: u32) -> u64 {
        (a as u64) << 32 | b as u64
    }
    /// Keys are never zero.
    pub fn get(&self, k: u64) -> Option<u32> {
        if self.slots.is_empty() {
            return None;
        }
        let mut i = spot(k, self.slots.len());
        loop {
            let s = self.slots[i];
            if s.0 == k {
                return Some(s.1);
            }
            if s.0 == 0 {
                return None;
            }
            i = (i + 1) & (self.slots.len() - 1);
        }
    }
    pub fn set(&mut self, k: u64, v: u32) {
        if self.n * 4 >= self.slots.len() * 3 {
            let old = core::mem::take(&mut self.slots);
            self.slots.resize((old.len() * 2).max(64), (0, 0));
            for (k, v) in old {
                if k != 0 {
                    let i = self.free(k);
                    self.slots[i] = (k, v);
                }
            }
        }
        let i = self.free(k);
        self.n += (self.slots[i].0 == 0) as usize;
        self.slots[i] = (k, v);
    }
    fn free(&self, k: u64) -> usize {
        let mut i = spot(k, self.slots.len());
        while self.slots[i].0 != 0 && self.slots[i].0 != k {
            i = (i + 1) & (self.slots.len() - 1);
        }
        i
    }
}
