//! Typed arrays and buffers: how they are made, and what typed arrays do differently from ordinary ones.

use crate::array::{self, len, put, raw};
use crate::builtin::each;
use crate::fail::{self, Say};
use crate::num::int32;
use crate::ops::{to_number, truthy};
use crate::vm::*;
use crate::{builtin, gc, num, object, ops, sys, text};
use ibex4_abi::{self as abi, ARR_LEN, ARR_STORE, ELEM_BUFFER, ELEM_CAP, ELEM_DATA, Kind, MAX_LEN, NO_STORE, TYPED_NAMES, TYPED_OWNER, TYPED_SIZES, shape};

fn is(vm: Vm, r: R) -> bool {
    vm.kind(r) == Kind::Typed
}
fn size(vm: Vm, r: R) -> u32 {
    TYPED_SIZES[(vm.shape(r) - shape::TYPED) as usize] as u32
}
/// Zeroed storage for so many bytes.
fn bytes(vm: Vm, n: u32) -> R {
    let size = (ELEM_DATA + n).next_multiple_of(8);
    let e = gc::alloc(vm, size);
    vm.set_d(e, shape::ELEM_BYTES as u64);
    vm.set_d(e + ELEM_CAP, n as u64);
    unsafe { core::ptr::write_bytes(vm.at(e + ELEM_DATA), 0, (size - ELEM_DATA) as usize) };
    e
}
/// A typed array, or a buffer, over part of some storage, or over nothing.
fn view(vm: Vm, s: u32, e: R, from: u32, n: u32) -> R {
    let a = gc::alloc(vm, abi::TYPED_SIZE);
    vm.set_d(a, s as u64);
    vm.set_w(a + ARR_LEN, n);
    vm.set_w(a + ARR_STORE, if e == 0 { NO_STORE } else { e + ELEM_DATA + from });
    vm.set_d(a + TYPED_OWNER, e as u64);
    a
}
pub fn new(vm: Vm, s: u32, n: u32) -> R {
    let e = if n == 0 { 0 } else { bytes(vm, n * TYPED_SIZES[(s - shape::TYPED) as usize] as u32) };
    view(vm, s, e, 0, n)
}
/// The same elements from some position on.
pub fn sub(vm: Vm, r: R, from: u32, n: u32) -> R {
    view(vm, vm.shape(r), vm.w(r + TYPED_OWNER), offset(vm, r) + from * size(vm, r), n)
}
/// How many bytes of its storage come before a typed array.
pub fn offset(vm: Vm, r: R) -> u32 {
    match vm.w(r + TYPED_OWNER) {
        0 => 0,
        e => vm.w(r + ARR_STORE) - ELEM_DATA - e,
    }
}
/// The one buffer for what a typed array looks at.
pub fn buffer(vm: Vm, r: R) -> R {
    let mut e = vm.w(r + TYPED_OWNER);
    if e == 0 {
        e = bytes(vm, 0);
        vm.set_w(r + ARR_STORE, e + ELEM_DATA);
        vm.set_w(r + TYPED_OWNER, e);
        vm.barrier(r);
    }
    if vm.w(e + ELEM_BUFFER) == 0 {
        let n = vm.w(e + ELEM_CAP);
        if n > MAX_LEN {
            array::too_long();
        }
        let b = view(vm, shape::BUFFER, e, 0, n);
        vm.set_w(e + ELEM_BUFFER, b);
        vm.barrier(e);
    }
    vm.w(e + ELEM_BUFFER)
}
pub fn new_buffer(vm: Vm, n: u32) -> R {
    let e = bytes(vm, n);
    let b = view(vm, shape::BUFFER, e, 0, n);
    vm.set_w(e + ELEM_BUFFER, b);
    b
}
/// A copy of part of a buffer.
pub fn cut(vm: Vm, r: R, from: u32, to: u32) -> R {
    let n = to.max(from) - from;
    let b = new_buffer(vm, n);
    unsafe { core::ptr::copy_nonoverlapping(vm.at(vm.w(r + ARR_STORE) + from), vm.at(vm.w(b + ARR_STORE)), n as usize) };
    b
}
/// A position or a length, which can't be negative.
fn index(vm: Vm, v: V) -> Res<Option<i64>> {
    let k = num::integer(if v == UNDEF { 0.0 } else { to_number(vm, v)? });
    Ok((0..=9007199254740991).contains(&k).then_some(k))
}
pub fn bad_length<T>(vm: Vm, n: V) -> Res<T> {
    fail::fail(vm, fail::RANGE, &[Say::Text("Invalid typed array length: "), Say::Value(n)])
}
/// A buffer from what a program gives as its length.
pub fn buffer_of(vm: Vm, n: V, how: V) -> Res<R> {
    let k = index(vm, n)?.filter(|&n| n < 1 << 53);
    if how != UNDEF {
        sys::unsupported("options for `ArrayBuffer`");
    }
    match k {
        None => vm.range_error("Invalid array buffer length"),
        Some(k) if k > MAX_LEN as i64 => array::too_long(),
        Some(k) => Ok(new_buffer(vm, k as u32)),
    }
}
/// A typed array that looks at a buffer.
fn over(vm: Vm, s: u32, b: R, from: V, len: V) -> Res<R> {
    let k = (s - shape::TYPED) as usize;
    let (z, total) = (TYPED_SIZES[k] as i64, vm.w(b + ARR_LEN) as i64);
    let bad = |x: V| fail::fail(vm, fail::RANGE, &[Say::Text("Start offset "), Say::Value(x), Say::Text(" is outside the bounds of the buffer")]);
    let Some(at) = index(vm, from)? else { return bad(from) };
    if at % z != 0 {
        return fail::fail(vm, fail::RANGE, &[Say::Text("start offset of "), Say::Text(TYPED_NAMES[k]), Say::Text(" should be a multiple of "), Say::Value(abi::int(z as i32))]);
    }
    let n = if len == UNDEF {
        if total % z != 0 {
            return fail::fail(vm, fail::RANGE, &[Say::Text("byte length of "), Say::Text(TYPED_NAMES[k]), Say::Text(" should be a multiple of "), Say::Value(abi::int(z as i32))]);
        }
        if at > total {
            return bad(num(at as f64));
        }
        (total - at) / z
    } else {
        match index(vm, len)? {
            Some(n) if n <= total && at + n * z <= total => n,
            Some(n) => return bad_length(vm, num(n as f64)),
            None => return bad_length(vm, len),
        }
    };
    Ok(view(vm, s, vm.w(b + TYPED_OWNER), at as u32, n as u32))
}
/// A typed array from a length, from other values, or over a buffer.
pub fn from_values(vm: Vm, s: u32, v: V, from: V, len: V) -> Res<R> {
    if is_ref(v) && vm.kind(v as R) == Kind::Buffer {
        return over(vm, s, v as R, from, len);
    }
    if !is_ref(v) || nullish(v) || !object::is_object(vm, v as R) {
        let n = if v == UNDEF { 0.0 } else { to_number(vm, v)? };
        let k = num::integer(n);
        if k < 0 || k > 9007199254740991 {
            return bad_length(vm, num(n));
        }
        if k > MAX_LEN as i64 {
            array::too_long();
        }
        return Ok(new(vm, s, k as u32));
    }
    let r = v as R;
    if matches!(vm.kind(r), Kind::Arr | Kind::Typed) && plain(vm, r) {
        let t = new(vm, s, self::len(vm, r));
        copy(vm, r, t, 0);
        return Ok(t);
    }
    if !object::listed_by(vm, v) {
        sys::unsupported("a typed array made from something that isn't a list");
    }
    let list = array::items(vm, v, 0)?;
    let t = new(vm, s, list.len() as u32);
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
    let t = new(vm, vm.shape(r), n);
    unsafe { core::ptr::copy_nonoverlapping(vm.at(vm.w(r + abi::ARR_STORE) + from * z), vm.at(vm.w(t + abi::ARR_STORE)), (n * z) as usize) };
    t
}

// ----- methods called as values -----
pub fn map(vm: Vm, r: R, f: V, own: V) -> Res<R> {
    let out = new(vm, vm.shape(r), len(vm, r));
    each(vm, r, f, own, |i, _, y| {
        put(vm, out, i, num(to_number(vm, y)?));
        Ok(true)
    })?;
    Ok(out)
}
pub fn filter(vm: Vm, r: R, f: V, own: V) -> Res<R> {
    let (out, mut n) = (new(vm, vm.shape(r), len(vm, r)), 0);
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
/// What they and buffers have besides their methods and `length`.
pub fn get(vm: Vm, r: R, name: R) -> Option<V> {
    if builtin::ordinary(vm, name) {
        return None;
    }
    let t = text::text(vm, name);
    let is = |s: &'static str| t.same(text::Text::One(s.as_bytes()));
    if vm.kind(r) == Kind::Buffer {
        return match () {
            _ if is("byteLength") || is("maxByteLength") => Some(abi::int(len(vm, r) as i32)),
            _ if is("detached") || is("resizable") => Some(builtin::boolean_value(false)),
            _ => None,
        };
    }
    match () {
        _ if is("BYTES_PER_ELEMENT") => Some(abi::int(size(vm, r) as i32)),
        _ if is("byteLength") => Some(num(len(vm, r) as f64 * size(vm, r) as f64)),
        _ if is("byteOffset") => Some(num(offset(vm, r) as f64)),
        _ if is("buffer") => Some(abi::reference(buffer(vm, r))),
        _ => None,
    }
}
