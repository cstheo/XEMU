//! G-stage memory management for the H-extension.
//!
//! Programs `hgatp` once during boot with a Sv39x4 table that identity-maps
//! the hypervisor image. Validation is purely software: `dump()` walks the
//! installed table back from HS-mode and prints the root PPN, the
//! MODE-stripped `hgatp_ppn`, and one canary leaf PTE. The Makefile's
//! `mm-check` target asserts the printed `hgatp_ppn` matches `root_ppn` via
//! a `paste` + `grep -E` back-reference — no awk arithmetic.
//!
//! G-stage applies only to VS-stage outputs (guest-physical addresses); a
//! HS-mode load bypasses `hgatp` entirely. There is no hardware-traversal
//! smoke signal to be had from HS-mode this iteration — the cross-check
//! validates the *programmed* CSR state, not a live walk. Real hardware
//! traversal lands with the `xvisor-guest` task.

pub mod arena;
pub mod gstage;
pub mod sv39x4;

use core::{
    cell::UnsafeCell,
    fmt::Write,
    sync::atomic::{AtomicPtr, Ordering},
};

use gstage::GStageTable;
use sv39x4::{HGATP_MODE_STRIP_MASK, HGATP_MODE_SV39X4, LeafFlags};

use super::csr;
use crate::hal::platform::uart::writer;

/// Newtype wrapping the single global slot. The `unsafe impl Sync` is sound
/// because writes are gated by the `AtomicPtr` CAS in `install` — only one
/// hart wins, and it does so before any reader observes `TABLE` as non-null.
struct SlotWrapper(UnsafeCell<Option<GStageTable>>);

// SAFETY: see SlotWrapper docs. Single-writer-by-construction; readers see
// `&'static GStageTable` only after the CAS that publishes the pointer with
// AcqRel ordering.
unsafe impl Sync for SlotWrapper {}

/// Storage for the installed table. Stays `None` until `install`.
static SLOT: SlotWrapper = SlotWrapper(UnsafeCell::new(None));

/// Published pointer to the installed table. Null before `install`.
static TABLE: AtomicPtr<GStageTable> = AtomicPtr::new(core::ptr::null_mut());

unsafe extern "C" {
    /// Linker-defined start of the hypervisor image.
    static _hyp_start: u8;
    /// Linker-defined one-past-end of the hypervisor image.
    static _hyp_end: u8;
}

/// Build the G-stage identity table for the hypervisor image, program
/// `hgatp`, and publish the table. Called once from `boot.rs` after
/// `hext::init`.
///
/// Panics on arena exhaustion or double-install.
pub fn init() {
    let mut table = GStageTable::new();

    // Identity-map [_hyp_start, ALIGN_UP(_hyp_end, 4 KiB)) with R|W|X.
    let start = (&raw const _hyp_start) as usize;
    let end_raw = (&raw const _hyp_end) as usize;
    let end = (end_raw + 0xFFF) & !0xFFF;
    let flags = LeafFlags {
        r: true,
        w: true,
        x: true,
    };
    let mut addr = start & !0xFFF;
    while addr < end {
        table.map_4k(addr, addr, flags);
        addr += 4096;
    }

    let root_ppn = table.root_ppn();

    // SAFETY: writing `hgatp` requires the H-extension; presence is
    // guaranteed by the OpenSBI handoff (see hext SPEC C-4) and already
    // exercised by `hext::init`. The constructed table's root is 16 KiB-
    // aligned per Sv39x4 (arena C-12 + sv39x4 C-2), so the low two PPN bits
    // are zero. `hfence.gvma` flushes any stale G-stage TLB state before the
    // table is published (C-23).
    unsafe {
        csr::write_hgatp(HGATP_MODE_SV39X4 | root_ppn);
        // `hfence.gvma x0, x0` (`HFENCE.GVMA` with both rs1 and rs2 = x0) flushes
        // the entire G-stage TLB. Encoded numerically so the assembler does not
        // need an H-extension target feature enabled — the project builds for
        // bare `rv64gc`, where the mnemonic is unrecognized.
        // Encoding: 0110001 00000 00000 000 00000 1110011 = 0x62000073.
        core::arch::asm!(".4byte 0x62000073", options(nostack, preserves_flags));
    }

    install(table);
}

/// Move the constructed table into the global slot. Safe — the write is
/// gated by an `AtomicPtr::compare_exchange` from null. Panics if the slot
/// is already installed.
pub fn install(table: GStageTable) {
    // SAFETY: only one caller wins the CAS below; that caller is the only
    // writer to `SLOT` (single-writer-by-construction), and the `SLOT` write
    // happens-before the CAS publish via AcqRel.
    let ptr: *mut GStageTable = unsafe {
        let slot = &mut *SLOT.0.get();
        *slot = Some(table);
        slot.as_mut().expect("just wrote Some") as *mut GStageTable
    };
    TABLE
        .compare_exchange(
            core::ptr::null_mut(),
            ptr,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .expect("xvisor: mm table already installed");
}

/// Borrow the installed table. `None` before `install`.
pub fn table() -> Option<&'static GStageTable> {
    let p = TABLE.load(Ordering::Acquire);
    if p.is_null() {
        None
    } else {
        // SAFETY: once `TABLE` is non-null, the pointee lives for `'static`
        // (it points into `SLOT`, which is itself `'static`) and is never
        // freed or mutated again (single-writer-by-construction; `SLOT`
        // is written only in `install`, and only once thanks to the CAS).
        Some(unsafe { &*p })
    }
}

/// Dump the programmed G-stage CSR state and one canary leaf PTE as three
/// UART lines for verification. Format:
///
///   * `xvisor: mm root_ppn=0x<hex>`
///   * `xvisor: mm hgatp_ppn=0x<hex>`
///   * `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>`
///
/// `mm-check` asserts the first two lines carry identical hex sequences via
/// a `paste -sd' ' | grep -E '... \1'` back-reference.
pub fn dump() {
    // SAFETY: reading `hgatp` requires the H-extension; already exercised by
    // `hext::init`.
    let hgatp = unsafe { csr::read_hgatp() };
    let hgatp_ppn = hgatp & HGATP_MODE_STRIP_MASK;

    let canary_gpa: usize = 0x8020_0000;
    let pte = table()
        .map(|t| t.walk(canary_gpa))
        .unwrap_or(sv39x4::Pte(0));

    let mut w = writer();
    let _ = writeln!(
        w,
        "xvisor: mm root_ppn=0x{:x}",
        table().map(|t| t.root_ppn()).unwrap_or(0),
    );
    let _ = writeln!(w, "xvisor: mm hgatp_ppn=0x{:x}", hgatp_ppn);
    let _ = writeln!(
        w,
        "xvisor: mm pte[gpa=0x{:x}]=0x{:x} flags=0x{:x}",
        canary_gpa,
        pte.0,
        pte.flags(),
    );
}
