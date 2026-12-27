//! The collector: generational, and it never moves an object. New objects go one after another into runs of free
//! lines. One of more than a line that doesn't fit goes to a block of its kind, so short runs are left for smaller ones
//! and nobody has to go past many of them. A collection keeps what it can reach and marks its lines as taken; everything else is free again without
//! being looked at. Whatever the stack might point to is kept, so compiled code needs no maps of its registers.
//!
//! @ref LLP 0038#5-memory — sticky marks, free-line runs and conservative roots

use crate::{map, sys};
use crate::vm::*;
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind, META_NEEDS_BARRIER, META_OLD, Store, sh, shape, vm as at};

const BLOCK: u32 = 32 << 10;
const LINE: u32 = 256;
const LINES: usize = (BLOCK / LINE) as usize;
/// A bit for each eight bytes of a block.
const WORDS: usize = (BLOCK / 512) as usize;
/// Large objects have the upper half of the cage.
const BIG: u32 = 2 << 30;
const BIG_MIN: u32 = 8 << 10;
const PAGE: u32 = 16 << 10;
/// How much a program allocates between two collections: this many times what survived the last one, within these limits.
/// Then collecting takes a few hundredths of the time, and a program that keeps little stays in the caches.
const NURSERY: usize = 32;
const MIN_NURSERY: usize = 4 << 20;
const MAX_NURSERY: usize = 32 << 20;
const MIN_HEAP: usize = 8 << 20;
/// Shorter runs of free lines than this stay empty until the next full collection: starting one takes about as long as
/// filling it.
const MIN_RUN: usize = 4;
/// About how many runs can be started in the time of a full collection that finds nothing alive. It takes twice that for
/// each `LIVE` bytes that are.
const FULL: usize = 5_000;
const LIVE: usize = 1 << 20;
const OLD: u32 = META_OLD | META_NEEDS_BARRIER;
/// New storage keeps the room in front of it, in bytes, above the flags of its header, times this.
const ROOM: u32 = 2;

/// How hard to look for mistakes, from the variable `IBEX4_STRESS`.
#[derive(Clone, Copy, PartialEq)]
pub enum Stress {
    Off,
    /// Collect at every allocation, and fill what is free with junk.
    Always,
    /// Collect whenever a run is used up. Check that every run is a row of well-formed objects and that what survived
    /// refers only to what survived, and fill what is free with junk.
    Check,
}
/// A large object, and the pages it has to itself. It starts later than they do if it has been cut at the front.
struct Big {
    page: R,
    at: R,
    size: u32,
}
pub struct Gc {
    /// Which lines hold objects that survived, and where those objects start.
    lines: *mut [u8; LINES],
    starts: *mut [u64; WORDS],
    /// Where the marks of a full collection go, because it needs the earlier ones until it's done.
    marks: *mut [u64; WORDS],
    blocks: u32,
    /// Where the search for free lines continues.
    block: u32,
    line: u32,
    /// Bytes handed out since the last collection, and the runs they came in, in order.
    since: u32,
    nursery: u32,
    runs: Vec<(R, R)>,
    /// How many more runs than blocks there were since the last full collection, and how many are worth another one.
    pieces: usize,
    patience: usize,
    end: R,
    /// Is the current run long enough for any object that isn't large?
    long: bool,
    /// Blocks that were wholly free, for objects that are longer than the runs. The room in the last one, and where the
    /// search for another continues.
    spares: Vec<u32>,
    spare: (R, R),
    spare_block: u32,
    full: bool,
    remembered: Vec<R>,
    work: Vec<R>,
    /// Tables whose entries keep their values alive only as long as something else does that for their keys.
    weak: Vec<R>,
    /// References that the runtime's own tables have gained since the last collection.
    pub fresh: Vec<R>,
    bigs: Vec<Big>,
    big_end: u32,
    holes: Vec<(u32, u32)>,
    live: usize,
    limit: usize,
    stress: Stress,
    top: usize,
    pub count: u32,
}

impl Gc {
    pub fn new(top: usize, stress: Stress) -> Gc {
        let max = ((BIG - abi::HEAP) / BLOCK) as usize;
        Gc {
            lines: sys::reserve(max * LINES) as *mut _,
            starts: sys::reserve(max * WORDS * 8) as *mut _,
            marks: sys::reserve(max * WORDS * 8) as *mut _,
            blocks: 0,
            block: 0,
            line: 0,
            since: 0,
            nursery: MIN_NURSERY as u32,
            runs: Vec::new(),
            pieces: 0,
            patience: FULL,
            end: 0,
            long: false,
            spares: Vec::new(),
            spare: (0, 0),
            spare_block: 0,
            full: false,
            remembered: Vec::new(),
            work: Vec::new(),
            weak: Vec::new(),
            fresh: Vec::new(),
            bigs: Vec::new(),
            big_end: BIG,
            holes: Vec::new(),
            live: 0,
            limit: MIN_HEAP,
            stress,
            top,
            count: 0,
        }
    }
}

/// Memory for an object. The caller writes its header before anything else can collect.
#[inline]
pub fn alloc(vm: Vm, n: u32) -> R {
    #[cfg(debug_assertions)]
    if vm.s().still {
        sys::die("a function that is listed as not allocating did");
    }
    let p: u64 = vm.d(at::ALLOC);
    if p + n as u64 <= vm.d(at::LIMIT) {
        vm.set_d(at::ALLOC, p + n as u64);
        return (p - vm.0 as u64) as R;
    }
    slow(vm, n)
}
/// Gives back the end of the object that was made last. A large one keeps all of it.
#[inline(always)]
pub fn shrink(vm: Vm, r: R, from: u32, to: u32) {
    if vm.d(at::ALLOC) == vm.at(r + from) as u64 {
        vm.set_d(at::ALLOC, vm.at(r + to) as u64);
    } else {
        shrink_spare(vm, r + from, r + to);
    }
}
#[cold]
fn shrink_spare(vm: Vm, from: R, to: R) {
    let g = &mut vm.s().gc;
    debug_assert!(from >= BIG || g.spare.0 == from);
    if g.spare.0 == from {
        g.spare.0 = to;
        vm.set_d(to, 0);
    }
}
/// Makes objects that nothing refers to out of memory that is no longer needed.
pub fn fill(vm: Vm, r: R, n: u32) {
    match n {
        0 => {}
        8 => vm.set_d(r, shape::HOLE as u64),
        _ => {
            vm.set_d(r, shape::ELEM_RAW8 as u64);
            vm.set_d(r + abi::ELEM_CAP, ((n - abi::ELEM_DATA) / 8) as u64);
        }
    }
}
/// Lets an array's storage start a multiple of four bytes later, over the first of its elements. Gives its new address.
/// Compiled code finds what it needs at the same distances from the first element as before. New storage notes how much
/// room there is in front of it now, until something may be made there.
pub fn advance(vm: Vm, e: R, by: u32) -> R {
    let (s, meta, cap) = (vm.w(e), vm.w(e + abi::H_META), vm.w(e + abi::ELEM_CAP));
    let to = e + by;
    let more = if meta & META_OLD == 0 && e < BIG { by * ROOM } else { 0 };
    start_at(vm, e, to, s, meta + more, cap - by / elem_size(s));
    to
}
/// Lets storage start earlier again, if it has the room. What comes before its elements then is as good as anything.
pub fn retreat(vm: Vm, e: R, by: u32) -> Option<R> {
    let g = &mut vm.s().gc;
    let (s, meta, cap) = (vm.w(e), vm.w(e + abi::H_META), vm.w(e + abi::ELEM_CAP));
    let (room, less) = if e >= BIG {
        (e - g.bigs[g.bigs.partition_point(|b| b.page <= e) - 1].page, 0)
    } else {
        (vm.extra(e) / ROOM, by * ROOM)
    };
    if by > room {
        return None;
    }
    let to = e - by;
    let from = (e - room) & !7;
    start_at(vm, from, to, s, meta - less, cap + by / elem_size(s));
    Some(to)
}
/// Writes the header of storage that starts somewhere else now. Before it there's nothing but room from some address on.
fn start_at(vm: Vm, e: R, to: R, s: u32, meta: u32, cap: u32) {
    let g = &mut vm.s().gc;
    vm.set_w(to, s);
    vm.set_w(to + abi::H_META, meta);
    vm.set_w(to + abi::ELEM_CAP, cap);
    vm.set_w(to + abi::ELEM_CAP + 4, 0);
    // Whoever goes over the objects here one after the other must still find objects.
    let (old, new) = (e & !7, to & !7);
    if new != to {
        vm.set_w(new, shape::HALF);
    }
    fill(vm, old, new - old);
    if to >= BIG {
        let i = g.bigs.partition_point(|b| b.page <= to);
        g.bigs[i - 1].at = to;
    } else if meta & META_OLD != 0 && new != old {
        for (p, on) in [(old, 0), (new, 1)] {
            let o = p - abi::HEAP;
            let w = unsafe { &mut (&mut (*g.starts.add((o / BLOCK) as usize)))[(o % BLOCK / 512) as usize] };
            *w = *w & !(1 << (o % 512 / 8)) | on << (o % 512 / 8);
        }
    }
    if meta & OLD == META_OLD {
        // It's on the list under its old address.
        g.remembered.push(to);
    }
}
/// While this exists, nothing may allocate.
#[cfg(debug_assertions)]
pub struct Still(Vm, bool);
#[cfg(debug_assertions)]
impl Still {
    pub fn new(vm: Vm, on: bool) -> Still {
        Still(vm, core::mem::replace(&mut vm.s().still, on))
    }
}
#[cfg(debug_assertions)]
impl Drop for Still {
    fn drop(&mut self) {
        self.0.s().still = self.1;
    }
}
/// Zeroed memory with its header written.
pub fn object(vm: Vm, shape: u32, n: u32) -> R {
    let r = alloc(vm, n);
    unsafe { core::ptr::write_bytes(vm.at(r), 0, n as usize) };
    vm.set_w(r, shape);
    r
}
#[cold]
fn slow(vm: Vm, n: u32) -> R {
    let g = &mut vm.s().gc;
    if n > BIG_MIN {
        return big(vm, n);
    }
    if g.since >= g.nursery || g.stress != Stress::Off {
        collect(vm, false);
    }
    let rest = vm.d(at::LIMIT).saturating_sub(vm.d(at::ALLOC));
    if n <= LINE || g.long || rest < LINE as u64 {
        close(vm);
        next_run(vm);
    }
    let p = vm.d(at::ALLOC);
    if p + n as u64 > vm.d(at::LIMIT) {
        return spare(vm, n);
    }
    vm.set_d(at::ALLOC, p + n as u64);
    if g.stress == Stress::Always {
        // The next allocation comes back here.
        vm.set_d(at::LIMIT, 0);
    }
    (p - vm.0 as u64) as R
}
/// Memory for an object that is longer than the current run.
fn spare(vm: Vm, n: u32) -> R {
    let g = &mut vm.s().gc;
    if g.spare.0 + n > g.spare.1 {
        let mut b = g.spare_block.max(g.block + 1);
        while b < g.blocks && unsafe { *g.lines.add(b as usize) } != [0; LINES] {
            b += 1;
        }
        if b >= (BIG - abi::HEAP) / BLOCK {
            sys::die("out of memory");
        }
        g.blocks = g.blocks.max(b + 1);
        g.spare_block = b + 1;
        // Until the next collection no run may start here.
        unsafe { (*g.lines.add(b as usize)).fill(1) };
        g.spares.push(b);
        let s = abi::HEAP + b * BLOCK;
        if g.stress != Stress::Off {
            unsafe { core::ptr::write_bytes(vm.at(s), 0xA5, BLOCK as usize) };
        }
        g.since += BLOCK;
        // No object ends where the next block starts. It would look like the last one of a run that starts there.
        g.spare = (s, s + BLOCK - 8);
    }
    let r = g.spare.0;
    g.spare.0 += n;
    vm.set_d(g.spare.0, 0);
    r
}
fn big(vm: Vm, n: u32) -> R {
    let g = &mut vm.s().gc;
    let n = n.div_ceil(PAGE) * PAGE;
    if g.since >= g.nursery || g.stress != Stress::Off {
        collect(vm, false);
    }
    g.since = g.since.saturating_add(n);
    for full in [false, true] {
        if full {
            collect(vm, true);
        }
        let r = match g.holes.iter().position(|h| h.1 >= n) {
            Some(i) => {
                let r = g.holes[i].0;
                g.holes[i].0 += n;
                g.holes[i].1 -= n;
                if g.holes[i].1 == 0 {
                    g.holes.remove(i);
                }
                r
            }
            None if (g.big_end as u64 + n as u64) < 1 << 32 => {
                g.big_end += n;
                g.big_end - n
            }
            None => continue,
        };
        let i = g.bigs.partition_point(|b| b.page < r);
        g.bigs.insert(i, Big { page: r, at: r, size: n });
        vm.set_d(r, shape::FREE as u64);
        return r;
    }
    sys::die("out of memory")
}
/// Marks the end of what is in use in the current run.
fn close(vm: Vm) {
    let p = (vm.d(at::ALLOC) - vm.0 as u64) as R;
    if p < vm.s().gc.end {
        vm.set_d(p, 0);
    }
}
/// The first line from `i` on that is free, or isn't, looking at eight at a time. Every line is 0 or 1.
fn next_line(lines: &[u8; LINES], i: usize, free: bool) -> usize {
    let mut skip = i % 8;
    for (k, w) in lines.as_chunks::<8>().0.iter().enumerate().skip(i / 8) {
        let used = u64::from_le_bytes(*w);
        let m = (if free { !used } else { used }) & 0x0101_0101_0101_0101 & u64::MAX << (8 * skip);
        if m != 0 {
            return 8 * k + m.trailing_zeros() as usize / 8;
        }
        skip = 0;
    }
    LINES
}
/// Moves on to the next run of free lines.
fn next_run(vm: Vm) {
    let g = &mut vm.s().gc;
    loop {
        if g.block >= g.blocks {
            if g.block >= (BIG - abi::HEAP) / BLOCK {
                sys::die("out of memory");
            }
            g.blocks += 1;
        }
        let lines = unsafe { &*g.lines.add(g.block as usize) };
        let i = next_line(lines, g.line as usize, true);
        if i == LINES {
            g.block += 1;
            g.line = 0;
            continue;
        }
        let j = next_line(lines, i + 1, false);
        g.line = j as u32;
        if j - i < MIN_RUN && g.stress == Stress::Off {
            continue;
        }
        let base = abi::HEAP + g.block * BLOCK;
        let (s, e) = (base + i as u32 * LINE, base + j as u32 * LINE);
        if g.stress != Stress::Off {
            unsafe { core::ptr::write_bytes(vm.at(s), 0xA5, (e - s) as usize) };
        }
        vm.set_d(at::ALLOC, vm.at(s) as u64);
        vm.set_d(at::LIMIT, vm.at(e) as u64);
        (g.end, g.long) = (e, e - s >= BIG_MIN);
        g.runs.push((s, e));
        g.since += e - s;
        return;
    }
}
pub fn start(vm: Vm) {
    vm.set_d(at::ALLOC, vm.at(abi::HEAP) as u64);
    if vm.s().gc.stress == Stress::Always {
        vm.s().gc.end = abi::HEAP;
    } else {
        next_run(vm);
    }
}

/// How many bytes an object takes. Every object ends where a word does.
pub fn size(vm: Vm, r: R) -> u32 {
    let s = vm.shape(r);
    let n = vm.w(r + 8);
    match vm.kind_of(s) {
        Kind::Str1 | Kind::Str2 if crate::text::shares(vm, r) => abi::STR_SHARED,
        Kind::Str1 => abi::str_size(n),
        Kind::Str2 => abi::str_size(2 * n),
        Kind::Elem => (r + abi::ELEM_DATA + n * elem_size(s)).next_multiple_of(8) - r,
        Kind::Extra => 16 + 8 * n,
        Kind::Table => map::table_size(n),
        _ => vm.get::<u16>(record(s) + sh::SIZE) as u32,
    }
}
fn elem_size(s: u32) -> u32 {
    match s {
        shape::ELEM_RAW4 | shape::ELEM_REF => 4,
        shape::ELEM_BYTES => 1,
        _ => 8,
    }
}

pub fn remember(vm: Vm, r: R) {
    let m = vm.w(r + abi::H_META);
    vm.set_w(r + abi::H_META, m & !META_NEEDS_BARRIER);
    vm.s().gc.remembered.push(r);
}

#[inline]
fn mark(vm: Vm, g: &mut Gc, r: R) {
    if r < abi::HEAP {
        return;
    }
    let m = vm.w(r + abi::H_META);
    if m & META_OLD != 0 {
        return;
    }
    if g.stress != Stress::Off && !is_object(vm, r) {
        sys::die("something refers to memory that was freed");
    }
    // What was in front of storage doesn't belong to it any more.
    let m = if m > 7 && matches!(vm.shape(r), shape::ELEM_RAW4..=shape::ELEM_ANY) { m & 7 } else { m };
    vm.set_w(r + abi::H_META, m | OLD);
    let n = size(vm, r);
    g.live += n as usize;
    if r < BIG {
        let o = r - abi::HEAP;
        let (b, o) = ((o / BLOCK) as usize, o % BLOCK);
        let marks = if g.full { g.marks } else { g.starts };
        unsafe {
            (&mut (*marks.add(b)))[(o / 512) as usize] |= 1 << (o % 512 / 8);
            (&mut (*g.lines.add(b)))[(o / LINE) as usize..=((o + n - 1) / LINE) as usize].fill(1);
        }
    }
    if !is_raw(vm, r) {
        g.work.push(r);
    }
}
fn is_raw(vm: Vm, r: R) -> bool {
    match vm.shape(r) {
        shape::STR1 | shape::STR2 => !crate::text::shares(vm, r),
        shape::ELEM_BYTES => vm.w(r + abi::ELEM_BUFFER) == 0,
        s => matches!(s, shape::ELEM_RAW4 | shape::ELEM_RAW8 | shape::CELL_RAW),
    }
}
fn is_object(vm: Vm, r: R) -> bool {
    let s = vm.shape(r);
    (s as usize) < vm.s().shapes.len().max(vm.s().p.nshapes as usize) && vm.kind_of(s) != Kind::Free
}
#[inline(always)]
fn mark_value(vm: Vm, g: &mut Gc, v: V) {
    if is_ref(v) {
        mark(vm, g, v as R);
    }
}
/// Marks everything an object refers to.
fn scan(vm: Vm, g: &mut Gc, r: R) {
    if vm.shape(r) == shape::WEAK {
        g.weak.push(r);
        return mark(vm, g, vm.w(r + abi::TABLE_MOVED));
    }
    each(vm, g, r, mark);
}
/// Marks what the entries of weak tables keep alive, and drops the other entries. All else is marked.
fn settle(vm: Vm, g: &mut Gc) {
    let lives = |e: u32| {
        let k = vm.w(e);
        k < abi::HEAP || vm.w(k + abi::H_META) & META_OLD != 0
    };
    loop {
        let mut i = 0;
        while i < g.weak.len() {
            map::each(vm, g.weak[i], |e| if lives(e) { mark_value(vm, g, vm.d(e + map::VALUE)) });
            i += 1;
        }
        // A value can lead to other keys, and to more such tables.
        if g.work.is_empty() {
            break;
        }
        while let Some(r) = g.work.pop() {
            scan(vm, g, r);
        }
    }
    for t in core::mem::take(&mut g.weak) {
        map::each(vm, t, |e| if !lives(e) { map::erase(vm, t, e) });
    }
}
#[inline(always)]
fn each(vm: Vm, g: &mut Gc, r: R, see: impl Fn(Vm, &mut Gc, R)) {
    let see_value = |g: &mut Gc, v: V| if is_ref(v) { see(vm, g, v as R) };
    let s = vm.shape(r);
    let rec = record(s);
    let x = vm.extra(r);
    if x != 0 {
        see(vm, g, x);
    }
    match vm.kind_of(s) {
        Kind::Arr => see(vm, g, vm.w(r + abi::ARR_STORE) - abi::ELEM_DATA),
        // One that shares its characters. The others aren't looked into.
        Kind::Str1 | Kind::Str2 => see(vm, g, vm.w(r + abi::STR_OF)),
        Kind::Typed | Kind::Buffer => see(vm, g, vm.w(r + abi::TYPED_OWNER)),
        Kind::Elem if s == shape::ELEM_BYTES => see(vm, g, vm.w(r + abi::ELEM_BUFFER)),
        Kind::Elem | Kind::Extra => {
            let n = vm.w(r + 8);
            if s == shape::ELEM_REF {
                (0..n).for_each(|i| see(vm, g, vm.w(r + abi::ELEM_DATA + 4 * i)));
            } else {
                (0..n).for_each(|i| see_value(g, vm.d(r + abi::ELEM_DATA + 8 * i)));
            }
        }
        Kind::Table => map::table_refs(vm, r, |v| see_value(g, v)),
        _ => {
            let mut m = vm.d(rec + sh::REFS);
            while m != 0 {
                see(vm, g, vm.w(r + 4 * m.trailing_zeros()));
                m &= m - 1;
            }
            let mut m = vm.d(rec + sh::ANYS);
            while m != 0 {
                see_value(g, vm.d(r + 4 * m.trailing_zeros()));
                m &= m - 1;
            }
            // What a closure captured.
            let (refs, anys) = (vm.w(rec + sh::CAPS) & 0xFFFF, vm.w(rec + sh::CAPS) >> 16);
            (0..refs).for_each(|i| see(vm, g, vm.w(r + abi::FN_CAPS + 4 * i)));
            let at = r + (abi::FN_CAPS + 4 * refs).next_multiple_of(8);
            (0..anys).for_each(|i| see_value(g, vm.d(at + 8 * i)));
        }
    }
}
/// Checks that a run is a row of objects whose sizes add up.
fn check(vm: Vm, mut p: R, end: R) {
    while p < end && vm.w(p) != shape::FREE {
        if !is_object(vm, p) {
            sys::die("a run holds something that isn't an object");
        }
        let n = size(vm, p);
        if n == 0 || (p + n) % 8 != 0 && vm.w(p) != shape::HALF || p + n > end {
            sys::die("an object has an impossible size");
        }
        if vm.w(p) == shape::STR1 && vm.w(p + abi::STR_LEN) < 2 {
            sys::die("a string of one byte or none was made again");
        }
        p += n;
    }
}
/// Checks that what survived refers only to what survived. Otherwise a write to an old object went unnoticed.
fn check_old(vm: Vm, g: &mut Gc) {
    for r in survivors(vm, g) {
        if !is_raw(vm, r) {
            each(vm, g, r, |vm, g, x| {
                if x >= abi::HEAP && survivor(vm, g, x) != Some(x) {
                    sys::die("an old object refers to one that was freed");
                }
            });
        }
    }
}
fn survivors(vm: Vm, g: &Gc) -> Vec<R> {
    let mut out: Vec<R> = Vec::new();
    for b in 0..g.blocks {
        for (i, &w) in unsafe { &*g.starts.add(b as usize) }.iter().enumerate() {
            let mut m = w;
            while m != 0 {
                out.push(behind(vm, abi::HEAP + b * BLOCK + i as u32 * 512 + 8 * m.trailing_zeros()));
                m &= m - 1;
            }
        }
    }
    out
}
/// Fills what is free with junk.
fn spoil(vm: Vm, g: &Gc) {
    for b in 0..g.blocks {
        let lines = unsafe { &*g.lines.add(b as usize) };
        for i in (0..LINES).filter(|&i| lines[i] == 0) {
            unsafe { core::ptr::write_bytes(vm.at(abi::HEAP + b * BLOCK + i as u32 * LINE), 0xA5, LINE as usize) };
        }
    }
}
/// The object that starts in this word.
fn behind(vm: Vm, r: R) -> R {
    if vm.w(r) == shape::HALF { r + 4 } else { r }
}
/// Finds the object holding a position in a run, starting from one object in it.
fn walk(vm: Vm, mut p: R, end: R, to: R) -> Result<R, R> {
    while p < end && vm.w(p) != shape::FREE {
        let n = size(vm, p);
        if to < p + n && vm.w(p) != shape::HALF {
            return Ok(p);
        }
        p += n;
    }
    Err(end)
}
/// The large object, or the object that survived an earlier collection, that holds a position.
fn survivor(vm: Vm, g: &Gc, p: R) -> Option<R> {
    if p >= BIG {
        let i = g.bigs.partition_point(|b| b.page <= p);
        return g.bigs[..i].last().filter(|b| p < b.page + b.size && vm.w(b.at) != shape::FREE).map(|b| b.at);
    }
    let o = p - abi::HEAP;
    if o / BLOCK >= g.blocks {
        return None;
    }
    let starts = unsafe { &*g.starts.add((o / BLOCK) as usize) };
    let (mut i, bit) = ((o % BLOCK / 512) as usize, o % 512 / 8);
    let mut m = starts[i] & (u64::MAX >> (63 - bit));
    while m == 0 {
        if i == 0 {
            return None;
        }
        i -= 1;
        m = starts[i];
    }
    let r = behind(vm, abi::HEAP + o / BLOCK * BLOCK + i as u32 * 512 + 8 * (63 - m.leading_zeros()));
    (p < r + size(vm, r)).then_some(r)
}

/// Frees what can't be reached. A full collection looks at everything, and otherwise only at what is new.
#[inline(never)]
pub fn collect(vm: Vm, full: bool) {
    let mut regs = [0u64; 10];
    unsafe {
        core::arch::asm!(
            "stp x19, x20, [{0}]", "stp x21, x22, [{0}, #16]", "stp x23, x24, [{0}, #32]", "stp x25, x26, [{0}, #48]", "stp x27, x28, [{0}, #64]",
            in(reg) regs.as_mut_ptr(), options(nostack)
        );
    }
    let s = vm.s();
    s.whole.fill((0, 0));
    let g = &mut s.gc;
    g.count += 1;
    // What one collection keeps stays until the next full one, so a missing reference shows up only then.
    let often = match g.stress {
        Stress::Off => u32::MAX,
        Stress::Always => 256,
        Stress::Check => 4,
    };
    g.pieces += g.runs.len().saturating_sub((g.since / BLOCK) as usize);
    let full = full || g.live > g.limit || g.pieces > g.patience || g.count % often == 0;
    let before = g.live;
    close(vm);

    // Anything on the stack that could be a reference, or an address in the cage, might be one.
    let mut cands: Vec<u32> = Vec::new();
    let (heap, big) = (g.blocks * BLOCK, g.big_end - BIG);
    let mut consider = |w: u64| {
        let d = w.wrapping_sub(vm.0 as u64);
        for c in [if d >> 32 == 0 { d as u32 } else { 0 }, w as u32, (w >> 32) as u32] {
            if c.wrapping_sub(abi::HEAP) < heap || c.wrapping_sub(BIG) < big {
                cands.push(c);
            }
        }
    };
    let mut p: usize;
    unsafe { core::arch::asm!("mov {}, sp", out(reg) p, options(nomem, nostack)) };
    while p < g.top {
        consider(unsafe { core::ptr::read_volatile(p as *const u64) });
        p += 8;
    }
    (0..at::NARGS).for_each(|i| consider(vm.d(at::ARGS + 8 * i)));
    consider(vm.d(at::EXC));
    cands.sort_unstable();
    cands.dedup();
    // Two rows that are in order already.
    g.runs.extend(g.spares.iter().map(|b| abi::HEAP + b * BLOCK).map(|s| (s, s + BLOCK)));
    g.runs.sort();
    if g.stress == Stress::Check {
        g.runs.iter().for_each(|&(s, e)| check(vm, s, e));
    }
    let mut found: Vec<R> = Vec::new();
    let (mut k, mut p) = (0, 0);
    for c in cands {
        if c >= BIG {
            found.extend(survivor(vm, g, c));
            continue;
        }
        while k < g.runs.len() && g.runs[k].1 <= c {
            k += 1;
            p = 0;
        }
        match g.runs.get(k) {
            Some(&(s, e)) if s <= c => match walk(vm, if p == 0 { s } else { p }, e, c) {
                Ok(r) => {
                    found.push(r);
                    p = r;
                }
                Err(e) => p = e,
            },
            _ if full => found.extend(survivor(vm, g, c)),
            _ => {}
        }
    }

    for b in core::mem::take(&mut g.spares) {
        unsafe { (*g.lines.add(b as usize)).fill(0) };
    }
    if full {
        for b in 0..g.blocks as usize {
            let starts = unsafe { &*g.starts.add(b) };
            for (i, &w) in starts.iter().enumerate() {
                let mut m = w;
                while m != 0 {
                    let r = behind(vm, abi::HEAP + b as u32 * BLOCK + i as u32 * 512 + 8 * m.trailing_zeros());
                    vm.set_w(r + abi::H_META, vm.w(r + abi::H_META) & !OLD);
                    m &= m - 1;
                }
            }
            unsafe { (*g.lines.add(b)).fill(0) };
        }
        for b in &g.bigs {
            vm.set_w(b.at + abi::H_META, vm.w(b.at + abi::H_META) & !OLD);
        }
        g.live = 0;
        g.full = true;
        // Everything the runtime refers to, and every object from the executable, is a root again.
        s.atoms.each(|r| mark(vm, g, r));
        s.small.iter().chain(&s.builtins).chain(&s.registry).for_each(|&r| mark(vm, g, r));
        s.shapes.iter().for_each(|x| mark(vm, g, x.proto));
        s.shapes.iter().filter(|x| x.symbols).flat_map(|x| x.names()).for_each(|r| mark(vm, g, r));
        let (mut p, end) = (abi::IMAGE, abi::IMAGE + s.p.image_len);
        while p < end {
            if !is_raw(vm, p) {
                scan(vm, g, p);
            }
            p += size(vm, p);
        }
    }
    for r in core::mem::take(&mut g.fresh) {
        mark(vm, g, r);
    }
    for r in core::mem::take(&mut g.remembered) {
        // Storage that has moved since is there more than once.
        let gone = |b: &Big| b.at != r;
        if r >= BIG && gone(&g.bigs[g.bigs.partition_point(|b| b.page <= r) - 1]) || matches!(vm.w(r), shape::FREE | shape::HOLE | shape::HALF) {
            continue;
        }
        vm.set_w(r + abi::H_META, vm.w(r + abi::H_META) | META_NEEDS_BARRIER);
        // A full collection reaches old objects by itself, if anything still does.
        if !full {
            scan(vm, g, r);
        }
    }
    found.into_iter().for_each(|r| mark(vm, g, r));
    s.temps.iter().for_each(|&v| mark_value(vm, g, v));
    s.tasks.each(|v| mark_value(vm, g, v));
    for i in 0..s.p.nglobals as usize {
        let [off, how] = unsafe { *s.p.globals.add(i) };
        match Store::from_u8(how as u8) {
            Store::Ref => mark(vm, g, vm.w(off)),
            Store::Any => mark_value(vm, g, vm.d(off)),
            _ => {}
        }
    }
    while let Some(r) = g.work.pop() {
        scan(vm, g, r);
    }
    settle(vm, g);
    if full {
        (0..g.blocks as usize).for_each(|b| unsafe { (*g.starts.add(b)).fill(0) });
        core::mem::swap(&mut g.starts, &mut g.marks);
        g.full = false;
    }
    if g.stress == Stress::Check {
        check_old(vm, g);
        spoil(vm, g);
    }

    // What the dead large objects took joins the free space on either side of it. Both lists are in order.
    let mut old = core::mem::take(&mut g.holes).into_iter().peekable();
    let free = |g: &mut Vec<(R, u32)>, (at, size): (R, u32)| match g.last_mut() {
        Some(h) if h.0 + h.1 == at => h.1 += size,
        _ => g.push((at, size)),
    };
    let holes = &mut g.holes;
    g.bigs.retain(|b| {
        let live = vm.w(b.at + abi::H_META) & META_OLD != 0;
        if !live {
            while let Some(h) = old.next_if(|h| h.0 < b.page) {
                free(holes, h);
            }
            free(holes, (b.page, b.size));
        }
        live
    });
    old.for_each(|h| free(holes, h));
    if full {
        g.limit = MIN_HEAP.max(2 * g.live);
        (g.pieces, g.patience) = (0, FULL + 2 * FULL * (g.live / LIVE));
    } else {
        // Between two requests hardly anything may survive, so it goes down step by step.
        g.nursery = (NURSERY * (g.live - before)).clamp(MIN_NURSERY.max(g.nursery as usize / 2), MAX_NURSERY) as u32;
    }
    g.runs.clear();
    (g.block, g.line, g.since) = (0, 0, 0);
    (g.spare, g.spare_block) = ((0, 0), 0);
    // Nothing is current until the caller asks for a run.
    g.end = 0;
    vm.set_d(at::ALLOC, vm.at(abi::HEAP) as u64);
    vm.set_d(at::LIMIT, 0);
}
