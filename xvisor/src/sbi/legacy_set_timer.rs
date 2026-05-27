//! SBI legacy set_timer extension (EID 0x00).
//!
//! Deprecated v0.1 ABI retained so xkernels guests built before the
//! v2.0 Timer extension still service. Delegates to the modern
//! `time::set_timer` so both ABIs share the Sstc-backed `vstimecmp`
//! path (PLAN C-11).
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-legacy.adoc`.

use super::time;

/// EID for the legacy `set_timer`.
pub const EID: usize = 0x00;

/// Service the legacy set_timer ecall. No FID surface — every (FID,
/// args) lands here. On RV64 the 64-bit timer value is entirely in a0.
pub fn dispatch(_fid: usize, args: [usize; 6]) -> Option<(usize, usize)> {
    Some(time::set_timer(args[0]))
}
