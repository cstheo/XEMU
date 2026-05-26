//! `xvisor-guest` platform — runtime environment for xkernels binaries that
//! run as VS-mode guests under the xvisor hypervisor.
//!
//! Mirrors the file layout of [`super::xemu`] / [`super::qemu_virt`] but
//! routes all I/O through SBI (S-mode) instead of touching M-mode CSRs or
//! raw ACLINT MMIO. The guest enters at the platform's `kernel-base`
//! (`0x80200000`) with VS-mode privilege; xvisor handles the SBI ecalls
//! the guest issues for console / timer / shutdown.

mod boot;
pub mod console;
pub mod misc;
pub mod timer;
pub mod trap;

unsafe extern "C" {
    fn main(args: *const u8) -> i32;
    static mainargs: u8;
}

// Weak default: programs that don't define mainargs get an empty string.
core::arch::global_asm!(".weak mainargs; mainargs: .byte 0");

/// AM-style runtime entry point. Called by `_start` after the stack is
/// established. Forwards to the linked-in `main`, then halts via SBI SRST.
#[unsafe(no_mangle)]
pub extern "C" fn _trm_init() -> ! {
    let args = unsafe { &mainargs as *const u8 };
    let ret = unsafe { main(args) };
    self::misc::terminate(ret)
}
