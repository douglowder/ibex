//! Hash tables that remember the order things were added, for `Map`, `Set` and objects with many properties. Compiled
//! code looks at the first entry of a bucket itself, and goes over whole tables.
//!
//! A table is one object. Removing an entry leaves a gap, which says in place of a value how far it is to the next entry
//! at least. A full table is replaced by a new one and keeps its address,
//! so that an iteration in progress can follow.
//!
//! @ref LLP 0038#42-every-name-has-a-home — one layout for tables, shared with compiled code

use crate::array;
use crate::gc;
use crate::text;
use crate::vm::*;
use ibex4_abi::{
    self as abi, ENTRY_HASH, ENTRY_NEXT, ENTRY_SIZE, ENTRY_VALUE, ITER_AT, ITER_DONE, ITER_OVER, ITER_SIZE, ITER_WHAT, Kind, MAP_SIZE, MAP_TABLE, Store, TABLE_BUCKETS, TABLE_END, TABLE_LIVE, TABLE_MASK, TABLE_MOVED,
    shape,
};

/// Fields of an entry, after its key.
pub const VALUE: u32 = ENTRY_VALUE;
/// The key's hash. For an object's table, the property's attributes.
pub const ATTRS: u32 = ENTRY_HASH;

pub fn table_size(mask: u32) -> u32 {
    TABLE_BUCKETS + (mask + 1) * (4 + ENTRY_SIZE / 2)
}
/// Where the first entry is.
fn first(vm: Vm, t: R) -> u32 {
    TABLE_BUCKETS + 4 * (vm.w(t + TABLE_MASK) + 1)
}
#[inline(always)]
fn bucket(vm: Vm, t: R, h: u32) -> u32 {
    t + TABLE_BUCKETS + 4 * (h & vm.w(t + TABLE_MASK))
}
/// The entries that aren't gone, up to a place.
fn entries(vm: Vm, t: R, end: u32) -> impl Iterator<Item = u32> {
    between(vm, t, first(vm, t), end)
}
#[inline(always)]
fn between(vm: Vm, t: R, mut i: u32, end: u32) -> impl Iterator<Item = u32> {
    core::iter::from_fn(move || {
        while i < end {
            let e = t + i;
            if vm.d(e) != EMPTY {
                i += ENTRY_SIZE;
                return Some(e);
            }
            i += vm.w(e + VALUE);
        }
        None
    })
}
/// Where the next entry is, from a gap that isn't behind the last one. The gap learns how far that is, so whoever comes
/// here again and again while a table is emptied from the front doesn't have to go over all of its gaps.
pub fn skip(vm: Vm, t: R, i: u32) -> u32 {
    let (mut to, end) = (i, vm.w(t + TABLE_END));
    while to < end && vm.d(t + to) == EMPTY {
        to += vm.w(t + to + VALUE);
    }
    vm.set_w(t + i + VALUE, to - i);
    to
}
pub fn table_refs(vm: Vm, t: R, mut f: impl FnMut(V)) {
    f(abi::reference(vm.w(t + TABLE_MOVED)));
    each(vm, t, |e| {
        f(vm.d(e));
        f(vm.d(e + VALUE));
    });
}
/// A table for so many entries, which must be a power of two.
pub fn new_table(vm: Vm, cap: u32) -> R {
    let t = gc::alloc(vm, table_size(2 * cap - 1));
    vm.set_d(t, shape::TABLE as u64);
    vm.set_w(t + TABLE_MASK, 2 * cap - 1);
    let end = first(vm, t);
    vm.set_w(t + TABLE_END, end);
    // Nothing looks at entries that haven't been added.
    unsafe { core::ptr::write_bytes(vm.at(t + TABLE_LIVE), 0, (end - TABLE_LIVE) as usize) };
    t
}
/// Keys that are the same must look the same: whole numbers are integers, and strings are written out.
#[inline]
pub fn normal(vm: Vm, k: V) -> V {
    if is_ref(k) {
        return if vm.shape(k as R) == shape::ROPE { abi::reference(text::flat(vm, k as R)) } else { k };
    }
    match int32(k) {
        Some(n) => abi::int(n),
        None if number(k) == 0.0 => abi::int(0),
        None => k,
    }
}
pub fn hash(vm: Vm, k: V) -> u32 {
    if is_text(vm, k) { text::hash(vm, k as R) } else { abi::hash_key(k) }
}
fn is_text(vm: Vm, k: V) -> bool {
    is_ref(k) && matches!(vm.shape(k as R), shape::STR1 | shape::STR2)
}
/// The entry for a name, which is an atom, or for a key already in its normal form that isn't a string.
#[inline]
pub fn find(vm: Vm, t: R, k: V) -> Option<u32> {
    let mut i = vm.w(bucket(vm, t, hash(vm, k)));
    while i != 0 {
        if vm.d(t + i) == k {
            return Some(t + i);
        }
        i = vm.w(t + i + ENTRY_NEXT);
    }
    None
}
/// The same for any string, comparing contents. Entries of a `Map` or `Set` remember the hash of their key.
#[inline]
pub fn find_text(vm: Vm, t: R, k: R) -> Option<u32> {
    find_hashed(vm, t, k, text::hash(vm, k))
}
#[inline]
fn find_hashed(vm: Vm, t: R, k: R, h: u32) -> Option<u32> {
    let mut i = vm.w(bucket(vm, t, h));
    while i != 0 {
        let e = t + i;
        if vm.w(e + ENTRY_HASH) == h {
            let y = vm.d(e);
            if y == abi::reference(k) || is_text(vm, y) && text::same(vm, y as R, k) {
                return Some(e);
            }
        }
        i = vm.w(e + ENTRY_NEXT);
    }
    None
}
/// The entry in a `Map` or `Set`'s table for a key in its normal form, or 0.
#[inline]
pub fn find_any(vm: Vm, t: R, k: V) -> u32 {
    if is_text(vm, k) { find_text(vm, t, k as R) } else { find(vm, t, k) }.unwrap_or(0)
}
/// Adds an entry to a table that has room for it.
fn append(vm: Vm, t: R, k: V, h: u32) -> u32 {
    let i = vm.w(t + TABLE_END);
    let (e, b) = (t + i, bucket(vm, t, h));
    vm.set_d(e, k);
    vm.set_d(e + VALUE, 0);
    vm.set_w(e + ENTRY_NEXT, vm.w(b));
    vm.set_w(e + ENTRY_HASH, h);
    vm.set_w(b, i);
    vm.set_w(t + TABLE_END, i + ENTRY_SIZE);
    vm.set_w(t + TABLE_LIVE, vm.w(t + TABLE_LIVE) + 1);
    e
}
/// Make the same two-entry table as growing the shared empty table. The caller stores the value and applies the barrier.
#[inline]
pub fn first_entry(vm: Vm, k: V, h: u32) -> (R, R) {
    let t = new_table(vm, 2);
    (t, append(vm, t, k, h))
}

/// Adds a key that isn't there. Returns the table, which may be a new one, and the entry.
pub fn insert(vm: Vm, t: R, k: V) -> (R, u32) {
    insert_as(vm, t, k, hash(vm, k), false)
}
/// The same for a key whose hash is known, and a table whose entries may all remember theirs.
#[inline]
pub fn insert_as(vm: Vm, mut t: R, k: V, h: u32, hashed: bool) -> (R, u32) {
    let mask = vm.w(t + TABLE_MASK);
    if vm.w(t + TABLE_END) + ENTRY_SIZE > table_size(mask) {
        // Many objects never have more than two properties, and those that do often have many.
        let cap = (mask + 1) / 2;
        let more = if cap < 8 { cap * 4 } else { cap * 2 };
        let new = new_table(vm, if vm.w(t + TABLE_LIVE) * 4 > cap * 3 { more } else { cap.max(2) });
        // Those that don't keep their keys alive have a shape of their own.
        vm.set_w(new, vm.shape(t));
        let (start, mask) = (first(vm, new), vm.w(new + TABLE_MASK));
        let mut i = start;
        each(vm, t, |e| {
            let (k, w) = (vm.d(e), vm.w(e + ENTRY_HASH));
            let b = new + TABLE_BUCKETS + 4 * (if hashed { w } else { hash(vm, k) } & mask);
            vm.set_d(new + i, k);
            vm.set_d(new + i + VALUE, vm.d(e + VALUE));
            vm.set_w(new + i + ENTRY_NEXT, vm.w(b));
            vm.set_w(new + i + ENTRY_HASH, w);
            vm.set_w(b, i);
            i += ENTRY_SIZE;
        });
        vm.set_w(new + TABLE_END, i);
        vm.set_w(new + TABLE_LIVE, (i - start) / ENTRY_SIZE);
        give_way(vm, t, new);
        t = new;
    }
    let e = append(vm, t, k, h);
    vm.barrier(t);
    (t, e)
}
/// A table with the same entries. Places in a table are counted from its start, so mostly it's just copied.
pub fn copy(vm: Vm, t: R) -> R {
    if t == abi::NO_TABLE {
        return t;
    }
    let (end, live) = (vm.w(t + TABLE_END), vm.w(t + TABLE_LIVE));
    if end - first(vm, t) == live * ENTRY_SIZE {
        let new = gc::alloc(vm, table_size(vm.w(t + TABLE_MASK)));
        vm.set_d(new, shape::TABLE as u64);
        unsafe { core::ptr::copy_nonoverlapping(vm.at(t + TABLE_MASK), vm.at(new + TABLE_MASK), (end - TABLE_MASK) as usize) };
        vm.barrier(new);
        return new;
    }
    let mut new = new_table(vm, live.max(2).next_power_of_two());
    each(vm, t, |e| {
        let to;
        (new, to) = insert_as(vm, new, vm.d(e), vm.w(e + ENTRY_HASH), true);
        vm.set_d(to + VALUE, vm.d(e + VALUE));
    });
    new
}
/// Lets a table take the place of another. The old one looks as if it ended here, so whoever goes over it asks why.
fn give_way(vm: Vm, t: R, new: R) {
    if t == abi::NO_TABLE {
        return;
    }
    vm.set_w(t + TABLE_END, 0);
    vm.set_w(t + TABLE_MOVED, new);
    vm.barrier(t);
}
pub fn erase(vm: Vm, t: R, e: u32) {
    vm.set_d(e, EMPTY);
    vm.set_d(e + VALUE, ENTRY_SIZE as u64);
    vm.set_w(t + TABLE_LIVE, vm.w(t + TABLE_LIVE) - 1);
}
pub fn each(vm: Vm, t: R, f: impl FnMut(u32)) {
    entries(vm, t, vm.w(t + TABLE_END)).for_each(f);
}

// ----- `Map` and `Set` -----
pub fn new(vm: Vm, set: bool) -> R {
    for_some(vm, set, 0)
}
/// One that will probably get so many entries.
pub fn for_some(vm: Vm, set: bool, n: u32) -> R {
    let t = new_table(vm, n.clamp(8, 1024).next_power_of_two());
    let m = gc::object(vm, if set { shape::SET } else { shape::MAP }, 16);
    vm.set_w(m + MAP_TABLE, t);
    m
}
/// A `WeakMap` or a `WeakSet`. Nobody can ask how many entries it has, so what it says about that isn't kept right.
pub fn new_weak(vm: Vm, set: bool) -> R {
    let t = new_table(vm, 8);
    vm.set_w(t, shape::WEAK);
    let m = gc::object(vm, if set { shape::WEAK_SET } else { shape::WEAK_MAP }, 16);
    vm.set_w(m + MAP_TABLE, t);
    m
}
/// Can one of those have this as a key? Anyone can get the symbols that are shared at any time.
pub fn holds_weakly(vm: Vm, k: V) -> bool {
    is_ref(k) && if crate::symbol::is(vm, k as R) { vm.w(k as R + abi::SYM_SHARED) == 0 } else { crate::object::is_object(vm, k as R) }
}
/// Another `Map` or `Set` with the same entries.
pub fn twin(vm: Vm, m: R) -> R {
    let t = copy(vm, vm.w(m + MAP_TABLE));
    let new = gc::object(vm, vm.shape(m), 16);
    vm.set_w(new + MAP_TABLE, t);
    vm.set_w(new + MAP_SIZE, vm.w(m + MAP_SIZE));
    new
}
/// The entry for a key in its normal form, or 0.
#[inline]
pub fn find_in(vm: Vm, m: R, k: V) -> u32 {
    find_any(vm, vm.w(m + MAP_TABLE), k)
}
pub fn get(vm: Vm, m: R, k: V) -> Option<V> {
    match find_in(vm, m, normal(vm, k)) {
        0 => None,
        e => Some(vm.d(e + VALUE)),
    }
}
pub fn set(vm: Vm, m: R, k: V, v: V) {
    let k = normal(vm, k);
    match find_in(vm, m, k) {
        0 => add(vm, m, k, v),
        e => {
            vm.set_d(e + VALUE, v);
            vm.barrier(vm.w(m + MAP_TABLE));
        }
    }
}
/// Adds the elements of an array to a `Set`.
pub fn add_all(vm: Vm, m: R, a: R) {
    let ints = vm.shape(a) == shape::ARR_I32;
    // See LLP 0038.028 §2 — at most one insertion per input, with no table growth.
    let (n, t) = (vm.w(a + abi::ARR_LEN), vm.w(m + MAP_TABLE));
    if vm.w(t + TABLE_END) == first(vm, t) && n <= (vm.w(t + TABLE_MASK) + 1) / 2 {
        for i in 0..n {
            let k = if ints { abi::int(vm.get(vm.w(a + abi::ARR_STORE) + 4 * i)) } else { normal(vm, array::at(vm, a, i)) };
            let h = if !ints && is_text(vm, k) {
                let h = text::hash(vm, k as R);
                if find_hashed(vm, t, k as R, h).is_some() { continue; }
                h
            } else {
                let h = abi::hash_key(k);
                let mut at = vm.w(bucket(vm, t, h));
                while at != 0 && vm.d(t + at) != k {
                    at = vm.w(t + at + ENTRY_NEXT);
                }
                if at != 0 { continue; }
                h
            };
            let e = append(vm, t, k, h);
            vm.set_d(e + VALUE, UNDEF);
            vm.barrier(t);
        }
        vm.set_w(m + MAP_SIZE, vm.w(t + TABLE_LIVE));
        return;
    }
    for i in 0..vm.w(a + abi::ARR_LEN) {
        let k = if ints { abi::int(vm.get(vm.w(a + abi::ARR_STORE) + 4 * i)) } else { normal(vm, crate::array::at(vm, a, i)) };
        if !ints && is_text(vm, k) {
            set(vm, m, k, UNDEF);
            continue;
        }
        let (t, h) = (vm.w(m + MAP_TABLE), abi::hash_key(k));
        let mut at = vm.w(bucket(vm, t, h));
        while at != 0 && vm.d(t + at) != k {
            at = vm.w(t + at + ENTRY_NEXT);
        }
        if at == 0 {
            put(vm, m, k, h, UNDEF);
        }
    }
}
/// The same for a key in its normal form that isn't there yet.
pub fn add(vm: Vm, m: R, k: V, v: V) {
    put(vm, m, k, hash(vm, k), v);
}
#[inline]
fn put(vm: Vm, m: R, k: V, h: u32, v: V) {
    let (t, e) = insert_as(vm, vm.w(m + MAP_TABLE), k, h, true);
    vm.set_d(e + VALUE, v);
    vm.barrier(t);
    vm.set_w(m + MAP_SIZE, vm.w(m + MAP_SIZE) + 1);
    if t != vm.w(m + MAP_TABLE) {
        vm.set_w(m + MAP_TABLE, t);
        vm.barrier(m);
    }
}
pub fn delete(vm: Vm, m: R, k: V) -> bool {
    let e = find_in(vm, m, normal(vm, k));
    if e == 0 {
        return false;
    }
    erase(vm, vm.w(m + MAP_TABLE), e);
    vm.set_w(m + MAP_SIZE, vm.w(m + MAP_SIZE) - 1);
    true
}
pub fn clear(vm: Vm, m: R) {
    let new = new_table(vm, 8);
    let t = vm.w(m + MAP_TABLE);
    each(vm, t, |e| erase(vm, t, e));
    give_way(vm, t, new);
    vm.set_w(m + MAP_TABLE, new);
    vm.set_w(m + MAP_SIZE, 0);
    vm.barrier(m);
}
/// The table that a collection uses now, from one that it used before.
pub fn now(vm: Vm, mut t: R) -> R {
    while vm.w(t + TABLE_MOVED) != 0 {
        t = vm.w(t + TABLE_MOVED);
    }
    t
}
/// Where an iteration that has come this far in a table is in the one that the collection uses now.
pub fn spot(vm: Vm, mut t: R, mut at: u32) -> u32 {
    while at != ITER_DONE && vm.w(t + TABLE_MOVED) != 0 {
        // Only what was still there has moved.
        let n = entries(vm, t, at).count() as u32;
        t = vm.w(t + TABLE_MOVED);
        at = first(vm, t) + ENTRY_SIZE * n;
    }
    at
}

// ----- iterators -----
pub fn iterable(vm: Vm, v: V) -> bool {
    is_ref(v) && matches!(vm.kind(v as R), Kind::Map | Kind::Set | Kind::Arr | Kind::Typed | Kind::Str1 | Kind::Str2 | Kind::Rope | Kind::Iter | Kind::Generator)
}
/// An iterator over a collection. `what` is 0 for values, 1 for keys, 2 for pairs and 3 for what a loop gives,
/// plus 256 times the shape of the arrays that hold pairs. `name` is what the program calls it, or 0.
pub fn iterate(vm: Vm, v: V, what: u32, name: R) -> Res<R> {
    let kind = if is_ref(v) { vm.kind(v as R) } else { Kind::Free };
    let over = match kind {
        Kind::Map | Kind::Set => vm.w(v as R + MAP_TABLE),
        Kind::Arr | Kind::Typed => v as R,
        Kind::Str1 | Kind::Str2 | Kind::Rope => crate::array::chars(vm, v as R, shape::ARR_REF),
        Kind::Iter | Kind::Generator => return Ok(v as R),
        // Compiled code asks for a method like this first, wherever it can see that something goes over an object.
        Kind::Object if vm.s().names.iterator != 0 && crate::object::lookup(vm, v as R, vm.s().names.iterator).is_some() => {
            crate::sys::unsupported("going over an object with `[Symbol.iterator]` this way")
        }
        _ => return crate::fail::not_iterable(vm, v, name),
    };
    let what = if what & 3 == 3 { what & !3 | if kind == Kind::Map { 2 } else { 0 } } else { what };
    let it = gc::object(vm, shape::ITER, ITER_SIZE);
    vm.set_w(it + ITER_WHAT, what | (kind == Kind::Set) as u32 * 4);
    vm.set_w(it + ITER_AT, if vm.kind(over) == Kind::Table { first(vm, over) } else { 0 });
    vm.set_w(it + ITER_OVER, over);
    Ok(it)
}
/// Is this an iterator over a `Map` or a `Set`, and one that gives pairs?
pub fn over_table(vm: Vm, it: R) -> Option<(bool, bool)> {
    let what = vm.w(it + ITER_WHAT);
    (vm.kind(it) == Kind::Iter && vm.kind(vm.w(it + ITER_OVER)) == Kind::Table).then_some((what & 4 != 0, what & 3 == 2))
}
/// Another iterator that is where this one is.
pub fn fork(vm: Vm, it: R) -> R {
    let new = gc::object(vm, shape::ITER, ITER_SIZE);
    for at in [ITER_WHAT, ITER_AT, ITER_OVER] {
        vm.set_w(new + at, vm.w(it + at));
    }
    new
}
/// What an iterator says it is.
pub fn tag(vm: Vm, it: R) -> &'static str {
    if vm.kind(it) == Kind::Stream {
        return "AsyncGenerator";
    }
    match over_table(vm, it) {
        Some((set, _)) => if set { "Set Iterator" } else { "Map Iterator" },
        None if vm.kind(it) == Kind::Iter => "Array Iterator",
        None if crate::object::told(vm, it).2 == abi::FN_MATCHES => "RegExp String Iterator",
        None => "Generator",
    }
}
/// Moves to the next item. Returns whether there are no more.
pub fn step(vm: Vm, it: R) -> Res<bool> {
    if vm.kind(it) == Kind::Generator { resume(vm, it, UNDEF, 0) } else { Ok(next(vm, it)) }
}
/// Runs a generator until it next gives something or is finished. `mode` is 1 to throw what is sent, and 2 to return
/// it.
pub fn resume(vm: Vm, it: R, sent: V, mode: i32) -> Res<bool> {
    let code = crate::code(vm, vm.shape(it), (mode != 0) as u32);
    Ok(crate::unwind::run(vm, code, 0, UNDEF, &[abi::reference(it), sent, abi::int(mode)])? == TRUE)
}
/// Hands over what a loop over something gives, each as soon as it comes. An error with one ends the iteration, and
/// matters more than whatever goes wrong with that.
pub fn go_over(vm: Vm, v: V, mut take: impl FnMut(V) -> Res<()>) -> Res<()> {
    if is_ref(v) && vm.kind(v as R) == Kind::Arr {
        let mut i = 0;
        while i < vm.w(v as R + abi::ARR_LEN) {
            take(array::at(vm, v as R, i))?;
            i += 1;
        }
        return Ok(());
    }
    let it = iterate(vm, v, 3, 0)?;
    while !step(vm, it)? {
        if let Err(Thrown) = take(item(vm, it)) {
            if vm.kind(it) == Kind::Generator {
                let e = vm.d(abi::vm::EXC);
                let _ = resume(vm, it, UNDEF, 2);
                vm.set_d(abi::vm::EXC, e);
            }
            return Err(Thrown);
        }
    }
    Ok(())
}
/// What a generator gave last, or what it returned.
pub fn kept(vm: Vm, it: R, returned: bool) -> V {
    crate::object::nth(vm, it, returned as usize)
}
fn next(vm: Vm, it: R) -> bool {
    let (mut t, mut i) = (vm.w(it + ITER_OVER), vm.w(it + ITER_AT));
    let more = if vm.kind(t) != Kind::Table {
        i < vm.w(t + abi::ARR_LEN)
    } else {
        loop {
            if i < vm.w(t + TABLE_END) {
                if vm.d(t + i) != EMPTY {
                    break true;
                }
                i = skip(vm, t, i);
                continue;
            }
            if vm.w(t + TABLE_MOVED) == 0 || i == ITER_DONE {
                break false;
            }
            (t, i) = (now(vm, t), spot(vm, t, i));
            vm.set_w(it + ITER_OVER, t);
            vm.barrier(it);
        }
    };
    let size = if vm.kind(t) == Kind::Table { ENTRY_SIZE } else { 1 };
    vm.set_w(it + ITER_AT, if more { i + size } else { ITER_DONE });
    !more
}
/// Adds what an iterator over a `Map` or a `Set` still has to give to an array, and ends it. False if it's another kind.
pub fn drain(vm: Vm, a: R, it: R) -> bool {
    if over_table(vm, it).is_none() {
        return false;
    }
    let (t, w) = (vm.w(it + ITER_OVER), vm.w(it + ITER_WHAT));
    let from = spot(vm, t, vm.w(it + ITER_AT));
    vm.set_w(it + ITER_AT, ITER_DONE);
    if from != ITER_DONE {
        pour(vm, a, now(vm, t), w, from);
    }
    true
}
/// Adds everything in a `Map` or a `Set` to an array. `pairs` is 256 times the shape of the pairs of a `Map`.
pub fn spread(vm: Vm, a: R, m: R, pairs: u32) {
    let t = vm.w(m + MAP_TABLE);
    pour(vm, a, t, if vm.kind(m) == Kind::Set { 4 } else { 2 | pairs }, first(vm, t));
}
/// Adds the entries of a table from one on to an array. `w` says what of them, as in an iterator.
fn pour(vm: Vm, a: R, t: R, w: u32, at: u32) {
    let (len, n) = (array::len(vm, a), left(vm, t, at));
    array::grow(vm, a, len + n);
    lay_out(vm, a, len, t, w, at, n);
}
/// A new array of what an iteration still has to give that has come so far in a table, stored as its shape says and
/// with room for some more.
pub fn items(vm: Vm, t: R, at: u32, w: u32, s: u32, more: u32) -> R {
    let (at, t) = (spot(vm, t, at), now(vm, t));
    let n = left(vm, t, at);
    // The collector may look at the array before all pairs are there.
    let a = array::with_room(vm, s, if w & 3 == 2 { 0 } else { n }, n + more);
    lay_out(vm, a, 0, t, w, at, n);
    a
}
/// How many entries there are from one on.
fn left(vm: Vm, t: R, at: u32) -> u32 {
    if at == first(vm, t) { vm.w(t + TABLE_LIVE) } else { between(vm, t, at, vm.w(t + TABLE_END)).count() as u32 }
}
/// Puts what so many entries from one on have into an array, which has room for it, from an element on.
fn lay_out(vm: Vm, a: R, i: u32, t: R, w: u32, at: u32, n: u32) {
    let value = if w & 4 != 0 { 0 } else { VALUE };
    if w & 3 == 2 {
        let mut all = between(vm, t, at, vm.w(t + TABLE_END));
        return array::put_pairs(vm, a, i, w >> 8, n, || all.next().map_or([UNDEF; 2], |e| [vm.d(e), vm.d(e + value)]));
    }
    let from = if w & 3 == 0 { value } else { 0 };
    let (_, store, int) = array::how(vm.shape(a));
    let first = vm.w(a + abi::ARR_STORE);
    let p = first + i * store.size();
    match store {
        Store::I32 | Store::Ref => row(vm, t, at, n, from, |i, v| vm.set_w(p + 4 * i, v as u32)),
        Store::Any if int => row(vm, t, at, n, from, |i, v| vm.set_d(p + 8 * i, v)),
        Store::Any => row(vm, t, at, n, from, |i, v| vm.set_d(p + 8 * i, if is_ref(v) { v } else { number(v).to_bits() })),
        Store::F64 => row(vm, t, at, n, from, |i, v| vm.set_d(p + 8 * i, number(v).to_bits())),
    }
    vm.set_w(a + abi::ARR_LEN, i + n);
    if n > 0 {
        vm.barrier(first - abi::ELEM_DATA);
    }
}
/// Hands on what so many entries from one on have at some offset, each with its place among them.
#[inline(always)]
fn row(vm: Vm, t: R, at: u32, n: u32, from: u32, write: impl Fn(u32, V)) {
    let end = vm.w(t + TABLE_END);
    // An iterator that has ended is nowhere.
    if n == 0 || end - at > 2 * ENTRY_SIZE * n + 1024 {
        return between(vm, t, at, end).zip(0..n).for_each(|(e, i)| write(i, vm.d(e + from)));
    }
    // Nobody can foretell where the gaps are. What is written for one is replaced by what the next entry has.
    let (mut i, mut e) = (0, t + at);
    while i < n {
        write(i, vm.d(e + from));
        i += (vm.d(e) != EMPTY) as u32;
        e += ENTRY_SIZE;
    }
}
/// The item the last step found.
pub fn item(vm: Vm, it: R) -> V {
    if vm.kind(it) == Kind::Generator {
        return kept(vm, it, false);
    }
    let (t, i, w) = (vm.w(it + ITER_OVER), vm.w(it + ITER_AT), vm.w(it + ITER_WHAT));
    let (k, v) = if vm.kind(t) == Kind::Table {
        let e = t + i - ENTRY_SIZE;
        (vm.d(e), vm.d(if w & 4 != 0 { e } else { e + VALUE }))
    } else {
        (abi::int(i as i32 - 1), crate::array::at(vm, t, i - 1))
    };
    match w & 3 {
        0 => v,
        1 => k,
        _ => abi::reference(crate::array::of(vm, w >> 8, &[k, v])),
    }
}
