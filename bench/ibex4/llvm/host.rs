#![no_std]
#![crate_type = "staticlib"]
// Runtime fast paths and a user's Rust host function, written once in Rust and shipped as bitcode.
#[panic_handler]
fn p(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
#[repr(C)]
pub struct Row {
    shape: u32,
    meta: u32,
    x: f64,
    y: f64,
    id: i32,
    pad: u32,
}
#[no_mangle]
#[inline]
pub unsafe extern "C" fn user_weigh(
    epochs: *const u32,
    slot: u32,
    epoch: u32,
    row: *const Row,
    ok: *mut u32,
) -> f64 {
    if *epochs.add((slot & 63) as usize) != epoch {
        *ok = 0;
        return 0.0;
    }
    (*row).x * 2.0 + (*row).y
}
#[no_mangle]
#[cold]
#[inline(never)]
pub unsafe extern "C" fn rt_poll_slow(vm: *mut u8) {
    core::ptr::write_volatile(vm.add(16) as *mut u32, 0)
}
