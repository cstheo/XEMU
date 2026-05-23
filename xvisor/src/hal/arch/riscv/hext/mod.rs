//! H-extension setup: program the hypervisor delegation and status CSRs once
//! at boot so the CPU is in HS-mode hypervisor posture from the first Rust
//! statement onward. Dump the programmed values over UART so `make hext-check`
//! can assert the configuration landed.
//!
//! The runtime contract:
//!   * `hedeleg = 0` — every VS-mode exception (page faults, ecalls,
//!     virtual-instructions) exits to HS-mode so xvisor sees it. Setting a bit
//!     here would forward that cause *down* to VS-mode, which is the opposite
//!     of what a Type-1 hypervisor wants.
//!   * `hideleg` routes VS-mode interrupts (VSSI/VSTI/VSEI = bits 2/6/10) to
//!     the guest's own VS CSRs so VS handles its own timer / IPI / ext.
//!   * `hgatp` is left at reset here; the G-stage table and `hgatp.MODE`
//!     programming are owned by `hal::arch::mm::init`, which runs immediately
//!     after this module during boot. `dump` reads `hgatp` back, so its line
//!     reflects whatever `mm::init` ultimately wrote.
//!   * `hstatus.SPV = 1` means the next `sret` targets VS-mode rather than
//!     HS-mode. The bit is set defensively now even though no `sret` runs until
//!     P3.

use core::fmt::Write;

use super::csr;
use crate::hal::platform::uart::writer;

// Pin the SPV constant: `set_hstatus_spv` hardcodes `1 << 7` for SPEC C-6,
// and this static check guarantees `expected::HSTATUS_SPV` agrees with that
// literal so the two never drift.
const _: () = assert!(expected::HSTATUS_SPV == 1 << 7);

/// Compile-time expected values for the H-ext CSR posture.
/// `make hext-check` greps for these in the QEMU stdout.
pub mod expected {
    /// `hedeleg = 0`: every VS-mode exception exits to HS-mode. Setting a bit
    /// here forwards that cause *down* to VS-mode, bypassing the hypervisor.
    pub const HEDELEG: usize = 0;

    /// `hideleg`: bit 2 (VSSI) | bit 6 (VSTI) | bit 10 (VSEI).
    pub const HIDELEG: usize = (1 << 2) | (1 << 6) | (1 << 10);

    /// `hstatus`: bit 7 (SPV) — future `sret` targets VS-mode.
    pub const HSTATUS_SPV: usize = 1 << 7;
}

/// Program the H-ext CSRs into hypervisor posture. Called from `boot.rs`
/// after `install_trap_vector` and before `rust_main`.
///
/// Missing H-extension support (`-cpu rv64,h=true` not passed to QEMU)
/// surfaces here as an illegal-instruction trap on the first `csrw` —
/// the trap dispatcher logs `cause=0x2` and halts via `terminate(Failure)`.
pub fn init() {
    // SAFETY: each write requires the H-extension. We rely on the OpenSBI
    // handoff (framework SPEC C-4) for presence; failure mode is a visible
    // illegal-instruction trap routed through the P1 dispatcher.
    unsafe {
        csr::write_hedeleg(expected::HEDELEG);
        csr::write_hideleg(expected::HIDELEG);
        csr::set_hstatus_spv();
    }
}

/// Dump the programmed H-ext CSRs as four UART lines for verification.
/// Format: `xvisor: hext <csr>=0x<hex>`. Called from `rust_main` after the
/// banner.
///
/// Note: under `trap-canary`, the dispatcher's `sret` between `init` and `dump`
/// clears `hstatus.SPV` (RISC-V H-ext semantics: SRET from HS-mode zeros SPV),
/// so the `make trap-test` dump shows the bit cleared. `make hext-check` takes
/// no traps, so SPV survives and the dump shows it set.
pub fn dump() {
    // SAFETY: each read requires the H-extension. By the time `dump` runs,
    // `init` has already exercised the same CSRs successfully, so the H-ext
    // precondition holds.
    let (hedeleg, hideleg, hgatp, hstatus) = unsafe {
        (
            csr::read_hedeleg(),
            csr::read_hideleg(),
            csr::read_hgatp(),
            csr::read_hstatus(),
        )
    };

    let mut w = writer();
    let _ = writeln!(w, "xvisor: hext hedeleg=0x{:x}", hedeleg);
    let _ = writeln!(w, "xvisor: hext hideleg=0x{:x}", hideleg);
    let _ = writeln!(w, "xvisor: hext hgatp=0x{:x}", hgatp);
    let _ = writeln!(w, "xvisor: hext hstatus=0x{:x}", hstatus);
}
