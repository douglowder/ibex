//! Typed arrays: how they are made from other things, and what they do differently from ordinary arrays.

use crate::array::{self, len, put, raw};
use crate::builtin::each;
use crate::fail::{self, Say};
use crate::num::int32;
use crate::ops::{to_number, truthy};
use crate::vm::*;
use crate::{builtin, num, object, ops, sys, text};
use ibex4_abi::{self as abi, Kind, TYPED_SIZES, shape};

fn is(vm: Vm, r: R) -> bool {
    vm.kind(r) == Kind::Typed
}
fn size(vm: Vm, r: R) -> u32 {
    TYPED_SIZES[(vm.shape(r) - shape::TYPED) as usize] as u32
}
/// A typed array from a length or from other values.
pub fn from_values(vm: Vm, s: u32, v: V) -> Res<R> {
    if !is_ref(v) || nullish(v) || !object::is_object(vm, v as R) {
        let n = if v == UNDEF { 0.0 } else { to_number(vm, v)? };
        let k = num::integer(n);
        if k < 0 || k > 9007199254740991 {
            return fail::fail(vm, fail::RANGE, &[Say::Text("Invalid typed array length: "), Say::Value(num(n))]);
        }
        if k > abi::MAX_LEN as i64 {
            array::too_long();
        }
        return Ok(array::new_typed(vm, s, k as u32));
    }
    let r = v as R;
    if matches!(vm.kind(r), Kind::Arr | Kind::Typed) && plain(vm, r) {
        let t = array::new_typed(vm, s, len(vm, r));
        copy(vm, r, t, 0);
        return Ok(t);
    }
    if !object::listed_by(vm, v) {
        sys::unsupported("a typed array made from something that isn't a list");
    }
    let list = array::items(vm, v, 0)?;
    let t = array::new_typed(vm, s, list.len() as u32);
    for (i, x) in list.iter().enumerate() {
        put(vm, t, i as u32, num(to_number(vm, x)?));
    }
    Ok(t)
}
/// Are the elements stored as numbers, so that nothing has to be converted by functions of the program?
fn plain(vm: Vm, r: R) -> bool {
    is(vm, r) || matches!(vm.shape(r), shape::ARR_I32 | shape::ARR_F64)
}
/// Copies all elements of one array to a place in a typed array where they fit.
pub fn copy(vm: Vm, from: R, to: R, at: u32) {
    let (n, p, q) = (len(vm, from) as usize, vm.at(vm.w(from + abi::ARR_STORE)), vm.at(vm.w(to + abi::ARR_STORE) + at * size(vm, to)));
    fn go<S: Copy, D>(p: *const u8, q: *mut u8, n: usize, f: impl Fn(S) -> D) {
        let (p, q) = (p as *const S, q as *mut D);
        (0..n).for_each(|i| unsafe { q.add(i).write(f(p.add(i).read())) });
    }
    macro_rules! each_kind {
        ($s:ty, $int:expr) => {
            match vm.shape(to) - shape::TYPED {
                0 | 1 => go(p, q, n, |x: $s| $int(x) as u8),
                2 => go(p, q, n, |x: $s| array::clamp(x as f64)),
                3 | 4 => go(p, q, n, |x: $s| $int(x) as u16),
                5 | 6 => go(p, q, n, |x: $s| $int(x)),
                7 => go(p, q, n, |x: $s| x as f32),
                _ => go(p, q, n, |x: $s| x as f64),
            }
        };
    }
    match vm.shape(from) {
        s if s == vm.shape(to) => unsafe { crate::lists::slide(p, q, n * size(vm, to) as usize) },
        shape::ARR_I32 => each_kind!(i32, |x| x),
        shape::ARR_F64 => each_kind!(f64, int32),
        _ => (0..n as u32).for_each(|i| put(vm, to, at + i, raw(vm, from, i))),
    }
}
pub fn set(vm: Vm, r: R, from: V, at: i64) -> Res<()> {
    let fits = |n: u32| at >= 0 && at + n as i64 <= len(vm, r) as i64;
    let bad = || vm.range_error("offset is out of bounds");
    if at < 0 {
        return bad();
    }
    if is_ref(from) && matches!(vm.kind(from as R), Kind::Arr | Kind::Typed) && plain(vm, from as R) {
        if !fits(len(vm, from as R)) {
            return bad();
        }
        copy(vm, from as R, r, at as u32);
        return Ok(());
    }
    // This goes by a length and positions, not by what a loop would give.
    if nullish(from) {
        return fail::to_object(vm);
    }
    let n = if is_ref(from) { to_number(vm, object::get(vm, from, vm.s().names.length)?)? } else { 0.0 };
    let n = num::integer(n).clamp(0, u32::MAX as i64) as u32;
    if !fits(n) {
        return bad();
    }
    for i in 0..n {
        let x = ops::get_elem(vm, from, abi::int(i as i32))?;
        put(vm, r, at as u32 + i, num(to_number(vm, x)?));
    }
    Ok(())
}
/// A copy of a part.
pub fn part(vm: Vm, r: R, from: u32, to: u32) -> R {
    let (n, z) = (to.max(from) - from, size(vm, r));
    let t = array::new_typed(vm, vm.shape(r), n);
    unsafe { core::ptr::copy_nonoverlapping(vm.at(vm.w(r + abi::ARR_STORE) + from * z), vm.at(vm.w(t + abi::ARR_STORE)), (n * z) as usize) };
    t
}

// ----- methods called as values -----
pub fn map(vm: Vm, r: R, f: V, own: V) -> Res<R> {
    let out = array::new_typed(vm, vm.shape(r), len(vm, r));
    each(vm, r, f, own, |i, _, y| {
        put(vm, out, i, num(to_number(vm, y)?));
        Ok(true)
    })?;
    Ok(out)
}
pub fn filter(vm: Vm, r: R, f: V, own: V) -> Res<R> {
    let (out, mut n) = (array::new_typed(vm, vm.shape(r), len(vm, r)), 0);
    each(vm, r, f, own, |_, x, y| {
        if truthy(vm, y) {
            put(vm, out, n, x);
            n += 1;
        }
        Ok(true)
    })?;
    Ok(part(vm, out, 0, n))
}
pub fn with(vm: Vm, r: R, at: V, x: V) -> Res<R> {
    let (n, i) = (len(vm, r) as i64, num::integer(to_number(vm, at)?));
    let (i, x) = (if i < 0 { i + n } else { i }, to_number(vm, x)?);
    if i < 0 || i >= n {
        return vm.range_error("Invalid typed array index");
    }
    let out = part(vm, r, 0, n as u32);
    put(vm, out, i as u32, num(x));
    Ok(out)
}
/// What they have besides their methods and `length`.
pub fn get(vm: Vm, r: R, name: R) -> Option<V> {
    if builtin::ordinary(vm, name) {
        return None;
    }
    let t = text::text(vm, name);
    let is = |s: &'static str| t.same(text::Text::One(s.as_bytes()));
    if is("BYTES_PER_ELEMENT") {
        return Some(abi::int(size(vm, r) as i32));
    }
    is("byteLength").then(|| num(len(vm, r) as f64 * size(vm, r) as f64))
}
