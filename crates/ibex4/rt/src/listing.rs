//! Copying and listing all properties of an object at once.
//!
//! @ref LLP 0038#4-values-and-objects — a name has the same home in every object, so an object is copied word by word

use crate::array;
use crate::dict;
use crate::map;
use crate::object::{self, ACCESSOR, EXTRA, HIDDEN, LENT, Place, Prop, READ_ONLY};
use crate::ops;
use crate::text;
use crate::vm::*;
use alloc::vec::Vec;
use ibex4_abi::{self as abi, ARR_STORE, Kind, sh, shape};

// ----- copying -----
/// What stands for the list of names to leave out when the program assigns, so that its own setters may run.
pub const ASSIGN: R = 1;
const PLANS: usize = 256;

/// How to copy everything from objects of one shape to objects of another, once that has been done the long way.
#[derive(Clone, Default)]
pub struct Plan {
    to: u32,
    from: u32,
    skip: R,
    /// The shape that the other object gets.
    new: u32,
    /// The words that are at the same place in both.
    words: u64,
    /// Other properties, where one of the two objects has them in its extra storage.
    rest: Vec<(Place, Place)>,
    /// Slots of extra storage that the new shape has.
    extras: u32,
}
fn slot(to: u32, from: u32, skip: R) -> usize {
    (to.wrapping_mul(0x9E37_79B1) >> 8 ^ from.wrapping_mul(29) ^ skip >> 3) as usize % PLANS
}
/// Copies what a plan says. False if there's none, or if a value doesn't fit where the last one did. Then what has been
/// written is either in places that the shape says are free, or will be written again.
#[inline]
fn quick(vm: Vm, to: R, from: R, skip: R) -> bool {
    let (a, b) = (vm.shape(to), vm.shape(from));
    let Some(p) = vm.s().copies.get(slot(a, b, skip)) else { return false };
    if p.to != a || p.from != b || p.skip != skip {
        return false;
    }
    if !p.rest.is_empty() {
        object::make_room(vm, to, p.extras);
        for &(x, y) in &p.rest {
            let x = x.get(vm, from);
            if !y.put(vm, to, if is_ref(x) { x } else { number(x).to_bits() }) {
                return false;
            }
        }
    }
    let mut w = p.words;
    while w != 0 {
        let k = w.trailing_zeros();
        if k & 1 == 0 && w >> k & 2 != 0 {
            vm.set_d(to + 4 * k, vm.d(from + 4 * k));
            w &= !(3 << k);
        } else {
            vm.set_w(to + 4 * k, vm.w(from + 4 * k));
            w &= w - 1;
        }
    }
    vm.set_w(to, p.new);
    vm.barrier(to);
    true
}
fn ordinary(vm: Vm, s: u32) -> bool {
    vm.get::<u8>(record(s) + sh::FLAGS) == 1
}
/// Remembers what copying did to an object that had some shape before. Setters and read-only properties further up are
/// looked for only now: no program can reach a prototype, so none can change one later. Once one can, whatever changes a
/// prototype has to empty `State.copies`, and forget the steps that places in the program remember (`object::set_here`).
fn plan(vm: Vm, old: u32, to: R, from: R, skip: R, list: &[Prop]) {
    let (b, new) = (vm.shape(from), vm.shape(to));
    if !ordinary(vm, old) || !ordinary(vm, new) {
        return;
    }
    let proto = object::proto(vm, to);
    let mut p = Plan { to: old, from: b, skip, new, extras: object::extras(vm, new), ..Default::default() };
    for x in list {
        if skip == ASSIGN && !matches!(proto, 0 | abi::EMPTY) && object::lookup(vm, proto, x.name).is_some_and(|s| s.attrs & (READ_ONLY | ACCESSOR) != 0) {
            return;
        }
        let Some(y) = object::prop(vm, new, x.name) else { return };
        if (x.at | y.at) & EXTRA != 0 {
            p.rest.push((Place::of(vm, x), Place::of(vm, &y)));
        } else {
            let (off, store, _) = object::home(vm, x.name);
            p.words |= (if store.size() == 8 { 3 } else { 1 }) << (off / 4);
        }
    }
    let all = &mut vm.s().copies;
    if all.is_empty() {
        all.resize(PLANS, Plan::default());
    }
    all[slot(old, b, skip)] = p;
}
/// Copies what a pattern hasn't taken: neither under one of these names nor with a key from the other list.
pub fn copy_rest(vm: Vm, to: R, from: V, skip: R, keys: R) -> Res<()> {
    let n = vm.w(skip + abi::ARR_LEN);
    let mut names: Vec<R> = (0..n).map(|i| vm.w(vm.w(skip + ARR_STORE) + 4 * i)).collect();
    for i in 0..array::len(vm, keys) {
        // Names are never thrown away.
        names.push(object::key(vm, array::at(vm, keys, i))?);
    }
    if is_ref(from) && dict::is(vm, from as R) && dict::is(vm, to) {
        // Nothing runs when all of a table is copied.
        copy_props(vm, to, from, 0)?;
        names.iter().for_each(|&k| dict::delete(vm, to, dict::key_of(vm, k)));
        return Ok(());
    }
    // One name can stand for a list, and be remembered.
    if let [k] = names[..] {
        return copy_props(vm, to, from, k);
    }
    let all = array::refs(vm, shape::ARR_REF, &names);
    if is_ref(from) && !nullish(from) { copy(vm, to, from, all, false) } else { Ok(()) }
}
/// Copies every property that a spread sees, except those in a list, or one with this name.
pub fn copy_props(vm: Vm, to: R, from: V, skip: R) -> Res<()> {
    if !is_ref(from) || nullish(from) || quick(vm, to, from as R, skip) {
        return Ok(());
    }
    copy(vm, to, from, skip, true)
}
/// The same, one property at a time. How that went is only worth remembering if the list can come `again`.
fn copy(vm: Vm, to: R, from: V, skip: R, again: bool) -> Res<()> {
    let (r, define) = (from as R, skip != ASSIGN);
    let symbol = vm.s().names.iterator;
    if symbol != 0 && object::is_plain(vm, r) && object::own(vm, r, symbol).is_some() {
        let x = object::get(vm, from, symbol)?;
        object::set(vm, abi::reference(to), symbol, x, define)?;
    }
    let one = skip > ASSIGN && text::is(vm, skip);
    let skipped = |name: R| if one { skip == name } else { skip > ASSIGN && (0..vm.w(skip + abi::ARR_LEN)).any(|i| vm.w(vm.w(skip + ARR_STORE) + 4 * i) == name) };
    // Into a table that is still empty. Only a definition can put this one name there.
    let fresh = dict::is(vm, to) && vm.extra(to) == abi::NO_TABLE && (define || !object::has_own(vm, r, vm.s().names.proto));
    if dict::is(vm, r) && dict::is(vm, to) && skip <= ASSIGN {
        let t = vm.extra(r);
        if fresh {
            let new = map::copy(vm, t);
            vm.set_extra(to, new);
            return Ok(());
        }
        map::each(vm, t, |e| if define { dict::put(vm, to, vm.d(e), vm.d(e + map::VALUE)) } else { dict::assign(vm, to, vm.d(e), vm.d(e + map::VALUE)) });
        return Ok(());
    }
    match vm.kind(r) {
        Kind::Object | Kind::Function => {
            // Nothing here changes the object, unless it has a getter, or the other one has a setter.
            if let Some(list) = object::listed(vm, r).filter(|l| l.iter().all(|p| p.at & ACCESSOR == 0)) {
                if fresh {
                    let t = map::new_table(vm, (list.len() as u32).max(2).next_power_of_two());
                    vm.set_extra(to, t);
                    for &p in list.iter().filter(|p| !skipped(p.name)) {
                        dict::add(vm, to, dict::key_of(vm, p.name), object::value_of(vm, r, p).unwrap());
                    }
                    return Ok(());
                }
                let (old, shape) = (vm.shape(to), vm.shape(r));
                let list: Vec<Prop> = list.iter().copied().filter(|p| !skipped(p.name)).collect();
                for &p in &list {
                    let x = if vm.shape(r) == shape {
                        object::value_of(vm, r, p).unwrap()
                    } else if object::own(vm, r, p.name).is_some() {
                        object::get(vm, from, p.name)?
                    } else {
                        continue;
                    };
                    object::set(vm, abi::reference(to), p.name, x, define)?;
                }
                if again && vm.shape(r) == shape {
                    plan(vm, old, to, r, skip, &list);
                }
                return Ok(());
            }
            for p in object::names(vm, r) {
                if p.at & HIDDEN != 0 || skipped(p.name) || object::own(vm, r, p.name).is_none() {
                    continue;
                }
                let x = object::get(vm, from, p.name)?;
                object::set(vm, abi::reference(to), p.name, x, define)?;
            }
        }
        kind => {
            let some = skip > ASSIGN && vm.w(skip + abi::ARR_LEN) != 0;
            for i in 0..object::positions(vm, r) {
                // A setter can have taken some away.
                let there = kind != Kind::Arr || i < array::len(vm, r) && array::raw(vm, r, i) != EMPTY;
                if there && !(some && skipped(object::number_name(vm, i as i32))) {
                    let k = (i as f64).to_bits();
                    let x = ops::get_elem(vm, from, k)?;
                    ops::set_elem(vm, abi::reference(to), k, x, define)?;
                }
            }
            for p in object::added_names(vm, r) {
                if p.at & HIDDEN == 0 && !skipped(p.name) {
                    let x = object::get(vm, from, p.name)?;
                    object::set(vm, abi::reference(to), p.name, x, define)?;
                }
            }
        }
    }
    Ok(())
}

// ----- listing -----
pub const KEYS: u32 = 0;
pub const VALUES: u32 = 1;
pub const ENTRIES: u32 = 2;

/// `Object.keys(v)`, or `values` or `entries`. `made` says how the array stores its elements, and in its second byte how
/// the pairs in it do.
pub fn list(vm: Vm, v: V, what: u32, made: u32) -> Res<R> {
    let item = |k: &dyn Fn() -> R, x: V| match what {
        KEYS => abi::reference(k()),
        VALUES => x,
        _ => abi::reference(array::of(vm, made >> 8, &[abi::reference(k()), x])),
    };
    if is_ref(v) && dict::is(vm, v as R) {
        let t = vm.extra(v as R);
        let out = array::new(vm, made & 255, vm.w(t + abi::TABLE_LIVE), 0);
        // Whole numbers come first, by size. The largest are keys as text.
        let large = vm.s().large;
        let number = |k: V| if !is_ref(k) { Some(k as u32) } else if large { object::index(vm, k as R) } else { None };
        let mut nums: Vec<(u32, R)> = Vec::new();
        map::each(vm, t, |e| if let Some(n) = number(vm.d(e)) { nums.push((n, e)) });
        nums.sort_unstable();
        for (i, &(n, e)) in nums.iter().enumerate() {
            array::put(vm, out, i as u32, item(&|| if is_ref(vm.d(e)) { vm.w(e) } else { object::number_name(vm, n as i32) }, vm.d(e + map::VALUE)));
        }
        let mut i = nums.len() as u32;
        if what == KEYS && made & 255 == shape::ARR_REF {
            let p = vm.w(out + ARR_STORE);
            map::each(vm, t, |e| {
                if number(vm.d(e)).is_none() {
                    vm.set_w(p + 4 * i, vm.w(e));
                    i += 1;
                }
            });
            if i > 0 {
                vm.barrier(p - abi::ELEM_DATA);
            }
            return Ok(out);
        }
        map::each(vm, t, |e| {
            if number(vm.d(e)).is_none() {
                array::put(vm, out, i, item(&|| vm.w(e), vm.d(e + map::VALUE)));
                i += 1;
            }
        });
        return Ok(out);
    }
    if let Some(list) = if is_ref(v) { object::listed(vm, v as R) } else { None } {
        if what == KEYS || list.iter().all(|p| p.at & ACCESSOR == 0) {
            let n = list.len() as u32;
            if what == KEYS && matches!(made & 255, shape::ARR_REF) {
                let out = array::with_room(vm, shape::ARR_REF, n, 0);
                let p = vm.w(out + ARR_STORE);
                list.iter().enumerate().for_each(|(i, x)| vm.set_w(p + 4 * i as u32, x.name));
                return Ok(out);
            }
            let out = array::new(vm, made & 255, n, 0);
            for (i, &p) in list.iter().enumerate() {
                let x = if what == KEYS { 0 } else { object::value_of(vm, v as R, p).unwrap() };
                array::put(vm, out, i as u32, item(&|| p.name, x));
            }
            return Ok(out);
        }
    }
    let names = object::key_list(vm, v)?;
    let out = array::new(vm, made & 255, 0, names.len() as u32);
    for n in names {
        // A getter can have removed it.
        if what != KEYS && object::is_plain(vm, v as R) && object::own(vm, v as R, n).is_none() {
            continue;
        }
        let x = if what == KEYS { 0 } else { object::get(vm, v, n)? };
        array::push(vm, out, item(&|| n, x));
    }
    Ok(out)
}
/// How many names `Object.keys` would list.
pub fn count(vm: Vm, v: V) -> Res<i32> {
    if is_ref(v) && dict::is(vm, v as R) {
        return Ok(vm.w(vm.extra(v as R) + abi::TABLE_LIVE) as i32);
    }
    if let Some(list) = if is_ref(v) { object::listed(vm, v as R) } else { None } {
        return Ok(list.len() as i32);
    }
    if is_ref(v) && vm.kind(v as R) == Kind::Arr && vm.extra(v as R) == 0 {
        let a = v as R;
        return Ok((0..array::len(vm, a)).filter(|&i| array::raw(vm, a, i) != EMPTY).count() as i32);
    }
    Ok(object::key_list(vm, v)?.len() as i32)
}
/// Every name that `for (k in v)` visits, as an array.
pub fn for_in(vm: Vm, v: V) -> Res<R> {
    if nullish(v) {
        return Ok(array::with_room(vm, shape::ARR_REF, 0, 0));
    }
    let plain = is_ref(v) && object::is_plain(vm, v as R);
    let mut o = if plain { object::proto(vm, v as R) } else { 0 };
    while o != 0 && o != abi::EMPTY && object::listed(vm, o).is_some_and(|l| l.is_empty()) {
        o = object::proto(vm, o);
    }
    if o == 0 || o == abi::EMPTY {
        return list(vm, v, KEYS, shape::ARR_REF);
    }
    let mut out = object::key_list(vm, v)?;
    while o != 0 && o != abi::EMPTY {
        for p in object::names(vm, o) {
            if p.at & (HIDDEN | LENT) == 0 && !out.contains(&p.name) {
                out.push(p.name);
            }
        }
        o = object::proto(vm, o);
    }
    Ok(array::refs(vm, shape::ARR_REF, &out))
}
