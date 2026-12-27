//! Typed arrays and the buffers they look at. Those that share memory are one to everything that asks what a store changes.

use super::*;
use ibex4_abi::{MAX_LEN, TYPED_SIZES};

impl Infer {
    /// Notes that a typed array gets memory of its own.
    pub(super) fn owns(&mut self, o: Obj) {
        self.buffers.entry(o).or_insert(None);
        if !self.obj(o).key.readers.is_empty() {
            self.own_buffer(o);
        }
    }
    fn own_buffer(&mut self, o: Obj) {
        if self.buffers.get(&o) == Some(&None) {
            let b = self.object(OKind::Buffer, self.obj(o).site);
            self.buffers.insert(o, Some(b));
            self.look_at(o, b);
        }
    }
    /// Notes that a typed array looks at a buffer.
    pub(super) fn look_at(&mut self, o: Obj, b: Obj) {
        self.views.insert((o, b));
        self.key_write(o, &Ty::obj(b));
    }
    /// The buffers that a typed array can be over. They stand where a `Map` keeps what its keys can be.
    pub(super) fn buffers_of(&mut self, o: Obj, r: Reader) -> Ty {
        let t = self.key_read(o, r);
        self.own_buffer(o);
        t.join(&self.obj(o).key.ty)
    }
    /// What a typed array or a buffer says about itself.
    pub(super) fn about_bytes(&mut self, o: Obj, name: Atom, r: Reader) -> Option<Ty> {
        let most = |n: f64| Ty::num(Num::ints(0.0, n.min(i32::MAX as f64)));
        Some(match (self.obj(o).kind, self.p.atoms.bytes(name)) {
            (OKind::Typed(k), b"BYTES_PER_ELEMENT") => Ty::num(Num::constant(TYPED_SIZES[k as usize] as f64)),
            (OKind::Typed(k), b"byteLength" | b"byteOffset") => most(MAX_LEN as f64 * TYPED_SIZES[k as usize] as f64),
            (OKind::Typed(_), b"buffer") => self.buffers_of(o, r),
            (OKind::Buffer, b"byteLength" | b"maxByteLength") => most(MAX_LEN as f64),
            (OKind::Buffer, b"detached" | b"resizable") => Ty::kinds(FALSE),
            _ => return None,
        })
    }
}
