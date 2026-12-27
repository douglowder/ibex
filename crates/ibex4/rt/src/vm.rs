//! The VM's memory and the values in it, as compiled code sees them.
//!
//! @ref LLP 0038#4-values-and-objects — references are offsets in a cage, and the VM's fields are at its base

use alloc::boxed::Box;
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind, sh, vm as at};

/// A reference: an offset in the cage.
pub type R = u32;
/// A value of any type.
pub type V = u64;

pub const UNDEF: V = abi::reference(abi::UNDEF);
pub const NULL: V = abi::reference(abi::NULL);
pub const TRUE: V = abi::reference(abi::TRUE);
pub const FALSE: V = abi::reference(abi::FALSE);
pub const EMPTY: V = abi::reference(abi::EMPTY);
const NAN: V = 0x7FF8 << 48;

/// An exception is on its way. The value is in the VM.
#[derive(Debug)]
pub struct Thrown;
pub type Res<T> = Result<T, Thrown>;

/// The base of the cage.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Vm(pub *mut u8);

/// What the instances of one of the program's classes inherit from.
pub struct Class {
    pub at: R,
    pub name: R,
    /// Does it say itself whose it is, under `constructor`?
    pub named: bool,
    /// The place of the built-in class of errors that it extends, counted from 1.
    pub error: u8,
}

/// What the runtime keeps outside the cage.
pub struct State {
    pub p: &'static abi::Program,
    pub gc: crate::gc::Gc,
    pub shapes: Vec<crate::object::Shape>,
    /// How shapes lead to other shapes, and other facts about pairs of numbers.
    pub steps: crate::table::Pairs,
    pub atoms: crate::text::Atoms,
    /// Strings for small integers and single characters, made when first needed.
    pub small: [R; 256],
    /// The hashes of all names that built-in objects have, in a table with room for four times as many.
    pub usual: Vec<u32>,
    /// The names of whole numbers that were used as property keys lately, by their last bits.
    pub numbers: [(i32, R); 1024],
    /// The texts of whole numbers since the last collection, by their last bits.
    pub whole: [(i32, R); 1024],
    pub builtins: Vec<R>,
    /// Values that only Rust code is holding on to, in memory the collector doesn't scan.
    pub temps: Vec<V>,
    /// Arrays whose elements are being turned into text.
    pub joining: Vec<R>,
    pub names: crate::text::Names,
    pub classes: Vec<Class>,
    /// The shape of objects that say themselves what they inherit from, or 0, and what the last of them said.
    pub inside: u32,
    pub heir: R,
    /// Can such objects inherit setters or read-only properties?
    pub guarded: bool,
    /// Places in the program that remember steps between shapes.
    pub places: Vec<R>,
    /// Those that remember what objects inherit, or that they don't.
    pub reads: Vec<R>,
    pub tasks: crate::promise::Tasks,
    pub printing: crate::json::Memory,
    pub parsing: crate::parse::Memory,
    pub regexes: crate::regex::Programs,
    /// Memory for text that is being put together, when nothing is using it.
    pub scratch: (Vec<u8>, Vec<u16>),
    /// The same for a list of names.
    pub naming: Vec<R>,
    /// Lists of names that objects were made from more than once.
    pub forms: Vec<crate::object::Form>,
    /// How objects of one shape are copied to objects of another.
    pub copies: Vec<crate::listing::Plan>,
    /// What adding a property to an ordinary object did to its shape, lately.
    pub grown: [crate::object::Grown; crate::object::GROWN],
    /// The last such step.
    pub step: crate::object::Grown,
    /// Has a dictionary been given a name that is a whole number, but too large for its keys?
    pub large: bool,
    /// Has one been given a symbol for a name, which nothing lists?
    pub symbolic: bool,
    /// The symbols of the registry that the compiler doesn't know.
    pub registry: Vec<R>,
    /// How errors were filled in.
    pub errors: Vec<crate::object::Filled>,
    /// The last one that was used.
    pub form: usize,
    pub console: crate::console::Console,
    pub zone: crate::date::Zone,
    /// Ways to compare texts that were asked for.
    pub orders: Vec<crate::locale::How>,
    pub start: u64,
    pub random: [u64; 2],
    #[cfg(debug_assertions)]
    pub still: bool,
}
/// Where the VM keeps the address of its state.
const STATE: u32 = 40;

impl Vm {
    #[inline(always)]
    pub fn at(self, r: u32) -> *mut u8 {
        self.0.wrapping_add(r as usize)
    }
    #[inline(always)]
    pub fn get<T: Copy>(self, r: u32) -> T {
        unsafe { *(self.at(r) as *const T) }
    }
    #[inline(always)]
    pub fn set<T: Copy>(self, r: u32, x: T) {
        unsafe { *(self.at(r) as *mut T) = x }
    }
    #[inline(always)]
    pub fn w(self, r: u32) -> u32 {
        self.get(r)
    }
    #[inline(always)]
    pub fn set_w(self, r: u32, x: u32) {
        self.set(r, x);
    }
    #[inline(always)]
    pub fn d(self, r: u32) -> u64 {
        self.get(r)
    }
    #[inline(always)]
    pub fn set_d(self, r: u32, x: u64) {
        self.set(r, x);
    }
    /// Eight bytes from anywhere.
    #[inline(always)]
    pub fn eight(self, r: u32) -> u64 {
        unsafe { (self.at(r) as *const u64).read_unaligned() }
    }
    #[inline(always)]
    pub fn shape(self, r: R) -> u32 {
        self.w(r)
    }
    #[inline(always)]
    pub fn kind_of(self, shape: u32) -> Kind {
        self.get(record(shape) + sh::KIND)
    }
    /// Whoever asks this doesn't expect a proxy. There's `proxy::is` for those that do.
    #[inline(always)]
    pub fn kind(self, r: R) -> Kind {
        let k = self.kind_of(self.shape(r));
        if k == Kind::Proxy {
            crate::proxy::met();
        }
        k
    }
    #[inline(always)]
    pub fn s(self) -> &'static mut State {
        unsafe { &mut *self.get::<*mut State>(STATE) }
    }
    pub fn install(self, s: Box<State>) {
        self.set(STATE, Box::into_raw(s));
    }
    /// The object's storage for properties away from home, or zero.
    #[inline(always)]
    pub fn extra(self, r: R) -> R {
        self.w(r + abi::H_META) & !7
    }
    pub fn set_extra(self, r: R, x: R) {
        self.set_w(r + abi::H_META, self.w(r + abi::H_META) & 7 | x);
        self.barrier(r);
    }
    /// Follows a store of a reference into an object.
    #[inline(always)]
    pub fn barrier(self, r: R) {
        if self.w(r + abi::H_META) & abi::META_NEEDS_BARRIER != 0 {
            crate::gc::remember(self, r);
        }
    }
    /// Fails when there isn't much of the stack left.
    #[inline(always)]
    pub fn room(self) -> Res<()> {
        let here: u64;
        unsafe { core::arch::asm!("mov {}, sp", out(reg) here, options(nomem, nostack, preserves_flags)) };
        if here < self.d(at::STACK_LIMIT) { self.range_error("Maximum call stack size exceeded") } else { Ok(()) }
    }
    pub fn throw<T>(self, v: V) -> Res<T> {
        self.set_d(at::EXC, v);
        Err(Thrown)
    }
    pub fn type_error<T>(self, m: &str) -> Res<T> {
        let m = crate::text::new(self, m);
        let e = crate::object::new_error(self, 1, abi::reference(m));
        self.throw(abi::reference(e))
    }
    pub fn range_error<T>(self, m: &str) -> Res<T> {
        let m = crate::text::new(self, m);
        let e = crate::object::new_error(self, 2, abi::reference(m));
        self.throw(abi::reference(e))
    }
}
pub fn record(shape: u32) -> u32 {
    abi::SHAPES + (shape << abi::SHAPE_SHIFT)
}

/// Keeps the compiler from preparing a loop for many rounds when it nearly always has few.
#[inline(always)]
pub fn rarely() {
    unsafe { core::arch::asm!("", options(nomem, nostack, preserves_flags)) };
}
#[inline(always)]
pub fn num(x: f64) -> V {
    if x.is_nan() { NAN } else { x.to_bits() }
}
#[inline(always)]
pub fn boolean(b: bool) -> V {
    if b { TRUE } else { FALSE }
}
#[inline(always)]
pub fn is_ref(v: V) -> bool {
    v >= abi::TAG_REF
}
/// The number a value holds. It must hold one.
#[inline(always)]
pub fn number(v: V) -> f64 {
    if v >= abi::TAG_INT { v as i32 as f64 } else { f64::from_bits(v) }
}
#[inline(always)]
pub fn nullish(v: V) -> bool {
    v == UNDEF || v == NULL
}
/// A number that is a 32-bit integer and isn't minus zero.
#[inline(always)]
pub fn int32(v: V) -> Option<i32> {
    if abi::is_int(v) {
        return Some(v as i32);
    }
    let x = f64::from_bits(v);
    let n = x as i32;
    (v < abi::TAG_INT && (n as f64).to_bits() == v).then_some(n)
}
