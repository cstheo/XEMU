//! SBI Base Extension (EID 0x10).
//!
//! The base extension is the only SBI surface every SBI implementation
//! must service. It returns spec/impl metadata and a probe predicate
//! that lets supervisor-mode software discover the rest of the surface.
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-base.adoc`,
//! SBI v2.0 §"Base Extension".

use super::{
    SBI_SUCCESS, dbcn, hsm, ipi, legacy_console_putchar, legacy_set_timer, rfence, srst, time,
};

/// EID for the Base extension. Required by every SBI implementation.
pub const EID: usize = 0x10;

/// `sbi_get_spec_version` — FID 0.
const FID_GET_SPEC_VERSION: usize = 0;
/// `sbi_get_impl_id` — FID 1.
const FID_GET_IMPL_ID: usize = 1;
/// `sbi_get_impl_version` — FID 2.
const FID_GET_IMPL_VERSION: usize = 2;
/// `sbi_probe_extension` — FID 3.
const FID_PROBE_EXTENSION: usize = 3;
/// `sbi_get_mvendorid` — FID 4.
const FID_GET_MVENDORID: usize = 4;
/// `sbi_get_marchid` — FID 5.
const FID_GET_MARCHID: usize = 5;
/// `sbi_get_mimpid` — FID 6.
const FID_GET_MIMPID: usize = 6;

/// `sbi_get_spec_version` returns the encoded major/minor of the SBI
/// specification version we implement. Layout: bits 31..24 = major,
/// bits 23..0 = minor. Bit 31 must be 0.
///
/// `0x0200_0000` == major 2, minor 0.
pub const SBI_SPEC_VERSION_V2_0: usize = 0x0200_0000;

/// SBI Implementation ID for Xvisor, per spec table "SBI Implementation
/// IDs" in `src/ext-base.adoc`.
pub const SBI_IMPL_ID_XVISOR: usize = 2;

/// Service one Base-extension call.
pub fn dispatch(fid: usize, args: [usize; 6]) -> Option<(usize, usize)> {
    match fid {
        FID_GET_SPEC_VERSION => Some((SBI_SUCCESS, SBI_SPEC_VERSION_V2_0)),
        FID_GET_IMPL_ID => Some((SBI_SUCCESS, SBI_IMPL_ID_XVISOR)),
        FID_GET_IMPL_VERSION => Some((SBI_SUCCESS, 0)),
        FID_PROBE_EXTENSION => {
            let probed = args[0];
            let supported = matches!(
                probed,
                EID | time::EID
                    | ipi::EID
                    | rfence::EID
                    | hsm::EID
                    | srst::EID
                    | dbcn::EID
                    | legacy_set_timer::EID
                    | legacy_console_putchar::EID,
            );
            Some((SBI_SUCCESS, if supported { 1 } else { 0 }))
        }
        FID_GET_MVENDORID | FID_GET_MARCHID | FID_GET_MIMPID => Some((SBI_SUCCESS, 0)),
        _ => None, // route to miss path
    }
}
