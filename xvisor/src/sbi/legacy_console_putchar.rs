//! SBI legacy console_putchar extension (EID 0x01).
//!
//! Deprecated v0.1 ABI retained so xkernels guests built before DBCN
//! still service. Forwards a single byte to the host SBI's
//! `console_putchar`.
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-legacy.adoc`.

use super::SBI_SUCCESS;

/// EID for the legacy `console_putchar`.
pub const EID: usize = 0x01;

/// Service the legacy console_putchar ecall. No FID surface; the byte
/// is in a0.
pub fn dispatch(_fid: usize, args: [usize; 6]) -> Option<(usize, usize)> {
    #[allow(deprecated)]
    sbi_rt::legacy::console_putchar(args[0] & 0xff);
    Some((SBI_SUCCESS, 0))
}
