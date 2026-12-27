//! Objects made like others: from a list of names, or as copies, with their values put straight where they belong.

use super::*;

/// How to make objects from a list of names.
pub struct Form {
    names: Vec<R>,
    how: Recipe,
    places: Vec<Place>,
}
/// Makes an object from names and as many values that have been put aside. Objects with the same names in the same
/// order get the same size, so that they can share a shape, unless only one of them is parsed.
pub fn build(vm: Vm, names: &[R], base: usize, parsed: bool) -> R {
    let hash = names.iter().fold(0xCBF2_9CE4u32 ^ parsed as u32, |k, &n| (k ^ n).wrapping_mul(0x0100_0193));
    let known = vm.s().steps.get(Pairs::key(FORMS, hash));
    if let Some(f) = known.and_then(|i| vm.s().forms.get(i as usize)).filter(|f| f.names == names) {
        if !parsed {
            vm.s().form = known.unwrap() as usize;
        }
        let r = f.how.blank(vm);
        if vm.s().temps[base..].iter().zip(&f.places).all(|(&v, p)| p.put(vm, r, v)) {
            return r;
        }
    }
    let ends = names.iter().map(|&n| home(vm, n)).filter(|h| h.0 != NO_HOME).map(|h| h.0 + h.1.size());
    let size = ends.max().unwrap_or(0).max(16).next_multiple_of(8);
    let r = gc::object(vm, root(vm, size, parsed), size);
    names.iter().enumerate().for_each(|(i, &name)| define(vm, r, name, vm.s().temps[base + i], 0));
    // A list that comes again is worth remembering.
    match known {
        None => vm.s().steps.set(Pairs::key(FORMS, hash), u32::MAX),
        Some(u32::MAX) => {
            if let Some((how, places)) = Recipe::of(vm, r, names.len()) {
                vm.s().steps.set(Pairs::key(FORMS, hash), vm.s().forms.len() as u32);
                vm.s().forms.push(Form { names: names.to_vec(), how, places });
            }
        }
        _ => {}
    }
    r
}
/// The shape of objects of this size without properties.
fn root(vm: Vm, size: u32, parsed: bool) -> u32 {
    let key = Pairs::key(SIZES, size | parsed as u32);
    vm.s().steps.get(key).unwrap_or_else(|| {
        let n = add_shape(vm, Kind::Object, size, 0, Shape { parsed, ..Default::default() });
        vm.s().steps.set(key, n);
        n
    })
}
/// What `JSON.parse` makes of `{}`.
pub fn parsed(vm: Vm) -> R {
    if vm.s().p.adopts == 0 { new(vm) } else { gc::object(vm, root(vm, 16, true), 16) }
}
/// Makes an object from an array of arrays that each hold a name and a value, if the names are those that the last one
/// was made from, in the same order.
pub fn alike(vm: Vm, list: R) -> Option<R> {
    let f = vm.s().forms.get(vm.s().form)?;
    if crate::array::len(vm, list) as usize != f.names.len() {
        return None;
    }
    let r = f.how.blank(vm);
    for (i, (&name, place)) in f.names.iter().zip(&f.places).enumerate() {
        let p = crate::array::raw(vm, list, i as u32);
        if !is_ref(p) || vm.kind(p as R) != Kind::Arr || crate::array::len(vm, p as R) < 2 {
            return None;
        }
        let (k, x) = (crate::array::raw(vm, p as R, 0), crate::array::raw(vm, p as R, 1));
        let known = k == abi::reference(name) || is_ref(k) && text::is(vm, k as R) && text::is_name(vm, k as R, name);
        let x = if is_ref(x) { x } else { number(x).to_bits() };
        if !known || x == EMPTY || !place.put(vm, r, x) {
            return None;
        }
    }
    Some(r)
}
/// Where the objects of one shape have a property.
#[derive(Clone, Copy)]
pub struct Place {
    at: u16,
    pub store: Store,
    int: bool,
    extra: bool,
    /// In the object, and good for every value.
    any: bool,
}
impl Place {
    pub fn of(vm: Vm, p: &Prop) -> Place {
        if p.at & EXTRA != 0 {
            return Place { at: (16 + 8 * (p.at & INDEX)) as u16, store: Store::Any, int: false, extra: true, any: false };
        }
        let (at, store, int) = home(vm, p.name);
        Place { at: at as u16, store, int, extra: false, any: store == Store::Any && !int }
    }
    #[inline(always)]
    pub fn get(self, vm: Vm, r: R) -> V {
        load(vm, self.at as u32 + if self.extra { vm.extra(r) } else { r }, self.store)
    }
    /// Writes a reference or a double if the place can hold it.
    #[inline(always)]
    pub fn put(self, vm: Vm, r: R, v: V) -> bool {
        if self.any {
            vm.set_d(r + self.at as u32, v);
            if is_ref(v) {
                vm.barrier(r);
            }
            return true;
        }
        self.put_other(vm, r, v)
    }
    fn put_other(self, vm: Vm, r: R, v: V) -> bool {
        let holder = if self.extra { vm.extra(r) } else { r };
        let at = holder + self.at as u32;
        if is_ref(v) {
            match self.store {
                Store::Any => vm.set_d(at, v),
                Store::Ref => vm.set_w(at, v as u32),
                _ => return false,
            }
            vm.barrier(holder);
            return true;
        }
        match self.store {
            Store::Ref => return false,
            Store::Any if !self.int => vm.set_d(at, v),
            Store::F64 => vm.set_d(at, v),
            _ => match int32(v) {
                None => return false,
                Some(n) if self.store == Store::I32 => vm.set_w(at, n as u32),
                Some(n) => vm.set_d(at, abi::int(n)),
            },
        }
        true
    }
}
/// The names and places that a listing of an object with this shape has, in order. None if the shape doesn't say, or
/// if there's more to reading them, or to writing the names.
pub fn places(vm: Vm, n: u32) -> Option<Vec<(R, Place)>> {
    let s = info(vm, n);
    if s.dict || s.native == abi::NATIVE_TEXT || s.props.iter().any(|p| p.at & ACCESSOR != 0 && p.at & HIDDEN == 0) {
        return None;
    }
    let list = in_order(vm, n, s.props.clone());
    let list: Vec<(R, Place)> = list.iter().filter(|p| p.at & HIDDEN == 0).map(|p| (p.name, Place::of(vm, p))).collect();
    list.iter().all(|p| vm.shape(p.0) == shape::STR1).then_some(list)
}
/// Do objects with this shape have a property with this name, or inherit one?
pub fn finds(vm: Vm, n: u32, name: R) -> bool {
    let s = info(vm, n);
    position(s, name).is_some() || s.proto == abi::INSIDE || !matches!(s.proto, 0 | abi::EMPTY) && lookup(vm, s.proto, name).is_some()
}
/// How to make an object like another in one go.
#[derive(Clone, Copy)]
pub struct Recipe {
    shape: u32,
    size: u32,
    /// Slots of extra storage.
    extras: u32,
}
impl Recipe {
    /// The recipe for an object that was built from this many names, and where it has them, unless some were the same
    /// or it keeps them in a table.
    pub fn of(vm: Vm, r: R, names: usize) -> Option<(Recipe, Vec<Place>)> {
        let n = vm.shape(r);
        let s = info(vm, n);
        let extras = if s.extras > 0 { s.extras.next_power_of_two().max(4) } else { 0 };
        let how = Recipe { shape: n, size: vm.get::<u16>(record(n) + sh::SIZE) as u32, extras };
        (!s.dict && s.props.len() == names).then(|| (how, s.props.iter().map(|p| Place::of(vm, p)).collect()))
    }
    /// An object with nothing in its places yet.
    #[inline(always)]
    pub fn blank(self, vm: Vm) -> R {
        let clear = |r: R, n: u32| {
            let mut k = 8;
            while k < n {
                vm.set_d(r + k, 0);
                k += 8;
                rarely();
            }
        };
        let mut x = 0;
        if self.extras > 0 {
            x = gc::alloc(vm, 16 + 8 * self.extras);
            vm.set_d(x, shape::EXTRA as u64);
            clear(x, 16 + 8 * self.extras);
            vm.set_w(x + 8, self.extras);
        }
        let r = gc::alloc(vm, self.size);
        vm.set_d(r, self.shape as u64 | (x as u64) << 32);
        clear(r, self.size);
        r
    }
}
