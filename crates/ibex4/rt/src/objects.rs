//! The functions of `Object`, and one of `Error`.

use crate::array::{self, Held};
use crate::builtin::{arg, boolean_value, builtins, is_same, pair, string_of};
use crate::fail::{self, Say};
use crate::listing;
use crate::ops::truthy;
use crate::vm::*;
use crate::text::{self, Text};
use crate::{frozen, map, object, ops, standard, sys};
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind};

/// What a descriptor says about a property, itself or through what it inherits from.
#[derive(Clone, Copy)]
struct How {
    value: Option<V>,
    get: Option<V>,
    set: Option<V>,
    writable: Option<bool>,
    enumerable: Option<bool>,
    configurable: Option<bool>,
}
fn described(vm: Vm, d: V) -> Res<How> {
    if !is_ref(d) || !object::is_object(vm, d as R) {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Property description must be an object: "), Say::Value(d)]);
    }
    let n = &vm.s().names;
    let read = |k: R| -> Res<Option<V>> { if object::has(vm, d, k)? { Ok(Some(object::get(vm, d, k)?)) } else { Ok(None) } };
    let is = |k: R| -> Res<Option<bool>> { Ok(read(k)?.map(|x| truthy(vm, x))) };
    let function = |k: R, about: &'static str| match read(k)? {
        Some(f) if f != UNDEF && !crate::callable(vm, f) => fail::fail(vm, fail::TYPE, &[Say::Text(about), Say::Text(" must be a function: "), Say::Value(f)]),
        f => Ok(f),
    };
    let (enumerable, configurable) = (is(n.enumerable)?, is(n.configurable)?);
    let (value, writable) = (read(n.value)?, is(n.writable)?);
    let (get, set) = (function(n.get, "Getter")?, function(n.set, "Setter")?);
    if (get.is_some() || set.is_some()) && (value.is_some() || writable.is_some()) {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Invalid property descriptor. Cannot both specify accessors and a value or writable attribute, "), Say::Value(d)]);
    }
    Ok(How { value, get, set, writable, enumerable, configurable })
}
fn define(vm: Vm, o: V, name: R, how: &How) -> Res<V> {
    let n = &vm.s().names;
    let r = match vm.kind(o as R) {
        Kind::Object | Kind::Function => o as R,
        Kind::Arr | Kind::Map | Kind::Set if object::index(vm, name).is_none() && name != n.length && name != n.size => object::adding(vm, o as R),
        _ => sys::unsupported("`Object.defineProperty` on this kind of object"),
    };
    if name == n.prototype {
        crate::proto::show(vm, r);
    }
    let mut old = object::own(vm, r, name);
    if let Some(s) = &mut old {
        s.attrs = object::given_as(vm, name, s.attrs);
    }
    if old.is_none() && object::is_closed(vm, r) {
        return fail::fail(vm, fail::TYPE, &[Say::Text("Cannot define property "), Say::Value(abi::reference(name)), Say::Text(", object is not extensible")]);
    }
    let fixed = old.as_ref().is_some_and(|s| s.attrs & object::FIXED != 0);
    let refuse = || fail::fail(vm, fail::TYPE, &[Say::Text("Cannot redefine property: "), Say::Value(abi::reference(name))]);
    let attrs = |all: &[(Option<bool>, u32)]| {
        let on = |given: Option<bool>, bit: u32| given.unwrap_or_else(|| old.as_ref().is_some_and(|s| s.attrs & bit == 0));
        all.iter().map(|&(given, bit)| if on(given, bit) { 0 } else { bit }).sum::<u32>()
    };
    let was = old.as_ref().filter(|s| s.attrs & object::ACCESSOR != 0).map(|s| object::pair(vm, s.get(vm)));
    if how.get.is_some() || how.set.is_some() || was.is_some() && how.value.is_none() && how.writable.is_none() {
        let attrs = attrs(&[(how.enumerable, object::HIDDEN), (how.configurable, object::FIXED)]);
        // One that it had stays unless the program says otherwise.
        let pair = was.unwrap_or((UNDEF, UNDEF));
        let (get, set) = (how.get.unwrap_or(pair.0), how.set.unwrap_or(pair.1));
        if let Some(s) = old.filter(|_| fixed) {
            let same = was.is_some() && pair == (get, set) && (s.attrs ^ attrs) & (object::FIXED | object::HIDDEN) == 0;
            return if same { Ok(o) } else { refuse() };
        }
        if r != o as R {
            sys::unsupported("a getter or setter of this kind of object");
        }
        object::define(vm, r, name, UNDEF, attrs);
        object::define_accessor(vm, r, name, get, false, attrs);
        object::define_accessor(vm, r, name, set, true, attrs);
        return Ok(o);
    }
    let attrs = attrs(&[(how.writable, object::READ_ONLY), (how.enumerable, object::HIDDEN), (how.configurable, object::FIXED)]);
    let x = how.value.unwrap_or_else(|| old.as_ref().map_or(UNDEF, |s| s.get(vm)));
    if let Some(s) = old.filter(|_| fixed) {
        // Little of it can still change: only a value that isn't read-only, and that into one that is.
        let locked = s.attrs & object::READ_ONLY != 0;
        let same = is_same(vm, x, s.get(vm)) && attrs & object::READ_ONLY != 0;
        if (s.attrs ^ attrs) & (object::FIXED | object::HIDDEN | object::ACCESSOR) != 0 || locked && !same {
            return refuse();
        }
    }
    object::define(vm, r, name, x, attrs);
    Ok(o)
}

builtins! {
    fn object_assign(vm, this, a, made) {
        if is_ref(arg(a, 0)) && nullish(a[0]) {
            return fail::to_object(vm);
        }
        if !is_ref(a[0]) || !object::is_object(vm, a[0] as R) {
            sys::unsupported("an object around a primitive value");
        }
        let plain = object::is_plain(vm, a[0] as R);
        for &from in &a[1..] {
            if plain {
                listing::copy_props(vm, a[0] as R, from, listing::ASSIGN)?;
                continue;
            }
            listing::visit(vm, from, |name, x| object::set(vm, a[0], name, x, false))?;
        }
        Ok(a[0])
    }
    fn object_keys(vm, this, a, made) { string_of(listing::list(vm, arg(a, 0), listing::KEYS, made)?) }
    fn object_values(vm, this, a, made) { string_of(listing::list(vm, arg(a, 0), listing::VALUES, made)?) }
    fn object_entries(vm, this, a, made) { string_of(listing::list(vm, arg(a, 0), listing::ENTRIES, made)?) }
    fn object_from_entries(vm, this, a, made) {
        let list = arg(a, 0);
        if is_ref(list) && vm.kind(list as R) == Kind::Arr {
            if let Some(o) = object::alike(vm, list as R) {
                return string_of(o);
            }
        }
        let (base, mut held) = (vm.s().temps.len(), Held::new(vm));
        let mut names = core::mem::take(&mut vm.s().naming);
        names.clear();
        let number = |x: V| if is_ref(x) { x } else { crate::vm::number(x).to_bits() };
        // Nobody sees the pairs of a `Map`, and a text runs no code when it becomes a name.
        if is_ref(list) && vm.kind(list as R) == Kind::Map {
            let (t, mut texts) = (vm.w(list as R + abi::MAP_TABLE), true);
            map::each(vm, t, |e| texts &= is_ref(vm.d(e)) && crate::text::is(vm, vm.d(e) as R));
            if texts {
                map::each(vm, t, |e| {
                    names.push(crate::text::atom(vm, vm.d(e) as R));
                    held.push(number(vm.d(e + map::VALUE)));
                });
                let o = object::build(vm, &names, base, false);
                vm.s().naming = names;
                return string_of(o);
            }
        }
        map::go_over(vm, arg(a, 0), |p| {
            let (k, x) = pair(vm, p)?;
            names.push(object::key(vm, k)?);
            held.push(number(x));
            Ok(())
        })?;
        let o = object::build(vm, &names, base, false);
        vm.s().naming = names;
        string_of(o)
    }
    fn object_define_property(vm, this, a, made) {
        let o = arg(a, 0);
        if !is_ref(o) || !object::is_object(vm, o as R) {
            return vm.type_error("Object.defineProperty called on non-object");
        }
        let name = object::key(vm, arg(a, 1))?;
        let how = described(vm, arg(a, 2))?;
        define(vm, o, name, &how)
    }
    fn object_define_properties(vm, this, a, made) {
        let (o, from) = (arg(a, 0), arg(a, 1));
        if !is_ref(o) || !object::is_object(vm, o as R) {
            return vm.type_error("Object.defineProperties called on non-object");
        }
        if is_ref(from) && nullish(from) {
            return fail::to_object(vm);
        }
        // All of them are read before the first is made.
        let (mut held, mut all) = (Held::new(vm), Vec::new());
        listing::visit(vm, from, |name, x| {
            let how = described(vm, x)?;
            [how.value, how.get, how.set].into_iter().flatten().filter(|&x| is_ref(x)).for_each(|x| held.push(x));
            all.push((name, how));
            Ok(())
        })?;
        for (name, how) in &all {
            define(vm, o, *name, how)?;
        }
        Ok(o)
    }
    // Where the program is isn't known, so there's only what the first line says.
    fn error_capture_stack_trace(vm, this, a, made) {
        let o = arg(a, 0);
        if !is_ref(o) || !object::is_object(vm, o as R) {
            return vm.type_error("invalid_argument");
        }
        if !matches!(vm.kind(o as R), Kind::Object | Kind::Function) {
            sys::unsupported("`Error.captureStackTrace` for this kind of object");
        }
        let n = &vm.s().names;
        if object::own(vm, o as R, n.stack).is_none() && object::is_closed(vm, o as R) {
            return vm.type_error("Cannot define property stack, object is not extensible");
        }
        let mut held = Held::new(vm);
        let mut line = [n.error, n.empty];
        for (at, k) in line.iter_mut().zip([n.name, n.message]) {
            let x = object::get(vm, o, k)?;
            if x != UNDEF {
                *at = ops::to_str(vm, x)?;
                held.push(abi::reference(*at));
            }
        }
        let [name, message] = line.map(|x| text::text(vm, x));
        let colon = Text::One(if name.len() == 0 || message.len() == 0 { b"" } else { b": " });
        let stack = text::joined(vm, &[name, colon, message, Text::One(b"\n    at <native code>")]);
        object::define(vm, o as R, n.stack, abi::reference(stack), object::HIDDEN);
        Ok(UNDEF)
    }
    fn object_freeze(vm, this, a, made) {
        let v = arg(a, 0);
        if is_ref(v) && object::is_object(vm, v as R) {
            frozen::freeze(vm, v as R)?;
        }
        Ok(v)
    }
    // Nothing else can close an object yet.
    fn object_is_frozen(vm, this, a, made) { Ok(boolean_value(!is_ref(arg(a, 0)) || !object::is_object(vm, a[0] as R) || frozen::is(vm, a[0] as R))) }
    fn object_is_sealed(vm, this, a, made) { object_is_frozen(vm, this, a, made) }
    fn object_is_extensible(vm, this, a, made) { object_is_frozen(vm, this, a, made).map(|x| boolean_value(x == FALSE)) }
    fn object_get_prototype_of(vm, this, a, made) { standard::above(vm, arg(a, 0)) }
    fn object_is_prototype_of(vm, this, a, made) {
        let mut v = arg(a, 0);
        if !is_ref(v) || !object::is_object(vm, v as R) {
            return Ok(FALSE);
        }
        if is_ref(this) && nullish(this) {
            return fail::to_object(vm);
        }
        loop {
            v = standard::above(vm, v)?;
            if v == this || v == NULL {
                return Ok(boolean_value(v != NULL));
            }
        }
    }
    fn object_property_is_enumerable(vm, this, a, made) {
        let name = object::key(vm, arg(a, 0))?;
        if is_ref(this) && nullish(this) {
            return fail::to_object(vm);
        }
        Ok(boolean_value(is_ref(this) && object::is_listed(vm, this as R, name)))
    }
    fn function_prototype(vm, this, a, made) { Ok(UNDEF) }
    fn object_get_own_property_symbols(vm, this, a, made) {
        let v = arg(a, 0);
        if is_ref(v) && matches!(vm.kind(v as R), Kind::Standard) {
            sys::unsupported("the symbols of what the instances of a built-in class inherit from");
        }
        if is_ref(v) && nullish(v) {
            return fail::to_object(vm);
        }
        let all = if is_ref(v) { object::symbols(vm, v as R) } else { Vec::new() };
        let all: Vec<V> = all.iter().map(|p| abi::reference(p.name)).collect();
        string_of(array::of(vm, made & 255, &all))
    }
}
