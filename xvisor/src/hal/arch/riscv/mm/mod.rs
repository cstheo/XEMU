//! G-stage memory management for the H-extension.
//!
//! Two-phase lifecycle:
//!
//!   1. `mm::init` (called from `boot.rs` in `_start`'s asm) constructs the
//!      hyp-identity table in the static slot. It does *not* write `hgatp` or
//!      `hfence.gvma` and does *not* publish the AtomicPtr.
//!   2. `vm::zone::Zone::create_default` extends the table with the guest's RAM
//!      mapping via `mm::map_range_4k` (operating on `table_mut_pre_publish`),
//!      then calls `mm::install`, which writes `hgatp = HGATP_MODE_SV39X4 |
//!      root_ppn`, issues `hfence.gvma`, and publishes the AtomicPtr. After
//!      publication, the table is immutable.
//!
//! Per the guest task SPEC's CHANGELOG entry: this supersedes the prior
//! mm SPEC C-1 / C-16 / C-17 / C-21 / C-23 framing where `init` itself
//! published the table.

pub mod arena;
pub mod gstage;
pub mod sv39x4;

use core::{
    cell::UnsafeCell,
    sync::atomic::{AtomicPtr, Ordering},
};

use gstage::GStageTable;
use sv39x4::{HGATP_MODE_SV39X4, LeafFlags, PTE_R, PTE_W};

use super::csr;

/// Newtype wrapping the single global slot. The `unsafe impl Sync` is sound
/// because writes are gated by the boot-time single-writer-by-construction
/// invariant (`init` runs once on the boot hart; `map_range_4k` runs once
/// in `Zone::create_default`; `install` CASes from null exactly once).
struct SlotWrapper(UnsafeCell<Option<GStageTable>>);

// SAFETY: see SlotWrapper docs.
unsafe impl Sync for SlotWrapper {}

/// Storage for the in-construction / installed table. Stays `None` until
/// `init` populates it.
static SLOT: SlotWrapper = SlotWrapper(UnsafeCell::new(None));

/// Published pointer to the installed table. Null until `install`.
static TABLE: AtomicPtr<GStageTable> = AtomicPtr::new(core::ptr::null_mut());

unsafe extern "C" {
    /// Linker-defined start of the hypervisor image.
    static _hyp_start: u8;
    /// Linker-defined one-past-end of the hypervisor image.
    static _hyp_end: u8;
}

/// Build the G-stage identity table for the hypervisor image and store it
/// in the static slot. Does *not* program `hgatp`, does *not* issue
/// `hfence.gvma`, and does *not* publish the AtomicPtr. Publication is
/// `mm::install`'s responsibility, called from `Zone::create_default`
/// after guest mappings are added.
///
/// Panics on arena exhaustion.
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

    // SAFETY: single-writer-by-construction; only the boot hart writes
    // `SLOT`, and only here in `init` (pre-`map_range_4k`/pre-`install`).
    unsafe {
        let slot = &mut *SLOT.0.get();
        *slot = Some(table);
    }
}

/// 4 KiB-leaf identity-map of `[gpa_base, gpa_base + size)` to
/// `[hpa_base, hpa_base + size)` with `flags`. Operates on the in-memory
/// table built by `init`. Panics if called after `install` has run, or if
/// `init` has not run.
pub fn map_range_4k(gpa_base: usize, hpa_base: usize, size: usize, flags: LeafFlags) {
    let t = table_mut_pre_publish().expect(
        "xvisor: mm::map_range_4k called outside the pre-publish window (either before mm::init \
         or after mm::install)",
    );
    let size = (size + 0xFFF) & !0xFFF;
    let mut off = 0;
    while off < size {
        t.map_4k(gpa_base + off, hpa_base + off, flags);
        off += 4096;
    }
}

/// Borrow the unpublished, mutable G-stage table built by `init`. Returns
/// `None` once `install` has run (publication is one-way). Returns `None`
/// before `init` has run.
pub fn table_mut_pre_publish() -> Option<&'static mut GStageTable> {
    if !TABLE.load(Ordering::Acquire).is_null() {
        // Already published — no more mutation.
        return None;
    }
    // SAFETY: pre-publish window; the boot hart is the only writer and is
    // currently in `Zone::create_default` between `init` and `install`.
    unsafe { (*SLOT.0.get()).as_mut() }
}

/// Program `hgatp`, fence the G-stage TLB, and publish the table. After
/// this returns, [`table_mut_pre_publish`] returns `None` and [`table`]
/// returns the published reference. Panics if called twice.
pub fn install() {
    // SAFETY: single-writer-by-construction; we're in the boot path.
    let table_ref: &'static mut GStageTable = unsafe {
        (*SLOT.0.get())
            .as_mut()
            .expect("xvisor: mm::install called before mm::init")
    };

    let root_ppn = table_ref.root_ppn();

    // SAFETY: writing `hgatp` requires the H-extension; presence is
    // guaranteed by the OpenSBI handoff (hext SPEC C-4) and already
    // exercised by `hext::init`. The root is 16 KiB-aligned per
    // arena/sv39x4 invariants.
    unsafe {
        csr::write_hgatp(HGATP_MODE_SV39X4 | root_ppn);
        // `hfence.gvma x0, x0` flushes the entire G-stage TLB. Numeric
        // encoding so the bare-`rv64gc` assembler accepts it without the
        // H-extension target feature.
        // Encoding: 0110001 00000 00000 000 00000 1110011 = 0x62000073.
        core::arch::asm!(".4byte 0x62000073", options(nostack, preserves_flags));
    }

    // Publish the AtomicPtr last; from this point on, `table_mut_pre_publish`
    // returns None and `table` returns the immutable view.
    let ptr: *mut GStageTable = table_ref as *mut GStageTable;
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
        // (it points into `SLOT`, itself `'static`) and is never mutated
        // again (publication is one-way).
        Some(unsafe { &*p })
    }
}

/// Reason a G-stage walk did not yield a usable HPA. The discriminants line
/// up with SBI error codes consumers commonly map to: `Unmapped` and
/// `WriteDenied` both collapse to `SBI_ERR_INVALID_PARAM` in DBCN today;
/// future extensions may discriminate (e.g. `WriteDenied` → `SBI_ERR_DENIED`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GpaWalkError {
    /// No valid mapping for the GPA at one of the three Sv39x4 levels.
    Unmapped,
    /// Leaf is mapped but lacks Read permission.
    ReadDenied,
    /// Leaf is mapped but lacks Write permission and the caller asked for W.
    WriteDenied,
}

/// Translate a guest physical address to its host physical address by
/// walking the currently-published G-stage table. Returns `Err(Unmapped)`
/// on any invalid walk step or missing leaf, `Err(ReadDenied)` when the
/// leaf has no R, `Err(WriteDenied)` when `need_write && !leaf.W`, and
/// `Ok(hpa)` otherwise. Pure read; safe to call from any HS-mode context
/// after `mm::install`.
pub fn gpa_to_hpa(gpa: usize, need_write: bool) -> Result<usize, GpaWalkError> {
    let tbl = table().ok_or(GpaWalkError::Unmapped)?;
    let pte = tbl.walk(gpa);
    if !pte.is_valid() || !pte.is_leaf() {
        return Err(GpaWalkError::Unmapped);
    }
    let flags = pte.flags();
    if flags & PTE_R == 0 {
        return Err(GpaWalkError::ReadDenied);
    }
    if need_write && flags & PTE_W == 0 {
        return Err(GpaWalkError::WriteDenied);
    }
    Ok((pte.ppn() << 12) | (gpa & 0xFFF))
}
