//! Compile-time-embedded guest blob and HPA backing.
//!
//! The guest binary is selected at build time by the `X_GUEST` Makefile
//! variable; `build.rs` re-exports the resolved absolute path as the
//! `XVISOR_GUEST_BIN` env var, and we `include_bytes!` it here. Default:
//! `xvisor/guests/hello.bin` (built from `hello.S` by the Makefile).
//!
//! The backing HPA region is a `static GUEST_RAM` array of 4 KiB-aligned
//! pages totalling 8 MiB. `Zone::create_default` copies `GUEST_BLOB` into
//! `GUEST_RAM` at offset 0, identity-maps the range into G-stage, and
//! lets the guest run.

use core::cell::UnsafeCell;

/// Raw bytes of the guest binary. The blob's first instruction at offset 0
/// is what the guest's `_start` resolves to once xvisor `sret`s into it.
pub const GUEST_BLOB: &[u8] = include_bytes!(env!("XVISOR_GUEST_BIN"));

/// Total guest RAM size in bytes. 8 MiB; must match `Zone::ram_size` and
/// the xvisor-guest xam platform's `mem-size` declaration.
pub const GUEST_RAM_SIZE: usize = 0x80_0000;

/// One 4 KiB physical frame, 4 KiB-aligned. Newtype around `[u8; 4096]`.
#[repr(C, align(4096))]
struct Page4K([u8; 4096]);

/// Pages required to back `GUEST_RAM_SIZE`.
const GUEST_RAM_PAGES: usize = GUEST_RAM_SIZE / 4096;

/// `Sync` wrapper around the guest RAM backing; written only at boot by the
/// loader, never concurrently.
struct GuestRamWrapper(UnsafeCell<[Page4K; GUEST_RAM_PAGES]>);

// SAFETY: write-once-at-boot; the boot hart populates `GUEST_RAM` exactly
// once in `Zone::create_default` before any guest entry, and the guest
// itself observes it through G-stage translation. No concurrent writers.
unsafe impl Sync for GuestRamWrapper {}

/// Backing storage for the guest's RAM extent. Lives in `.bss`. Aligned to
/// 4 KiB so identity-mapping is sound (each Page4K is one G-stage leaf).
static GUEST_RAM: GuestRamWrapper = GuestRamWrapper(UnsafeCell::new(
    [const { Page4K([0; 4096]) }; GUEST_RAM_PAGES],
));

/// HPA backing the guest's RAM. Returns a raw pointer to the first byte;
/// the loader copies `GUEST_BLOB` here and the G-stage identity-map points
/// `0x80200000+` at this same HPA.
pub fn guest_ram_hpa() -> usize {
    GUEST_RAM.0.get() as *const u8 as usize
}

/// Copy `GUEST_BLOB` into the start of `GUEST_RAM`. Rejects ELF blobs at
/// load time; panics on oversize.
pub fn copy_blob_into_guest_ram() {
    // Reject ELF blobs early: the loader works on raw .bin only.
    if GUEST_BLOB.len() >= 4
        && GUEST_BLOB[0] == 0x7F
        && GUEST_BLOB[1] == b'E'
        && GUEST_BLOB[2] == b'L'
        && GUEST_BLOB[3] == b'F'
    {
        panic!("xvisor: guest blob is ELF, expected raw binary; rebuild with objcopy -O binary");
    }

    if GUEST_BLOB.len() > GUEST_RAM_SIZE {
        panic!(
            "xvisor: guest blob len 0x{:x} exceeds GUEST_RAM_SIZE 0x{:x}",
            GUEST_BLOB.len(),
            GUEST_RAM_SIZE
        );
    }

    // SAFETY: `GUEST_RAM` is exclusively owned by the boot hart at this
    // point (called from `Zone::create_default`, pre-`mm::install`). The
    // pointer is 4 KiB-aligned; the write does not overflow the array.
    unsafe {
        let dst = GUEST_RAM.0.get() as *mut u8;
        core::ptr::copy_nonoverlapping(GUEST_BLOB.as_ptr(), dst, GUEST_BLOB.len());
    }
}
