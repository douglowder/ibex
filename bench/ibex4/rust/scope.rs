//! With objects that never move, a rooted object can be borrowed across calls back into JS.
use std::{
    cell::{Cell, RefCell},
    marker::PhantomData,
};
#[repr(C)]
pub struct Realm {
    base: *mut u8,
    top: u32,
    pub roots: *const RefCell<Vec<u32>>,
    pub ran: u32,
}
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
pub struct Row {
    pub shape: u32,
    pub meta: u32,
    pub x: Cell<f64>,
    pub y: Cell<f64>,
}
/// Roots pushed here are traced; they are popped when the scope ends.
pub struct Scope {
    base: *mut u8,
    roots: RefCell<Vec<u32>>,
}
impl Scope {
    #[inline]
    pub fn root<'s, T>(&'s self, g: Gc<'_, T>) -> &'s T {
        self.roots.borrow_mut().push(g.off);
        unsafe { &*self.base.add(g.off as usize).cast() }
    }
}
impl Realm {
    pub fn new(mem: &mut [u64]) -> Realm {
        Realm {
            base: mem.as_mut_ptr().cast(),
            top: 64,
            roots: std::ptr::null(),
            ran: 0,
        }
    }
    pub fn scope<R>(&mut self, f: impl for<'s> FnOnce(&'s Scope, &mut Realm) -> R) -> R {
        let s = Scope {
            base: self.base,
            roots: RefCell::new(Vec::with_capacity(16)),
        };
        let old = std::mem::replace(&mut self.roots, &s.roots);
        let r = f(&s, self);
        self.roots = old;
        r
    }
    pub fn row(&mut self, x: f64, y: f64) -> Gc<'_, Row> {
        let o = self.top;
        self.top += 24;
        unsafe {
            self.base.add(o as usize).cast::<Row>().write(Row {
                shape: 7 << 16,
                meta: 0,
                x: Cell::new(x),
                y: Cell::new(y),
            })
        }
        Gc {
            off: o,
            _p: PhantomData,
        }
    }
    /// Runs JS, which may allocate and collect.
    pub fn call_js(&mut self, f: impl Fn(&mut Realm)) {
        self.ran += 1;
        f(self)
    }
}
