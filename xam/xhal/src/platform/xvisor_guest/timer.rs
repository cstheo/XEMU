/// Read 64-bit `mtime` via the VS-mode `time` CSR (CSR `0xC01`). xvisor
/// programs `hcounteren = 0x2` on VM entry to expose the counter directly
/// to the guest, so this read does not trap.
#[unsafe(no_mangle)]
pub extern "C" fn mtime() -> u64 {
    let v: u64;
    unsafe {
        core::arch::asm!("csrr {}, time", out(reg) v, options(nomem, nostack, preserves_flags));
    }
    v
}

/// Microseconds since boot. QEMU virt's mtimer ticks at 10 MHz.
#[unsafe(no_mangle)]
pub extern "C" fn uptime() -> u64 {
    mtime() / 10
}

/// Program the next timer interrupt at absolute `mtime = val`. Routes via
/// SBI legacy `set_timer` (EID `0x00`); xvisor's SBI dispatcher forwards
/// to the host SBI which programs the host mtimecmp.
///
/// Legacy set_timer is deprecated upstream in favor of the v0.2 Timer
/// extension (EID `0x54494D45`), but our SBI dispatch table services the
/// legacy EID for backward compatibility this iteration.
#[allow(deprecated)]
#[unsafe(no_mangle)]
pub extern "C" fn set_mtimecmp(val: u64) {
    sbi_rt::legacy::set_timer(val);
}
