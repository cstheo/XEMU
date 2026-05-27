//! SBI Timer Extension (EID 0x54494D45 "TIME").
//!
//! v0.2+ timer ABI: a single FID 0 (`set_timer`) programming a 64-bit
//! absolute time at which `hvip.VSTIP` should fire for the guest. We
//! implement this via Sstc (`vstimecmp`) — the hardware compares
//! `(time + htimedelta) >= vstimecmp` continuously and sets VSTIP
//! without any HS-mode involvement per timer tick.
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-time.adoc` and
//! the Sstc Extension v1.0 PDF (§"Behaviour table").

use super::SBI_SUCCESS;
use crate::hal::arch::csr;

/// EID for the Timer extension.
pub const EID: usize = 0x5449_4D45;

/// `sbi_set_timer` — FID 0.
const FID_SET_TIMER: usize = 0;

/// Service one Timer-extension call. The only FID is 0
/// (`sbi_set_timer(stime_value)`); any other FID returns `None` for the
/// outer dispatcher to route to the miss path.
pub fn dispatch(fid: usize, args: [usize; 6]) -> Option<(usize, usize)> {
    match fid {
        FID_SET_TIMER => Some(set_timer(args[0])),
        _ => None,
    }
}

/// Program the guest's next timer event by writing `vstimecmp` directly.
/// Per Sstc v1.0 §"Behaviour table" with `henvcfg.STCE = 1` (set by
/// `hext::init`), the hardware compares `(time + htimedelta) >=
/// vstimecmp` and sets `hvip.VSTIP` automatically — no manual injection.
/// Also reachable from `legacy::set_timer` (EID 0x00) so the two ABI
/// shapes share one implementation.
pub fn set_timer(stime_value: usize) -> (usize, usize) {
    // SAFETY: hext::init enabled henvcfg.STCE and panicked if it could
    // not. vstimecmp is now writable from HS-mode.
    unsafe {
        csr::write_vstimecmp(stime_value);
    }
    (SBI_SUCCESS, 0)
}
