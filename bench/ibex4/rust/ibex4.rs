//! Can Rust borrow typed JS objects in a moving heap, with misuse rejected at compile time?
use std::{cell::Cell, marker::PhantomData};
/// One realm. `&mut Realm` is the permission to run JS or allocate, so it is the permission to move objects.
#[repr(C)]
pub struct Realm {
    pub base: *mut u8,
    pub alloc: u32,
    pub limit: u32,
    pub epochs: [u32; 64],
    pub moves: u64,
}
/// A 32-bit reference whose validity is tied to a borrow of the realm.
#[repr(transparent)]
pub struct Gc<'r, T> {
    off: u32,
    _p: PhantomData<(&'r Realm, Cell<T>)>,
}
impl<T> Clone for Gc<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Gc<'_, T> {}
#[repr(C)]
pub struct Header {
    pub shape: u32,
    pub meta: u32,
}
/// Layout emitted by the compiler for `class Row { x: number; y: number; id: int32 }`.
#[repr(C)]
pub struct Row {
    pub h: Header,
    pub x: Cell<f64>,
    pub y: Cell<f64>,
    pub id: Cell<i32>,
    _pad: u32,
}
#[repr(C)]
pub struct Rows {
    pub h: Header,
    pub len: u32,
    _pad: u32,
}
impl Realm {
    #[inline(always)]
    pub fn get<'r, T>(&'r self, g: Gc<'r, T>) -> &'r T {
        unsafe { &*self.base.add(g.off as usize).cast() }
    }
    /// May collect: needs `&mut self`, so every outstanding `&Row` and `Gc<'r, _>` must be dead.
    pub fn alloc_row(&mut self, x: f64, y: f64, id: i32) -> u32 {
        let o = self.alloc;
        self.alloc += 32;
        if self.alloc > self.limit {
            self.collect()
        }
        let o = if self.alloc > self.limit { 64 } else { o };
        unsafe {
            self.base.add(o as usize).cast::<Row>().write(Row {
                h: Header {
                    shape: 7 << 16,
                    meta: 0,
                },
                x: Cell::new(x),
                y: Cell::new(y),
                id: Cell::new(id),
                _pad: 0,
            })
        }
        o
    }
    #[cold]
    fn collect(&mut self) {
        self.moves += 1
    }
    pub fn typed<'r, T>(&'r self, off: u32) -> Gc<'r, T> {
        Gc { off, _p: PhantomData }
    }
}
pub struct HostCap {
    pub slot: u32,
    pub epoch: u32,
}
/// #[ibex::export] host function: typed arguments, revocable authority, no handles.
#[inline(never)]
pub fn weigh_called(r: &Realm, cap: &HostCap, row: &Row) -> Result<f64, ()> {
    weigh(r, cap, row)
}
#[inline(always)]
pub fn weigh(r: &Realm, cap: &HostCap, row: &Row) -> Result<f64, ()> {
    if r.epochs[(cap.slot & 63) as usize] != cap.epoch {
        return Err(());
    }
    Ok(row.x.get() * 2.0 + row.y.get())
}
#[inline(always)]
fn rows<'r>(r: &'r Realm, a: Gc<'r, Rows>) -> &'r [u32] {
    let h = r.get(a);
    unsafe { std::slice::from_raw_parts((h as *const Rows).add(1).cast(), h.len as usize) }
}
#[inline(never)]
pub fn sum_called(r: &Realm, cap: &HostCap, a: Gc<Rows>) -> Result<f64, ()> {
    let mut s = 0.0;
    for &o in rows(r, a) {
        s += weigh_called(r, cap, r.get(r.typed::<Row>(o)))?
    }
    Ok(s)
}
#[inline(never)]
pub fn sum_inlined(r: &Realm, cap: &HostCap, a: Gc<Rows>) -> Result<f64, ()> {
    let mut s = 0.0;
    for &o in rows(r, a) {
        s += weigh(r, cap, r.get(r.typed::<Row>(o)))?
    }
    Ok(s)
}
