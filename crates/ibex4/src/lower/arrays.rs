//! Arrays and typed arrays.

use super::among::Among;
use super::objects::Key;
use super::tables::Name;
use super::*;

/// How a value's elements are laid out, when everything it can be agrees.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Elems {
    Array { class: u32, slot: Slot, holes: bool },
    Typed { class: u32, kind: u8 },
}
impl Elems {
    pub(super) fn class(self) -> u32 {
        match self {
            Elems::Array { class, .. } | Elems::Typed { class, .. } => class,
        }
    }
    fn mt(self) -> Mt {
        match self {
            Elems::Array { slot, .. } => slot.mt(),
            Elems::Typed { kind, .. } => [Mt::I8, Mt::U8, Mt::U8, Mt::I16, Mt::U16, Mt::W, Mt::W, Mt::F32, Mt::Raw][kind as usize],
        }
    }
}

impl<'a> Low<'a> {
    pub(super) fn elems(&self, v: V) -> Option<Elems> {
        let t = self.ty(v);
        if !t.drop(NULLISH).only(OBJ) || t.objs.any() {
            return None;
        }
        self.elems_of(t.objs.list())
    }
    pub(super) fn elems_of(&self, objs: &[Obj]) -> Option<Elems> {
        let mut out: Option<Elems> = None;
        for &o in objs {
            let x = self.a.obj(o);
            let mut e = match x.kind {
                OKind::Array => Elems::Array { class: self.l.class(o), slot: self.l.elem(o), holes: x.holes },
                OKind::Typed(k) if k < 9 => Elems::Typed { class: self.l.class(o), kind: k },
                _ => return None,
            };
            if let (Some(Elems::Array { holes: h, .. }), Elems::Array { holes, .. }) = (out, &mut e) {
                *holes |= h;
                out = Some(e);
            }
            if out.is_some_and(|p| p != e) {
                return None;
            }
            out = Some(e);
        }
        out
    }
    /// The shape that arrays laid out like this are made with.
    fn kind_shape(&self, o: Obj) -> Option<u32> {
        match self.a.obj(o).kind {
            OKind::Array => Some(self.l.elem(o).array()),
            OKind::Typed(k) if k < 9 => Some(abi::shape::TYPED + k as u32),
            _ => None,
        }
    }
    /// If a value is one of a few kinds of arrays, whether it is of the first kind, and its type for either answer.
    pub(super) fn array_kinds(&mut self, base: V) -> Option<(V, Ty, Ty)> {
        let b = self.ty(base).clone();
        if !b.only(OBJ) || b.objs.any() {
            return None;
        }
        let kinds: Vec<u32> = b.objs.list().iter().map(|&o| self.kind_shape(o)).collect::<Option<_>>()?;
        let first = *kinds.first()?;
        let mut all = kinds.clone();
        all.sort();
        all.dedup();
        if !(2..=4).contains(&all.len()) {
            return None;
        }
        let part = |same: bool| {
            let mut t = b.clone();
            t.objs = b.objs.filter(|o| (self.kind_shape(o) == Some(first)) == same);
            t
        };
        let (x, y) = (part(true), part(false));
        // Each part has to be laid out in one way, or this would ask again and learn nothing.
        self.elems_of(x.objs.list())?;
        let r = self.get(base, Rep::Ref);
        let p = self.ptr(r);
        let s = self.ld(Mt::W, p, abi::H_SHAPE, Alias::Shape, Rep::I32);
        Some((self.cmpk(Cc::Eq, s, first as i64), x, y))
    }
    pub(super) fn len(&mut self, p: V, e: Elems) -> V {
        let n = self.ld(Mt::W, p, abi::ARR_LEN, Alias::ArrLen(e.class()), Rep::I32);
        self.out.range.entry(n).or_insert((0, abi::MAX_LEN as i64));
        n
    }
    /// Pointer to element 0.
    pub(super) fn data(&mut self, p: V, e: Elems) -> V {
        let r = self.ld(Mt::W, p, abi::ARR_STORE, Alias::ArrStore(e.class()), Rep::Ref);
        self.ptr(r)
    }
    /// The element at a position that is in bounds. A hole reads as undefined.
    pub(super) fn load(&mut self, e: Elems, data: V, i: V) -> V {
        let al = Alias::Elem(e.class());
        let m = e.mt();
        match e {
            Elems::Array { slot, holes, .. } => {
                let x = self.e(Op::LdX(m, al), &[data, i], slot.rep());
                if holes && matches!(slot.store, abi::Store::Ref | abi::Store::Any) {
                    let tag = if slot.store == abi::Store::Any { abi::TAG_REF as i64 } else { 0 };
                    let hole = self.cmpk(Cc::Eq, x, tag | abi::EMPTY as i64);
                    let u = self.k(tag | abi::UNDEF as i64, slot.rep());
                    return self.sel(hole, u, x);
                }
                x
            }
            Elems::Typed { kind: 6, .. } => {
                let x = self.e(Op::LdX(m, al), &[data, i], Rep::I32);
                self.cv(Conv::Zext, x, Rep::I64)
            }
            Elems::Typed { kind: 7 | 8, .. } => {
                let x = self.e(Op::LdX(m, al), &[data, i], Rep::F64);
                self.e(Op::F1(Fun::Canon), &[x], Rep::F64)
            }
            Elems::Typed { .. } => self.e(Op::LdX(m, al), &[data, i], Rep::I32),
        }
    }
    /// Is there an element at a position that is in bounds?
    pub(super) fn filled(&mut self, e: Elems, data: V, i: V) -> V {
        let Elems::Array { slot, holes: true, .. } = e else { return self.k(1, Rep::Bool) };
        let tag = match slot.store {
            abi::Store::Any => abi::TAG_REF as i64,
            abi::Store::Ref => 0,
            _ => return self.k(1, Rep::Bool),
        };
        let x = self.e(Op::LdX(e.mt(), Alias::Elem(e.class())), &[data, i], slot.rep());
        self.cmpk(Cc::Ne, x, tag | abi::EMPTY as i64)
    }
    /// Stores an element that is in bounds.
    pub(super) fn store(&mut self, e: Elems, data: V, i: V, x: V, t: &Ty) {
        let x = match e {
            Elems::Array { slot, .. } => self.conv(x, slot.rep()),
            _ => x,
        };
        self.e(Op::StX(e.mt(), Alias::Elem(e.class())), &[data, i, x], Rep::None);
        if let Elems::Array { slot, .. } = e {
            if matches!(slot.store, abi::Store::Ref | abi::Store::Any) {
                self.barrier(data, -(abi::ELEM_DATA as i32), t);
            }
        }
    }
    /// A number as an index, and whether it is one below `n`.
    pub(super) fn index(&mut self, k: V, n: V) -> (V, V) {
        let t = self.ty(k);
        if t.num.fits_i32() {
            let i = self.get(k, Rep::I32);
            return (i, self.cmp(Cc::Lo, i, n));
        }
        if rep_of(t) == Rep::I64 {
            let w = self.get(k, Rep::I64);
            return self.below(w, n);
        }
        let f = self.get(k, Rep::F64);
        let i = self.cv(Conv::JsI32, f, Rep::I32);
        let g = self.conv(i, Rep::F64);
        let whole = self.cmp(Cc::Eq, f, g);
        let ok = self.cmp(Cc::Lo, i, n);
        (i, self.e(Op::A(Alu::And), &[whole, ok], Rep::Bool))
    }
    /// The low half of a 64-bit position, and whether the position is below `n`.
    pub(super) fn below(&mut self, w: V, n: V) -> (V, V) {
        let m = self.cv(Conv::Zext, n, Rep::I64);
        let ok = self.cmp(Cc::Lo, w, m);
        (self.cv(Conv::Low, w, Rep::I32), ok)
    }
    pub(super) fn within(&mut self, base: V, k: V) -> bool {
        self.objs(base).iter().all(|&o| self.a.in_bounds(self.f, o, base, k))
    }

    fn get_elem(&mut self, v: V, base: V, k: V) {
        if self.from_pattern() {
            self.check_nullish(base, Key::At(k), false);
        }
        if self.dead || self.get_named(v, base) {
            return;
        }
        let x = self.elem(v, base, k);
        self.set(v, x);
    }
    /// Does a key that may be something else turn out to be a number? Such a key is often an element of another array,
    /// and might be missing.
    fn number(&mut self, base: V, k: V) -> Option<V> {
        let (b, kt) = (self.ty(base), self.ty(k));
        let arrays = b.only(OBJ) && !b.objs.any() && !b.objs.list().is_empty() && b.objs.list().iter().all(|&o| self.kind_shape(o).is_some());
        let split = kt.may(NUM) && !kt.only(NUM) && (arrays || self.elems(base).is_some() || b.only(STR) || self.dictionaries(base));
        split.then(|| self.is_kind(k, NUM))
    }
    fn elem(&mut self, v: V, base: V, k: V) -> V {
        let (t, b, kt) = (self.ty(v), self.ty(base), self.ty(k));
        if self.is_record(base) {
            self.check_nullish(base, Key::At(k), false);
            return if self.dead { NONE } else { self.group(v, base, k) };
        }
        let rep = rep_of(t);
        if b.may(NULLISH) && !b.only(NULLISH) {
            self.check_nullish(base, Key::At(k), false);
            if self.dead {
                return NONE;
            }
            return self.with(base, b.drop(NULLISH), |s| s.elem(v, base, k));
        }
        if kt.only(NUM) && b.may(STR) && !b.only(STR) {
            let is = self.is_kind(base, STR);
            return self.either(is, rep, |s| s.with(base, b.keep(STR), |s| s.elem(v, base, k)), |s| s.with(base, b.drop(STR), |s| s.elem(v, base, k)));
        }
        if let Some(is) = self.number(base, k) {
            return self.either(is, rep, |s| s.with(k, kt.keep(NUM), |s| s.elem(v, base, k)), |s| s.with(k, kt.drop(NUM), |s| s.elem(v, base, k)));
        }
        if kt.only(NUM) {
            if let Some(e) = self.elems(base) {
                self.check_nullish(base, Key::At(k), false);
                if self.dead {
                    return NONE;
                }
                let r = self.get(base, Rep::Ref);
                let p = self.ptr(r);
                if self.within(base, k) && kt.num.fits_i32() {
                    let i = self.get(k, Rep::I32);
                    let d = self.data(p, e);
                    return self.load(e, d, i);
                }
                if let Some(known) = constant(self.a, t) {
                    return self.known(known, rep);
                }
                let n = self.len(p, e);
                let (i, ok) = self.index(k, n);
                return self.either(
                    ok,
                    rep,
                    |s| {
                        let d = s.data(p, e);
                        s.load(e, d, i)
                    },
                    |s| {
                        if !t.may(UNDEF) {
                            return s.rt(Rt::arr_changed, &[]);
                        }
                        if kt.num.position() || !s.objs(base).iter().any(|&o| s.a.obj(o).beside) {
                            return s.missing(rep);
                        }
                        let (x, y) = (s.raw(base), s.raw(k));
                        s.rt(Rt::get_elem, &[x, y])
                    },
                );
            }
            if let Some((is, x, y)) = self.array_kinds(base) {
                return self.either(is, rep, |s| s.with(base, x, |s| s.elem(v, base, k)), |s| s.with(base, y, |s| s.elem(v, base, k)));
            }
            if let Some((is, x, y)) = self.among(base, Among::Array, None) {
                return self.either(is, rep, |s| s.with(base, x, |s| s.elem(v, base, k)), |s| s.with(base, y, |s| s.elem(v, base, k)));
            }
            if b.only(OBJ) && !b.objs.any() && b.objs.list().iter().all(|&o| self.a.no_numbers(o)) {
                return self.missing(rep);
            }
            if b.only(STR) {
                let r = self.get(base, Rep::Ref);
                if !t.may(UNDEF) && kt.num.fits_i32() {
                    let i = self.get(k, Rep::I32);
                    let c = self.char_at(r, i);
                    return self.char_text(c);
                }
                let p = self.ptr(r);
                let n = self.ld(Mt::W, p, abi::STR_LEN, Alias::Frozen, Rep::I32);
                let (i, ok) = self.index(k, n);
                return self.either(
                    ok,
                    rep,
                    |s| {
                        let c = s.char_at(r, i);
                        s.char_text(c)
                    },
                    |s| s.missing(rep),
                );
            }
        }
        if let Some(n) = self.one_name(kt) {
            self.get_prop(v, base, n);
            let x = if self.dead { NONE } else { self.get(v, rep) };
            self.val[v as usize] = NONE;
            return x;
        }
        if self.dictionaries(base) && kt.may(NUM | STR | SYM) {
            let Some(first) = self.key_kind(kt) else { return self.dict_get(base, Name::At(k), rep) };
            let is = self.is_kind(k, first);
            return self.either(is, rep, |s| s.with(k, kt.keep(first), |s| s.elem(v, base, k)), |s| s.with(k, kt.drop(first), |s| s.elem(v, base, k)));
        }
        if let Some(x) = self.named(v, base, k) {
            return x;
        }
        if let Some(first) = self.some_named(kt) {
            let is = self.is_kind(k, first);
            return self.either(is, rep, |s| s.with(k, kt.keep(first), |s| s.elem(v, base, k)), |s| s.with(k, kt.drop(first), |s| s.elem(v, base, k)));
        }
        if let Some(x) = self.elem_elsewhere(base, k, rep) {
            return x;
        }
        let (x, y) = (self.raw(base), self.raw(k));
        let z = self.rt(if kt.few_names() { Rt::get_elem } else { Rt::get_any }, &[x, y]);
        self.conv(z, rep)
    }
    /// The name that a key always is, if that isn't a number.
    fn one_name(&self, kt: &Ty) -> Option<Atom> {
        match constant(self.a, kt)? {
            Known::Sym(n) => Some(n),
            Known::Str(n) => Some(n).filter(|&n| !self.a.p.atoms.is_numeric(n)),
            _ => None,
        }
    }
    /// Is a key one of a few names or something else, such as a missing element? Then which kind of name.
    fn some_named(&self, kt: &Ty) -> Option<u16> {
        self.key_kind(&if kt.strs.any() { kt.drop(STR) } else { kt.clone() }).filter(|&x| !kt.only(x) && !(x == SYM && kt.syms.any()))
    }
    fn set_elem(&mut self, base: V, k: V, val: V, define: bool) {
        let (kt, t) = (self.ty(k), self.ty(val));
        if let Some(is) = self.number(base, k) {
            self.check_nullish(base, Key::At(k), true);
            if self.dead {
                return;
            }
            let put = |s: &mut Self| {
                s.set_elem(base, k, val, define);
                NONE
            };
            self.either(is, Rep::None, |s| s.with(k, kt.keep(NUM), put), |s| s.with(k, kt.drop(NUM), put));
            return;
        }
        if kt.only(NUM) {
            if let Some(e) = self.elems(base) {
                self.check_nullish(base, Key::At(k), true);
                if self.dead {
                    return;
                }
                let x = match e {
                    Elems::Array { slot, .. } => self.get(val, slot.rep()),
                    Elems::Typed { kind: 7 | 8, .. } => self.to_f64(val),
                    Elems::Typed { kind: 2, .. } => {
                        let f = self.to_f64(val);
                        let (lo, hi) = (self.f(0.0), self.f(255.0));
                        let f = self.fpu(Fpu::Max, f, lo);
                        let f = self.fpu(Fpu::Min, f, hi);
                        let f = self.e(Op::F1(Fun::Even), &[f], Rep::F64);
                        self.cv(Conv::F2I, f, Rep::I32)
                    }
                    Elems::Typed { .. } => self.to_i32(val),
                };
                let r = self.get(base, Rep::Ref);
                let p = self.ptr(r);
                if self.within(base, k) && kt.num.fits_i32() {
                    let i = self.get(k, Rep::I32);
                    let d = self.data(p, e);
                    return self.store(e, d, i, x, t);
                }
                let n = self.len(p, e);
                let (i, ok) = self.index(k, n);
                let kx = self.raw(k);
                self.either(
                    ok,
                    Rep::None,
                    |s| {
                        let d = s.data(p, e);
                        s.store(e, d, i, x, t);
                        NONE
                    },
                    |s| match e {
                        _ if s.within(base, k) => s.rt(Rt::arr_changed, &[]),
                        Elems::Array { .. } if s.src.ours => s.rt(Rt::arr_put, &[r, kx, x]),
                        Elems::Array { .. } => {
                            // Right behind the last element, this is another way to add one.
                            let to = rep_of(kt);
                            let (j, n) = (s.get(k, to), s.conv(n, to));
                            let last = s.cmp(Cc::Eq, j, n);
                            let add = |s: &mut Self| {
                                s.push(r, e, x, t);
                                NONE
                            };
                            s.either(last, Rep::None, add, |s| s.rt(Rt::set_elem, &[r, kx, x]))
                        }
                        _ => NONE,
                    },
                );
                return;
            }
        }
        if kt.only(NUM) {
            if let Some((is, x, y)) = self.array_kinds(base) {
                let put = |s: &mut Self| {
                    s.set_elem(base, k, val, define);
                    NONE
                };
                self.either(is, Rep::None, |s| s.with(base, x, put), |s| s.with(base, y, put));
                return;
            }
        }
        if let Some(n) = self.one_name(kt) {
            return self.set_prop(base, n, val, define);
        }
        if self.dictionaries(base) && kt.may(NUM | STR | SYM) {
            let Some(first) = self.key_kind(kt) else { return self.dict_set(base, Name::At(k), val, define) };
            let is = self.is_kind(k, first);
            let put = |s: &mut Self| {
                s.set_elem(base, k, val, define);
                NONE
            };
            self.either(is, Rep::None, |s| s.with(k, kt.keep(first), put), |s| s.with(k, kt.drop(first), put));
            return;
        }
        if self.set_named(base, k, val, define) {
            return;
        }
        if let Some(first) = self.some_named(kt) {
            let is = self.is_kind(k, first);
            let put = |s: &mut Self| {
                s.set_elem(base, k, val, define);
                NONE
            };
            self.either(is, Rep::None, |s| s.with(k, kt.keep(first), put), |s| s.with(k, kt.drop(first), put));
            return;
        }
        let (x, y, z) = (self.raw(base), self.raw(k), self.raw(val));
        self.rt(if define { Rt::def_elem } else { Rt::set_elem }, &[x, y, z]);
    }

    /// A new array holding these values, already in the slot's format.
    pub(super) fn new_array(&mut self, class: u32, slot: Slot, items: &[V]) -> V {
        let n = items.len() as u32;
        if n == 0 {
            let p = self.alloc(abi::ARR_SIZE, slot.array());
            let w = self.k((abi::NO_STORE as i64) << 32, Rep::I64);
            self.st(Mt::D, p, abi::ARR_LEN, Alias::ArrLen(class), w);
            return self.conv(p, Rep::Ref);
        }
        // Many constants are copied in one go.
        let constant = |x: &V| match self.out.op(*x) {
            Op::I(k) => Some(*k as u64),
            Op::Num(n) => Some(n.0),
            _ => None,
        };
        if let (true, Some(all)) = (n > 16, items.iter().map(constant).collect::<Option<Vec<u64>>>()) {
            let bytes = all.iter().flat_map(|x| x.to_le_bytes().into_iter().take(slot.size() as usize)).collect();
            let from = self.im.raw(bytes);
            let args = [slot.array(), n, from].map(|k| self.i(k as i64));
            return self.rt(Rt::arr_copy, &args);
        }
        let e = Elems::Array { class, slot, holes: false };
        let size = (abi::ELEM_DATA + n * slot.size()).next_multiple_of(8);
        if size > 2048 {
            let (s, k) = (self.i(slot.array() as i64), self.i(n as i64));
            let r = self.rt(Rt::arr_new, &[s, k]);
            let p = self.ptr(r);
            let d = self.data(p, e);
            for (i, &x) in items.iter().enumerate() {
                self.st(slot.mt(), d, i as u32 * slot.size(), Alias::Elem(class), x);
            }
            return r;
        }
        // The array and its storage are allocated together. The code may keep nothing but the address of the first,
        // and the collector finds the storage by the array, but not the other way around.
        let (p, s) = (self.e(Op::Alloc(abi::ARR_SIZE + size), &[], Rep::Ptr), abi::ARR_SIZE);
        self.header(p, 0, slot.array());
        self.header(p, s, slot.storage());
        let (len, cap) = (self.i(n as i64), self.k(n as i64, Rep::I64));
        self.st(Mt::D, p, s + abi::ELEM_CAP, Alias::ArrStore(class), cap);
        for (i, &x) in items.iter().enumerate() {
            self.st(slot.mt(), p, s + abi::ELEM_DATA + i as u32 * slot.size(), Alias::Elem(class), x);
        }
        let r = self.conv(p, Rep::Ref);
        let store = self.aluk(Alu::Add, r, (s + abi::ELEM_DATA) as i64);
        self.st(Mt::W, p, abi::ARR_LEN, Alias::ArrLen(class), len);
        self.st(Mt::W, p, abi::ARR_STORE, Alias::ArrStore(class), store);
        r
    }
    /// Appends one value, already in the slot's format. Returns the new length.
    pub(super) fn push(&mut self, r: V, e: Elems, x: V, t: &Ty) -> V {
        let Elems::Array { class, slot, .. } = e else { unreachable!() };
        let p = self.ptr(r);
        let n = self.len(p, e);
        let store = self.ld(Mt::W, p, abi::ARR_STORE, Alias::ArrStore(class), Rep::Ref);
        let d = self.ptr(store);
        let cap = self.ld(Mt::W, d, (abi::ELEM_CAP as i32 - abi::ELEM_DATA as i32) as u32, Alias::ArrStore(class), Rep::I32);
        let room = self.cmp(Cc::Lt, n, cap);
        let next = self.aluk(Alu::Add, n, 1);
        self.out.range.insert(next, (1, abi::MAX_LEN as i64));
        let store = self.either(room, Rep::Ref, |_| store, |s| s.rt(Rt::arr_grow, &[r, next]));
        let d = self.ptr(store);
        self.e(Op::StX(slot.mt(), Alias::Elem(class)), &[d, n, x], Rep::None);
        if matches!(slot.store, abi::Store::Ref | abi::Store::Any) {
            self.barrier(d, -(abi::ELEM_DATA as i32), t);
        }
        self.st(Mt::W, p, abi::ARR_LEN, Alias::ArrLen(class), next);
        next
    }

    /// The first use of an array literal without elements at its beginning, if that adds those of another array or what
    /// is in a table.
    fn begins_as(&mut self, v: V) -> Option<V> {
        if !self.src.args(v).is_empty() {
            return None;
        }
        let mut rest = self.src.b(self.from).insts.iter().copied().skip_while(|&x| x != v).skip(1);
        let first = rest.find(|&x| self.src.args(x).contains(&v))?;
        let a = self.src.args(first);
        if self.src.op(first) != &Op::ArrSpread || a[0] != v || a[1] == v {
            return None;
        }
        let (x, t) = (a[1], self.ty(a[1]).drop(NULLISH));
        (!t.is_none() && self.with(x, t, |s| s.a.only_arrays(s.ty(x)) || s.has_table(x))).then_some(first)
    }
    /// Raises the error for going over null or undefined, when the value can be either.
    fn check_spread(&mut self, x: V, call: bool) {
        let ok = self.is_kind(x, !NULLISH);
        if self.out.int(ok) == Some(1) {
            return;
        }
        let bad = self.unless(ok, true);
        let good = self.cur;
        self.start(bad);
        let (x, none, call, said) = (self.raw(x), self.k(0, Rep::Ref), self.i(call as i64), self.said());
        self.rt(Rt::arr_push_all, &[none, x, call, said]);
        self.end(Term::Dead);
        self.start(good);
    }
    pub(super) fn array_op(&mut self, v: V, op: &Op, a: &[V]) {
        match *op {
            // Most often something is there, though it may be `undefined` as far as its type goes.
            Op::ArrSpread | Op::Items if self.ty(a[a.len() - 1]).may(NULLISH) && self.ty(a[a.len() - 1]).k & !NULLISH == OBJ => {
                let x = a[a.len() - 1];
                self.check_spread(x, op == &Op::Items);
                let t = self.ty(x).drop(NULLISH);
                self.with(x, t, |s| s.array_op(v, op, a));
            }
            Op::GetElem => self.get_elem(v, a[0], a[1]),
            Op::SetElem => {
                self.guard_elem(a[0], a[1]);
                self.checked(v, [a[0], a[1], a[2]], |s| s.set_elem(a[0], a[1], a[2], false));
            }
            Op::DefElem => self.set_elem(a[0], a[1], a[2], true),
            // It begins as a copy of another array, which is made then.
            Op::NewArr if self.begins_as(v).is_some() => {}
            Op::NewArr => {
                let o = self.site(v, 0).unwrap();
                let slot = self.l.elem(o);
                let items: Vec<V> = a.iter().map(|&x| self.get(x, slot.rep())).collect();
                let r = self.new_array(self.l.class(o), slot, &items);
                self.set(v, r);
            }
            Op::ArrPush => {
                let e = self.elems(a[0]).unwrap();
                let Elems::Array { slot, .. } = e else { unreachable!() };
                let (r, x) = (self.get(a[0], Rep::Ref), self.get(a[1], slot.rep()));
                self.push(r, e, x, self.ty(a[1]));
            }
            Op::ArrSpread if self.a.only_arrays(self.ty(a[1])) || self.begins_as(a[0]) == Some(v) => {
                // What the literal adds after this has room as well.
                let after = self.src.b(self.from).insts.iter().skip_while(|&&x| x != v).filter(|&&x| self.src.op(x) == &Op::ArrPush && self.src.args(x)[0] == a[0]);
                let more = self.i(after.count() as i64);
                if self.begins_as(a[0]) == Some(v) {
                    let slot = self.l.elem(self.site(a[0], 0).unwrap());
                    if self.has_table(a[1]) {
                        let r = self.items(v, a[1], slot, more);
                        return self.set(a[0], r);
                    }
                    let (x, s) = (self.get(a[1], Rep::Ref), self.i(slot.array() as i64));
                    let r = self.rt(Rt::arr_spread, &[x, more, s]);
                    return self.set(a[0], r);
                }
                let (r, x) = (self.get(a[0], Rep::Ref), self.get(a[1], Rep::Ref));
                self.rt(Rt::arr_append, &[r, x, more]);
            }
            Op::ArrSpread if self.a.generator(self.ty(a[1])).is_some() && self.elems(a[0]).is_some() => {
                let (r, e) = (self.get(a[0], Rep::Ref), self.elems(a[0]).unwrap());
                let Elems::Array { slot, .. } = e else { unreachable!() };
                let (head, body, exit) = (self.block(false), self.block(false), self.block(false));
                self.end(Term::Jmp(head));
                self.cur = head;
                self.dead = false;
                let done = self.advance(a[1], Arg::Undef, 0);
                self.end(Term::Br(done, exit, body));
                self.start(body);
                let x = self.last(a[1], false, slot.rep());
                self.push(r, e, x, &Ty::any());
                self.e(Op::Poll, &[], Rep::None);
                self.end(Term::Jmp(head));
                self.start(exit);
            }
            Op::ArrSpread => {
                let (r, x) = (self.get(a[0], Rep::Ref), self.raw(a[1]));
                let (what, said) = (self.i(self.pairs(v) << 8), self.said());
                self.rt(Rt::arr_push_all, &[r, x, what, said]);
            }
            Op::Items if self.a.only_arrays(self.ty(a[0])) => self.alias(v, a[0]),
            Op::Items if self.has_table(a[0]) => {
                let (slot, none) = (self.l.elem(self.site(v, 0).unwrap()), self.i(0));
                let r = self.items(v, a[0], slot, none);
                self.set(v, r);
            }
            Op::Items => {
                let o = self.site(v, 0).unwrap();
                let r = self.new_array(self.l.class(o), self.l.elem(o), &[]);
                let (x, what, said) = (self.raw(a[0]), self.i(self.pairs(v) << 8 | 1), self.said());
                self.rt(Rt::arr_push_all, &[r, x, what, said]);
                self.set(v, r);
            }
            Op::Rest(_) if self.l.sigs[self.f as usize].counted => {}
            Op::Rest(_) => {
                let n = self.out.params.len() - 1;
                let x = self.param(n);
                self.set(v, x);
            }
            _ => unreachable!(),
        }
    }
}
