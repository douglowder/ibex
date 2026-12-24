//! What methods of arrays do with whole stretches of elements: they look for one, several at a time, and move and copy
//! the others without looking at them.
//!
//! @ref LLP 0038#8-built-ins — built-ins that compiled code calls directly

use crate::array::{self, copy_to, grow, how, len, place, with_room};
use crate::vm::*;
use crate::{gc, ops, text};
use core::arch::aarch64::*;
use ibex4_abi::{self as abi, ARR_LEN, ARR_STORE, ELEM_CAP, ELEM_DATA, Kind, NO_STORE, STR_LEN, Store, shape};

/// When the first elements go, so many bytes that stay are moved. If there are more, the storage starts later instead.
const FAR: usize = 256;

fn store(vm: Vm, a: R) -> Store {
    how(vm.shape(a)).1
}
fn found(i: Option<usize>) -> i32 {
    i.map_or(-1, |i| i as i32)
}

// ----- searching -----
/// Where the first of so many words is that passes a test, from a position on, looking at 16 together. Like the next
/// function, it reads up to 64 bytes past the end.
#[inline(always)]
unsafe fn first4(p: *const u32, n: usize, mut i: usize, same: impl Fn(uint32x4_t) -> uint32x4_t) -> Option<usize> {
    while i < n {
        let m = unsafe {
            let at = |k| vreinterpretq_u16_u32(same(vld1q_u32(p.add(i + k))));
            let (a, b) = (vuzp1q_u16(at(0), at(4)), vuzp1q_u16(at(8), at(12)));
            let all = vreinterpretq_u16_u8(vuzp1q_u8(vreinterpretq_u8_u16(a), vreinterpretq_u8_u16(b)));
            vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(all)))
        };
        if m != 0 {
            return Some(i + m.trailing_zeros() as usize / 4).filter(|&i| i < n);
        }
        i += 16;
    }
    None
}
/// The same for words of eight bytes, looking at eight together.
#[inline(always)]
unsafe fn first8(p: *const u64, n: usize, mut i: usize, same: impl Fn(uint64x2_t) -> uint64x2_t) -> Option<usize> {
    while i < n {
        let m = unsafe {
            let at = |k| vreinterpretq_u32_u64(same(vld1q_u64(p.add(i + k))));
            let (a, b) = (vuzp1q_u32(at(0), at(2)), vuzp1q_u32(at(4), at(6)));
            let all = vuzp1q_u16(vreinterpretq_u16_u32(a), vreinterpretq_u16_u32(b));
            vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(all)))
        };
        if m != 0 {
            return Some(i + m.trailing_zeros() as usize / 8).filter(|&i| i < n);
        }
        i += 8;
    }
    None
}
/// Where a whole number or a reference comes among others, or -1. A string that isn't the only one with its text has
/// to be looked for by its text.
pub fn find4(vm: Vm, a: R, x: u32, from: i32) -> i32 {
    let n = len(vm, a);
    let x = unsafe { vdupq_n_u32(x) };
    found(unsafe { first4(vm.at(vm.w(a + ARR_STORE)) as *const u32, n as usize, place(from as i64, n) as usize, |v| vceqq_u32(v, x)) })
}
/// Where a number comes in an array of numbers or of anything. `nan` says whether NaN is like itself.
pub fn find_num(vm: Vm, a: R, x: f64, from: i32, nan: bool) -> i32 {
    let n = len(vm, a);
    let (p, n, i) = (vm.at(vm.w(a + ARR_STORE)) as *const u64, n as usize, place(from as i64, n) as usize);
    unsafe {
        if x.is_nan() {
            // There is only one NaN, and it's no reference.
            let x = vdupq_n_u64(f64::NAN.to_bits());
            return if nan { found(first8(p, n, i, |v| vceqq_u64(v, x))) } else { -1 };
        }
        let x = vdupq_n_f64(x);
        found(first8(p, n, i, |v| vceqq_f64(vreinterpretq_f64_u64(v), x)))
    }
}
/// Where a text comes. The string is in one piece.
pub fn find_text(vm: Vm, a: R, x: R, from: i32) -> i32 {
    let (refs, n) = (store(vm, a) == Store::Ref, len(vm, a));
    if refs && x < abi::NO_TABLE {
        return find4(vm, a, x, from);
    }
    let (m, i) = (vm.w(x + STR_LEN), place(from as i64, n));
    let same = |r: R| r == x || vm.w(r + STR_LEN) == m && text::is(vm, r) && text::eq(vm, r, x);
    let p = vm.w(a + ARR_STORE);
    let at = if refs {
        (i..n).find(|&i| same(vm.w(p + 4 * i)))
    } else {
        (i..n).find(|&i| is_ref(vm.d(p + 8 * i)) && same(vm.d(p + 8 * i) as R))
    };
    found(at.map(|i| i as usize))
}
/// Where any value comes in any array. With `like`, NaN is like itself and a missing element like `undefined`.
pub fn find(vm: Vm, a: R, x: V, from: i32, like: bool) -> i32 {
    let n = len(vm, a);
    if vm.kind(a) != Kind::Arr || like && x == UNDEF {
        let i = place(from as i64, n);
        let same = |i| if like { ops::same_value_zero(vm, array::at(vm, a, i), x) } else { ops::strict_eq(vm, array::raw(vm, a, i), x) };
        return found((i..n).find(|&i| same(i)).map(|i| i as usize));
    }
    let (_, store, int) = how(vm.shape(a));
    if !is_ref(x) {
        let k = if number(x) == 0.0 { Some(0) } else { int32(x) };
        return match (store, k) {
            (Store::I32, Some(k)) => find4(vm, a, k as u32, from),
            (Store::F64, _) => find_num(vm, a, number(x), from, like),
            (Store::Any, Some(k)) if int => find8(vm, a, abi::int(k), from),
            (Store::Any, _) if !int => find_num(vm, a, number(x), from, like),
            _ => -1,
        };
    }
    match store {
        _ if text::is(vm, x as R) && store != Store::I32 && store != Store::F64 => find_text(vm, a, text::flat(vm, x as R), from),
        Store::Ref => find4(vm, a, x as R, from),
        Store::Any => find8(vm, a, x, from),
        _ => -1,
    }
}
fn find8(vm: Vm, a: R, x: V, from: i32) -> i32 {
    let n = len(vm, a);
    let x = unsafe { vdupq_n_u64(x) };
    found(unsafe { first8(vm.at(vm.w(a + ARR_STORE)) as *const u64, n as usize, place(from as i64, n) as usize, |v| vceqq_u64(v, x)) })
}
/// Where a value comes last among so many elements.
pub fn find_last(vm: Vm, a: R, x: V, n: u32) -> i32 {
    let p = vm.w(a + ARR_STORE);
    let text = is_ref(x) && text::is(vm, x as R) && x as R >= abi::NO_TABLE;
    let i = match vm.shape(a) {
        shape::ARR_I32 => match int32(x).or((!is_ref(x) && number(x) == 0.0).then_some(0)) {
            Some(k) => (0..n).rev().find(|&i| vm.get::<i32>(p + 4 * i) == k),
            None => None,
        },
        shape::ARR_REF if is_ref(x) && !text => (0..n).rev().find(|&i| vm.w(p + 4 * i) == x as R),
        shape::ARR_F64 if !is_ref(x) => (0..n).rev().find(|&i| vm.get::<f64>(p + 8 * i) == number(x)),
        _ => (0..n).rev().find(|&i| ops::strict_eq(vm, array::raw(vm, a, i), x)),
    };
    found(i.map(|i| i as usize))
}

// ----- moving -----
/// Moves bytes, of which there are a multiple of four, to a lower position.
#[inline]
unsafe fn down(from: *const u8, to: *mut u8, n: usize) {
    unsafe {
        if n > FAR || n < 8 {
            return if n == 4 { (to as *mut u32).write((from as *const u32).read()) } else { core::ptr::copy(from, to, n) };
        }
        if n < 16 {
            let (a, b) = ((from as *const u64).read_unaligned(), (from.add(n - 8) as *const u64).read_unaligned());
            (to as *mut u64).write_unaligned(a);
            return (to.add(n - 8) as *mut u64).write_unaligned(b);
        }
        // What is read last might be written over first.
        let (last, mut i) = (vld1q_u8(from.add(n - 16)), 0);
        while i + 16 < n {
            vst1q_u8(to.add(i), vld1q_u8(from.add(i)));
            i += 16;
        }
        vst1q_u8(to.add(n - 16), last);
    }
}
/// The same to a higher position.
#[inline]
unsafe fn up(from: *const u8, to: *mut u8, n: usize) {
    unsafe {
        if n > FAR || n < 16 {
            return core::ptr::copy(from, to, n);
        }
        let (first, mut i) = (vld1q_u8(from), n);
        while i > 16 {
            i -= 16;
            vst1q_u8(to.add(i), vld1q_u8(from.add(i)));
        }
        vst1q_u8(to, first);
    }
}
/// Moves any number of bytes, wherever to.
#[inline]
pub unsafe fn slide(from: *const u8, to: *mut u8, n: usize) {
    unsafe {
        match n {
            0..16 => core::ptr::copy(from, to, n),
            _ if (to as usize) < from as usize => down(from, to, n),
            _ => up(from, to, n),
        }
    }
}
/// Drops elements from the front of an array that has more than those.
fn drop_first(vm: Vm, a: R, k: u32) {
    let (n, p, z) = (len(vm, a) - k, vm.w(a + ARR_STORE), store(vm, a).size());
    let bytes = (n * z) as usize;
    if bytes > FAR && p >= abi::HEAP {
        let e = gc::advance(vm, p - ELEM_DATA, k * z);
        vm.set_w(a + ARR_STORE, e + ELEM_DATA);
    } else {
        // Safe for the collector, as below: the storage still holds only what it held.
        unsafe { down(vm.at(p + k * z), vm.at(p), bytes) };
    }
    vm.set_w(a + ARR_LEN, n);
}
/// Lets an array start with so many more elements, which are zero for now.
fn add_first(vm: Vm, a: R, k: u32) {
    let (n, p, z) = (len(vm, a), vm.w(a + ARR_STORE), store(vm, a).size());
    let e = gc::retreat(vm, p - ELEM_DATA, k * z).unwrap_or_else(|| {
        // In front there's as much room as there are elements, and behind them half as much for who adds there too.
        let front = n + k;
        let q = array::storage(vm, vm.w(p - ELEM_DATA), front + n + n / 2, z, front + n);
        unsafe { core::ptr::copy_nonoverlapping(vm.at(p), vm.at(q + front * z), (n * z) as usize) };
        gc::advance(vm, q - ELEM_DATA, n * z)
    });
    unsafe { core::ptr::write_bytes(vm.at(e + ELEM_DATA), 0, (k * z) as usize) };
    vm.set_w(a + ARR_STORE, e + ELEM_DATA);
    vm.barrier(a);
    vm.set_w(a + ARR_LEN, n + k);
}
/// Removes the first element of an array that has one.
pub fn shift(vm: Vm, a: R) {
    drop_first(vm, a, 1);
}
/// Takes elements out of an array and leaves room for so many others. What is in that room is one or another of the
/// old elements. Gives the position.
pub fn splice(vm: Vm, a: R, at: i32, cut: i32, room: u32) -> u32 {
    let n = len(vm, a);
    let at = place(at as i64, n);
    let cut = cut.clamp(0, (n - at) as i32) as u32;
    let (z, m) = (store(vm, a).size(), n - cut + room);
    if at == 0 && room == 0 && cut > 0 {
        drop_first(vm, a, cut);
        return 0;
    }
    if at == 0 && room > cut && (n * z) as usize > FAR && n < abi::MAX_LEN / 4 {
        add_first(vm, a, room - cut);
        return 0;
    }
    let p = if m > n { grow(vm, a, m) } else { vm.w(a + ARR_STORE) };
    let (from, to, bytes) = (vm.at(p + (at + cut) * z), vm.at(p + (at + room) * z), ((n - at - cut) * z) as usize);
    if room < cut {
        unsafe { down(from, to, bytes) };
    } else if room > cut {
        unsafe { up(from, to, bytes) };
    }
    vm.set_w(a + ARR_LEN, m);
    at
}
/// The elements that `splice` takes out for the same position and number.
pub fn cut(vm: Vm, a: R, at: i32, cut: i32, s: u32) -> R {
    let n = len(vm, a);
    let at = place(at as i64, n);
    array::part(vm, a, at, at + cut.clamp(0, (n - at) as i32) as u32, s)
}
/// Two arrays one after the other in a new one, or just the first, with room for more.
pub fn concat(vm: Vm, a: R, b: R, room: u32, s: u32) -> R {
    let (n, m) = (len(vm, a), if b == 0 { 0 } else { len(vm, b) });
    let r = with_room(vm, s, n + m, n + m + room);
    copy_to(vm, a, 0, n, r, 0);
    if m > 0 {
        copy_to(vm, b, 0, m, r, n);
    }
    r
}
/// A new array with the elements of another, `undefined` for those that are missing, and room for some more.
pub fn spread(vm: Vm, a: R, more: u32, s: u32) -> R {
    let n = len(vm, a);
    let r = with_room(vm, s, n, n + more);
    copy_to(vm, a, 0, n, r, 0);
    let p = vm.w(r + ARR_STORE);
    match store(vm, r) {
        Store::Ref => (0..n).for_each(|i| if vm.w(p + 4 * i) == abi::EMPTY { vm.set_w(p + 4 * i, abi::UNDEF) }),
        Store::Any => (0..n).for_each(|i| if vm.d(p + 8 * i) == EMPTY { vm.set_d(p + 8 * i, UNDEF) }),
        _ => {}
    }
    r
}
/// Adds each element of another array. Those that are missing stay so.
pub fn add(vm: Vm, a: R, b: R) {
    let (n, m) = (len(vm, a), len(vm, b));
    let p = grow(vm, a, n + m);
    copy_to(vm, b, 0, m, a, n);
    vm.set_w(a + ARR_LEN, n + m);
    vm.barrier(p - ELEM_DATA);
}
pub fn reverse(vm: Vm, a: R) {
    let (p, n) = (vm.at(vm.w(a + ARR_STORE)), len(vm, a) as usize);
    match store(vm, a).size() {
        4 => unsafe { core::slice::from_raw_parts_mut(p as *mut u32, n) }.reverse(),
        _ => unsafe { core::slice::from_raw_parts_mut(p as *mut u64, n) }.reverse(),
    }
}
/// Ends an array that was given more room than it turned out to need.
pub fn trim(vm: Vm, a: R, n: u32) {
    let (p, z) = (vm.w(a + ARR_STORE), store(vm, a).size());
    let end = |k: u32| (p + k * z).next_multiple_of(8);
    vm.set_w(a + ARR_LEN, n);
    let cap = vm.w(p - ELEM_DATA + ELEM_CAP);
    let (new, old) = (end(n), end(cap));
    if vm.d(abi::vm::ALLOC) == vm.at(old) as u64 && p != NO_STORE {
        vm.set_d(abi::vm::ALLOC, vm.at(if n == 0 { p - ELEM_DATA } else { new }) as u64);
        if n == 0 {
            vm.set_w(a + ARR_STORE, NO_STORE);
            return;
        }
    } else if old - new >= 64 && n > 0 {
        gc::fill(vm, new, old - new);
    } else {
        return;
    }
    vm.set_w(p - ELEM_DATA + ELEM_CAP, n);
}

// ----- all of them -----
/// The largest of an array's numbers, or the smallest. NaN if there is one.
pub fn most(vm: Vm, a: R, min: bool) -> f64 {
    let (p, n) = (vm.at(vm.w(a + ARR_STORE)), len(vm, a) as usize);
    if n == 0 {
        return if min { f64::INFINITY } else { f64::NEG_INFINITY };
    }
    if vm.shape(a) == shape::ARR_I32 {
        let all = unsafe { core::slice::from_raw_parts(p as *const i32, n) };
        return if min { all.iter().copied().fold(i32::MAX, i32::min) } else { all.iter().copied().fold(i32::MIN, i32::max) } as f64;
    }
    let p = p as *const f64;
    unsafe {
        let pick = |x, y| if min { vminq_f64(x, y) } else { vmaxq_f64(x, y) };
        let mut all = [vdupq_n_f64(p.read()); 4];
        let mut i = 0;
        while i + 8 <= n {
            (0..4).for_each(|k| all[k] = pick(all[k], vld1q_f64(p.add(i + 2 * k))));
            i += 8;
        }
        let mut x = pick(pick(all[0], all[1]), pick(all[2], all[3]));
        while i < n {
            x = pick(x, vdupq_n_f64(p.add(i).read()));
            i += 1;
        }
        if min { vminvq_f64(x) } else { vmaxvq_f64(x) }
    }
}
/// Orders numbers by size. Returns false without doing it when one of them is NaN, whose place depends on the method.
pub fn sort(vm: Vm, a: R, down: bool) -> bool {
    let (p, n) = (vm.at(vm.w(a + ARR_STORE)), len(vm, a) as usize);
    if vm.shape(a) == shape::ARR_I32 {
        let all = unsafe { core::slice::from_raw_parts_mut(p as *mut i32, n) };
        if down { all.sort_unstable_by(|x, y| y.cmp(x)) } else { all.sort_unstable() }
        return true;
    }
    let all = unsafe { core::slice::from_raw_parts_mut(p as *mut f64, n) };
    let odd = all.iter().fold(0, |k, x| k | (x.is_nan() as u8) << 1 | (x.to_bits() == 1 << 63) as u8);
    if odd > 1 {
        return false;
    }
    let order = |x: &f64, y: &f64| if x < y { core::cmp::Ordering::Less } else if x > y { core::cmp::Ordering::Greater } else { core::cmp::Ordering::Equal };
    match (odd, down) {
        // 0 and -0 stay in the order in which they are.
        (1, false) => all.sort_by(order),
        (1, true) => all.sort_by(|x, y| order(y, x)),
        (_, false) => all.sort_unstable_by(order),
        (_, true) => all.sort_unstable_by(|x, y| order(y, x)),
    }
    true
}
