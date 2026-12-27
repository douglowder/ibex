//! Text in the order that people expect, for `localeCompare`, and as wide as they see it.

use crate::builtin::{arg, builtins, str_arg, string_of, this_text};
use crate::fail::{self, Say};
use crate::text::{self, Text};
use crate::vm::*;
use crate::{letters, object, ops, sys};
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use ibex4_abi as abi;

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
    if is_ascii(a) && is_ascii(b) { plain(a, b, true) } else { system(a, b) }
}
fn is_ascii(t: Text) -> bool {
    t.iter().all(|c| c < 128)
}
/// The order of two texts in ASCII.
fn plain(a: Text, b: Text, capitals: bool) -> Ordering {
    let weights = |t: Text| t.iter().map(|c| WEIGHTS[c as usize]).filter(|w| w.0 != 0);
    let (x, y) = (weights(a), weights(b));
    x.clone().map(|w| w.0).cmp(y.clone().map(|w| w.0)).then_with(|| if capitals { x.map(|w| w.1).cmp(y.map(|w| w.1)) } else { Ordering::Equal })
}

/// How to compare texts if a program says more than which.
#[derive(PartialEq)]
pub struct How {
    /// What the system's tables call the language, with a zero behind it. English has the order that all have which
    /// don't say otherwise, and no name here.
    language: Vec<u8>,
    /// What each of `SETTINGS` is, or -1 if the program doesn't say.
    set: [i32; 5],
    /// Where the system keeps this.
    collator: usize,
}
/// UCOL_STRENGTH, UCOL_CASE_LEVEL, UCOL_NUMERIC_COLLATION, UCOL_CASE_FIRST and UCOL_ALTERNATE_HANDLING.
const SETTINGS: [i32; 5] = [5, 3, 7, 2, 1];
const OFF: i32 = 16;
const ON: i32 = 17;
fn language(vm: Vm, v: V) -> Res<Vec<u8>> {
    if v == UNDEF {
        return Ok(Vec::new());
    }
    if !ops::is_str(vm, v) {
        sys::unsupported("`localeCompare` with a list of languages");
    }
    let mut tag = ops::utf8(vm, v as R);
    let mut parts = tag.split(|&c| c == b'-');
    let first = parts.next().unwrap();
    if !matches!(first.len(), 2 | 3 | 5..=8) || !first.iter().all(u8::is_ascii_alphabetic) || !parts.clone().all(|p| matches!(p.len(), 1..=8) && p.iter().all(u8::is_ascii_alphanumeric)) {
        return fail::fail(vm, fail::RANGE, &[Say::Text("Incorrect locale information provided")]);
    }
    if parts.clone().any(|p| p.len() == 1) {
        sys::unsupported("`localeCompare` with a language that says how to compare");
    }
    if first.eq_ignore_ascii_case(b"en") {
        return Ok(Vec::new());
    }
    tag.iter_mut().filter(|c| **c == b'-').for_each(|c| *c = b'_');
    tag.push(0);
    Ok(tag)
}
/// Which of some texts an option is, if it's there.
fn option(vm: Vm, options: V, name: R, about: &'static str, all: &[&'static str]) -> Res<Option<usize>> {
    let x = object::get(vm, options, name)?;
    if x == UNDEF {
        return Ok(None);
    }
    let r = text::atom(vm, ops::to_str(vm, x)?);
    match all.iter().position(|a| text::text(vm, r).same(Text::One(a.as_bytes()))) {
        Some(i) => Ok(Some(i)),
        None => fail::fail(vm, fail::RANGE, &[Say::Text("Value "), Say::Value(abi::reference(r)), Say::Text(" out of range for Intl.Collator options property "), Say::Text(about)]),
    }
}
fn settings(vm: Vm, options: V) -> Res<[i32; 5]> {
    let mut set = [-1; 5];
    if options == UNDEF {
        return Ok(set);
    }
    if !is_ref(options) || nullish(options) {
        return vm.type_error("Cannot convert undefined or null to object");
    }
    let n = &vm.s().names;
    let (numeric, first, sensitivity, punctuation) = (n.numeric, n.case_first, n.sensitivity, n.ignore_punctuation);
    let flag = |k: R| -> Res<Option<bool>> { Ok(Some(object::get(vm, options, k)?).filter(|&x| x != UNDEF).map(|x| ops::truthy(vm, x))) };
    if option(vm, options, n.usage, "usage", &["sort", "search"])? == Some(1) {
        sys::unsupported("`localeCompare` with `usage: \"search\"`");
    }
    option(vm, options, n.locale_matcher, "localeMatcher", &["lookup", "best fit"])?;
    if object::get(vm, options, vm.s().names.collation)? != UNDEF {
        sys::unsupported("`localeCompare` with a `collation`");
    }
    if let Some(is) = flag(numeric)? {
        set[2] = if is { ON } else { OFF };
    }
    // UCOL_UPPER_FIRST, UCOL_LOWER_FIRST.
    if let Some(i) = option(vm, options, first, "caseFirst", &["upper", "lower", "false"])? {
        set[3] = [25, 24, OFF][i];
    }
    // UCOL_PRIMARY, UCOL_SECONDARY, UCOL_TERTIARY.
    if let Some(i) = option(vm, options, sensitivity, "sensitivity", &["base", "accent", "case", "variant"])? {
        (set[0], set[1]) = [(0, -1), (1, -1), (0, ON), (2, -1)][i];
    }
    // UCOL_SHIFTED, UCOL_NON_IGNORABLE.
    if let Some(is) = flag(punctuation)? {
        set[4] = if is { 20 } else { 21 };
    }
    Ok(set)
}
fn ordered(vm: Vm, a: Text, b: Text, language: Vec<u8>, set: [i32; 5]) -> Ordering {
    if language.is_empty() && matches!(set[2..], [-1 | OFF, -1 | OFF, -1 | 21]) && is_ascii(a) && is_ascii(b) {
        return plain(a, b, !matches!(set, [0 | 1, -1, ..]));
    }
    let orders = &mut vm.s().orders;
    let known = orders.iter().position(|o| o.language == language && o.set == set);
    let i = known.unwrap_or_else(|| {
        let collator = open(if language.is_empty() { b"\0" } else { &language });
        type Set = extern "C" fn(usize, i32, i32, *mut i32);
        let [change] = find([c"ucol_setAttribute"]);
        for (what, to) in SETTINGS.into_iter().zip(set).filter(|s| s.1 >= 0) {
            unsafe { core::mem::transmute::<usize, Set>(change)(collator, what, to, &mut 0) };
        }
        orders.push(How { language, set, collator });
        orders.len() - 1
    });
    by(orders[i].collator, a, b)
}

/// The addresses of functions in the library with Unicode's tables that comes with macOS, or zeros.
pub fn find<const N: usize>(names: [&core::ffi::CStr; N]) -> [usize; N] {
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

builtins! {
    fn string_locale_compare(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let x = str_arg(vm, a, 0)?;
        if arg(a, 1) == UNDEF && arg(a, 2) == UNDEF {
            return Ok(abi::int(letters::order(text::view(vm, s), text::view(vm, x))));
        }
        let language = language(vm, arg(a, 1))?;
        let set = settings(vm, arg(a, 2))?;
        Ok(abi::int(ordered(vm, text::view(vm, s), text::view(vm, x), language, set) as i32))
    }
    fn string_normalize(vm, this, a, made) {
        let s = this_text(vm, this)?;
        let form = if arg(a, 0) == UNDEF { 0 } else { text::atom(vm, ops::to_str(vm, arg(a, 0))?) };
        let known = ["NFC", "NFD", "NFKC", "NFKD"].iter().position(|f| form == 0 || text::text(vm, form).same(Text::One(f.as_bytes())));
        let Some(form) = known else {
            return fail::fail(vm, fail::RANGE, &[Say::Text("The normalization form should be one of NFC, NFD, NFKC, NFKD.")]);
        };
        let t = text::view(vm, s);
        // Nothing in ASCII can be written in another way.
        if t.iter().all(|c| c < 128) {
            return string_of(s);
        }
        type Open = extern "C" fn(*mut i32) -> usize;
        type Normalize = extern "C" fn(usize, *const u16, i32, *mut u16, i32, *mut i32) -> i32;
        let [open, normalize] = find([[c"unorm2_getNFCInstance", c"unorm2_getNFDInstance", c"unorm2_getNFKCInstance", c"unorm2_getNFKDInstance"][form], c"unorm2_normalize"]);
        if open == 0 || normalize == 0 {
            sys::unsupported("`normalize` with text outside ASCII on this system");
        }
        let from = t.iter().collect::<Vec<u16>>();
        // No character becomes more than 18.
        let mut to = Vec::<u16>::with_capacity(18 * from.len());
        let mut error = 0;
        unsafe {
            let by = core::mem::transmute::<usize, Open>(open)(&mut error);
            let n = core::mem::transmute::<usize, Normalize>(normalize)(by, from.as_ptr(), from.len() as i32, to.as_mut_ptr(), to.capacity() as i32, &mut error);
            if error > 0 {
                sys::unsupported("`normalize` with a text that's so long");
            }
            to.set_len(n as usize);
        }
        string_of(text::new2(vm, &to))
    }
}
/// Everything else is left to the tables that come with macOS.
fn system(a: Text, b: Text) -> Ordering {
    static READY: AtomicUsize = AtomicUsize::new(0);
    if READY.load(Relaxed) == 0 {
        READY.store(open(b"\0"), Relaxed);
    }
    by(READY.load(Relaxed), a, b)
}
/// What the system needs to compare texts of a language.
fn open(language: &[u8]) -> usize {
    type Open = extern "C" fn(*const u8, *mut i32) -> usize;
    type Set = extern "C" fn(usize, i32, i32, *mut i32);
    let [open, set, compare] = find([c"ucol_open", c"ucol_setAttribute", c"ucol_strcoll"]);
    if open == 0 || set == 0 || compare == 0 {
        sys::unsupported("`localeCompare` with text outside ASCII on this system");
    }
    let mut error = 0;
    let order = unsafe {
        let order = core::mem::transmute::<usize, Open>(open)(language.as_ptr(), &mut error);
        // Characters written in different ways are the same: UCOL_NORMALIZATION_MODE.
        core::mem::transmute::<usize, Set>(set)(order, 4, ON, &mut error);
        order
    };
    if error > 0 {
        sys::unsupported("`localeCompare` with text outside ASCII on this system");
    }
    order
}
fn by(collator: usize, a: Text, b: Text) -> Ordering {
    type Compare = extern "C" fn(usize, *const u16, i32, *const u16, i32) -> i32;
    static READY: AtomicUsize = AtomicUsize::new(0);
    if READY.load(Relaxed) == 0 {
        READY.store(find([c"ucol_strcoll"])[0], Relaxed);
    }
    let compare = unsafe { core::mem::transmute::<usize, Compare>(READY.load(Relaxed)) };
    let [a, b] = [a, b].map(|t| t.iter().collect::<Vec<u16>>());
    compare(collator, a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32).cmp(&0)
}
