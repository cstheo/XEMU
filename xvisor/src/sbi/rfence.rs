//! SBI RFENCE Extension (EID 0x52464E43 "RFNC").
//!
//! Remote-fence broadcasts. Single-hart (framework C-17 `MAX_HARTS = 1`)
//! collapses every "remote" fence to a local one — we ignore the
//! `hart_mask`/`hart_mask_base` args and issue the corresponding local
//! fence via inline assembly. Encodings for `hfence.gvma` and
//! `hfence.vvma` are emitted as `.4byte` so the bare `rv64gc` assembler
//! accepts them without the H-extension target feature (matches the
//! pattern used by `mm::install` per mm SPEC).
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-rfence.adoc`.
//! FID-to-instruction map verified against SBI v2.0 §"RFENCE Extension".

use super::SBI_SUCCESS;

/// EID for the RFENCE extension.
pub const EID: usize = 0x5246_4E43;

/// `sbi_remote_fence_i` — FID 0.
const FID_FENCE_I: usize = 0;
/// `sbi_remote_sfence_vma` — FID 1.
const FID_SFENCE_VMA: usize = 1;
/// `sbi_remote_sfence_vma_asid` — FID 2.
const FID_SFENCE_VMA_ASID: usize = 2;
/// `sbi_remote_hfence_gvma_vmid` — FID 3.
const FID_HFENCE_GVMA_VMID: usize = 3;
/// `sbi_remote_hfence_gvma` — FID 4.
const FID_HFENCE_GVMA: usize = 4;
/// `sbi_remote_hfence_vvma_asid` — FID 5.
const FID_HFENCE_VVMA_ASID: usize = 5;
/// `sbi_remote_hfence_vvma` — FID 6.
const FID_HFENCE_VVMA: usize = 6;

/// Service one RFENCE call. Single-hart NG-3: hart_mask/base ignored;
/// each FID issues the matching local fence and returns SUCCESS.
pub fn dispatch(fid: usize, _args: [usize; 6]) -> Option<(usize, usize)> {
    // SAFETY: all the fence instructions below are unprivileged in HS-mode
    // (sfence.vma, hfence.gvma, hfence.vvma, fence.i). None mutates state
    // outside TLB / icache shootdown, which is the intended effect.
    unsafe {
        match fid {
            FID_FENCE_I => {
                core::arch::asm!("fence.i", options(nomem, nostack, preserves_flags));
            }
            FID_SFENCE_VMA | FID_SFENCE_VMA_ASID => {
                core::arch::asm!("sfence.vma", options(nomem, nostack, preserves_flags));
            }
            FID_HFENCE_GVMA | FID_HFENCE_GVMA_VMID => {
                // hfence.gvma x0, x0 = 0x6200_0073.
                core::arch::asm!(".4byte 0x62000073", options(nostack, preserves_flags));
            }
            FID_HFENCE_VVMA | FID_HFENCE_VVMA_ASID => {
                // hfence.vvma x0, x0 = 0x2200_0073.
                core::arch::asm!(".4byte 0x22000073", options(nostack, preserves_flags));
            }
            _ => return None,
        }
    }
    Some((SBI_SUCCESS, 0))
}
