//! SBI System Reset Extension (EID 0x53525354 "SRST").
//!
//! Synchronous shutdown / reboot. We forward to `sbi_rt::system_reset`
//! with `(Shutdown, NoReason)` unconditionally — xvisor's deployment
//! target is a controlled environment where the guest's only sensible
//! exit is host shutdown. The HIT GOOD/BAD TRAP aggregator sentinels
//! are printed by the **guest** (via `xam/xhal/src/platform/
//! xvisor_guest/misc.rs::terminate`) before it issues this ecall;
//! xvisor does not emit them itself.
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-sys-reset.adoc`.

use sbi_rt::{NoReason, Shutdown};

use super::SBI_SUCCESS;

/// EID for the System Reset extension.
pub const EID: usize = 0x5352_5354;

/// `sbi_system_reset` — FID 0.
const FID_SYSTEM_RESET: usize = 0;

/// Reset-type values from spec §"SRST System Reset Types". Kept as a
/// typed enum (rather than a raw constant) so future call-sites that
/// honour `reset_type` can pattern-match.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // vocabulary for future call-sites that honour reset_type
pub enum ResetType {
    /// Power down the system.
    Shutdown   = 0,
    /// Cold-reboot (full power cycle).
    ColdReboot = 1,
    /// Warm-reboot (main processor only).
    WarmReboot = 2,
}

/// Reset-reason values from spec §"SRST System Reset Reasons".
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // vocabulary for future call-sites
pub enum ResetReason {
    /// No specific reason.
    NoReason      = 0,
    /// Generic system failure.
    SystemFailure = 1,
}

/// Service one SRST call. FID 0 forwards to host SBI's `system_reset`
/// and never returns; any other FID falls through to the miss path.
pub fn dispatch(fid: usize, _args: [usize; 6]) -> Option<(usize, usize)> {
    match fid {
        FID_SYSTEM_RESET => {
            sbi_rt::system_reset(Shutdown, NoReason);
            // Should not reach; host SBI shutdown is terminal.
            Some((SBI_SUCCESS, 0))
        }
        _ => None,
    }
}
