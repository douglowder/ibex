//! Joining strings. A short result is written out at once. A longer one is a rope: it points to its two halves, and is
//! written out when something looks inside it. When text keeps growing at its end, the right half is a buffer with
//! room for more. The next piece goes there, and a new rope shares the buffer with the old one, which is still as
//! long as it was. There are buffers for one byte and for two bytes per character, which differ in their shape.

use crate::gc;
use crate::num;
use crate::text::{self, Text, flat, len};
use crate::vm::*;
use ibex4_abi::{self as abi, ARR_STORE, ELEM_CAP, ELEM_DATA, ROPE_LEFT, ROPE_RIGHT, ROPE_SIZE, STR_DATA, STR_HASH, STR_LEN, shape, vm as at};

/// Results up to this length are always written out.
pub const FLAT: usize = 48;
/// The longest piece that is copied rather than pointed to.
pub const PIECE: usize = 256;
/// Text is copied this many bytes at a time, so there must be room for as many after it.
pub const STEP: usize = 16;
/// The most bytes in a buffer, which has pages of its own then.
pub const LARGE: usize = (1 << 14) - ELEM_DATA as usize;
/// In a buffer, where an array's storage has nothing: the length of the newest rope that it belongs to.
pub const END: u32 = 12;
/// Ropes remember in place of a hash whether anything in them needs two bytes.
const WIDE: u32 = STR_HASH;
/// More than any piece.
const TOO_LONG: usize = 1 << 40;

/// Writes a string of one-byte characters, or a number.
#[inline(always)]
pub unsafe fn put(vm: Vm, v: V, to: *mut u8) -> usize {
    if !is_ref(v) {
        return unsafe { digits(v, to) };
    }
    let (from, n) = (vm.at(text::first(vm, v as R)) as *const u8, len(vm, v as R));
    let mut i = 0;
    loop {
        unsafe { (to.add(i) as *mut u128).write_unaligned((from.add(i) as *const u128).read_unaligned()) };
        i += STEP;
        if i >= n {
            return n;
        }
        rarely();
    }
}
#[inline(never)]
pub unsafe fn digits(v: V, to: *mut u8) -> usize {
    if abi::is_int(v) {
        return unsafe { num::int(v as i32 as i64, to) };
    }
    let b = num::Buf::of(f64::from_bits(v));
    let s = b.get();
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), to, s.len()) };
    s.len()
}
/// How many characters `put` writes at most, or `TOO_LONG` for what it can't write.
#[inline(always)]
pub fn most(vm: Vm, v: V) -> usize {
    if !is_ref(v) {
        num::ROOM
    } else if vm.shape(v as R) == shape::STR1 {
        len(vm, v as R)
    } else {
        TOO_LONG
    }
}
/// A string with all of these, which `put` can write and which have at most `most` characters.
#[inline(always)]
fn write(vm: Vm, parts: impl Iterator<Item = V>, most: usize) -> R {
    fill(vm, most, |to| parts.fold(0, |n, v| n + unsafe { put(vm, v, to.add(n)) }))
}
/// A string of at most `most` characters, which something writes that then says how many there are.
#[inline(always)]
fn fill(vm: Vm, most: usize, put: impl FnOnce(*mut u8) -> usize) -> R {
    let room = (STR_DATA as usize + most + STEP).next_multiple_of(8) as u32;
    let r = gc::alloc(vm, room);
    let to = vm.at(r + STR_DATA);
    let n = put(to);
    unsafe { (to.add(n) as *mut u64).write_unaligned(0) };
    if n < 2 {
        let c = vm.get::<u8>(r + STR_DATA) as u16;
        // It may be one that keeps its memory.
        text::head(vm, r, shape::STR1, 2);
        gc::shrink(vm, r, room, 0);
        return if n == 0 { abi::BLANK } else { text::one(vm, c) };
    }
    text::head(vm, r, shape::STR1, n);
    gc::shrink(vm, r, room, abi::str_size(n as u32));
    r
}
/// An array's elements with a separator between them, if they are plain text and numbers.
pub fn list(vm: Vm, a: R, by: R) -> Option<R> {
    let (n, p) = (len(vm, a) as u32, vm.w(a + ARR_STORE));
    // What is written for an element. Those that are missing count as nothing.
    let text = |v: V| if is_ref(v) && nullish(v) || v == EMPTY { abi::reference(abi::BLANK) } else { v };
    macro_rules! list {
        ($most:expr, $put:expr) => {{
            let by = abi::reference(by);
            let mut all = n as usize * most(vm, by);
            for i in 0..n {
                all += $most(i);
                if all > abi::MAX_LEN as usize {
                    return None;
                }
            }
            let one = is_ref(by) && len(vm, by as R) == 1;
            let c = vm.get::<u8>(by as R + STR_DATA);
            Some(fill(vm, all, |to| {
                let mut at = 0;
                for i in 0..n {
                    if i > 0 && one {
                        unsafe { *to.add(at) = c };
                        at += 1;
                    } else if i > 0 {
                        at += unsafe { put(vm, by, to.add(at)) };
                    }
                    at += unsafe { $put(i, to.add(at)) };
                }
                at
            }))
        }};
    }
    match vm.shape(a) {
        shape::ARR_I32 => {
            let at = |i: u32| vm.get::<i32>(p + 4 * i);
            list!(|i| num::width(at(i)), |i, to| num::int(at(i) as i64, to))
        }
        shape::ARR_REF => {
            let at = |i: u32| text(abi::reference(vm.w(p + 4 * i)));
            list!(|i| most(vm, at(i)), |i, to| put(vm, at(i), to))
        }
        shape::ARR_F64 | shape::ARR_ANY | shape::ARR_ANYI => {
            let at = |i: u32| text(vm.d(p + 8 * i));
            list!(|i| most(vm, at(i)), |i, to| put(vm, at(i), to))
        }
        _ => None,
    }
}
pub fn node(vm: Vm, a: R, b: R, n: usize, wide: bool) -> R {
    let r = gc::alloc(vm, ROPE_SIZE);
    vm.set_d(r, shape::ROPE as u64);
    vm.set_w(r + STR_LEN, n as u32);
    vm.set_w(r + WIDE, wide as u32);
    vm.set_w(r + ROPE_LEFT, a);
    vm.set_w(r + ROPE_RIGHT, b);
    r
}
/// The rope that a long string becomes when a piece of at most `most` characters is added to its end.
#[inline(always)]
fn append(vm: Vm, a: R, most: usize, piece: impl Iterator<Item = V> + Clone) -> R {
    let n = len(vm, a);
    if vm.shape(a) != shape::ROPE || vm.w(a + ROPE_RIGHT) == 0 {
        // Text that something has just looked at, or that hasn't grown before.
        let b = write(vm, piece, most);
        return node(vm, flat(vm, a), b, n + len(vm, b), is_wide(vm, a));
    }
    let (mut left, mut t) = (vm.w(a + ROPE_LEFT), vm.w(a + ROPE_RIGHT));
    if vm.shape(t) == shape::ELEM_RAW4 {
        return append_wide(vm, a, false, most, piece);
    }
    if vm.shape(t) != shape::ELEM_RAW8 || vm.w(t + END) as usize != n || n - len(vm, left) + most + STEP > 8 * vm.w(t + ELEM_CAP) as usize {
        (left, t) = buffer(vm, a, most);
    }
    let r = node(vm, left, t, n, vm.w(a + WIDE) != 0);
    let mut to = n - len(vm, left);
    for v in piece {
        to += unsafe { put(vm, v, vm.at(t + ELEM_DATA).add(to)) };
    }
    let n = (len(vm, left) + to) as u32;
    vm.set_w(t + END, n);
    vm.set_w(r + STR_LEN, n);
    r
}
/// A new buffer for the end of a rope, and what comes before it.
#[inline(never)]
fn buffer(vm: Vm, a: R, most: usize) -> (R, R) {
    let (left, right) = (vm.w(a + ROPE_LEFT), vm.w(a + ROPE_RIGHT));
    // A short right half moves into the buffer. One that is a buffer already is full, or other text has grown there.
    let (left, old, last) = match vm.shape(right) {
        shape::STR1 if len(vm, right) <= PIECE => (left, abi::reference(right), len(vm, right)),
        shape::ELEM_RAW8 => (a, abi::reference(abi::BLANK), 8 * vm.w(right + ELEM_CAP) as usize),
        _ => (a, abi::reference(abi::BLANK), 0),
    };
    let need = len(vm, old as R) + most + STEP;
    let bytes = (2 * (last + need)).min(LARGE).max(need).next_multiple_of(8);
    let t = gc::alloc(vm, ELEM_DATA + bytes as u32);
    vm.set_d(t, shape::ELEM_RAW8 as u64);
    vm.set_w(t + ELEM_CAP, bytes as u32 / 8);
    vm.set_w(t + END, len(vm, a) as u32);
    unsafe { put(vm, old, vm.at(t + ELEM_DATA)) };
    (left, t)
}

/// Like `put`, with two bytes for each character, and also for characters given by their numbers.
#[inline]
unsafe fn put_wide(vm: Vm, v: V, to: *mut u16) -> usize {
    let widen = |s: &[u8]| s.iter().enumerate().for_each(|(i, &c)| unsafe { *to.add(i) = c as u16 });
    if v >> 32 == abi::TAG_CODE >> 32 {
        unsafe { *to = v as u16 };
        return 1;
    }
    if !is_ref(v) {
        let mut b = [0; num::ROOM];
        let n = unsafe { digits(v, b.as_mut_ptr()) };
        widen(&b[..n]);
        return n;
    }
    let t = text::view(vm, v as R);
    match t {
        Text::One(s) => widen(s),
        Text::Two(s) => unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), to, s.len()) },
    }
    t.len()
}
/// The same as `append`, for text that needs two bytes for a character near its end. If nothing else uses the rope, it
/// just becomes longer.
#[inline(never)]
pub fn append_wide(vm: Vm, a: R, own: bool, most: usize, piece: impl Iterator<Item = V>) -> R {
    let n = len(vm, a);
    let (mut left, mut t) = if vm.shape(a) == shape::ROPE { (vm.w(a + ROPE_LEFT), vm.w(a + ROPE_RIGHT)) } else { (a, 0) };
    let last = if t != 0 && vm.shape(t) == shape::ELEM_RAW4 { 4 * vm.w(t + ELEM_CAP) as usize } else { 0 };
    let full = last == 0 || vm.w(t + END) as usize != n || 2 * (n - len(vm, left) + most) > last;
    if full {
        let bytes = (2 * last + 4 * most).clamp(64, LARGE).max(2 * most).next_multiple_of(8);
        left = a;
        t = gc::alloc(vm, ELEM_DATA + bytes as u32);
        vm.set_d(t, shape::ELEM_RAW4 as u64);
        vm.set_w(t + ELEM_CAP, bytes as u32 / 4);
        vm.set_w(t + END, n as u32);
    }
    let r = if own && !full { a } else { node(vm, left, t, n, true) };
    let mut to = n - len(vm, left);
    for v in piece {
        rarely();
        to += unsafe { put_wide(vm, v, (vm.at(t + ELEM_DATA) as *mut u16).add(to)) };
    }
    let n = (len(vm, left) + to) as u32;
    vm.set_w(t + END, n);
    vm.set_w(r + STR_LEN, n);
    r
}
/// Are the last characters of a text in a buffer for two bytes, but none of them needs two?
pub fn narrow(vm: Vm, r: R) -> bool {
    const ENOUGH: usize = 48;
    if vm.shape(r) != shape::ROPE || vm.w(r + ROPE_RIGHT) == 0 || vm.shape(vm.w(r + ROPE_RIGHT)) != shape::ELEM_RAW4 {
        return true;
    }
    let n = len(vm, r) - len(vm, vm.w(r + ROPE_LEFT));
    let s = unsafe { core::slice::from_raw_parts(vm.at(vm.w(r + ROPE_RIGHT) + ELEM_DATA) as *const u16, n) };
    n >= ENOUGH && s[n - 1] < 256 && s[n - ENOUGH..].iter().fold(0, |x, &c| x | c) < 256
}

pub fn concat(vm: Vm, a: R, b: R) -> Res<R> {
    let (n, m) = (len(vm, a), len(vm, b));
    if m == 0 {
        return Ok(text::whole(vm, a));
    }
    if n == 0 {
        return Ok(text::whole(vm, b));
    }
    let parts = [abi::reference(a), abi::reference(b)];
    if vm.shape(b) == shape::STR1 && m <= PIECE && n + m <= abi::MAX_LEN as usize {
        if vm.shape(a) == shape::STR1 && n + m <= FLAT {
            return Ok(write(vm, parts.into_iter(), n + m));
        }
        return Ok(append(vm, a, m, core::iter::once(parts[1])));
    }
    other(vm, a, b)
}
#[inline(never)]
fn other(vm: Vm, a: R, b: R) -> Res<R> {
    let (n, m) = (len(vm, a), len(vm, b));
    if n + m > abi::MAX_LEN as usize {
        return vm.range_error("Invalid string length");
    }
    let wide = is_wide(vm, a) || is_wide(vm, b);
    if m > PIECE || n + m > FLAT && !wide {
        return Ok(node(vm, a, b, n + m, wide));
    }
    let b = flat(vm, b);
    if n + m > FLAT {
        return Ok(append_wide(vm, a, false, m, core::iter::once(abi::reference(b))));
    }
    let a = flat(vm, a);
    if !wide {
        return Ok(text::joined(vm, &[text::view(vm, a), text::view(vm, b)]));
    }
    let r = text::blank(vm, n + m, true);
    let to = vm.at(r + STR_DATA) as *mut u16;
    unsafe {
        put_wide(vm, abi::reference(a), to);
        put_wide(vm, abi::reference(b), to.add(n));
    }
    Ok(r)
}

/// One of the arguments that compiled code left in the VM.
#[inline(always)]
pub fn part(vm: Vm, i: usize) -> V {
    vm.d(at::ARGS + 8 * i as u32)
}
/// Joins the first so many arguments: strings, numbers, and other things that have a fixed text.
pub fn join(vm: Vm, n: usize) -> Res<R> {
    let part = move |i: usize| part(vm, i);
    let a = part(0);
    if n == 1 {
        return crate::ops::to_str(vm, a);
    }
    let (first, mut rest) = (most(vm, a), 0);
    for i in 1..n {
        rest += most(vm, part(i));
        rarely();
    }
    // What is longer than all that is added to it will probably go on growing.
    if first + rest <= FLAT || first + rest <= PIECE && first <= FLAT.max(rest) {
        return Ok(write(vm, (0..n).map(part), first + rest));
    }
    if rest <= PIECE && is_ref(a) && text::is(vm, a as R) && len(vm, a as R) + rest <= abi::MAX_LEN as usize {
        return Ok(append(vm, a as R, rest, (1..n).map(part)));
    }
    one_by_one(vm, n)
}
#[inline(never)]
fn one_by_one(vm: Vm, n: usize) -> Res<R> {
    let mut parts = [abi::UNDEF as V; at::NARGS as usize];
    (0..n).for_each(|i| parts[i] = part(vm, i));
    let mut a = crate::ops::to_str(vm, parts[0])?;
    for &v in &parts[1..n] {
        let b = crate::ops::to_str(vm, v)?;
        a = concat(vm, a, b)?;
    }
    Ok(a)
}

pub fn is_wide(vm: Vm, r: R) -> bool {
    match vm.shape(r) {
        shape::ROPE => vm.w(r + WIDE) != 0,
        s => s == shape::STR2,
    }
}
/// Writes out a rope, and gives the string with its text.
pub fn write_out(vm: Vm, r: R) -> R {
    if vm.w(r + ROPE_RIGHT) == 0 {
        return vm.w(r + ROPE_LEFT);
    }
    let (n, wide) = (len(vm, r), vm.w(r + WIDE) != 0);
    let to = text::blank(vm, n, wide);
    // Filled from the end, since text usually grows to the right.
    let mut end = n;
    let mut fill = |t: Text| {
        end -= t.len();
        let at = to + STR_DATA + ((end as u32) << wide as u32);
        match t {
            Text::One(s) if !wide => unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), vm.at(at), s.len()) },
            Text::Two(s) => unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), vm.at(at) as *mut u16, s.len()) },
            Text::One(s) => s.iter().enumerate().for_each(|(i, &c)| vm.set(at + 2 * i as u32, c as u16)),
        }
    };
    let mut work = alloc::vec![r];
    while let Some(mut x) = work.pop() {
        while vm.shape(x) == shape::ROPE {
            let (a, b) = (vm.w(x + ROPE_LEFT), vm.w(x + ROPE_RIGHT));
            if b != 0 && vm.shape(b) == shape::ELEM_RAW8 {
                // As much of the buffer as belongs to this rope.
                fill(Text::One(unsafe { core::slice::from_raw_parts(vm.at(b + ELEM_DATA), len(vm, x) - len(vm, a)) }));
            } else if b != 0 && vm.shape(b) == shape::ELEM_RAW4 {
                fill(Text::Two(unsafe { core::slice::from_raw_parts(vm.at(b + ELEM_DATA) as *const u16, len(vm, x) - len(vm, a)) }));
            } else if b != 0 {
                work.push(a);
                x = b;
                continue;
            }
            x = a;
        }
        fill(text::view(vm, x));
    }
    vm.set_w(r + ROPE_LEFT, to);
    vm.set_w(r + ROPE_RIGHT, 0);
    vm.barrier(r);
    to
}
