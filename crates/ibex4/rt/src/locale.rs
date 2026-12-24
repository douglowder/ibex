//! Text in the order that people expect, for `localeCompare`, and as wide as they see it.

use crate::sys;
use crate::text::Text;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The ASCII characters that count, in order.
const ORDER: &[u8] = b"\t\n\x0b\x0c\r _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789aAbBcCdDeEfFgGhHiIjJkKlLmMnNoOpPqQrRsStTuUvVwWxXyYzZ";
/// Each character's place, and whether it's a capital, which only decides between texts that are the same otherwise.
static WEIGHTS: [(u8, bool); 128] = {
    let mut w = [(0, false); 128];
    let (mut i, mut n) = (0, 0);
    while i < ORDER.len() {
        let capital = ORDER[i].is_ascii_uppercase();
        n += !capital as u8;
        w[ORDER[i] as usize] = (n, capital);
        i += 1;
    }
    w
};

/// The place of a character among all, or 0 if it has none in this table.
pub fn weight(c: u8) -> u8 {
    WEIGHTS.get(c as usize).map_or(0, |w| w.0)
}
pub fn compare(a: Text, b: Text) -> Ordering {
    let ascii = |t: Text| t.iter().all(|c| c < 128);
    if !ascii(a) || !ascii(b) {
        return system(a, b);
    }
    let weights = |t: Text| t.iter().map(|c| WEIGHTS[c as usize]).filter(|w| w.0 != 0);
    let (x, y) = (weights(a), weights(b));
    x.clone().map(|w| w.0).cmp(y.clone().map(|w| w.0)).then_with(|| x.map(|w| w.1).cmp(y.map(|w| w.1)))
}

/// The addresses of functions in the library with Unicode's tables that comes with macOS, or zeros.
fn find<const N: usize>(names: [&core::ffi::CStr; N]) -> [usize; N] {
    unsafe {
        let lib = sys::dlopen(c"/usr/lib/libicucore.A.dylib".as_ptr().cast(), 1);
        names.map(|n| if lib == 0 { 0 } else { sys::dlsym(lib, n.as_ptr().cast()) })
    }
}
/// How many columns text takes on a screen, as Node counts them. Without the tables, one for each character.
pub fn columns(t: impl Iterator<Item = u32>) -> usize {
    type Property = extern "C" fn(i32, i32) -> i32;
    type Has = extern "C" fn(i32, i32) -> i8;
    type Kind = extern "C" fn(i32) -> i8;
    static READY: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
    let mut n = 0;
    for c in t {
        if c < 127 {
            n += (c >= 32) as usize;
            continue;
        }
        if READY[0].load(Relaxed) == 0 {
            let at = find([c"u_getIntPropertyValue", c"u_hasBinaryProperty", c"u_charType"]);
            if at.contains(&0) {
                n += 1;
                continue;
            }
            READY.iter().zip(at).for_each(|(r, x)| r.store(x, Relaxed));
        }
        let c = c as i32;
        let (property, has, kind) = unsafe {
            let at = |i: usize| READY[i].load(Relaxed);
            (core::mem::transmute::<usize, Property>(at(0)), core::mem::transmute::<usize, Has>(at(1)), core::mem::transmute::<usize, Kind>(at(2)))
        };
        // By UCHAR_EAST_ASIAN_WIDTH and UCHAR_EMOJI_PRESENTATION. Marks, control characters and the like take no room.
        n += match property(c, 0x1004) {
            3 | 5 => 2,
            0 | 1 if has(c, 58) != 0 => 2,
            _ if c != 0xAD && matches!(kind(c), 6 | 7 | 15 | 16) => 0,
            _ => 1,
        };
    }
    n
}

/// Everything else is left to the tables that come with macOS.
fn system(a: Text, b: Text) -> Ordering {
    type Open = extern "C" fn(*const u8, *mut i32) -> usize;
    type Set = extern "C" fn(usize, i32, i32, *mut i32);
    type Compare = extern "C" fn(usize, *const u16, i32, *const u16, i32) -> i32;
    static READY: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
    if READY[0].load(Relaxed) == 0 {
        unsafe {
            let [open, set, compare] = find([c"ucol_open", c"ucol_setAttribute", c"ucol_strcoll"]);
            if open == 0 || set == 0 || compare == 0 {
                sys::unsupported("`localeCompare` with text outside ASCII on this system");
            }
            let mut error = 0;
            let order = core::mem::transmute::<usize, Open>(open)(c"".as_ptr().cast(), &mut error);
            // Characters written in different ways are the same: UCOL_NORMALIZATION_MODE, UCOL_ON.
            core::mem::transmute::<usize, Set>(set)(order, 4, 17, &mut error);
            if error > 0 {
                sys::unsupported("`localeCompare` with text outside ASCII on this system");
            }
            READY[1].store(order, Relaxed);
            READY[0].store(compare, Relaxed);
        }
    }
    let [a, b] = [a, b].map(|t| t.iter().collect::<Vec<u16>>());
    let compare = unsafe { core::mem::transmute::<usize, Compare>(READY[0].load(Relaxed)) };
    compare(READY[1].load(Relaxed), a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32).cmp(&0)
}
