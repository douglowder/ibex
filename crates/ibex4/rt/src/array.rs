//! Arrays and typed arrays. An array's shape says how its elements are stored.

use crate::gc;
use crate::object::{load, save};
use crate::text;
use crate::vm::*;
use ibex4_abi::{self as abi, ARR_LEN, ARR_SIZE, ARR_STORE, ELEM_CAP, ELEM_DATA, Kind, NO_STORE, Store, TYPED_SIZES, shape, vm as at};

/// How the elements of an array with this shape are stored: the storage's shape, the format, and whether untyped
/// numbers are integers.
pub fn how(s: u32) -> (u32, Store, bool) {
    match s {
        shape::ARR_I32 => (shape::ELEM_RAW4, Store::I32, false),
        shape::ARR_F64 => (shape::ELEM_RAW8, Store::F64, false),
        shape::ARR_REF => (shape::ELEM_REF, Store::Ref, false),
        shape::ARR_ANYI => (shape::ELEM_ANY, Store::Any, true),
        _ => (shape::ELEM_ANY, Store::Any, false),
    }
}
/// An array with this many elements, all zero, and room for more. The caller fills it in.
pub fn new(vm: Vm, shape: u32, len: u32, cap: u32) -> R {
    let a = with_room(vm, shape, 0, cap.max(len));
    vm.set_w(a + ARR_LEN, len);
    a
}
/// Makes everything zero from a position up to the end of what was allocated there.
#[inline(always)]
fn clear(vm: Vm, from: R, end: R) {
    let (p, n, next) = (vm.at(from), end - from, vm.at(end) as u64);
    // Most often these are a few words, how many can't be foretold, and what comes after them is free.
    if n <= 64 && next == vm.d(at::ALLOC) && next + 64 <= vm.d(at::LIMIT) {
        unsafe { (p as *mut [u64; 8]).write_unaligned([0; 8]) };
    } else {
        unsafe { core::ptr::write_bytes(p, 0, n as usize) };
    }
}
/// The same, but what the first `len` elements are is left to the caller, who sees to it before anything can collect.
/// The room after them is zero.
#[inline]
pub fn with_room(vm: Vm, shape: u32, len: u32, cap: u32) -> R {
    let (shape, cap) = (if shape == 0 { shape::ARR_ANY } else { shape }, cap.max(len));
    if cap > abi::MAX_LEN {
        crate::sys::die("an array is too long");
    }
    let (s, store, _) = how(shape);
    let bytes = if cap == 0 { 0 } else { (ELEM_DATA + cap * store.size()).next_multiple_of(8) };
    // Storage that isn't large comes right after the array, because by the array's address the collector finds both.
    let near = bytes <= 4096;
    let a = gc::alloc(vm, ARR_SIZE + if near { bytes } else { 0 });
    vm.set_d(a, shape as u64);
    vm.set_w(a + ARR_LEN, 0);
    vm.set_w(a + ARR_STORE, NO_STORE);
    if cap > 0 {
        let e = if near { a + ARR_SIZE } else { gc::alloc(vm, bytes) };
        vm.set_d(e, s as u64);
        vm.set_d(e + ELEM_CAP, cap as u64);
        if len < cap {
            clear(vm, e + ELEM_DATA + len * store.size(), e + bytes);
        }
        vm.set_w(a + ARR_STORE, e + ELEM_DATA);
        vm.barrier(a);
    }
    vm.set_w(a + ARR_LEN, len);
    a
}
/// An array of constants, which are in the image as they're stored.
pub fn copy(vm: Vm, shape: u32, len: u32, from: u32) -> R {
    let a = with_room(vm, shape, len, 0);
    let size = how(shape).1.size() * len;
    unsafe { core::ptr::copy_nonoverlapping(vm.at(from), vm.at(vm.w(a + ARR_STORE)), size as usize) };
    a
}
/// An array with the same value everywhere.
pub fn filled(vm: Vm, shape: u32, len: u32, v: V) -> R {
    let a = with_room(vm, shape, len, 0);
    let (p, (_, store, int)) = (vm.w(a + ARR_STORE), how(vm.shape(a)));
    if len > 0 {
        save(vm, p, store, int, v);
        repeat(vm, p, store.size(), len);
        if matches!(store, Store::Ref | Store::Any) {
            vm.barrier(p - ELEM_DATA);
        }
    }
    a
}
/// Writes a value to every position from one up to another. All must be in bounds.
pub fn fill(vm: Vm, a: R, from: u32, to: u32, v: V) {
    if from < to {
        put(vm, a, from, v);
        let s = vm.shape(a);
        let size = if s >= shape::TYPED { TYPED_SIZES[(s - shape::TYPED) as usize] as u32 } else { how(s).1.size() };
        repeat(vm, vm.w(a + ARR_STORE) + from * size, size, to - from);
    }
}
/// Copies the first of so many elements to all the others.
fn repeat(vm: Vm, p: R, size: u32, n: u32) {
    let n = n as usize;
    unsafe {
        match size {
            1 => core::slice::from_raw_parts_mut(vm.at(p), n).fill(vm.get(p)),
            2 => core::slice::from_raw_parts_mut(vm.at(p) as *mut u16, n).fill(vm.get(p)),
            4 => core::slice::from_raw_parts_mut(vm.at(p) as *mut u32, n).fill(vm.get(p)),
            _ => core::slice::from_raw_parts_mut(vm.at(p) as *mut u64, n).fill(vm.get(p)),
        }
    }
}
/// Storage that is zero from some element on. Returns the position of its first element.
pub fn storage(vm: Vm, shape: u32, cap: u32, size: u32, from: u32) -> R {
    if cap > abi::MAX_LEN {
        crate::sys::die("an array is too long");
    }
    let n = (ELEM_DATA + cap * size).next_multiple_of(8);
    let e = gc::alloc(vm, n);
    vm.set_d(e, shape as u64);
    vm.set_d(e + ELEM_CAP, cap as u64);
    clear(vm, e + ELEM_DATA + from * size, e + n);
    e + ELEM_DATA
}
#[inline]
pub fn len(vm: Vm, a: R) -> u32 {
    vm.w(a + ARR_LEN)
}
/// Makes room for `need` elements. Returns the position of the first one.
pub fn grow(vm: Vm, a: R, need: u32) -> R {
    grow_by(vm, a, need, 0)
}
/// The same for a caller who writes the next few elements right away. If those are the first there's no more room than
/// they need.
fn grow_by(vm: Vm, a: R, need: u32, soon: u32) -> R {
    let p = vm.w(a + ARR_STORE);
    let cap = vm.w(p - ELEM_DATA + ELEM_CAP);
    if need <= cap {
        return p;
    }
    let (s, store, _) = how(vm.shape(a));
    let more = if soon == need { need } else { need.max(if cap < 64 { 2 * cap } else { cap + cap / 2 }).max(4) };
    let end = |cap: u32| (vm.at(p) as u64 + cap as u64 * store.size() as u64).next_multiple_of(8);
    let (old, new) = (end(cap), end(more));
    if vm.d(at::ALLOC) == old && new <= vm.d(at::LIMIT) {
        // What was made last can just become larger.
        let from = vm.at(p + cap * store.size());
        unsafe { core::ptr::write_bytes(from, 0, (new - from as u64) as usize) };
        vm.set_d(at::ALLOC, new);
        vm.set_w(p - ELEM_DATA + ELEM_CAP, more);
        return p;
    }
    let q = storage(vm, s, more, store.size(), len(vm, a) + soon);
    unsafe { core::ptr::copy_nonoverlapping(vm.at(p), vm.at(q), (len(vm, a) * store.size()) as usize) };
    vm.set_w(a + ARR_STORE, q);
    vm.barrier(a);
    q
}
/// An element that is in bounds, with a hole as `EMPTY`.
#[inline]
pub fn raw(vm: Vm, a: R, i: u32) -> V {
    let (s, p) = (vm.shape(a), vm.w(a + ARR_STORE));
    if s >= shape::TYPED {
        let k = (s - shape::TYPED) as usize;
        let at = p + i * TYPED_SIZES[k] as u32;
        return match k {
            0 => abi::int(vm.get::<i8>(at) as i32),
            1 | 2 => abi::int(vm.get::<u8>(at) as i32),
            3 => abi::int(vm.get::<i16>(at) as i32),
            4 => abi::int(vm.get::<u16>(at) as i32),
            5 => abi::int(vm.get(at)),
            6 => num(vm.w(at) as f64),
            7 => num(vm.get::<f32>(at) as f64),
            _ => num(vm.get(at)),
        };
    }
    let (_, store, _) = how(s);
    load(vm, p + i * store.size(), store)
}
/// `a[i]`.
pub fn at(vm: Vm, a: R, i: u32) -> V {
    if i >= len(vm, a) {
        return UNDEF;
    }
    let x = raw(vm, a, i);
    if x == EMPTY { UNDEF } else { x }
}
/// Writes an element that is in bounds.
#[inline]
pub fn put(vm: Vm, a: R, i: u32, v: V) {
    let (s, p) = (vm.shape(a), vm.w(a + ARR_STORE));
    if s >= shape::TYPED {
        let k = (s - shape::TYPED) as usize;
        let at = p + i * TYPED_SIZES[k] as u32;
        let x = number(v);
        match k {
            0 | 1 => vm.set(at, crate::num::int32(x) as u8),
            2 => vm.set(at, clamp(x)),
            3 | 4 => vm.set(at, crate::num::int32(x) as u16),
            5 | 6 => vm.set(at, crate::num::int32(x)),
            7 => vm.set(at, x as f32),
            _ => vm.set(at, x),
        }
        return;
    }
    let (_, store, int) = how(s);
    save(vm, p + i * store.size(), store, int, v);
    if matches!(store, Store::Ref | Store::Any) {
        vm.barrier(p - ELEM_DATA);
    }
}
pub fn clamp(x: f64) -> u8 {
    let r: f64;
    unsafe { core::arch::asm!("frintn {0:d}, {1:d}", out(vreg) r, in(vreg) x, options(pure, nomem, nostack)) };
    r as u8
}
#[inline]
pub fn push(vm: Vm, a: R, v: V) {
    let n = len(vm, a);
    if n >= vm.w(vm.w(a + ARR_STORE) - ELEM_DATA + abi::ELEM_CAP) {
        grow(vm, a, n + 1);
    }
    vm.set_w(a + ARR_LEN, n + 1);
    put(vm, a, n, v);
}
/// Puts arrays of two values each into an array, which has room for so many of them, from an element on. Finding the
/// values must not allocate.
pub fn put_pairs(vm: Vm, a: R, at: u32, shape: u32, n: u32, mut next: impl FnMut() -> [V; 2]) {
    const MOST: u32 = 64;
    let shape = if shape == 0 { shape::ARR_ANY } else { shape };
    let (s, store, int) = how(shape);
    let size = ARR_SIZE + ELEM_DATA + 2 * store.size();
    let mut i = 0;
    while i < n {
        // Several at once, one behind the other.
        let k = (n - i).min(MOST);
        let first = gc::alloc(vm, k * size);
        for r in (0..k).map(|j| first + j * size) {
            let e = r + ARR_SIZE;
            vm.set_d(r, shape as u64);
            vm.set_w(r + ARR_LEN, 2);
            vm.set_w(r + ARR_STORE, e + ELEM_DATA);
            vm.set_d(e, s as u64);
            vm.set_d(e + ELEM_CAP, 2);
            for (j, x) in (0..).zip(next()) {
                save(vm, e + ELEM_DATA + j * store.size(), store, int, x);
            }
        }
        (0..k).for_each(|j| put(vm, a, at + i + j, abi::reference(first + j * size)));
        i += k;
    }
    vm.set_w(a + ARR_LEN, at + n);
}
pub fn of(vm: Vm, shape: u32, items: &[V]) -> R {
    let a = with_room(vm, shape, items.len() as u32, 0);
    items.iter().enumerate().for_each(|(i, &v)| put(vm, a, i as u32, v));
    a
}
/// An array of the values that were put aside from a position on.
pub fn any(vm: Vm, base: usize) -> R {
    let items = &vm.s().temps[base..];
    let n = items.len() as u32;
    let a = with_room(vm, shape::ARR_ANY, n, 0);
    unsafe { core::ptr::copy_nonoverlapping(items.as_ptr(), vm.at(vm.w(a + ARR_STORE)) as *mut V, n as usize) };
    a
}
pub fn refs(vm: Vm, shape: u32, items: &[R]) -> R {
    let a = with_room(vm, if shape == 0 { shape::ARR_REF } else { shape }, items.len() as u32, 0);
    items.iter().enumerate().for_each(|(i, &r)| put(vm, a, i as u32, abi::reference(r)));
    a
}
/// `a[i] = v` anywhere, filling any gap with holes.
pub fn set_at(vm: Vm, a: R, i: u32, v: V) -> Res<()> {
    let n = len(vm, a);
    if vm.kind(a) == Kind::Typed {
        if i < n {
            put(vm, a, i, abi_num(vm, v)?);
        }
        return Ok(());
    }
    crate::frozen::elem(vm, a, i)?;
    if i >= abi::MAX_LEN {
        too_long();
    }
    if i >= n {
        grow(vm, a, i + 1);
        vm.set_w(a + ARR_LEN, i + 1);
        (n..i).for_each(|k| put(vm, a, k, EMPTY));
    }
    put(vm, a, i, v);
    Ok(())
}
fn abi_num(vm: Vm, v: V) -> Res<V> {
    crate::ops::to_number(vm, v).map(num)
}
pub fn set_len(vm: Vm, a: R, v: V) -> Res<()> {
    crate::frozen::length(vm, a)?;
    if is_ref(v) && crate::object::is_object(vm, v as R) {
        crate::ops::to_number(vm, v)?; // JavaScript asks an object twice.
    }
    let x = crate::ops::to_number(vm, v)?;
    let (n, m) = (len(vm, a), length(vm, x)?);
    if m > n {
        grow(vm, a, m);
        vm.set_w(a + ARR_LEN, m);
        (n..m).for_each(|k| put(vm, a, k, EMPTY));
    }
    vm.set_w(a + ARR_LEN, m);
    Ok(())
}
/// A length that the program asks for.
pub fn length(vm: Vm, x: f64) -> Res<u32> {
    if x < 0.0 || x > u32::MAX as f64 || x != crate::num::trunc(x) {
        return vm.range_error("Invalid array length");
    }
    if x > abi::MAX_LEN as f64 {
        too_long();
    }
    Ok(x as u32)
}
pub fn too_long() -> ! {
    crate::sys::unsupported("an array of more than 268435456 elements")
}
/// A result would have elements that were never set, and the compiler took it that it couldn't.
pub fn no_gaps() -> ! {
    crate::sys::unsupported("`map` over elements that were never set, as in `new Array(3).map(f)`,")
}
/// A callback made an array shorter that a method written in JavaScript was going through.
pub fn changed() -> ! {
    crate::sys::unsupported("a callback that changes the length of the array it's called for")
}
/// Such a method only writes to elements that are there, or right behind the last one.
pub fn put_next(vm: Vm, a: R, i: V, v: V) {
    if number(i) != len(vm, a) as f64 || vm.kind(a) != Kind::Arr {
        changed();
    }
    push(vm, a, v);
}
/// Copies part of an array into a new one. The positions must be in bounds and in order.
pub fn part(vm: Vm, a: R, from: u32, to: u32, s: u32) -> R {
    let n = to.max(from) - from;
    let b = with_room(vm, s, n, 0);
    copy_to(vm, a, from, n, b, 0);
    b
}
/// Copies so many elements from one array to a place in another, whether or not they are stored the same way there.
#[inline]
pub fn copy_to(vm: Vm, a: R, from: u32, n: u32, b: R, to: u32) {
    if vm.shape(a) != vm.shape(b) {
        return (0..n).for_each(|i| put(vm, b, to + i, raw(vm, a, from + i)));
    }
    let z = how(vm.shape(a)).1.size();
    let (p, q, bytes) = (vm.at(vm.w(a + ARR_STORE) + from * z), vm.at(vm.w(b + ARR_STORE) + to * z), (n * z) as usize);
    if bytes > 64 {
        return unsafe { core::ptr::copy_nonoverlapping(p, q, bytes) };
    }
    // Whole words of what are mostly few.
    (0..bytes / 8).for_each(|i| unsafe { (q as *mut u64).add(i).write_unaligned((p as *const u64).add(i).read_unaligned()) });
    if bytes % 8 != 0 {
        unsafe { (q.add(bytes - 4) as *mut u32).write_unaligned((p.add(bytes - 4) as *const u32).read_unaligned()) };
    }
}
/// Where a relative position lands: negative ones count from the end.
pub fn place(x: i64, len: u32) -> u32 {
    if x < 0 { (len as i64 + x).max(0) as u32 } else { x.min(len as i64) as u32 }
}
/// The characters of a string, as an array of strings.
pub fn chars(vm: Vm, s: R, made: u32) -> R {
    let a = new(vm, made, 0, text::len(vm, s) as u32);
    push_chars(vm, a, s);
    a
}
/// Adds each character of a string.
pub fn push_chars(vm: Vm, a: R, s: R) {
    let s = text::flat(vm, s);
    let t = text::view(vm, s);
    let n = len(vm, a);
    if let (text::Text::One(t), shape::ARR_REF) = (t, vm.shape(a)) {
        // Strings of one character are always there, so the collector needn't be told.
        let p = grow(vm, a, n + t.len() as u32) + 4 * n;
        t.iter().enumerate().for_each(|(i, &c)| vm.set_w(p + 4 * i as u32, abi::CHARS + ((c as u32) << abi::CHAR_SHIFT)));
        vm.set_w(a + ARR_LEN, n + t.len() as u32);
        return;
    }
    let mut i = 0;
    while i < t.len() {
        let (c, n) = t.point(i);
        i += n;
        let r = text::point(vm, c);
        push(vm, a, abi::reference(r));
    }
}
/// Adds each element of another array, and `undefined` for those that are missing. Leaves room for some more.
pub fn append(vm: Vm, a: R, b: R, more: u32) {
    let (n, m) = (len(vm, a), len(vm, b));
    let p = grow_by(vm, a, n + m + more, m);
    let q = vm.w(b + ARR_STORE);
    vm.set_w(a + ARR_LEN, n + m);
    if vm.shape(a) != vm.shape(b) {
        return (0..m).for_each(|i| put(vm, a, n + i, at(vm, b, i)));
    }
    match how(vm.shape(a)).1 {
        Store::I32 => unsafe { core::ptr::copy_nonoverlapping(vm.at(q), vm.at(p + 4 * n), 4 * m as usize) },
        Store::Ref => (0..m).for_each(|i| {
            let x = vm.w(q + 4 * i);
            vm.set_w(p + 4 * (n + i), if x == abi::EMPTY { abi::UNDEF } else { x });
        }),
        _ => (0..m).for_each(|i| {
            let x = vm.d(q + 8 * i);
            vm.set_d(p + 8 * (n + i), if x == EMPTY { UNDEF } else { x });
        }),
    }
    vm.barrier(p - ELEM_DATA);
}
/// Orders an array as text, if there's nothing but strings of one-byte characters in it.
pub fn sort_texts(vm: Vm, a: R) -> bool {
    if vm.shape(a) != shape::ARR_REF {
        return false;
    }
    let list = unsafe { core::slice::from_raw_parts_mut(vm.at(vm.w(a + ARR_STORE)) as *mut R, len(vm, a) as usize) };
    if list.iter().all(|r| (abi::CHARS..abi::BLANK).contains(r)) {
        // Those of one character lie in the same order.
        list.sort_unstable();
        return true;
    }
    if list.iter().any(|&r| vm.shape(r) != shape::STR1) {
        return false;
    }
    // Mostly the first eight characters decide.
    let of = |&r: &R| (vm.eight(text::first(vm, r)).swap_bytes(), r);
    let sort = |all: &mut [(u64, R)]| all.sort_unstable_by(|x, y| x.0.cmp(&y.0).then_with(|| text::compare(vm, x.1, y.1)));
    let mut few = [(0, 0); 64];
    if let Some(few) = few.get_mut(..list.len()) {
        few.iter_mut().zip(list.iter()).for_each(|(x, r)| *x = of(r));
        sort(few);
        list.iter_mut().zip(few).for_each(|(r, x)| *r = x.1);
    } else {
        let mut all: alloc::vec::Vec<(u64, R)> = list.iter().map(of).collect();
        sort(&mut all);
        list.iter_mut().zip(all).for_each(|(r, x)| *r = x.1);
    }
    true
}
/// A list of values that only Rust code has, kept where the collector looks until this is dropped.
pub struct Held {
    vm: Vm,
    from: usize,
    to: usize,
}
impl Held {
    pub fn new(vm: Vm) -> Held {
        let n = vm.s().temps.len();
        Held { vm, from: n, to: n }
    }
    /// Adds a value, when nothing that came later is still being held.
    pub fn push(&mut self, v: V) {
        self.vm.s().temps.push(v);
        self.to += 1;
    }
    pub fn len(&self) -> usize {
        self.to - self.from
    }
    pub fn at(&self, i: usize) -> V {
        self.vm.s().temps[self.from + i]
    }
    pub fn iter(&self) -> impl Iterator<Item = V> + '_ {
        (self.from..self.to).map(|i| self.vm.s().temps[i])
    }
}
impl Drop for Held {
    fn drop(&mut self) {
        self.vm.s().temps.truncate(self.from);
    }
}
/// Every value that a loop over something gives. For a `Map` those are arrays, and `pairs` is 256 times the shape they
/// should have: the one compiled code expects, or 0 if it never sees them.
pub fn items(vm: Vm, v: V, pairs: u32) -> Res<Held> {
    let from = vm.s().temps.len();
    let mut out = Held { vm, from, to: from };
    if is_ref(v) && vm.kind(v as R) == Kind::Set {
        crate::map::each(vm, vm.w(v as R + abi::MAP_TABLE), |e| vm.s().temps.push(vm.d(e)));
        out.to = vm.s().temps.len();
        return Ok(out);
    }
    if is_ref(v) && vm.kind(v as R) == Kind::Arr {
        out.to += len(vm, v as R) as usize;
        vm.s().temps.extend((0..len(vm, v as R)).map(|i| at(vm, v as R, i)));
        return Ok(out);
    }
    let it = crate::map::iterate(vm, v, 3 | pairs & !255, 0)?;
    while !crate::map::step(vm, it)? {
        let x = crate::map::item(vm, it);
        vm.s().temps.push(x);
        out.to += 1;
    }
    Ok(out)
}
pub fn new_typed(vm: Vm, s: u32, n: u32) -> R {
    let bytes = n as u64 * TYPED_SIZES[(s - shape::TYPED) as usize] as u64;
    let store = if n == 0 { NO_STORE } else { storage(vm, shape::ELEM_RAW8, bytes.div_ceil(8) as u32, 8, 0) };
    let a = gc::alloc(vm, ARR_SIZE);
    vm.set_d(a, s as u64);
    vm.set_w(a + ARR_LEN, n);
    vm.set_w(a + ARR_STORE, store);
    a
}
/// Orders a typed array by value, with -0 before 0 and NaN last.
pub fn sort_typed(vm: Vm, a: R) {
    let (at, n) = (vm.at(vm.w(a + ARR_STORE)), len(vm, a) as usize);
    macro_rules! sort {
        ($t:ty) => {
            unsafe { core::slice::from_raw_parts_mut(at as *mut $t, n) }.sort_unstable()
        };
        ($t:ty, float) => {
            unsafe { core::slice::from_raw_parts_mut(at as *mut $t, n) }.sort_unstable_by(|x, y| x.is_nan().cmp(&y.is_nan()).then(x.total_cmp(y)))
        };
    }
    if n < 2 {
        return;
    }
    match vm.shape(a) - shape::TYPED {
        0 => sort!(i8),
        1 | 2 => sort!(u8),
        3 => sort!(i16),
        4 => sort!(u16),
        5 => sort!(i32),
        6 => sort!(u32),
        7 => sort!(f32, float),
        _ => sort!(f64, float),
    }
}
