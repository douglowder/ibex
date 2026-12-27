//! Checks what a program makes its own objects from when it reads them back from JSON. The compiler takes it that a text
//! has what the program itself puts there: see `infer/adopt.rs`. If it hasn't, the program stops here.

use super::*;
use crate::{array, letters, ops, sys};
use alloc::collections::BTreeSet;
use ibex4_abi::adopt::*;

/// After so many objects and lists, remember which have been seen: the program may have put one into itself.
const PATIENCE: usize = 1000;

struct Walk {
    vm: Vm,
    /// Objects and lists to go through, with their roles.
    work: Vec<(R, u32)>,
    left: usize,
    seen: BTreeSet<(R, u32)>,
}

pub fn is_parsed(vm: Vm, r: R) -> bool {
    vm.kind_of(vm.shape(r)) == Kind::Object && info(vm, vm.shape(r)).parsed
}
fn is_list(vm: Vm, r: R) -> bool {
    vm.kind_of(vm.shape(r)) == Kind::Arr
}
/// The type that fields have for a name, if it's one of theirs.
fn field(vm: Vm, fields: R, name: R) -> Option<R> {
    let (mut lo, mut hi) = (0, vm.w(fields + 4));
    while lo < hi {
        let i = (lo + hi) / 2;
        match vm.w(fields + 8 + 8 * i) {
            x if x == name => return Some(vm.w(fields + 12 + 8 * i)),
            x if x < name => lo = i + 1,
            _ => hi = i,
        }
    }
    None
}
/// What to write under a name into an object of a class: a value that has the type for it, in which every text that has
/// to be one of a few is the one the program itself uses.
pub fn adopt(vm: Vm, to: V, k: V, v: V) -> V {
    let all = vm.s().p.adopts;
    if !is_ref(to) || vm.kind_of(vm.shape(to as R)) != Kind::Object {
        return v;
    }
    let above = proto(vm, to as R);
    let Some(i) = (0..vm.w(all)).find(|i| vm.w(all + 4 + 8 * i) == above) else { return v };
    let fields = vm.w(all + 8 + 8 * i);
    let name = text::atom(vm, k as R);
    let t = field(vm, fields, name).unwrap_or_else(|| {
        // Compiled code takes it that these are what the class has, and that only the program writes under numbers.
        let number = ops::is_numeral(vm, k) && (!letters::number_of(text::view(vm, name)).is_nan() || text::len(vm, name) == 3);
        if number || !matches!(has(vm, abi::reference(above), name), Ok(false)) {
            unlike(vm, name);
        }
        vm.w(fields)
    });
    let mut w = Walk { vm, work: Vec::new(), left: PATIENCE, seen: BTreeSet::new() };
    let Some(out) = w.take(v, t, false) else { unlike(vm, name) };
    let roles = all + 4 + 8 * vm.w(all);
    while let Some((r, i)) = w.work.pop() {
        w.left = w.left.saturating_sub(1);
        if w.left == 0 && !w.seen.insert((r, i)) {
            continue;
        }
        let what = vm.w(roles + 4 * (i - 1));
        if is_list(vm, r) { w.list(r, what, name) } else { w.object(r, what) }
    }
    out
}
fn unlike(vm: Vm, name: R) -> ! {
    let name: alloc::string::String = text::view(vm, name).iter().take(64).map(|c| char::from_u32(c as u32).unwrap_or('?')).collect();
    sys::unsupported(&alloc::format!("making an object of a class from parsed JSON that has something else under `{name}` than the program itself puts there"))
}
impl Walk {
    /// The value to have instead of one that has a type, or nothing if it hasn't.
    fn take(&mut self, v: V, t: R, in_list: bool) -> Option<V> {
        let vm = self.vm;
        let how = vm.w(t);
        let kind = ops::kind(vm, v);
        if how >> kind & 1 == 0 {
            return None;
        }
        let r = v as R;
        match kind {
            ops::TEXT if how >> TEXTS != 0 => {
                let r = text::flat(vm, r);
                (0..how >> TEXTS).map(|i| vm.w(t + 12 + 4 * i)).find(|&x| x == r || text::is_name(vm, r, x) || text::same(vm, r, x)).map(abi::reference)
            }
            ops::OBJECT if is_list(vm, r) => (how & LISTS != 0 || self.follow(r, vm.w(t + 8))).then_some(v),
            ops::OBJECT if is_parsed(vm, r) => (how & DATA != 0 || self.follow(r, vm.w(t + 4))).then_some(v),
            // A list that the program made can have others, and then the type has that list as well.
            ops::OBJECT => (in_list || how & OWN != 0).then_some(v),
            _ => Some(v),
        }
    }
    fn follow(&mut self, r: R, role: u32) -> bool {
        if role != 0 {
            self.work.push((r, role));
        }
        role != 0
    }
    fn list(&mut self, r: R, t: R, name: R) {
        let vm = self.vm;
        // All of these are numbers.
        let n = if matches!(vm.shape(r), shape::ARR_I32 | shape::ARR_F64) { array::len(vm, r).min(1) } else { array::len(vm, r) };
        for i in 0..n {
            let v = array::raw(vm, r, i);
            if v == EMPTY {
                continue;
            }
            match self.take(v, t, true) {
                Some(x) if x == v => {}
                Some(x) => array::put(vm, r, i, x),
                None => unlike(vm, name),
            }
        }
    }
    fn object(&mut self, r: R, fields: R) {
        let vm = self.vm;
        let s = info(vm, vm.shape(r));
        let one = |w: &mut Self, name: R, v: V| {
            // What's under a symbol is the program's.
            if symbol::is(vm, name) {
                return v;
            }
            let t = field(vm, fields, name).unwrap_or_else(|| vm.w(fields));
            w.take(v, t, false).unwrap_or_else(|| unlike(vm, name))
        };
        if s.dict {
            let x = vm.extra(r);
            map::each(vm, x, |e| {
                let v = vm.d(e + map::VALUE);
                let new = one(self, vm.w(e), v);
                if new != v {
                    vm.set_d(e + map::VALUE, new);
                    vm.barrier(x);
                }
            });
            return;
        }
        for &p in &s.props {
            let slot = slot_of(vm, r, p);
            let v = slot.get(vm);
            let new = one(self, p.name, v);
            if new != v {
                slot.set(vm, new);
            }
        }
    }
}
/// Stops the program before it puts a parsed object into another one, or a list if `lists` says that it can be parsed.
pub fn stay(vm: Vm, to: V, v: V, lists: bool) {
    if is_ref(to) && is_parsed(vm, to as R) && is_ref(v) && (is_parsed(vm, v as R) || lists && is_list(vm, v as R)) {
        sys::unsupported("putting a part of parsed JSON into another in a program that makes objects of a class from it");
    }
}
