//! SBI Debug Console Extension (EID 0x4442434E "DBCN").
//!
//! Modern v2.0 console ABI replacing legacy `console_putchar` (EID 0x01).
//! Linux's hvc-riscv-sbi prefers DBCN; legacy stays as fallback for
//! existing xkernels guests.
//!
//! Three FIDs:
//!   * 0 `console_write(num_bytes, base_addr_lo, base_addr_hi)`
//!   * 1 `console_read(num_bytes, base_addr_lo, base_addr_hi)`
//!   * 2 `console_write_byte(byte)`
//!
//! On RV64 the high half `base_addr_hi` (a2) must be zero; we mirror
//! OpenSBI's `lib/sbi/sbi_ecall_dbcn.c` and return `SBI_ERR_FAILED`
//! when a2 != 0. The buffer at `a1` is a guest physical address; we
//! translate it byte-by-byte via `mm::gpa_to_hpa` to honour SBI v2.0
//! §"Shared memory physical address range parameter" — unmapped GPAs
//! must return `SBI_ERR_INVALID_PARAM`, never a host-memory read.
//!
//! Spec source: `riscv-non-isa/riscv-sbi-doc` `src/ext-debug-console.adoc`.

use super::{SBI_ERR_FAILED, SBI_ERR_INVALID_PARAM, SBI_SUCCESS};
use crate::hal::arch::mm;

/// EID for the Debug Console extension.
pub const EID: usize = 0x4442_434E;

/// `sbi_debug_console_write` — FID 0.
const FID_CONSOLE_WRITE: usize = 0;
/// `sbi_debug_console_read` — FID 1.
const FID_CONSOLE_READ: usize = 1;
/// `sbi_debug_console_write_byte` — FID 2.
const FID_CONSOLE_WRITE_BYTE: usize = 2;

/// Service one DBCN call.
pub fn dispatch(fid: usize, args: [usize; 6]) -> Option<(usize, usize)> {
    match fid {
        FID_CONSOLE_WRITE => Some(console_write(args[0], args[1], args[2])),
        FID_CONSOLE_READ => Some(console_read(args[0], args[1], args[2])),
        FID_CONSOLE_WRITE_BYTE => Some(console_write_byte(args[0])),
        _ => None,
    }
}

/// `console_write` — translate `[gpa, gpa + num_bytes)` byte-by-byte via
/// the G-stage walk and forward each byte to the host SBI's legacy
/// putchar. On first walk error, return `(SBI_ERR_INVALID_PARAM,
/// bytes_written_so_far)` — caller may retry from offset.
fn console_write(num_bytes: usize, base_addr_lo: usize, base_addr_hi: usize) -> (usize, usize) {
    // RV64: high half must be zero (matches OpenSBI canonical behaviour).
    if base_addr_hi != 0 {
        return (SBI_ERR_FAILED, 0);
    }
    // Zero-byte write is a no-op; don't validate the address.
    if num_bytes == 0 {
        return (SBI_SUCCESS, 0);
    }
    let mut written: usize = 0;
    while written < num_bytes {
        let gpa = base_addr_lo + written;
        match mm::gpa_to_hpa(gpa, false) {
            Ok(hpa) => {
                // SAFETY: hpa was just verified mapped + readable by the
                // G-stage walk; we read one byte and forward it.
                let byte = unsafe { core::ptr::read(hpa as *const u8) };
                #[allow(deprecated)]
                sbi_rt::legacy::console_putchar(byte as usize);
                written += 1;
            }
            Err(_) => {
                // Both `Unmapped` and `WriteDenied` collapse to
                // INVALID_PARAM here (we did not request W). Future ext
                // callers may discriminate; DBCN does not.
                return (SBI_ERR_INVALID_PARAM, written);
            }
        }
    }
    (SBI_SUCCESS, written)
}

/// `console_read` — the QEMU UART input path is not wired in xvisor
/// (NG-2). Honour the spec's shape but always report zero bytes
/// available; Linux's hvc gracefully polls.
fn console_read(_num_bytes: usize, _base_addr_lo: usize, _base_addr_hi: usize) -> (usize, usize) {
    (SBI_SUCCESS, 0)
}

/// `console_write_byte` — single byte through host SBI putchar. Mask to
/// 8 bits per spec ("`uint8_t byte`"); ignore a1..a5.
fn console_write_byte(byte: usize) -> (usize, usize) {
    #[allow(deprecated)]
    sbi_rt::legacy::console_putchar(byte & 0xff);
    (SBI_SUCCESS, 0)
}
