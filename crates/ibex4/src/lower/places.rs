//! Reads of properties that aren't at home. The place in the program that reads one remembers where objects of a few
//! shapes had it, so that only new shapes take a search.

use super::objects::Way;
use super::*;
use abi::place;

impl Low<'_> {
    /// Is it worth remembering anything here? Only the program's own objects have shapes that say where to look.
    fn remembers(&self, base: V) -> bool {
        let b = self.ty(base);
        let ours = |&o: &Obj| matches!(self.a.obj(o).kind, OKind::Literal | OKind::Instance(_) | OKind::Proto(_) | OKind::Json);
        self.places && !self.a.once(self.f, self.now) && b.may(OBJ) && (b.objs.any() || b.objs.list().iter().any(ours))
    }
    /// Reads `x.name`, where `x` is any value of `base`. The property is somewhere else than at home, or nowhere.
    pub(super) fn elsewhere(&mut self, base: V, x: V, name: V, rep: Rep) -> V {
        if !self.remembers(base) {
            let y = self.rt(Rt::get_prop, &[x, name]);
            return self.conv(y, rep);
        }
        let (p, s, is) = self.any_shape(x);
        let (here, i) = (self.im.reader(), self.aluk(Alu::And, s, place::SHAPES as i64 - 1));
        let (here, i) = (self.k(here as i64, Rep::Ref), self.cv(Conv::Zext, i, Rep::Ptr));
        let q = self.ptr(here);
        let q = self.e(Op::AShl(Alu::Add, 3), &[q, i], Rep::Ptr);
        let from = self.ld(Mt::W, q, 0, Alias::Meta, Rep::I32);
        let known = self.cmp(Cc::Eq, from, s);
        let known = is.map_or(known, |is| self.e(Op::A(Alu::And), &[is, known], Rep::Bool));
        self.either(
            known,
            rep,
            |s| {
                let at = s.ld(Mt::W, q, 4, Alias::Meta, Rep::I32);
                s.far(p, at)
            },
            |s| s.rt(Rt::get_here, &[x, name, here]),
        )
    }
    /// What's so far into an object's extra storage, or at this address.
    fn far(&mut self, p: V, at: V) -> V {
        let own = self.cmpk(Cc::Lo, at, place::FAR as i64);
        let x = self.ld(Mt::W, p, abi::H_META, Alias::Meta, Rep::Ref);
        let (x, none) = (self.aluk(Alu::And, x, 0xFFFF_FFF8), self.k(0, Rep::Ref));
        let x = self.sel(own, x, none);
        let (x, i) = (self.ptr(x), self.cv(Conv::Zext, at, Rep::Ptr));
        let q = self.e(Op::A(Alu::Add), &[x, i], Rep::Ptr);
        self.ld(Mt::D, q, 0, Alias::Meta, Rep::Loose)
    }
    /// Reads a property under a name, wherever it is. What a key can be besides text never is a name.
    pub(super) fn elem_elsewhere(&mut self, base: V, k: V, rep: Rep) -> Option<V> {
        let (b, kt) = (self.ty(base), self.ty(k));
        if !kt.may(STR) || kt.may(NUM) || !self.remembers(base) {
            return None;
        }
        // The name says where its home is and how a value is kept there.
        let at_home = |&n: &Atom| b.objs.any() || b.objs.list().iter().any(|&o| matches!(self.way(o, n), Way::Home(_) | Way::Born(_)));
        let some = kt.strs.list().iter().any(at_home);
        let slots: Option<Vec<Slot>> = kt.strs.list().iter().map(|n| self.l.homes.get(n).map(|h| h.slot)).collect();
        let slots = slots.filter(|s| some && s.iter().all(|s| s.store != abi::Store::I32));
        let (x, key, ask) = (self.raw(base), self.get(k, Rep::Ref), if kt.few_names() { Rt::elem_here } else { Rt::any_here });
        let (p, shape, is) = self.any_shape(x);
        let Some(slots) = slots else { return Some(self.keyed(x, key, (p, shape, is), rep, ask)) };
        let q = self.ptr(key);
        let off = self.ld(Mt::U16, q, abi::STR_HOME, Alias::Frozen, Rep::I32);
        let off = self.cv(Conv::Zext, off, Rep::Ptr);
        let rec = self.record(shape);
        let row = self.e(Op::A(Alu::Add), &[rec, off], Rep::Ptr);
        let have = self.ld(Mt::W, row, abi::SHAPES + abi::sh::ROW, Alias::Frozen, Rep::Ref);
        let ok = self.cmp(Cc::Eq, have, key);
        let ok = is.map_or(ok, |is| self.e(Op::A(Alu::And), &[is, ok], Rep::Bool));
        let read = |s: &mut Self| {
            let at = s.e(Op::A(Alu::Add), &[p, off], Rep::Ptr);
            if slots.iter().all(|x| *x == slots[0]) {
                return s.ld(slots[0].mt(), at, 0, Alias::Fields, slots[0].rep());
            }
            let wide = s.ld(Mt::D, at, 0, Alias::Fields, Rep::Loose);
            if slots.iter().all(|x| x.store != abi::Store::Ref) {
                return wide;
            }
            let short = s.ld(Mt::W, at, 0, Alias::Fields, Rep::Ref);
            let short = s.conv(short, Rep::Loose);
            let how = s.ld(Mt::U8, q, abi::STR_HOME + 2, Alias::Frozen, Rep::I32);
            let how = s.aluk(Alu::And, how, 3);
            let is = s.cmpk(Cc::Eq, how, abi::Store::Ref as i64);
            s.sel(is, short, wide)
        };
        Some(self.either(ok, rep, read, |s| s.keyed(x, key, (p, shape, is), rep, ask)))
    }
    /// The same for something that isn't at home. Entries say which name they are about as well.
    fn keyed(&mut self, x: V, key: V, (p, s, is): (V, V, Option<V>), rep: Rep, ask: Rt) -> V {
        let here = self.im.reader();
        let here = self.k(here as i64, Rep::Ref);
        let i = self.e(Op::AK(Alu::Shr, 4), &[key], Rep::I32);
        let i = self.e(Op::A(Alu::Xor), &[i, s], Rep::I32);
        let i = self.aluk(Alu::And, i, place::NAMES as i64 - 1);
        let (q, i) = (self.ptr(here), self.cv(Conv::Zext, i, Rep::Ptr));
        let q = self.e(Op::AShl(Alu::Add, 4), &[q, i], Rep::Ptr);
        let (from, name) = (self.ld(Mt::W, q, 0, Alias::Meta, Rep::I32), self.ld(Mt::W, q, 4, Alias::Meta, Rep::Ref));
        let (a, b) = (self.cmp(Cc::Eq, from, s), self.cmp(Cc::Eq, name, key));
        let known = self.e(Op::A(Alu::And), &[a, b], Rep::Bool);
        let known = is.map_or(known, |is| self.e(Op::A(Alu::And), &[is, known], Rep::Bool));
        self.either(
            known,
            rep,
            |s| {
                let at = s.ld(Mt::W, q, 8, Alias::Meta, Rep::I32);
                s.far(p, at)
            },
            |s| {
                let k = s.conv(key, Rep::Loose);
                s.rt(ask, &[x, k, here])
            },
        )
    }
}
