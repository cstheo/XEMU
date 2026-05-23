//! G-stage page-table builder.
//!
//! Holds one `[Pte; 2048]` root (16 KiB, 16 KiB-aligned, sourced from the
//! static arena) and grows intermediate `[Pte; 512]` tables on demand as
//! `map_4k` populates leaves. Three-level walk (vpn2 root → vpn1 → vpn0
//! leaf); every leaf is 4 KiB this iteration. No huge pages.

use super::{
    arena,
    sv39x4::{self, LeafFlags, Pte, parts},
};

/// A populated G-stage page table. Owns its 16 KiB root and any intermediate
/// nodes allocated from the static arena. One per VM; one per system this
/// iteration.
pub struct GStageTable {
    /// 16 KiB root (2048 PTEs). The 11-bit topmost VPN selects within this.
    root: &'static mut [Pte; 2048],
}

impl GStageTable {
    /// Allocate the 16 KiB root from the arena. Panics on exhaustion.
    pub fn new() -> Self {
        let root = arena::alloc_root().expect("xvisor: mm arena exhausted at root alloc");
        GStageTable { root }
    }

    /// Install a 4 KiB leaf mapping `gpa -> hpa` with `flags` (`U`, `A`, `D`
    /// are forced true). Allocates intermediate tables from the arena on
    /// demand.
    pub fn map_4k(&mut self, gpa: usize, hpa: usize, flags: LeafFlags) {
        debug_assert!(
            gpa < (1usize << sv39x4::GPA_BITS),
            "gpa exceeds Sv39x4 41-bit width"
        );
        debug_assert!(gpa & 0xFFF == 0, "gpa is not 4 KiB-aligned");
        debug_assert!(hpa & 0xFFF == 0, "hpa is not 4 KiB-aligned");

        let p = parts(gpa);

        // Level 2 (root): index by vpn2; allocate vpn1 table if absent.
        let l1_ppn = ensure_child(&mut self.root[p.vpn2]);
        // Level 1: index by vpn1 inside the 512-entry vpn1 table.
        let l1_table = ppn_to_table_mut(l1_ppn);
        let l0_ppn = ensure_child(&mut l1_table[p.vpn1]);
        // Level 0 (leaf): write the leaf PTE.
        let l0_table = ppn_to_table_mut(l0_ppn);
        l0_table[p.vpn0] = Pte::leaf(hpa, flags);
    }

    /// `hgatp.PPN` value for this table (root HPA >> 12, low 2 PPN bits zero
    /// by 16 KiB alignment).
    pub fn root_ppn(&self) -> usize {
        (self.root.as_ptr() as usize) >> 12
    }

    /// Read-only walk: return the leaf PTE for `gpa`, or `Pte(0)` if any
    /// level is unmapped.
    pub fn walk(&self, gpa: usize) -> Pte {
        let p = parts(gpa);
        let l2 = self.root[p.vpn2];
        if !l2.is_valid() {
            return Pte(0);
        }
        let l1_table = ppn_to_table(l2.ppn());
        let l1 = l1_table[p.vpn1];
        if !l1.is_valid() {
            return Pte(0);
        }
        let l0_table = ppn_to_table(l1.ppn());
        l0_table[p.vpn0]
    }
}

/// Ensure the PTE at `slot` points at a child table; allocate one from the
/// arena if `slot` is empty. Returns the PPN of the child table.
fn ensure_child(slot: &mut Pte) -> usize {
    if slot.is_valid() {
        debug_assert!(!slot.is_leaf(), "mid-level slot already holds a leaf");
        return slot.ppn();
    }
    let page = arena::alloc_page().expect("xvisor: mm arena exhausted at intermediate alloc");
    let ppn = (page as *mut _ as usize) >> 12;
    *slot = Pte::nonleaf(ppn);
    ppn
}

/// Convert an arena-allocated PPN into a 512-entry `[Pte]` slice. Read-only.
fn ppn_to_table(ppn: usize) -> &'static [Pte; 512] {
    let addr = ppn << 12;
    // SAFETY: every PPN handed out by the arena points at a freshly zeroed
    // 4 KiB page that lives for `'static`. The cast to `[Pte; 512]` is valid
    // because 4 KiB / 8 B = 512 entries on RV64 and `Pte` is
    // `#[repr(transparent)]` over `usize`.
    unsafe { &*(addr as *const [Pte; 512]) }
}

/// Convert an arena-allocated PPN into a mutable 512-entry `[Pte]` slice.
fn ppn_to_table_mut(ppn: usize) -> &'static mut [Pte; 512] {
    let addr = ppn << 12;
    // SAFETY: arena pages are uniquely owned by the `GStageTable` they were
    // handed to; no two callers race on the same page because the arena's
    // bump cursor only hands each index out once. The cast to `[Pte; 512]`
    // is valid for the same reason as in `ppn_to_table`.
    unsafe { &mut *(addr as *mut [Pte; 512]) }
}
