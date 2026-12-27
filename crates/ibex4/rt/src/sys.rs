//! The few things the runtime takes from the operating system.

use alloc::alloc::{GlobalAlloc, Layout};

unsafe extern "C" {
    pub fn malloc(n: usize) -> *mut u8;
    pub fn realloc(p: *mut u8, n: usize) -> *mut u8;
    pub fn free(p: *mut u8);
    pub fn write(fd: i32, p: *const u8, n: usize) -> isize;
    pub fn abort() -> !;
    pub fn mmap(at: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    pub fn getenv(name: *const u8) -> *const u8;
    pub fn pthread_self() -> usize;
    pub fn pthread_get_stackaddr_np(t: usize) -> usize;
    pub fn pthread_get_stacksize_np(t: usize) -> usize;
    pub fn clock_gettime_nsec_np(clock: i32) -> u64;
    pub fn arc4random_buf(p: *mut u8, n: usize);
    pub fn usleep(us: u32) -> i32;
    pub fn dlopen(path: *const u8, mode: i32) -> usize;
    pub fn dlsym(lib: usize, name: *const u8) -> usize;
    pub fn sin(x: f64) -> f64;
    pub fn cos(x: f64) -> f64;
    pub fn tan(x: f64) -> f64;
    pub fn atan(x: f64) -> f64;
    pub fn atan2(y: f64, x: f64) -> f64;
    pub fn exp(x: f64) -> f64;
    pub fn log(x: f64) -> f64;
    pub fn log2(x: f64) -> f64;
    pub fn log10(x: f64) -> f64;
    pub fn cbrt(x: f64) -> f64;
    pub fn acos(x: f64) -> f64;
    pub fn acosh(x: f64) -> f64;
    pub fn asin(x: f64) -> f64;
    pub fn asinh(x: f64) -> f64;
    pub fn atanh(x: f64) -> f64;
    pub fn cosh(x: f64) -> f64;
    pub fn expm1(x: f64) -> f64;
    pub fn log1p(x: f64) -> f64;
    pub fn sinh(x: f64) -> f64;
    pub fn tanh(x: f64) -> f64;
    pub fn hypot(x: f64, y: f64) -> f64;
    pub fn pow(x: f64, y: f64) -> f64;
    pub fn fmod(x: f64, y: f64) -> f64;
}

struct Malloc;
unsafe impl GlobalAlloc for Malloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        // Nothing here needs more than the 16 bytes of alignment that malloc gives.
        unsafe { malloc(l.size()) }
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        unsafe { free(p) }
    }
    unsafe fn realloc(&self, p: *mut u8, _: Layout, n: usize) -> *mut u8 {
        unsafe { realloc(p, n) }
    }
}
#[global_allocator]
static HEAP: Malloc = Malloc;

pub fn print(fd: i32, mut s: &[u8]) {
    while !s.is_empty() {
        let n = unsafe { write(fd, s.as_ptr(), s.len()) };
        if n <= 0 {
            return;
        }
        s = &s[n as usize..];
    }
}
/// Reserves zeroed memory that costs nothing until it's touched.
pub fn reserve(n: usize) -> *mut u8 {
    // Read and write, private, anonymous, without reserving swap.
    let p = unsafe { mmap(core::ptr::null_mut(), n, 3, 0x1042, -1, 0) };
    if p as isize == -1 {
        die("can't reserve memory");
    }
    p
}
/// Stops the program, which could catch an exception and go on with something wrong.
pub fn unsupported(what: &str) -> ! {
    print(2, b"ibex4: ");
    print(2, what.as_bytes());
    print(2, b" isn't supported yet\n");
    unsafe { abort() }
}
#[cfg(debug_assertions)]
pub fn die_about(why: &str, what: &str) -> ! {
    print(2, b"ibex4: ");
    print(2, why.as_bytes());
    die(what)
}
pub fn die(why: &str) -> ! {
    stop(why.as_bytes())
}
pub fn stop(why: &[u8]) -> ! {
    print(2, b"ibex4: ");
    print(2, why);
    print(2, b"\n");
    unsafe { abort() }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(p: &core::panic::PanicInfo) -> ! {
    print(2, b"ibex4: internal error at ");
    if let Some(l) = p.location() {
        print(2, l.file().as_bytes());
        print(2, b":");
        let (mut n, mut at, mut d) = (l.line(), 10, [0u8; 10]);
        while n > 0 {
            at -= 1;
            d[at] = b'0' + (n % 10) as u8;
            n /= 10;
        }
        print(2, &d[at..]);
    }
    print(2, b"\n");
    unsafe { abort() }
}
/// The precompiled library mentions this, though nothing here unwinds.
#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}
