//! SBI IPI Extension (EID 0x735049 "sPI").
//!
//! Single-hart deployment (framework C-17 `MAX_HARTS = 1`): there is
//! no other hart to interrupt, so we accept the call and return
//! SUCCESS with no side effect. A future multi-hart task will replace
//! this stub with a real fan-out.
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-ipi.adoc`.

use super::SBI_SUCCESS;

/// EID for the IPI extension.
pub const EID: usize = 0x73_5049;

/// `sbi_send_ipi` — FID 0.
const FID_SEND_IPI: usize = 0;

/// Service one IPI call. Single-hart NG-3 collapse: ignore the
/// `hart_mask`/`hart_mask_base` args and return SUCCESS.
pub fn dispatch(fid: usize, _args: [usize; 6]) -> Option<(usize, usize)> {
    match fid {
        FID_SEND_IPI => Some((SBI_SUCCESS, 0)),
        _ => None,
    }
}
