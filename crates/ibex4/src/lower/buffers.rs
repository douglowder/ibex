//! What typed arrays and buffers say about themselves.

use super::arrays::Elems;
use super::objects::Key;
use super::*;

impl<'a> Low<'a> {
    /// Reads it directly if nothing but typed arrays, or nothing but buffers, comes here.
    pub(super) fn about_bytes(&mut self, v: V, base: V, name: Atom) -> bool {
        let what = self.a.p.atoms.bytes(name);
        let b = self.ty(base);
        let (objs, only) = (b.objs.list(), b.drop(NULLISH).only(OBJ) && !b.objs.any());
        let kinds: Vec<OKind> = objs.iter().map(|&o| self.a.obj(o).kind).collect();
        let Some(&first) = kinds.first().filter(|_| only) else { return false };
        let size = |k: OKind| match k {
            OKind::Typed(k) => abi::TYPED_SIZES[k as usize],
            OKind::Buffer => 1,
            _ => 0,
        };
        let same = size(first) != 0 && kinds.iter().all(|&k| size(k) == size(first));
        let typed = kinds.iter().all(|k| matches!(k, OKind::Typed(_)));
        let class = self.l.class(objs[0]);
        match what {
            b"byteLength" if same => {}
            b"buffer" | b"byteOffset" if typed => {}
            _ => return false,
        }
        let (buffer, offset) = (what == b"buffer", what == b"byteOffset");
        self.check_nullish(base, Key::Name(name), false);
        if self.dead {
            return true;
        }
        let r = self.get(base, Rep::Ref);
        let x = if buffer {
            self.rt(Rt::typed_buffer, &[r])
        } else if offset {
            self.rt(Rt::typed_offset, &[r])
        } else {
            let p = self.ptr(r);
            let n = self.ld(Mt::W, p, abi::ARR_LEN, Alias::ArrLen(class), Rep::I32);
            if size(first) == 1 { n } else { self.aluk(Alu::Mul, n, size(first) as i64) }
        };
        let x = self.conv(x, rep_of(self.ty(v)));
        self.set(v, x);
        true
    }
    /// The place `at` bytes into an array of bytes.
    fn place_in(&mut self, bytes: V, at: V) -> Option<(V, Alias)> {
        let Some(e @ Elems::Typed { kind: 1, .. }) = self.elems(bytes) else {
            self.unsupported("this function here");
            return None;
        };
        let r = self.get(bytes, Rep::Ref);
        let p = self.ptr(r);
        let (d, i) = (self.data(p, e), self.get(at, Rep::I32));
        let i = self.cv(Conv::Zext, i, Rep::I64);
        Some((self.e(Op::A(Alu::Add), &[d, i], Rep::Ptr), Alias::Elem(e.class())))
    }
    /// The kind of number that a call says it wants.
    fn kind_of_number(&self, k: V) -> usize {
        self.ty(k).num.lo as usize
    }
    /// Does something for one order of the bytes or the other.
    fn in_order(&mut self, little: V, kind: usize, rep: Rep, mut run: impl FnMut(&mut Self, bool) -> V) -> V {
        let known = if abi::TYPED_SIZES[kind] == 1 { Some(true) } else { self.ty(little).truth() };
        match known {
            Some(little) => run(self, !little),
            None => {
                let little = self.truthy(little);
                let run = std::cell::RefCell::new(run);
                self.either(little, rep, |s| run.borrow_mut()(s, false), |s| run.borrow_mut()(s, true))
            }
        }
    }
    /// `%load(bytes, at, kind, little)`: a number of any kind from any place that is far enough from the end.
    pub(super) fn load_bytes(&mut self, v: V, a: &[V]) {
        let k = self.kind_of_number(a[2]);
        let Some((p, al)) = self.place_in(a[0], a[1]) else { return };
        let size = abi::TYPED_SIZES[k];
        let rep = [Rep::I32, Rep::I32, Rep::I32, Rep::I32, Rep::I32, Rep::I32, Rep::I64, Rep::F64, Rep::F64][k];
        let x = self.in_order(a[3], k, rep, |s, turned| {
            let x = match (k, turned) {
                (7, false) => s.ld(Mt::F32, p, 0, al, Rep::F64),
                (8, false) => s.ld(Mt::Raw, p, 0, al, Rep::F64),
                (_, false) => {
                    let x = s.ld([Mt::I8, Mt::U8, Mt::U8, Mt::I16, Mt::U16, Mt::W, Mt::W][k], p, 0, al, Rep::I32);
                    return if k == 6 { s.cv(Conv::Zext, x, Rep::I64) } else { x };
                }
                (8, true) => {
                    let x = s.ld(Mt::D, p, 0, al, Rep::I64);
                    let x = s.cv(Conv::Rev, x, Rep::I64);
                    s.cv(Conv::Bits2F, x, Rep::F64)
                }
                _ => {
                    let x = s.ld(if size == 2 { Mt::U16 } else { Mt::W }, p, 0, al, Rep::I32);
                    let x = s.cv(Conv::Zext, x, Rep::I64);
                    let x = s.cv(Conv::Rev, x, Rep::I64);
                    let x = s.aluk(if matches!(k, 3 | 5) { Alu::Sar } else { Alu::Shr }, x, 64 - 8 * size as i64);
                    if k == 6 {
                        return x;
                    }
                    let x = s.cv(Conv::Low, x, Rep::I32);
                    if k < 6 {
                        return x;
                    }
                    s.cv(Conv::Half2F, x, Rep::F64)
                }
            };
            s.e(Op::F1(Fun::Canon), &[x], Rep::F64)
        });
        self.set(v, x);
    }
    /// `%store(bytes, at, kind, little, number)`
    pub(super) fn store_bytes(&mut self, a: &[V]) {
        let k = self.kind_of_number(a[2]);
        let Some((p, al)) = self.place_in(a[0], a[1]) else { return };
        let x = if k < 7 { self.to_i32(a[4]) } else { self.to_f64(a[4]) };
        let size = abi::TYPED_SIZES[k];
        self.in_order(a[3], k, Rep::None, |s, turned| {
            if !turned {
                s.st([Mt::U8, Mt::U8, Mt::U8, Mt::U16, Mt::U16, Mt::W, Mt::W, Mt::F32, Mt::F64][k], p, 0, al, x);
                return NONE;
            }
            let bits = match k {
                8 => s.cv(Conv::F2Bits, x, Rep::I64),
                7 => {
                    let x = s.cv(Conv::F2Half, x, Rep::I32);
                    s.cv(Conv::Zext, x, Rep::I64)
                }
                _ => s.cv(Conv::Zext, x, Rep::I64),
            };
            let y = s.cv(Conv::Rev, bits, Rep::I64);
            if size == 8 {
                s.st(Mt::D, p, 0, al, y);
                return NONE;
            }
            let y = s.aluk(Alu::Shr, y, 64 - 8 * size as i64);
            let y = s.cv(Conv::Low, y, Rep::I32);
            s.st(if size == 2 { Mt::U16 } else { Mt::W }, p, 0, al, y);
            NONE
        });
    }
}
