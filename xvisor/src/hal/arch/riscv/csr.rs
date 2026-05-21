//! S-mode (and HS-mode) CSR helpers used by `boot.rs`, the trap entry, and the
//! H-extension setup module. CSRs are addressed by numeric encoding rather
//! than assembler mnemonic so the asm bodies stay portable across LLVM
//! toolchain versions that don't recognize the H-ext CSR names.

/// Write `stvec` (S-mode trap vector base address).
///
/// # Safety
///
/// `addr` must be a 4-byte-aligned address of executable HS-mode code that
/// implements a valid trap handler.
#[inline]
pub unsafe fn write_stvec(addr: usize) {
    // SAFETY: writing `stvec` is privileged but supported in HS-mode; the
    // caller has guaranteed `addr` is a valid handler entry.
    unsafe {
        core::arch::asm!("csrw stvec, {}", in(reg) addr, options(nomem, nostack, preserves_flags));
    }
}

/// Write `hedeleg` (HS-mode exception delegation, CSR 0x602).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_hedeleg(value: usize) {
    // SAFETY: caller guarantees H-ext is present; the write is the documented
    // mechanism to delegate exception causes from HS-mode to itself.
    unsafe {
        // 0x602 = hedeleg
        core::arch::asm!(
            "csrw 0x602, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Read `hedeleg` (HS-mode exception delegation, CSR 0x602).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the read traps as
/// illegal-instruction.
#[inline]
pub unsafe fn read_hedeleg() -> usize {
    let value: usize;
    // SAFETY: caller guarantees H-ext is present; reading `hedeleg` is privileged
    // but supported in HS-mode and has no side effects.
    unsafe {
        // 0x602 = hedeleg
        core::arch::asm!(
            "csrr {}, 0x602",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

/// Write `hideleg` (HS-mode interrupt delegation, CSR 0x603).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_hideleg(value: usize) {
    // SAFETY: caller guarantees H-ext is present; the write is the documented
    // mechanism to delegate VS-mode interrupts to HS-mode.
    unsafe {
        // 0x603 = hideleg
        core::arch::asm!(
            "csrw 0x603, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Read `hideleg` (HS-mode interrupt delegation, CSR 0x603).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the read traps as
/// illegal-instruction.
#[inline]
pub unsafe fn read_hideleg() -> usize {
    let value: usize;
    // SAFETY: caller guarantees H-ext is present; reading `hideleg` is privileged
    // but supported in HS-mode and has no side effects.
    unsafe {
        // 0x603 = hideleg
        core::arch::asm!(
            "csrr {}, 0x603",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

/// Write `hgatp` (G-stage address translation and protection, CSR 0x680).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_hgatp(value: usize) {
    // SAFETY: caller guarantees H-ext is present; writing zero is the documented
    // setting for "no G-stage translation".
    unsafe {
        // 0x680 = hgatp
        core::arch::asm!(
            "csrw 0x680, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Read `hgatp` (G-stage address translation and protection, CSR 0x680).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the read traps as
/// illegal-instruction.
#[inline]
pub unsafe fn read_hgatp() -> usize {
    let value: usize;
    // SAFETY: caller guarantees H-ext is present; reading `hgatp` is privileged
    // but supported in HS-mode and has no side effects.
    unsafe {
        // 0x680 = hgatp
        core::arch::asm!(
            "csrr {}, 0x680",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

/// Read `hstatus` (hypervisor status, CSR 0x600).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the read traps as
/// illegal-instruction.
#[inline]
pub unsafe fn read_hstatus() -> usize {
    let value: usize;
    // SAFETY: caller guarantees H-ext is present; reading `hstatus` is privileged
    // but supported in HS-mode and has no side effects.
    unsafe {
        // 0x600 = hstatus
        core::arch::asm!(
            "csrr {}, 0x600",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

/// Set the `SPV` bit (bit 7) of `hstatus` (CSR 0x600) while leaving every
/// other field untouched.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the op traps as illegal-instruction.
#[inline]
pub unsafe fn set_hstatus_spv() {
    // SAFETY: caller guarantees H-ext is present; `csrrs` with `x0` as the
    // destination is the documented atomic set-bits primitive.
    unsafe {
        // 0x600 = hstatus; set-mask = 1 << 7 (SPV)
        core::arch::asm!(
            "csrrs x0, 0x600, {}",
            in(reg) 1usize << 7,
            options(nomem, nostack, preserves_flags),
        );
    }
}
