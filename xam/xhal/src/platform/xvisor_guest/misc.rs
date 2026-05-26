use sbi_rt::{NoReason, Shutdown};

/// Emit a single ASCII byte via the SBI legacy console-putchar route.
#[allow(deprecated)]
fn putb(c: u8) {
    sbi_rt::legacy::console_putchar(c as usize);
}

/// Emit a string + newline via the SBI console.
fn print_line(s: &str) {
    for b in s.as_bytes() {
        putb(*b);
    }
    putb(b'\n');
}

/// Halt the guest. Emits the xemu-compatible `HIT GOOD TRAP` /
/// `HIT BAD TRAP` sentinel so the am-tests result aggregator can grep for
/// it, then issues SBI SRST `system_reset(Shutdown, NoReason)`; xvisor's
/// SBI dispatcher forwards to the host SBI, which terminates the machine.
/// Never returns.
#[inline(always)]
pub fn terminate(code: i32) -> ! {
    if code == 0 {
        print_line("HIT GOOD TRAP");
    } else {
        print_line("HIT BAD TRAP");
    }
    sbi_rt::system_reset(Shutdown, NoReason);
    // Defensive: if SBI returns (shouldn't), park.
    loop {
        core::hint::spin_loop();
    }
}

/// C ABI entrypoint mirroring xemu / qemu_virt.
#[unsafe(no_mangle)]
pub extern "C" fn halt(code: i32) -> ! {
    terminate(code)
}
