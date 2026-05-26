//! Sv39x4 G-stage page-table format.
//!
//! Sv39x4 is the H-extension's variant of Sv39 used for guest-physical to
//! host-physical translation when `hgatp.MODE = 8` (Sv39x4). It differs from
//! Sv39 in two places:
//!
//!   * The guest-physical address is **41 bits wide** (2 extra bits over Sv39).
//!   * The root page table is a single contiguous **16 KiB / 2048-entry**
//!     region 16 KiB-aligned. The lower two levels are standard 4 KiB / 512-
//!     entry tables.
//!
//! GPA layout: `vpn2[40:30] (11 bits) | vpn1[29:21] | vpn0[20:12] | off[11:0]`.
//!
//! Leaf PTEs for G-stage carry `U=1` because the spec treats every G-stage
//! access as a U-mode access; `A`/`D` are pre-set because xvisor does not rely
//! on hardware A/D update (Svadue may be absent).

/// Page-table entry valid bit.
pub const PTE_V: usize = 1 << 0;
/// Read permission.
pub const PTE_R: usize = 1 << 1;
/// Write permission.
pub const PTE_W: usize = 1 << 2;
/// Execute permission.
pub const PTE_X: usize = 1 << 3;
/// U-mode access — required on every G-stage leaf.
pub const PTE_U: usize = 1 << 4;
/// Accessed (pre-set by xvisor).
pub const PTE_A: usize = 1 << 6;
/// Dirty (pre-set by xvisor).
pub const PTE_D: usize = 1 << 7;

/// `hgatp.MODE` value selecting Sv39x4 (bits 60..63 of `hgatp`).
pub const HGATP_MODE_SV39X4: usize = 8 << 60;

/// Mask that strips MODE from a 64-bit `hgatp` value (bits 0..60). NOT a
/// PPN-only mask: it leaves VMID intact. The cross-check in `mm-check`
/// relies on `VMID = 0` (xvisor-mm SPEC C-8); a future VMID-bearing task
/// must either reset VMID before the check or introduce a separate PPN mask.
pub const HGATP_MODE_STRIP_MASK: usize = 0x0FFF_FFFF_FFFF_FFFF;

/// Mask of the MODE field itself (bits 60..63). Disjoint complement of
/// `HGATP_MODE_STRIP_MASK`.
pub const HGATP_MODE_FIELD_MASK: usize = 0xF << 60;

/// Maximum GPA: 41-bit address space (2 TiB).
pub const GPA_BITS: usize = 41;

// SPEC C-3 + C-4 + C-21 compile-time pins.

// V-UT-1: PTE bit layout.
const _: () = assert!(
    PTE_V == 1
        && PTE_R == 2
        && PTE_W == 4
        && PTE_X == 8
        && PTE_U == 16
        && PTE_A == 64
        && PTE_D == 128
);

// V-UT-2: MODE field encoding for Sv39x4.
const _: () = assert!(HGATP_MODE_SV39X4 == 8 << 60);

// V-UT-3: Sv39x4 GPA width.
const _: () = assert!(GPA_BITS == 41);

// V-UT-6: STRIP and FIELD masks cover all 64 bits without overlap.
const _: () = assert!(HGATP_MODE_STRIP_MASK | HGATP_MODE_FIELD_MASK == usize::MAX);
const _: () = assert!(HGATP_MODE_STRIP_MASK & HGATP_MODE_FIELD_MASK == 0);

/// One Sv39x4 page-table entry. Bit layout (low-to-high):
/// `V|R|W|X|U|G|A|D|RSW(2)|PPN[43:10]`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Pte(pub usize);

impl Pte {
    /// Construct a non-leaf PTE pointing at a child table.
    #[inline]
    pub const fn nonleaf(child_ppn: usize) -> Self {
        Pte((child_ppn << 10) | PTE_V)
    }

    /// Construct a leaf PTE mapping the given HPA with the given flag bundle.
    /// `U`, `A`, `D` are forced true; `V` is set.
    #[inline]
    pub const fn leaf(hpa: usize, flags: LeafFlags) -> Self {
        let ppn = hpa >> 12;
        let mut bits = PTE_V | PTE_U | PTE_A | PTE_D | (ppn << 10);
        if flags.r {
            bits |= PTE_R;
        }
        if flags.w {
            bits |= PTE_W;
        }
        if flags.x {
            bits |= PTE_X;
        }
        Pte(bits)
    }

    /// `true` if the entry has its valid bit set.
    #[inline]
    pub const fn is_valid(self) -> bool {
        self.0 & PTE_V != 0
    }

    /// `true` if any of R/W/X are set — i.e. this entry is a leaf, not an
    /// internal node.
    #[inline]
    pub const fn is_leaf(self) -> bool {
        self.0 & (PTE_R | PTE_W | PTE_X) != 0
    }

    /// The PPN field of the PTE (bits 53..10).
    #[inline]
    pub const fn ppn(self) -> usize {
        (self.0 >> 10) & ((1 << 44) - 1)
    }

    /// The flag mask covering `V|R|W|X|U|A|D` (low byte minus G/RSW).
    #[inline]
    #[allow(dead_code)] // used by mm::dump (deleted) and future debug paths
    pub const fn flags(self) -> usize {
        self.0 & 0xFF
    }
}

/// PTE permission flag bundle used by `GStageTable::map_4k`.
#[derive(Copy, Clone, Debug)]
pub struct LeafFlags {
    /// Reader.
    pub r: bool,
    /// Writer.
    pub w: bool,
    /// Executor.
    pub x: bool,
}

/// Decoded Sv39x4 41-bit GPA: `vpn[2]` is 11 bits, `vpn[1]/vpn[0]` are 9
/// bits each, offset is 12 bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GpaParts {
    /// Top-level index (11 bits; selects within the 2048-entry root).
    pub vpn2: usize,
    /// Mid-level index (9 bits).
    pub vpn1: usize,
    /// Leaf-level index (9 bits).
    pub vpn0: usize,
    /// In-page offset (12 bits).
    pub off: usize,
}

/// Decode a GPA into its `(vpn2, vpn1, vpn0, offset)` parts.
#[inline]
pub const fn parts(gpa: usize) -> GpaParts {
    GpaParts {
        vpn2: (gpa >> 30) & 0x7FF,
        vpn1: (gpa >> 21) & 0x1FF,
        vpn0: (gpa >> 12) & 0x1FF,
        off: gpa & 0xFFF,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_0x80200000() {
        // V-UT-4 fixture. Math: vpn2 = (0x80200000 >> 30) & 0x7FF = 2,
        // vpn1 = (>> 21) & 0x1FF = 1, vpn0 = (>> 12) & 0x1FF = 0.
        let p = parts(0x8020_0000);
        assert_eq!(p.vpn2, 2);
        assert_eq!(p.vpn1, 1);
        assert_eq!(p.vpn0, 0);
        assert_eq!(p.off, 0);
    }

    #[test]
    fn parts_0xc000_0000() {
        // V-UT-5 fixture. Defends V-UT-4 against single-point mask typos.
        let p = parts(0xC000_0000);
        assert_eq!(p.vpn2, 3);
        assert_eq!(p.vpn1, 0);
        assert_eq!(p.vpn0, 0);
        assert_eq!(p.off, 0);
    }
}
