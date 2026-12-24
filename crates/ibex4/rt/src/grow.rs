//! Text that compiled code writes in place while it grows. Compiled code keeps three values for it: the object that
//! it is in, where its next character goes, and where its room ends. Only when a piece doesn't fit does it call
//! `add`, and once something else needs the text, `done` gives the string.
//!
//! Until then the object is a string that says it's as long as its room, or, for longer text, a rope with a buffer
//! that belongs to nothing else. Text that can't be written this way is an ordinary string, and its next character
//! goes to address zero, where there's no room. If the buffer is for two bytes per character, only `add` writes there,
//! and the rope always says how long the text is. The next character goes to address one then, which has no room either.

use crate::gc;
use crate::join::{END, FLAT, LARGE, PIECE, STEP, append_wide, concat, is_wide, most, narrow, node, part, put};
use crate::ops::to_str;
use crate::text::{self, len};
use crate::vm::*;
use ibex4_abi::{self as abi, ELEM_CAP, ELEM_DATA, ROPE_LEFT, ROPE_RIGHT, STR_DATA, STR_LEN, STR_LONG, shape, str_size, vm as at};

/// The least and the most memory for a string that is being written.
const FIRST: usize = 128;
const LAST: usize = 4096;
/// Where the next character goes in text with two bytes for each.
const WIDE: u64 = 1;
/// The longest string of a size.
fn longest(size: usize) -> usize {
    size - (STR_DATA + if size < str_size(STR_LONG) as usize { 1 } else { 8 }) as usize
}
fn size(vm: Vm, r: R) -> u32 {
    str_size(vm.w(r + STR_LEN))
}

fn address(vm: Vm, r: R) -> u64 {
    vm.at(r) as u64
}
/// How long the text is.
fn length(vm: Vm, r: R, to: u64) -> usize {
    if to <= WIDE {
        len(vm, r)
    } else if vm.shape(r) == shape::ROPE {
        len(vm, vm.w(r + ROPE_LEFT)) + (to - address(vm, vm.w(r + ROPE_RIGHT) + ELEM_DATA)) as usize
    } else {
        (to - address(vm, r + STR_DATA)) as usize
    }
}

/// Adds one character to a text in a buffer for two bytes per character, if there's room. Now and then it's left to
/// the general way, which sees when one byte is enough again.
fn one_more(vm: Vm, r: R, c: u16) -> bool {
    let (n, t) = (vm.w(r + STR_LEN), vm.w(r + ROPE_RIGHT));
    let at = n - len(vm, vm.w(r + ROPE_LEFT)) as u32;
    let fits = t != 0 && vm.shape(t) == shape::ELEM_RAW4 && vm.w(t + END) == n && at < 2 * vm.w(t + ELEM_CAP) && n < abi::MAX_LEN;
    if !fits || c < 256 && at % 32 == 0 {
        return false;
    }
    unsafe { (vm.at(t + ELEM_DATA) as *mut u16).add(at as usize).write(c) };
    vm.set_w(t + END, n + 1);
    vm.set_w(r + STR_LEN, n + 1);
    true
}
/// Adds the first so many arguments to a text. Where it goes on, and where its room ends, is left in the VM.
pub fn add(vm: Vm, r: R, to: u64, n: usize) -> Res<R> {
    if to == WIDE && n == 1 {
        let v = part(vm, 0);
        if v >> 32 == abi::TAG_CODE >> 32 && one_more(vm, r, v as u16) {
            vm.set_d(at::TEXT, WIDE);
            vm.set_d(at::TEXT + 8, 0);
            return Ok(r);
        }
    }
    let (mut rest, mut wide) = (0, false);
    for i in 0..n {
        let mut v = part(vm, i);
        if v >> 32 == abi::TAG_CODE >> 32 {
            if v as u32 > 255 {
                (wide, rest) = (true, rest + 1);
                rarely();
                continue;
            }
            v = abi::reference(text::one(vm, v as u16));
            vm.set_d(at::ARGS + 8 * i as u32, v);
        }
        if is_ref(v) && vm.shape(v as R) != shape::STR1 {
            let s = to_str(vm, v)?;
            let s = text::flat(vm, s);
            v = abi::reference(s);
            vm.set_d(at::ARGS + 8 * i as u32, v);
            if vm.shape(s) == shape::STR2 {
                (wide, v) = (true, abi::int(0));
                rest += len(vm, s);
            }
        }
        rest += most(vm, v);
    }
    let have = length(vm, r, to);
    let fits = have + rest <= abi::MAX_LEN as usize;
    if fits && have > FLAT && (wide || to <= WIDE && !narrow(vm, r)) {
        let r = done(vm, r, to);
        vm.set_d(at::TEXT, WIDE);
        vm.set_d(at::TEXT + 8, 0);
        return Ok(append_wide(vm, r, to == WIDE, rest, (0..n).map(|i| part(vm, i))));
    }
    // The rest of a very long text is added with exact lengths, and short text with wide characters is always written out.
    if !fits || wide || to == 0 && have <= FLAT && is_wide(vm, r) {
        let mut a = done(vm, r, to);
        for i in 0..n {
            let v = part(vm, i);
            let b = if v >> 32 == abi::TAG_CODE >> 32 { text::one(vm, v as u16) } else { to_str(vm, v)? };
            a = concat(vm, a, b)?;
        }
        vm.set_d(at::TEXT, 0);
        vm.set_d(at::TEXT + 8, 0);
        return Ok(a);
    }
    let (r, mut to, end) = room(vm, r, if to == WIDE { 0 } else { to }, have, rest + STEP);
    for i in 0..n {
        to += unsafe { put(vm, part(vm, i), to as *mut u8) } as u64;
        rarely();
    }
    vm.set_d(at::TEXT, to);
    vm.set_d(at::TEXT + 8, end);
    Ok(r)
}
/// Makes room for so many bytes more, if there isn't enough. Code that rarely runs asks without having looked.
fn room(vm: Vm, r: R, to: u64, have: usize, need: usize) -> (R, u64, u64) {
    let string = to != 0 && vm.shape(r) == shape::STR1;
    let end = |t: R| address(vm, t + ELEM_DATA) + 8 * vm.w(t + ELEM_CAP) as u64 - STEP as u64 + 1;
    if to != 0 {
        let end = if string { address(vm, r + size(vm, r)) - STEP as u64 + 1 } else { end(vm.w(r + ROPE_RIGHT)) };
        if to + (need as u64) < end {
            return (r, to, end);
        }
    }
    let new = (2 * (have + need) + STR_DATA as usize + 8).max(FIRST).next_multiple_of(8);
    if new <= LAST && (string || to == 0 && have <= PIECE && !is_wide(vm, r)) {
        if string {
            // What was made last can just become larger.
            let p = address(vm, r) + new as u64;
            if vm.d(at::ALLOC) == address(vm, r + size(vm, r)) && p <= vm.d(at::LIMIT) {
                vm.set_d(at::ALLOC, p);
                vm.set_w(r + STR_LEN, longest(new) as u32);
                return (r, to, p - STEP as u64 + 1);
            }
        }
        let from = if to == 0 { text::flat(vm, r) } else { r };
        let s = gc::alloc(vm, new as u32);
        unsafe { put(vm, abi::reference(from), vm.at(s + STR_DATA)) };
        text::head(vm, s, shape::STR1, longest(new));
        let p = address(vm, s);
        return (s, p + STR_DATA as u64 + have as u64, p + new as u64 - STEP as u64 + 1);
    }
    let mut last = 0;
    if vm.shape(r) == shape::ROPE && vm.w(r + ROPE_RIGHT) != 0 {
        let t = vm.w(r + ROPE_RIGHT);
        if vm.shape(t) == shape::ELEM_RAW8 {
            last = 8 * vm.w(t + ELEM_CAP) as usize;
            // An ordinary rope whose buffer has nothing after its own text.
            let left = vm.w(r + ROPE_LEFT);
            let to = address(vm, t + ELEM_DATA) + (have - len(vm, left)) as u64;
            if vm.w(t + END) as usize == have && to + (need as u64) < end(t) {
                let r = node(vm, left, t, 0, is_wide(vm, r));
                vm.set_w(t + END, 0);
                return (r, to, end(t));
            }
        }
    }
    let r = done(vm, r, to);
    let bytes = (2 * last.max(have.min(LAST)).max(need)).min(LARGE).max(need + 8).next_multiple_of(8);
    let t = gc::alloc(vm, ELEM_DATA + bytes as u32);
    vm.set_d(t, shape::ELEM_RAW8 as u64);
    vm.set_w(t + ELEM_CAP, bytes as u32 / 8);
    vm.set_w(t + END, 0);
    (node(vm, r, t, 0, is_wide(vm, r)), address(vm, t + ELEM_DATA), end(t))
}
/// The string that a text has become.
pub fn done(vm: Vm, r: R, to: u64) -> R {
    if to <= WIDE {
        return r;
    }
    let n = length(vm, r, to);
    if vm.shape(r) == shape::ROPE {
        vm.set_w(vm.w(r + ROPE_RIGHT) + END, n as u32);
        vm.set_w(r + STR_LEN, n as u32);
        return r;
    }
    unsafe { (to as *mut u64).write_unaligned(0) };
    let old = r + size(vm, r);
    let new = if n < 2 { r } else { r + str_size(n as u32) };
    let r = match n {
        0 => abi::BLANK,
        1 => text::one(vm, vm.get::<u8>(r + STR_DATA) as u16),
        _ => {
            vm.set_w(r + STR_LEN, n as u32);
            r
        }
    };
    if vm.d(at::ALLOC) == address(vm, old) {
        vm.set_d(at::ALLOC, address(vm, new));
    } else {
        gc::fill(vm, new, old - new);
    }
    r
}
