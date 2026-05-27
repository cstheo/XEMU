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

use super::csr;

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

    /// `henvcfg.STCE` bit position (bit 63). Setting this bit lets the
    /// guest's VS-mode access to `stimecmp` redirect to `vstimecmp` and
    /// the hardware deliver `hvip.VSTIP` automatically from
    /// `(time + htimedelta) >= vstimecmp`. Per RISC-V Sstc v1.0 §"Behaviour
    /// table". WARL: reads back 0 if Sstc not implemented or `menvcfg.STCE
    /// = 0` (M-mode gates HS access).
    pub const HENVCFG_STCE: usize = 1usize << 63;
}

/// Program the H-ext CSRs into hypervisor posture. Called from `boot.rs`
/// after `install_trap_vector` and before `rust_main`.
///
/// Missing H-extension support (`-cpu rv64,h=true` not passed to QEMU)
/// surfaces here as an illegal-instruction trap on the first `csrw` —
/// the trap dispatcher logs `cause=0x2` and halts via `terminate(Failure)`.
///
/// Also enables Sstc (`henvcfg.STCE = 1`) and panics if the bit is not
/// writable — i.e. the host SBI did not set `menvcfg.STCE = 1` or the
/// CPU does not implement Sstc. This is the sbi task's boot-time
/// precondition for the Time extension's `vstimecmp` path.
pub fn init() {
    // SAFETY: each write requires the H-extension. We rely on the OpenSBI
    // handoff (framework SPEC C-4) for presence; failure mode is a visible
    // illegal-instruction trap routed through the P1 dispatcher.
    unsafe {
        csr::write_hedeleg(expected::HEDELEG);
        csr::write_hideleg(expected::HIDELEG);
        csr::set_hstatus_spv();

        // Enable Sstc for VS-mode. OR-in STCE so we don't clobber any other
        // henvcfg bits OpenSBI may have set; read back and panic if WARL
        // pinned the bit at 0.
        let prev = csr::read_henvcfg();
        csr::write_henvcfg(prev | expected::HENVCFG_STCE);
        let readback = csr::read_henvcfg();
        assert!(
            readback & expected::HENVCFG_STCE != 0,
            "xvisor requires Sstc (henvcfg.STCE writable)"
        );
    }
}
