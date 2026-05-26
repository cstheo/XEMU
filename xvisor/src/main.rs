//! xvisor — Type-1 RISC-V hypervisor (HS-mode payload above OpenSBI fw_jump).

#![no_std]
#![no_main]
#![deny(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]

use core::fmt::Write;

mod hal;
mod mm;
mod sbi;
mod vcpu;
mod vm;

use hal::platform::{
    halt::{HaltCode, terminate},
    uart::writer,
};

/// HS-mode entry point. Called by `_start` after BSS clearing, `tp` setup,
/// `stvec` install, `hext::init`, and `mm::init`. Builds the default Zone
/// (which populates the G-stage guest mapping, copies the guest blob,
/// then `mm::install`s the table), then enters VS-mode. The trap pipe
/// services SBI in place; the guest exits the machine via SBI SRST.
#[unsafe(no_mangle)]
pub extern "C" fn rust_main(_hartid: usize, _dtb_ptr: usize) -> ! {
    let mut zone = vm::zone::Zone::create_default();
    // `run` diverges into VS-mode; control returns only via the trap pipe,
    // and only as a tail-call to `terminate` for clean SRST. So this call
    // is effectively the last thing rust_main does on the success path.
    vcpu::run::run(&mut zone.vcpu);
}

/// Panic handler: print the message over UART, then exit via the SiFive-test
/// finisher with a non-zero status.
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let _ = writeln!(writer(), "xvisor: panic: {}", info.message());
    terminate(HaltCode::Failure);
}
