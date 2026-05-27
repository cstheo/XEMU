//! S-mode (and HS-mode) CSR helpers used by `boot.rs`, the trap entry, and the
//! H-extension setup module. CSRs are addressed by numeric encoding rather
//! than assembler mnemonic so the asm bodies stay portable across LLVM
//! toolchain versions that don't recognize the H-ext CSR names.
//!
//! The `read_*` companions of each `write_*` are kept symmetric with their
//! sibling writers so future debugging / dump paths have them available;
//! they are dead-code today.
#![allow(dead_code)]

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

// ---------------------------------------------------------------------------
// VS-mode + H-extension entry-state CSRs used by the guest task's VM_ENTRY.
// All require the H-extension; the caller is responsible for ensuring it.
// CSR numeric encodings (RISC-V Privileged Spec Appendix A H-ext):
//   0x600 hstatus       0x604 hcounteren    0x605 htimedelta    0x645 hvip
//   0x200 vsstatus      0x205 vstvec        0x240 vsscratch
//   0x241 vsepc         0x242 vscause       0x243 vstval        0x280 vsatp
// ---------------------------------------------------------------------------

/// Write `hstatus` (CSR 0x600). VS-mode entry sets `SPV=1` + `SPVP=1`.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_hstatus(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        core::arch::asm!(
            "csrw 0x600, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `hcounteren` (CSR 0x606). Bit 1 (`TM`) exposes the `time` CSR to
/// VS-mode without trapping.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_hcounteren(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x606 = hcounteren
        core::arch::asm!(
            "csrw 0x606, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Read `hcounteren` (CSR 0x606).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the read traps as
/// illegal-instruction.
#[inline]
pub unsafe fn read_hcounteren() -> usize {
    let value: usize;
    // SAFETY: caller guarantees H-ext is present; reading is side-effect-free.
    unsafe {
        core::arch::asm!(
            "csrr {}, 0x606",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

/// Write `htimedelta` (CSR 0x605). Adjusts the offset between guest `time`
/// reads and host `time`.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_htimedelta(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x605 = htimedelta
        core::arch::asm!(
            "csrw 0x605, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `hvip` (CSR 0x645). Used to inject VS-mode interrupts (out of scope
/// this iteration; zeroed on entry).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_hvip(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x645 = hvip
        core::arch::asm!(
            "csrw 0x645, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `vsstatus` (CSR 0x200). VS-mode status register seen by the guest.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_vsstatus(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x200 = vsstatus
        core::arch::asm!(
            "csrw 0x200, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `vstvec` (CSR 0x205). Guest trap-vector base address.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_vstvec(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x205 = vstvec
        core::arch::asm!(
            "csrw 0x205, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `vsscratch` (CSR 0x240).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_vsscratch(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x240 = vsscratch
        core::arch::asm!(
            "csrw 0x240, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `vsepc` (CSR 0x241).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_vsepc(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x241 = vsepc
        core::arch::asm!(
            "csrw 0x241, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `vscause` (CSR 0x242).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_vscause(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x242 = vscause
        core::arch::asm!(
            "csrw 0x242, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `vstval` (CSR 0x243).
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_vstval(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x243 = vstval
        core::arch::asm!(
            "csrw 0x243, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Write `vsatp` (CSR 0x280). Zero == no VS-stage translation.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_vsatp(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x280 = vsatp
        core::arch::asm!(
            "csrw 0x280, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

// ---------------------------------------------------------------------------
// Sstc + henvcfg additions (P4 sbi task).
//   0x60A henvcfg       — bit 63 (STCE) enables vstimecmp for VS-mode.
//   0x24D vstimecmp     — VS-mode supervisor timer compare register; the
//                          hardware uses (time + htimedelta) >= vstimecmp
//                          to set hvip.VSTIP automatically.
// References:
//   - RISC-V Sstc Extension v1.0 (ratified 2021-10-13), §"CSR layout".
//   - RISC-V Privileged Spec, Hypervisor chapter, henvcfg definition.
// ---------------------------------------------------------------------------

/// Write `henvcfg` (CSR 0x60A). Bit 63 (`STCE`) enables `vstimecmp` access
/// for VS-mode; this is the gate the sbi task panics on if the bit cannot
/// be set.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the write traps as
/// illegal-instruction.
#[inline]
pub unsafe fn write_henvcfg(value: usize) {
    // SAFETY: caller guarantees H-ext is present.
    unsafe {
        // 0x60A = henvcfg
        core::arch::asm!(
            "csrw 0x60a, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Read `henvcfg` (CSR 0x60A). Used to probe Sstc availability after a
/// `write_henvcfg(STCE=1)`.
///
/// # Safety
///
/// Requires the H-extension; absent H-ext, the read traps as
/// illegal-instruction.
#[inline]
pub unsafe fn read_henvcfg() -> usize {
    let value: usize;
    // SAFETY: caller guarantees H-ext is present; reading is side-effect-free.
    unsafe {
        // 0x60A = henvcfg
        core::arch::asm!(
            "csrr {}, 0x60a",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

/// Write `vstimecmp` (CSR 0x24D). The Sstc-backed VS-mode timer-compare
/// register; the hardware compares `(time + htimedelta) >= vstimecmp` and
/// sets `hvip.VSTIP` automatically, so no per-tick VM-exit is needed.
///
/// # Safety
///
/// Requires the H-extension AND `menvcfg.STCE = 1` (set by OpenSBI) AND
/// `henvcfg.STCE = 1` (set by `hext::init`). Absent any of these, the
/// write traps.
#[inline]
pub unsafe fn write_vstimecmp(value: usize) {
    // SAFETY: caller has run `hext::init` which gates STCE writability.
    unsafe {
        // 0x24D = vstimecmp
        core::arch::asm!(
            "csrw 0x24d, {}",
            in(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
}
