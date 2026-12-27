//! The way in and out of compiled code: calls from the runtime, exceptions, and the rare paths that must leave
//! every register as they found it.
//!
//! @ref LLP 0038#71-machine-code-our-own — tables find handlers, so entering a `try` costs nothing

use crate::vm::*;
use ibex4_abi::{self as abi, Program, vm as at};

core::arch::global_asm!(
    r#"
.macro integers one, two
    \two x0, x1, [sp, #0]
    \two x2, x3, [sp, #16]
    \two x4, x5, [sp, #32]
    \two x6, x7, [sp, #48]
    \two x8, x9, [sp, #64]
    \two x10, x11, [sp, #80]
    \two x12, x13, [sp, #96]
    \two x14, x15, [sp, #112]
    \one x30, [sp, #128]
.endm
.macro vectors one, two
    \two q0, q1, [sp, #144]
    \two q2, q3, [sp, #176]
    \two q4, q5, [sp, #208]
    \two q6, q7, [sp, #240]
    \two q8, q9, [sp, #272]
    \two q10, q11, [sp, #304]
    \two q12, q13, [sp, #336]
    \two q14, q15, [sp, #368]
    \two q16, q17, [sp, #400]
    \two q18, q19, [sp, #432]
    \two q20, q21, [sp, #464]
    \two q22, q23, [sp, #496]
    \two q24, q25, [sp, #528]
    \two q26, q27, [sp, #560]
    \two q28, q29, [sp, #592]
    \one q30, [sp, #624]
.endm
.macro save
    sub sp, sp, #640
    integers str, stp
    vectors str, stp
.endm
.macro restore
    integers ldr, ldp
    vectors ldr, ldp
    add sp, sp, #640
    ret
.endm

// x16 bytes, already added to x27, don't fit. Leaves the new object in x17.
.globl _ibex4_alloc_slow
.p2align 4
_ibex4_alloc_slow:
    save
    sub x27, x27, x16
    str x27, [x28, #{alloc}]
    mov x0, x28
    mov x1, x16
    bl {slow}
    mov x17, x0
    ldr x27, [x28, #{alloc}]
    restore

// x16 is the address of an old object that was just written to.
.globl _ibex4_barrier_slow
.p2align 4
_ibex4_barrier_slow:
    save
    mov x0, x28
    sub x1, x16, x28
    bl {remember}
    restore

// x16 is a rope. Leaves the string it stands for in x17.
.globl _ibex4_flat_slow
.p2align 4
_ibex4_flat_slow:
    add x17, x28, x16
    ldr w17, [x17, #{right}]
    cbnz w17, 1f
    add x17, x28, x16
    ldr w17, [x17, #{left}]
    ret
1:  save
    str x27, [x28, #{alloc}]
    mov x0, x28
    mov x1, x16
    bl {flat}
    mov w17, w0
    ldr x27, [x28, #{alloc}]
    restore

// x16 is a character that takes two bytes. Leaves the string for it in x17.
.globl _ibex4_char_slow
.p2align 4
_ibex4_char_slow:
    save
    str x27, [x28, #{alloc}]
    mov x0, x28
    mov w1, w16
    bl {char}
    mov w17, w0
    ldr x27, [x28, #{alloc}]
    restore

// x16 is a table, and x17 a string that isn't the first key in its bucket, though it may be the same text as one there.
// Leaves the entry in x17, or 0.
.globl _ibex4_find_slow
.p2align 4
_ibex4_find_slow:
    stp x0, x1, [sp, #-64]!
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    add x16, x28, x16
    add x17, x28, w17, uxtw
    ldr w0, [x17, #{hash}]
    cbz w0, 6f
0:  ldr w1, [x16, #{mask}]
    and w1, w1, w0
    add x1, x16, x1, lsl #2
    ldr w1, [x1, #{buckets}]
1:  cbz w1, 4f
    add x1, x16, x1
    ldr w2, [x1, #{next}]
    ldr w3, [x1, #{key_hash}]
    cmp w3, w0
    b.ne 3f
    // The same hash. A string's shape tells how wide it is.
    ldr x3, [x1]
    lsr x4, x3, #32
    cmn w4, #1
    b.ne 3f
    add x3, x28, w3, uxtw
    ldr w4, [x17]
    ldr w5, [x3]
    cmp w4, w5
    b.ne 3f
    ldr w5, [x17, #{len}]
    ldr w6, [x3, #{len}]
    cmp w5, w6
    b.ne 3f
    // From the last word, which has the end of the text and zeros behind that, to the first.
    lsl w6, w5, #1
    cmp w4, #{wide}
    csel w5, w6, w5, eq
    lsr w5, w5, #3
    ldr w3, [x3, #{from}]
    add x3, x28, x3
    ldr w4, [x17, #{from}]
    add x4, x28, x4
2:  ldr x6, [x3, x5, lsl #3]
    ldr x7, [x4, x5, lsl #3]
    cmp x6, x7
    b.ne 3f
    subs w5, w5, #1
    b.pl 2b
    mov w17, w1
    b 5f
3:  mov w1, w2
    b 1b
4:  mov w17, #0
5:  ldp x2, x3, [sp, #16]
    ldp x4, x5, [sp, #32]
    ldp x6, x7, [sp, #48]
    ldp x0, x1, [sp], #64
    ret
    // Nothing has asked for the string's hash yet. It's worked out as `abi::hash` does it. x2 is the number of bytes,
    // and x3 whether there are two for each character.
6:  ldr w1, [x17]
    ldr w2, [x17, #{len}]
    cmp w1, #{wide}
    cset w3, eq
    lsl w2, w2, w3
    ldr x0, ={start}
    ldr x5, ={step}
    eor x0, x0, x2, lsl #1
    eor x0, x0, x3
    ldr w4, [x17, #{from}]
    add x4, x28, x4
    add w2, w2, #7
    lsr w2, w2, #3
    cbz w2, 8f
7:  ldr x6, [x4], #8
    eor x0, x0, x6
    mul x1, x0, x5
    umulh x0, x0, x5
    eor x0, x0, x1
    subs w2, w2, #1
    b.ne 7b
8:  orr w0, w0, #0x80000000
    str w0, [x17, #{hash}]
    b 0b
.ltorg

.globl _ibex4_poll_slow
.p2align 4
_ibex4_poll_slow:
    save
    str x27, [x28, #{alloc}]
    mov x0, x28
    bl {poll}
    ldr x27, [x28, #{alloc}]
    restore

// enter(vm, code, environment, this, arguments, count) returns the result, and whether it is an exception.
.globl _ibex4_enter
.globl _ibex4_entered
.globl _ibex4_caught
.p2align 4
_ibex4_enter:
    stp x29, x30, [sp, #-176]!
    mov x29, sp
    stp x19, x20, [sp, #16]
    stp x21, x22, [sp, #32]
    stp x23, x24, [sp, #48]
    stp x25, x26, [sp, #64]
    stp x27, x28, [sp, #80]
    stp d8, d9, [sp, #96]
    stp d10, d11, [sp, #112]
    stp d12, d13, [sp, #128]
    stp d14, d15, [sp, #144]
    mov x28, x0
    ldr x27, [x28, #{alloc}]
    mov x16, x1
    // Compiled code relies on a clear upper half, where Rust may leave anything.
    mov w0, w2
    mov x1, x3
    mov x2, x4
    mov x3, x5
    blr x16
.alt_entry _ibex4_entered
_ibex4_entered:
    mov x1, #0
1:  str x27, [x28, #{alloc}]
    ldp x19, x20, [sp, #16]
    ldp x21, x22, [sp, #32]
    ldp x23, x24, [sp, #48]
    ldp x25, x26, [sp, #64]
    ldp x27, x28, [sp, #80]
    ldp d8, d9, [sp, #96]
    ldp d10, d11, [sp, #112]
    ldp d12, d13, [sp, #128]
    ldp d14, d15, [sp, #144]
    ldp x29, x30, [sp], #176
    ret
.alt_entry _ibex4_caught
_ibex4_caught:
    mov x1, #1
    b 1b

// matches(vm, code, string, from): asks a pattern's machine code, which calls nothing that needs more than this.
.globl _ibex4_matches
.p2align 4
_ibex4_matches:
    stp x29, x30, [sp, #-32]!
    stp x27, x28, [sp, #16]
    mov x28, x0
    mov x16, x1
    mov w0, w2
    mov w1, w3
    blr x16
    ldp x27, x28, [sp, #16]
    ldp x29, x30, [sp], #32
    ret

// resume(vm, stack, code): continues in compiled code with an older stack.
.globl _ibex4_resume
.p2align 4
_ibex4_resume:
    mov x28, x0
    ldr x27, [x28, #{alloc}]
    mov sp, x1
    br x2
"#,
    alloc = const at::ALLOC,
    left = const abi::ROPE_LEFT,
    right = const abi::ROPE_RIGHT,
    slow = sym alloc_slow,
    remember = sym remember,
    flat = sym flat,
    char = sym char,
    start = const abi::HASH_START,
    step = const abi::HASH_STEP,
    hash = const abi::STR_HASH,
    len = const abi::STR_LEN,
    from = const abi::STR_FROM,
    wide = const abi::shape::STR2,
    mask = const abi::TABLE_MASK,
    buckets = const abi::TABLE_BUCKETS,
    next = const abi::ENTRY_NEXT,
    key_hash = const abi::ENTRY_HASH,
    poll = sym poll,
);

#[repr(C)]
struct Outcome {
    value: V,
    threw: u64,
}
unsafe extern "C" {
    #[link_name = "ibex4_enter"]
    fn enter(vm: Vm, code: *const u8, env: R, this: V, args: *const V, n: i32) -> Outcome;
    #[link_name = "ibex4_matches"]
    fn matching(vm: Vm, code: usize, s: R, from: u32) -> u32;
    #[link_name = "ibex4_resume"]
    fn resume(vm: Vm, sp: u64, code: u64) -> !;
    #[link_name = "ibex4_entered"]
    static ENTERED: u8;
    #[link_name = "ibex4_caught"]
    static CAUGHT: u8;
}

/// Looks for a match in a string with one byte per character. Where it is, is then in the list of arguments.
pub fn matches(vm: Vm, code: usize, s: R, from: u32) -> bool {
    unsafe { matching(vm, code, s, from) != 0 }
}
extern "C" fn alloc_slow(vm: Vm, n: u64) -> u64 {
    vm.at(crate::gc::alloc(vm, n as u32)) as u64
}
extern "C" fn remember(vm: Vm, r: u64) {
    crate::gc::remember(vm, r as R);
}
extern "C" fn flat(vm: Vm, r: R) -> R {
    crate::text::flat(vm, r)
}
extern "C" fn char(vm: Vm, c: u32) -> R {
    crate::text::one(vm, c as u16)
}
extern "C" fn poll(vm: Vm) {
    vm.set_w(at::POLL, 0);
}

/// Runs compiled code at a position, and gives its result or the exception it raised.
pub fn run(vm: Vm, code: u32, env: R, this: V, args: &[V]) -> Res<V> {
    #[cfg(debug_assertions)]
    if let n @ 1.. = vm.w(at::QUIET) {
        crate::sys::die_about("the compiler thought that this function of the runtime runs none of the program: ", crate::NAMES[n as usize - 1]);
    }
    // The exception machinery starts from where compiled code last called the runtime. Calling back changes that.
    let (sp, lr) = (vm.d(at::JS_SP), vm.d(at::JS_LR));
    let code = vm.s().p.code.wrapping_add(code as usize);
    // Compiled code may load an argument before it checks that there are as many, so the memory must be there.
    let mut list = [const { core::mem::MaybeUninit::<V>::uninit() }; at::NARGS as usize];
    let from = if args.len() < list.len() {
        args.iter().zip(&mut list).for_each(|(x, to)| { to.write(*x); });
        list.as_ptr() as *const V
    } else {
        args.as_ptr()
    };
    let o = unsafe { enter(vm, code, env, this, from, args.len() as i32) };
    vm.set_d(at::JS_SP, sp);
    vm.set_d(at::JS_LR, lr);
    if o.threw != 0 { Err(Thrown) } else { Ok(o.value) }
}

/// Continues in the nearest handler. Only the runtime function that compiled code called may do this, and only
/// when it has nothing left to clean up.
pub fn unwind(vm: Vm) -> ! {
    // A function that failed for lack of stack hasn't looked at this, and nobody else may.
    vm.set_w(at::MAY, 0);
    vm.set_w(at::QUIET, 0);
    let p: &Program = vm.s().p;
    let (mut sp, mut pc) = (vm.d(at::JS_SP), vm.d(at::JS_LR));
    let (frames, handlers) = unsafe { (core::slice::from_raw_parts(p.frames, p.nframes as usize), core::slice::from_raw_parts(p.handlers, p.nhandlers as usize)) };
    loop {
        if pc == &raw const ENTERED as u64 {
            unsafe { resume(vm, sp, &raw const CAUGHT as u64) }
        }
        let off = (pc - p.code as u64) as u32;
        if let Ok(i) = handlers.binary_search_by_key(&off, |h| h[0]) {
            unsafe { resume(vm, sp, p.code as u64 + handlers[i][1] as u64) }
        }
        // The call is the instruction before the one it returns to.
        let i = frames.partition_point(|f| f[0] < off) - 1;
        pc = unsafe { *(sp as *const u64) };
        sp += frames[i][1] as u64;
    }
}
