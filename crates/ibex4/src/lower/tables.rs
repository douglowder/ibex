//! `Map`, `Set` and objects filled under names computed at run time: lookups, and iterators over collections and
//! arrays, which compiled code makes and moves on itself. In a loop nothing else sees the iterator, so none is left once
//! the optimizer has taken it apart.
//!
//! @ref LLP 0038#42-every-name-has-a-home — one layout for tables, shared with compiled code

use super::arrays::Elems;
use super::*;
use crate::infer::NO_OBJ;

/// The entry for a key: the collection, its table, the key as entries hold it, and the entry or 0.
pub(super) struct Found {
    pub m: V,
    pub t: V,
    pub k: V,
    pub e: V,
}
/// The name of a property: a value, or known.
#[derive(Clone, Copy)]
pub(super) enum Name {
    At(V),
    Is(Atom),
}
/// A key as tables hold it, which may be something else unless `ok`.
struct DictKey {
    k: V,
    hash: V,
    text: bool,
    ok: Option<V>,
}
/// What an iterator goes over.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Walk {
    Table { set: bool },
    List(Elems),
}

impl Low<'_> {
    pub(super) fn only_kind(&self, v: V, k: OKind) -> bool {
        self.ty(v).only(OBJ) && !self.objs(v).is_empty() && self.objs(v).iter().all(|&o| self.a.obj(o).kind == k)
    }
    /// Makes sure that a method that goes over a `Map` or a `Set` is called on one. The runtime looks itself, and so does
    /// a lookup that compiled code can't do.
    pub(super) fn need_receiver(&mut self, b: Bi, this: Arg) {
        let (kind, shape) = match b.name().split_once('#') {
            Some(("Map", "forEach" | "keys" | "values" | "entries")) => (OKind::Map, shape::MAP),
            Some(("Set", "forEach" | "values" | "entries")) => (OKind::Set, shape::SET),
            _ => return,
        };
        if matches!(this, Arg::Src(v) if self.only_kind(v, kind)) {
            return;
        }
        let x = self.arg(this, Rep::Loose);
        let s = self.any_shape(x).1;
        let ok = self.cmpk(Cc::Eq, s, shape as i64);
        self.either(ok, Rep::None, |_| NONE, |s| {
            // This throws.
            s.builtin_call(b, Arg::New(x), &[], 0);
            s.stop();
            NONE
        });
    }
    pub(super) fn find(&mut self, m: V, k: V) -> Found {
        let (t, m) = (self.ty(k), self.get(m, Rep::Ref));
        let key = if t.only(STR) {
            let r = self.get(k, Rep::Ref);
            let r = self.flat(r);
            let p = self.ptr(r);
            // This is 0 until something needs it.
            let h = self.ld(Mt::W, p, abi::STR_HASH, Alias::Frozen, Rep::I32);
            (self.conv(r, Rep::Loose), Some(h))
        } else {
            // Integers are kept as such, and references as they are, unless they could be ropes.
            let x = self.raw(k);
            let k = if t.only(NUM) && self.out.rep(x) == Rep::I32 {
                let x = self.conv(x, Rep::AnyI);
                self.conv(x, Rep::Loose)
            } else {
                let y = self.conv(x, Rep::Loose);
                if t.only(NUM) { self.number_key(k, y) } else if t.may(STR | NUM) { self.rt(Rt::map_key, &[y]) } else { y }
            };
            let h = (!t.may(STR)).then(|| self.key_hash(k));
            (k, h)
        };
        let p = self.ptr(m);
        let table = self.ld(Mt::W, p, abi::MAP_TABLE, Alias::Keys, Rep::Ref);
        let e = match key {
            (k, Some(h)) => {
                let p = self.ptr(table);
                let mask = self.ld(Mt::W, p, abi::TABLE_MASK, Alias::Keys, Rep::I32);
                self.rt(if t.only(STR) { Rt::map_find_text } else { Rt::map_find }, &[p, mask, h, k])
            }
            (k, None) => self.rt(Rt::map_find_any, &[table, k]),
        };
        Found { m, t: table, k: key.0, e }
    }
    /// A number as tables hold it: whole ones as integers, of which there's only one zero. `x` is the number as a value.
    fn number_key(&mut self, k: V, x: V) -> V {
        let f = self.to_f64(k);
        let i = self.cv(Conv::F2I, f, Rep::I32);
        let g = self.conv(i, Rep::F64);
        let whole = self.cmp(Cc::Eq, f, g);
        self.either(whole, Rep::Loose, |s| s.conv(i, Rep::AnyI), |_| x)
    }
    /// The hash of a key that isn't a string, as `abi::hash_key` makes it.
    fn key_hash(&mut self, k: V) -> V {
        let (w, c) = (self.e(Op::Copy, &[k], Rep::I64), self.k(abi::HASH as i64, Rep::I64));
        let high = self.e(Op::AK(Alu::Shr, 32), &[w], Rep::I64);
        let w = self.e(Op::A(Alu::Xor), &[w, high], Rep::I64);
        let w = self.e(Op::A(Alu::Mul), &[w, c], Rep::I64);
        let w = self.e(Op::AK(Alu::Shr, 32), &[w], Rep::I64);
        self.cv(Conv::Low, w, Rep::I32)
    }

    // ----- objects that are tables from the start -----
    /// Can a value be such a table?
    pub(super) fn dictionaries(&self, base: V) -> bool {
        self.ty(base).may(OBJ) && self.objs(base).iter().any(|&o| self.l.table(o))
    }
    /// If a value is an object that the program made, is it such a table?
    pub(super) fn only_dictionaries(&self, base: V) -> bool {
        self.dictionaries(base) && self.objs(base).iter().all(|&o| self.l.table(o) || matches!(self.a.obj(o).kind, OKind::Builtin(_)))
    }
    /// The key for a name, which has to be a string, a symbol or a number.
    fn dict_key(&mut self, name: Name) -> DictKey {
        let known = match name {
            Name::Is(n) => Some((self.atom(n), !self.a.is_symbol(n))),
            Name::At(k) if self.ty(k).only(STR) => {
                let r = self.get(k, Rep::Ref);
                Some((self.flat(r), true))
            }
            Name::At(k) if self.ty(k).only(SYM) => Some((self.get(k, Rep::Ref), false)),
            Name::At(_) => None,
        };
        if let Some((r, text)) = known {
            let p = self.ptr(r);
            let hash = self.ld(Mt::W, p, abi::STR_HASH, Alias::Frozen, Rep::I32);
            return DictKey { k: self.conv(r, Rep::Loose), hash, text, ok: None };
        }
        let Name::At(k) = name else { unreachable!() };
        let n = self.ty(k).num;
        let (i, ok) = if n.fits_i32() {
            let i = self.get(k, Rep::I32);
            (i, (n.lo < 0.0).then(|| self.cmpk(Cc::Ge, i, 0)))
        } else {
            let f = self.to_f64(k);
            let i = self.cv(Conv::JsI32, f, Rep::I32);
            let g = self.conv(i, Rep::F64);
            let (whole, up) = (self.cmp(Cc::Eq, f, g), self.cmpk(Cc::Ge, i, 0));
            (i, Some(self.e(Op::A(Alu::And), &[whole, up], Rep::Bool)))
        };
        let x = self.conv(i, Rep::AnyI);
        let k = self.conv(x, Rep::Loose);
        DictKey { k, hash: self.key_hash(k), text: false, ok }
    }
    /// The address of an object, and whether it still is a table without attributes, and the key one that such a table
    /// can have. The value can be anything.
    fn dict_ok(&mut self, x: V, key: &DictKey) -> (V, V) {
        let r = self.conv(x, Rep::Ref);
        let p = self.ptr(r);
        let s = self.shape_of(p);
        let mut ok = self.cmpk(Cc::Eq, s, shape::DICT as i64);
        if self.out.rep(x).untyped() {
            let is = self.e(Op::Tag(Tag::Ref), &[x], Rep::Bool);
            ok = self.e(Op::A(Alu::And), &[is, ok], Rep::Bool);
        }
        (p, key.ok.map_or(ok, |fits| self.e(Op::A(Alu::And), &[fits, ok], Rep::Bool)))
    }
    /// The table and the entry, or 0.
    fn dict_entry(&mut self, p: V, key: &DictKey) -> (V, V) {
        let x = self.ld(Mt::W, p, abi::H_META, Alias::Keys, Rep::Ref);
        let t = self.aluk(Alu::And, x, 0xFFFF_FFF8);
        let q = self.ptr(t);
        let mask = self.ld(Mt::W, q, abi::TABLE_MASK, Alias::Keys, Rep::I32);
        (t, self.rt(if key.text { Rt::map_find_text } else { Rt::map_find }, &[q, mask, key.hash, key.k]))
    }
    pub(super) fn dict_get(&mut self, base: V, name: Name, rep: Rep) -> V {
        let (x, key) = (self.raw(base), self.dict_key(name));
        let (p, ok) = self.dict_ok(x, &key);
        let look = |s: &mut Self| {
            let (_, e) = s.dict_entry(p, &key);
            let there = s.cmpk(Cc::Ne, e, 0);
            let read = |s: &mut Self| {
                let q = s.ptr(e);
                s.ld(Mt::D, q, abi::ENTRY_VALUE, Alias::Entry, Rep::Loose)
            };
            let miss = |s: &mut Self| {
                // What every object inherits under this name is known.
                if let Name::Is(n) = name {
                    let n = s.a.p.atoms.get(n);
                    if let Some(b) = Bi::find(&format!("Object#{n}")) {
                        return s.known(Known::Builtin(b), Rep::Loose);
                    }
                    if !abi::has_method("Object", |x| x == n) {
                        return s.known(Known::Odd(abi::UNDEF), Rep::Loose);
                    }
                }
                let r = s.conv(x, Rep::Ref);
                s.rt(Rt::dict_miss, &[r, key.k])
            };
            s.either(there, rep, read, miss)
        };
        let other = |s: &mut Self| {
            let x = s.conv(x, Rep::Loose);
            match name {
                Name::Is(n) => {
                    let n = s.atom(n);
                    s.rt(Rt::get_prop, &[x, n])
                }
                Name::At(k) => {
                    let k = s.raw(k);
                    s.rt(Rt::get_any, &[x, k])
                }
            }
        };
        self.either(ok, rep, look, other)
    }
    pub(super) fn dict_set(&mut self, base: V, name: Name, val: V, define: bool) {
        let (o, key) = (self.raw(base), self.dict_key(name));
        let x = self.raw(val);
        let x = self.conv(x, Rep::Loose);
        let (p, ok) = self.dict_ok(o, &key);
        let other = |s: &mut Self| {
            let o = s.conv(o, Rep::Loose);
            match name {
                Name::Is(n) => {
                    let n = s.atom(n);
                    s.rt(if define { Rt::def_prop } else { Rt::set_prop }, &[o, n, x])
                }
                Name::At(k) => {
                    let k = s.raw(k);
                    s.rt(if define { Rt::def_elem } else { Rt::set_elem }, &[o, k, x])
                }
            }
        };
        let look = |s: &mut Self| {
            let (t, e) = s.dict_entry(p, &key);
            let there = s.cmpk(Cc::Ne, e, 0);
            let write = |s: &mut Self| {
                let q = s.ptr(e);
                s.st(Mt::D, q, abi::ENTRY_VALUE, Alias::Entry, x);
                let t = s.ptr(t);
                s.barrier(t, 0, s.ty(val));
                NONE
            };
            let miss = |s: &mut Self| {
                if define {
                    return other(s);
                }
                let r = s.conv(o, Rep::Ref);
                s.rt(Rt::dict_put, &[r, key.k, x])
            };
            s.either(there, Rep::None, write, miss)
        };
        self.either(ok, Rep::None, look, other);
    }

    /// A key that can be of several kinds, some of which tables know: the one to ask for first.
    pub(super) fn key_kind(&self, k: &Ty) -> Option<u16> {
        [STR, SYM].into_iter().find(|&x| k.may(x) && !k.only(x))
    }
    /// `k in o`.
    pub(super) fn is_in(&mut self, k: V, o: V) -> V {
        let kt = self.ty(k);
        if let Some(&n) = kt.strs.list().first().filter(|&&n| self.a.is_private(n)) {
            return self.in_private(n, o);
        }
        let ask = |s: &mut Self| {
            let (k, o) = (s.raw(k), s.raw(o));
            s.rt(Rt::has, &[k, o])
        };
        if let Some(e) = self.elems(o).filter(|_| kt.only(NUM) && self.ty(o).only(OBJ)) {
            let r = self.get(o, Rep::Ref);
            let p = self.ptr(r);
            let n = self.len(p, e);
            let (i, ok) = self.index(k, n);
            let holes = matches!(e, Elems::Array { holes: true, .. });
            let beside = !kt.num.position() && self.objs(o).iter().any(|&o| self.a.obj(o).beside);
            if !holes && !beside {
                return ok;
            }
            let there = |s: &mut Self| {
                if !holes {
                    return s.k(1, Rep::Bool);
                }
                let d = s.data(p, e);
                s.filled(e, d, i)
            };
            return self.either(ok, Rep::Bool, there, |s| if beside { ask(s) } else { s.k(0, Rep::Bool) });
        }
        if let Some(first) = self.key_kind(kt).filter(|_| self.dictionaries(o)) {
            let is = self.is_kind(k, first);
            return self.either(is, Rep::Bool, |s| s.with(k, kt.keep(first), |s| s.is_in(k, o)), |s| s.with(k, kt.drop(first), |s| s.is_in(k, o)));
        }
        if self.dictionaries(o) && (kt.only(NUM) || kt.only(STR) || kt.only(SYM)) {
            let (x, key) = (self.raw(o), self.dict_key(Name::At(k)));
            let (p, ok) = self.dict_ok(x, &key);
            let look = |s: &mut Self| {
                let (_, e) = s.dict_entry(p, &key);
                let there = s.cmpk(Cc::Ne, e, 0);
                let miss = |s: &mut Self| {
                    let (r, all) = (s.conv(x, Rep::Ref), s.i(1));
                    s.rt(Rt::dict_has, &[r, key.k, all])
                };
                s.either(there, Rep::Bool, |s| s.k(1, Rep::Bool), miss)
            };
            return self.either(ok, Rep::Bool, look, ask);
        }
        ask(self)
    }
    /// Does an object have a property of its own?
    pub(super) fn has_own(&mut self, o: V, k: V) -> V {
        if let Some(same) = self.still(o, k) {
            return self.either(same, Rep::Bool, |s| s.k(1, Rep::Bool), |s| s.owns(o, k));
        }
        self.owns(o, k)
    }
    fn owns(&mut self, o: V, k: V) -> V {
        let kt = self.ty(k);
        if self.dictionaries(o) && (kt.only(STR) || kt.only(SYM)) {
            let (x, key) = (self.raw(o), self.dict_key(Name::At(k)));
            let (p, ok) = self.dict_ok(x, &key);
            let look = |s: &mut Self| {
                let (_, e) = s.dict_entry(p, &key);
                let there = s.cmpk(Cc::Ne, e, 0);
                let miss = |s: &mut Self| {
                    let (r, all) = (s.conv(x, Rep::Ref), s.i(0));
                    s.rt(Rt::dict_has, &[r, key.k, all])
                };
                s.either(there, Rep::Bool, |s| s.k(1, Rep::Bool), miss)
            };
            let other = |s: &mut Self| {
                let (o, k) = (s.conv(x, Rep::Loose), key.k);
                s.rt(Rt::has_own, &[o, k])
            };
            return self.either(ok, Rep::Bool, look, other);
        }
        if let Some(first) = self.key_kind(kt).filter(|_| self.dictionaries(o)) {
            let is = self.is_kind(k, first);
            return self.either(is, Rep::Bool, |s| s.with(k, kt.keep(first), |s| s.owns(o, k)), |s| s.with(k, kt.drop(first), |s| s.owns(o, k)));
        }
        let (o, k) = (self.raw(o), self.raw(k));
        self.rt(Rt::has_own, &[o, k])
    }

    // ----- `Map` and `Set` -----
    /// The methods that find a key. None if this can be something else than a `Map` or `Set`.
    pub(super) fn table_method(&mut self, name: &str, this: V, a: &[V]) -> Option<V> {
        let map = self.only_kind(this, OKind::Map);
        if !(map || self.only_kind(this, OKind::Set)) || map != name.starts_with("Map#") || a.is_empty() {
            return None;
        }
        Some(match name.split('#').nth(1).unwrap() {
            "get" if map => {
                let f = self.find(this, a[0]);
                let there = self.cmpk(Cc::Ne, f.e, 0);
                let read = |s: &mut Self| {
                    let p = s.ptr(f.e);
                    s.ld(Mt::D, p, abi::ENTRY_VALUE, Alias::Entry, Rep::Loose)
                };
                self.either(there, Rep::Loose, read, |s| s.known(Known::Odd(abi::UNDEF), Rep::Loose))
            }
            "has" => {
                let f = self.find(this, a[0]);
                self.cmpk(Cc::Ne, f.e, 0)
            }
            "delete" => {
                let f = self.find(this, a[0]);
                let there = self.cmpk(Cc::Ne, f.e, 0);
                let erase = |s: &mut Self| {
                    let p = s.ptr(f.e);
                    let (gone, far) = (s.k((abi::TAG_REF | abi::EMPTY as u64) as i64, Rep::Loose), s.k(abi::ENTRY_SIZE as i64, Rep::I64));
                    s.st(Mt::D, p, 0, Alias::Keys, gone);
                    s.st(Mt::D, p, abi::ENTRY_VALUE, Alias::Entry, far);
                    for (r, at) in [(f.t, abi::TABLE_LIVE), (f.m, abi::MAP_SIZE)] {
                        let p = s.ptr(r);
                        let n = s.ld(Mt::W, p, at, Alias::Keys, Rep::I32);
                        let n = s.aluk(Alu::Add, n, -1);
                        s.st(Mt::W, p, at, Alias::Keys, n);
                    }
                    s.k(1, Rep::Bool)
                };
                self.either(there, Rep::Bool, erase, |s| s.k(0, Rep::Bool))
            }
            "set" | "add" if a.len() == 1 + map as usize => {
                let f = self.find(this, a[0]);
                let there = self.cmpk(Cc::Ne, f.e, 0);
                let x = if map { self.raw(a[1]) } else { self.k(abi::UNDEF as i64, Rep::Ref) };
                let x = self.conv(x, Rep::Loose);
                let write = |s: &mut Self| {
                    if map {
                        let p = s.ptr(f.e);
                        s.st(Mt::D, p, abi::ENTRY_VALUE, Alias::Entry, x);
                        let t = s.ptr(f.t);
                        s.barrier(t, 0, s.ty(a[1]));
                    }
                    NONE
                };
                self.either(there, Rep::None, write, |s| s.rt(Rt::map_add, &[f.m, f.k, x]));
                f.m
            }
            _ => return None,
        })
    }

    // ----- iterators -----
    /// What an iterator goes over and what it gives, if that is sure.
    pub(super) fn walk(&self, it: V) -> Option<(Walk, u8)> {
        let t = self.ty(it);
        if !t.only(OBJ) || t.objs.any() {
            return None;
        }
        let over: Vec<(Obj, u8)> = t.objs.list().iter().flat_map(|&i| if self.a.obj(i).over.is_empty() { vec![(NO_OBJ, 0)] } else { self.a.obj(i).over.clone() }).collect();
        let (first, what) = *over.first()?;
        if over.iter().any(|x| x.0 == NO_OBJ || x.1 != what) || what == 2 && self.pair(it).is_none() {
            return None;
        }
        let objs: Vec<Obj> = over.iter().map(|x| x.0).collect();
        let kind = self.a.obj(first).kind;
        let walk = match kind {
            OKind::Map | OKind::Set if objs.iter().all(|&o| self.a.obj(o).kind == kind) => Walk::Table { set: kind == OKind::Set },
            OKind::Array | OKind::Typed(_) => Walk::List(self.elems_of(&objs)?),
            _ => return None,
        };
        Some((walk, what))
    }
    /// The arrays in which an iterator gives keys and values together.
    fn pair(&self, it: V) -> Option<Obj> {
        let mut pairs = self.objs(it).iter().flat_map(|&i| self.a.obj(i).elem.ty.objs.list());
        let &p = pairs.next()?;
        pairs.all(|&q| q == p).then_some(p)
    }
    /// Makes the iterator `v` over a collection.
    pub(super) fn make_walk(&mut self, v: V, base: V) -> Option<V> {
        let (w, what) = self.walk(v)?;
        // What can't be gone over makes no iterator, so that one says nothing about it.
        let fits = |k: OKind| match w {
            Walk::Table { set } => k == if set { OKind::Set } else { OKind::Map },
            Walk::List(_) => matches!(k, OKind::Array | OKind::Typed(_)),
        };
        let t = self.ty(base);
        if !t.only(OBJ) || t.objs.any() || !self.objs(base).iter().all(|&o| fits(self.a.obj(o).kind)) {
            return None;
        }
        let r = self.get(base, Rep::Ref);
        let (over, at) = match w {
            Walk::Table { .. } => self.start_of(r),
            Walk::List(_) => (r, self.i(0)),
        };
        let what = self.i(what as i64 | (w == Walk::Table { set: true }) as i64 * 4 | self.pairs(v) << 8);
        let p = self.alloc(abi::ITER_SIZE, shape::ITER);
        for (off, x) in [(abi::ITER_WHAT, what), (abi::ITER_AT, at), (abi::ITER_OVER, over)] {
            self.st(Mt::W, p, off, Alias::Iter, x);
        }
        Some(self.conv(p, Rep::Ref))
    }
    /// The table of a `Map` or a `Set`, and where its first entry is.
    fn start_of(&mut self, r: V) -> (V, V) {
        let p = self.ptr(r);
        let t = self.ld(Mt::W, p, abi::MAP_TABLE, Alias::Keys, Rep::Ref);
        let p = self.ptr(t);
        // The entries begin behind the last bucket.
        let mask = self.ld(Mt::W, p, abi::TABLE_MASK, Alias::Keys, Rep::I32);
        let n = self.aluk(Alu::Shl, mask, 2);
        (t, self.aluk(Alu::Add, n, abi::TABLE_BUCKETS as i64 + 4))
    }
    /// Is this certainly a `Map`, a `Set`, or an iterator over one?
    pub(super) fn has_table(&self, x: V) -> bool {
        self.only_kind(x, OKind::Map) || self.only_kind(x, OKind::Set) || matches!(self.walk(x), Some((Walk::Table { .. }, _)))
    }
    /// A new array of what one of those gives, with room for some more. Whatever pairs there are belong to `v`.
    pub(super) fn items(&mut self, v: V, x: V, slot: Slot, more: V) -> V {
        let r = self.get(x, Rep::Ref);
        let (t, at, what) = if self.walk(x).is_some() {
            let p = self.ptr(r);
            let [t, at, what] = [(abi::ITER_OVER, Rep::Ref), (abi::ITER_AT, Rep::I32), (abi::ITER_WHAT, Rep::I32)].map(|(off, rep)| self.ld(Mt::W, p, off, Alias::Iter, rep));
            let done = self.i(abi::ITER_DONE as i32 as i64);
            self.st(Mt::W, p, abi::ITER_AT, Alias::Iter, done);
            (t, at, what)
        } else {
            let (t, at) = self.start_of(r);
            let what = if self.only_kind(x, OKind::Set) { 4 } else { 2 | self.pairs(v) << 8 };
            (t, at, self.i(what))
        };
        let s = self.i(slot.array() as i64);
        self.rt(Rt::map_items, &[t, at, what, s, more])
    }
    /// Moves an iterator on, and tells whether that was its end.
    pub(super) fn step(&mut self, it: V, w: Walk) -> V {
        let r = self.get(it, Rep::Ref);
        let p = self.ptr(r);
        let at = |s: &mut Self| s.ld(Mt::W, p, abi::ITER_AT, Alias::Iter, Rep::I32);
        let over = |s: &mut Self| s.ld(Mt::W, p, abi::ITER_OVER, Alias::Iter, Rep::Ref);
        let leave = |s: &mut Self, at: V| {
            s.st(Mt::W, p, abi::ITER_AT, Alias::Iter, at);
        };
        let end = |s: &mut Self| {
            let done = s.i(abi::ITER_DONE as i32 as i64);
            leave(s, done);
            s.k(1, Rep::Bool)
        };
        if let Walk::List(e) = w {
            let (r, i) = (over(self), at(self));
            let q = self.ptr(r);
            let n = self.len(q, e);
            let more = self.cmp(Cc::Lo, i, n);
            let go_on = |s: &mut Self| {
                let next = s.aluk(Alu::Add, i, 1);
                leave(s, next);
                s.k(0, Rep::Bool)
            };
            return self.either(more, Rep::Bool, go_on, end);
        }
        let mut arms = vec![];
        let head = self.block(false);
        self.go(head);
        self.start(head);
        let (t, i) = (over(self), at(self));
        let q = self.ptr(t);
        let stop = self.ld(Mt::W, q, abi::TABLE_END, Alias::Keys, Rep::I32);
        let more = self.cmp(Cc::Lo, i, stop);
        let none = self.unless(more, true);
        let next = self.aluk(Alu::Add, i, abi::ENTRY_SIZE as i64);
        leave(self, next);
        let e = self.entry(q, i);
        let k = self.ld(Mt::D, e, 0, Alias::Keys, Rep::Loose);
        let there = self.cmpk(Cc::Ne, k, (abi::TAG_REF | abi::EMPTY as u64) as i64);
        let gone = self.unless(there, true);
        let no = self.k(0, Rep::Bool);
        self.arm(&mut arms, no);
        // A gap says how far the next entry is, if none has gone since.
        self.start(gone);
        let far = self.ld(Mt::W, e, abi::ENTRY_VALUE, Alias::Entry, Rep::I32);
        let j = self.alu(Alu::Add, i, far);
        leave(self, j);
        let more = self.cmp(Cc::Lo, j, stop);
        let behind = self.unless(more, true);
        let e = self.entry(q, j);
        let k = self.ld(Mt::D, e, 0, Alias::Keys, Rep::Loose);
        let there = self.cmpk(Cc::Ne, k, (abi::TAG_REF | abi::EMPTY as u64) as i64);
        let again = self.unless(there, true);
        let next = self.aluk(Alu::Add, j, abi::ENTRY_SIZE as i64);
        leave(self, next);
        let no = self.k(0, Rep::Bool);
        self.arm(&mut arms, no);
        self.start(again);
        let j = self.rt(Rt::map_skip, &[t, i]);
        leave(self, j);
        self.go(head);
        self.start(behind);
        self.go(head);
        // Another table may have taken this one's place.
        self.start(none);
        let to = self.ld(Mt::W, q, abi::TABLE_MOVED, Alias::Keys, Rep::Ref);
        let last = self.cmpk(Cc::Eq, to, 0);
        let moved = self.unless(last, true);
        let yes = end(self);
        self.arm(&mut arms, yes);
        self.start(moved);
        let (i, t) = (self.rt(Rt::map_spot, &[t, i]), self.rt(Rt::map_now, &[t]));
        leave(self, i);
        self.st(Mt::W, p, abi::ITER_OVER, Alias::Iter, t);
        self.barrier(p, 0, &Ty::kinds(OBJ));
        self.go(head);
        self.meet(arms, Rep::Bool)
    }
    /// The address of an entry, from the table's and its place in there.
    fn entry(&mut self, table: V, place: V) -> V {
        let w = self.cv(Conv::Zext, place, Rep::I64);
        self.e(Op::A(Alu::Add), &[table, w], Rep::Ptr)
    }
    /// What the last step came to.
    pub(super) fn item(&mut self, it: V, w: Walk, what: u8, rep: Rep) -> V {
        let r = self.get(it, Rep::Ref);
        let p = self.ptr(r);
        let (at, over) = (self.ld(Mt::W, p, abi::ITER_AT, Alias::Iter, Rep::I32), self.ld(Mt::W, p, abi::ITER_OVER, Alias::Iter, Rep::Ref));
        let q = self.ptr(over);
        let (key, value): (V, V);
        match w {
            Walk::List(e) => {
                let i = self.aluk(Alu::Add, at, -1);
                self.out.range.insert(i, (0, abi::MAX_LEN as i64 - 1));
                key = i;
                value = if what == 1 { NONE } else {
                    let d = self.data(q, e);
                    self.load(e, d, i)
                };
            }
            Walk::Table { set } => {
                let i = self.aluk(Alu::Add, at, -(abi::ENTRY_SIZE as i64));
                let e = self.entry(q, i);
                key = self.ld(Mt::D, e, 0, Alias::Keys, Rep::Loose);
                value = if set || what == 1 { key } else { self.ld(Mt::D, e, abi::ENTRY_VALUE, Alias::Entry, Rep::Loose) };
            }
        }
        if what < 2 {
            return self.conv(if what == 1 { key } else { value }, rep);
        }
        let o = self.pair(it).unwrap();
        let (class, slot) = (self.l.class(o), self.l.elem(o));
        // Each has a type of its own, which is simpler than what the array has room for.
        let items: Vec<V> = [key, value]
            .into_iter()
            .enumerate()
            .map(|(i, x)| {
                let t = self.a.obj(o).tuple.as_ref().and_then(|t| t.get(i)).map(|c| rep_of(&c.ty)).filter(|&r| r != Rep::None);
                let x = if let Some(r) = t { self.conv(x, r) } else { x };
                self.conv(x, slot.rep())
            })
            .collect();
        let x = self.new_array(class, slot, &items);
        self.conv(x, rep)
    }
}
