
[**Goals**]

- G-1: Build a Sv39x4 G-stage table identity-mapping `_hyp_start.._hyp_end`.
- G-2: Program `hgatp` with `MODE=Sv39x4` and the root PPN at boot.
- G-3: Walk the table back from HS-mode and dump root PPN + a leaf PTE.
- G-4: Hand out 4 KiB and 16 KiB frames from a static page arena.
- G-5: Cross-validate `hgatp` MODE-stripped PPN equals `root_ppn` via grep.

[**Non-goals**]

- NG-1: No `sret`, no guest entry, no VS-mode CSRs touched.
- NG-2: No VS-stage (Sv39) translation; `vsatp` is left at reset.
- NG-3: No huge-page (2 MiB / 1 GiB) leaves; every leaf is a 4 KiB page.
- NG-4: No hardware G-stage traversal exercised here; that lands with `xvisor-guest`.

[**Architecture**]

```
xvisor/
├── Cargo.toml                                no new features, no new deps
├── Makefile                                  `mm-check` target: build + run + tee + grep + back-reference cross-check
└── src/
    ├── main.rs                               rust_main calls hal::arch::mm::dump after hext::dump
    └── hal/arch/riscv/
        ├── boot.rs                           calls mm::init() after hext::init()
        ├── csr.rs                            hgatp wrappers already present from hext
        └── mm/
            ├── mod.rs                        init / dump / install / table; AtomicPtr-backed slot
            ├── arena.rs                      PageArena: static [Page4K; ARENA_PAGES] + bump w/ root alignment
            ├── sv39x4.rs                     PTE bits, GpaParts, parts(), MODE constant, leaf walk
            └── gstage.rs                     GStageTable builder: map_4k, root_ppn, walk
```

[**Data Structure**]

```rust
/// One 4 KiB physical frame, 4 KiB-aligned. Newtype around `[u8; 4096]`.
#[repr(C, align(4096))]
pub struct Page4K(pub [u8; 4096]);

/// One Sv39x4 page-table entry. Bit layout is V|R|W|X|U|G|A|D|RSW|PPN[43:10].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Pte(pub usize);

/// PTE permission flag bundle used by `GStageTable::map_4k`.
#[derive(Copy, Clone, Debug)]
pub struct LeafFlags {
    pub r: bool, pub w: bool, pub x: bool, /* u, a, d are forced true */
}

/// A populated G-stage page table. Owns its 16 KiB root and any intermediate
/// nodes allocated from the static arena. One per VM; one per system this iteration.
pub struct GStageTable {
    /// 16 KiB root (2048 PTEs). The 11-bit topmost VPN selects within this.
    root: &'static mut [Pte; 2048],
}

/// Decoded Sv39x4 41-bit GPA: vpn[2] is 11 bits, vpn[1]/vpn[0] are 9 bits each.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GpaParts { pub vpn2: usize, pub vpn1: usize, pub vpn0: usize, pub off: usize }
```

[**API Surface**]

```rust
// xvisor/src/hal/arch/riscv/mm/arena.rs (re-exported as hal::arch::mm::arena::*)
/// Total pages reserved for the hypervisor page-table arena.
pub const ARENA_PAGES: usize = 64;
/// Acquire a fresh zero-initialised 4 KiB page from the arena. Returns `None` if exhausted.
pub fn alloc_page() -> Option<&'static mut Page4K>;
/// Acquire a 4-page (16 KiB) block aligned to 16 KiB; rounds bump cursor up to a multiple of 4 first.
pub fn alloc_root() -> Option<&'static mut [Pte; 2048]>;

// xvisor/src/hal/arch/riscv/mm/sv39x4.rs (re-exported as hal::arch::mm::sv39x4::*)
pub const PTE_V: usize = 1 << 0;
pub const PTE_R: usize = 1 << 1;
pub const PTE_W: usize = 1 << 2;
pub const PTE_X: usize = 1 << 3;
pub const PTE_U: usize = 1 << 4;
pub const PTE_A: usize = 1 << 6;
pub const PTE_D: usize = 1 << 7;
/// Sv39x4 `hgatp.MODE` value: 8 (= bits 60..63 of `hgatp`).
pub const HGATP_MODE_SV39X4: usize = 8 << 60;
/// Maximum GPA: 41-bit address space (2 TiB).
pub const GPA_BITS: usize = 41;
/// Mask that strips MODE from a 64-bit `hgatp` value (bits 0..60). NOT a PPN-only mask: it leaves VMID intact.
pub const HGATP_MODE_STRIP_MASK: usize = 0x0FFF_FFFF_FFFF_FFFF;
/// Mask of the MODE field itself (bits 60..63). Disjoint complement of `HGATP_MODE_STRIP_MASK`.
pub const HGATP_MODE_FIELD_MASK: usize = 0xF << 60;
/// Decode a GPA into its (vpn2, vpn1, vpn0, offset) parts. vpn2 is 11 bits wide.
pub fn parts(gpa: usize) -> GpaParts;

// xvisor/src/hal/arch/riscv/mm/gstage.rs (re-exported as hal::arch::mm::gstage::*)
impl GStageTable {
    /// Allocate the 16 KiB root from the arena. Panics on exhaustion.
    pub fn new() -> Self;
    /// Install a 4 KiB leaf mapping `gpa -> hpa` with `flags` (U/A/D forced true).
    pub fn map_4k(&mut self, gpa: usize, hpa: usize, flags: LeafFlags);
    /// `hgatp.PPN` value for this table (root HPA >> 12, low 2 bits zero by 16 KiB align).
    pub fn root_ppn(&self) -> usize;
    /// Read-only walk: return the leaf PTE for `gpa`, or `Pte(0)` if any level is unmapped.
    pub fn walk(&self, gpa: usize) -> Pte;
}

// xvisor/src/hal/arch/riscv/mm/mod.rs (re-exported as hal::arch::mm::*)
/// Build the G-stage identity table for the hypervisor image and program `hgatp`.
/// Called once during boot, after `hext::init`. Calls `install`.
pub fn init();
/// Read `hgatp` back, walk the stored table for the canary GPA, emit three lines on the UART.
pub fn dump();
/// Move the constructed table into the global slot. Panics if already installed.
/// Safe — write goes through `AtomicPtr::compare_exchange`.
pub fn install(table: GStageTable);
/// Borrow the installed table. `None` before `install`.
pub fn table() -> Option<&'static GStageTable>;
```

[**Constraints**]

- C-1: `hal::arch::mm::init` runs once during boot, invoked from `boot.rs` after `hext::init`.
- C-2: The Sv39x4 root is a single contiguous 16 KiB / 2048-PTE region 16 KiB-aligned (low 2 PPN bits zero).
- C-3: The topmost VPN field of a Sv39x4 GPA is 11 bits wide; the lower two levels are 9 bits each.
- C-4: Sv39x4 GPAs are 41 bits; `map_4k` rejects (debug_assert) addresses with bits >= 41 set.
- C-5: Every G-stage leaf carries `U=1`; G-stage accesses are treated as U-mode by the spec.
- C-6: Every G-stage leaf has `A=1` and `D=1` set; xvisor does not rely on hardware A/D update.
- C-7: Identity mapping covers `_hyp_start..=ALIGN_UP(_hyp_end, 4 KiB)` with `R|W|X` leaf flags.
- C-8: `hgatp` is programmed as `HGATP_MODE_SV39X4 | root_ppn`; `VMID` field stays zero.
- C-9: `PageArena` lives in `.bss` as `static mut`; backing storage is `[Page4K; ARENA_PAGES]`.
- C-10: `ARENA_PAGES = 64`; covers root (4) + identity mapping intermediates + up to 3 slack pages.
- C-11: `alloc_page` zero-fills the returned page before handing it out; bump cursor is monotonic.
- C-12: `alloc_root` rounds the bump cursor up to the next multiple of 4, then reserves 4 pages.
- C-13: `dump` emits exactly three new lines after the existing banner + four hext lines.
- C-14: New unsafe blocks live only under `hal/arch/riscv/{boot.rs, mm/}` (subtree); extends framework C-16.
- C-15: `hext::expected::HGATP` is removed; `hext-check`'s hgatp grep is widened to any hex value.
- C-16: `make mm-check` builds with default features, runs QEMU, tees stdout, greps the eight expected lines.
- C-17: `make mm-check` exits non-zero if any expected line is missing or any value is malformed.
- C-18: `dump` walks the installed table for `gpa = _hyp_start as usize` and prints the leaf PTE + flag mask.
- C-19: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time.
- C-20: Global slot is `UnsafeCell<Option<GStageTable>>` paired with `AtomicPtr<GStageTable>`; install CASes from null.
- C-21: `dump` prints `hgatp_ppn` MODE-stripped; `mm-check` asserts byte-identity via `paste`+`grep -E` back-reference.
- C-22: The hext SPEC carries a `[**CHANGELOG**]` entry naming `xvisor-mm` as supersede authority for C-5.
- C-23: `mm::init` issues `hfence.gvma` after writing `hgatp` and before `install` returns.

---
