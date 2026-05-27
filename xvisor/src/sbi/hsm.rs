//! SBI Hart State Management Extension (EID 0x48534D "HSM").
//!
//! Single-hart (framework C-17 `MAX_HARTS = 1`) deployment with hart 0
//! always STARTED — Linux probes HSM at boot and is happy as long as the
//! get_status return is consistent.
//!
//! Semantics:
//!   * `hart_get_status(0)` → STARTED (state id 0). Any other hartid →
//!     `SBI_ERR_INVALID_PARAM`.
//!   * `hart_start(0, _, _)` → `SBI_ERR_ALREADY_AVAILABLE` (hart 0 is already
//!     running). Any other hartid → `SBI_ERR_INVALID_PARAM`.
//!   * `hart_stop`, `hart_suspend` → `SBI_ERR_NOT_SUPPORTED`.
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-hsm.adoc`.

use super::{SBI_ERR_ALREADY_AVAILABLE, SBI_ERR_INVALID_PARAM, SBI_ERR_NOT_SUPPORTED, SBI_SUCCESS};

/// EID for the HSM extension.
pub const EID: usize = 0x48_534D;

/// `sbi_hart_start` — FID 0.
const FID_HART_START: usize = 0;
/// `sbi_hart_stop` — FID 1.
const FID_HART_STOP: usize = 1;
/// `sbi_hart_get_status` — FID 2.
const FID_HART_GET_STATUS: usize = 2;
/// `sbi_hart_suspend` — FID 3.
const FID_HART_SUSPEND: usize = 3;

/// HSM state id for "physically powered-up and executing normally".
pub const STATE_STARTED: usize = 0;

/// Service one HSM call.
pub fn dispatch(fid: usize, args: [usize; 6]) -> Option<(usize, usize)> {
    let hartid = args[0];
    match fid {
        FID_HART_START => {
            if hartid == 0 {
                Some((SBI_ERR_ALREADY_AVAILABLE, 0))
            } else {
                Some((SBI_ERR_INVALID_PARAM, 0))
            }
        }
        FID_HART_GET_STATUS => {
            if hartid == 0 {
                Some((SBI_SUCCESS, STATE_STARTED))
            } else {
                Some((SBI_ERR_INVALID_PARAM, 0))
            }
        }
        FID_HART_STOP | FID_HART_SUSPEND => Some((SBI_ERR_NOT_SUPPORTED, 0)),
        _ => None,
    }
}
