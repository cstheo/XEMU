# `xvisor-mm` PLAN `01`

> Status: Draft
> Feature: `xvisor-mm`
> Iteration: `01`
> Owner: Executor
> Depends on:
> - Previous Plan: `00_PLAN.md`
> - Review: `00_REVIEW.md`

---

## Summary

Add a G-stage page-table substrate to xvisor: a static `[Page4K; N]` arena
backing a bump page allocator, a Sv39x4 PTE builder with the 16 KiB / 2048-
entry root, and a boot-time `hgatp` install that identity-maps the
hypervisor's own image. Validation is purely software: the canary walks the
table back, dumps `root_ppn` + the leaf PTE + a flag mask, and cross-checks
`hgatp.PPN` against `root_ppn` in the Makefile recipe. No HS-mode "load
through the mapping" — G-stage applies only to VS-stage outputs, so that
signal is unsound (R-001). No guest, no `sret`, no SBI. The SPEC supersedes
`hext`'s `expected::HGATP` and appends a `[**CHANGELOG**]` entry to the hext
SPEC.

Note for PRD reconciliation: PRD lists "five greppable lines" by collapsing
the four `hext` dump lines into one bullet; the PLAN states the actual count
of seven lines (banner + 4 hext + 2 mm).

## Log

[**Added**]

- NG-4: hardware G-stage traversal is exercised by `xvisor-guest`, not here.
- Cross-check: Makefile recipe extracts `hgatp` hex, masks MODE, and asserts equality with `root_ppn`.
- Second `parts()` decode fixture (V-UT-5) to defend against single-point mask typos.
- Implementation Phase 4 step: append `[**CHANGELOG**]` entry to `.ark/specs/features/xvisor/hext/SPEC.md`.

[**Changed**]

- G-4 retired; replaced by G-5 (cross-validation) — see Response Matrix R-001.
- C-18 retired; replaced by a new C-18 describing the software self-consistency check.
- V-UT-4 fixture recomputed: `parts(0x80200000) = (vpn2=2, vpn1=1, vpn0=0, off=0)`.
- C-12 / C-10 — `alloc_root` rounds the bump cursor up to a multiple of 4 before reserving; C-10 documents the worst-case 3-page slack.
- C-20 — `OnceLock` replaced by `static mut TABLE: Option<GStageTable>` plus `install` / `table()` helpers; unsafe site remains within the C-14 allow-list.
- T-3 rewritten — drops the unsound "smoke signal" framing; identity map is justified by builder-coverage and `xvisor-guest` ergonomics.
- T-5 rewritten — names the actual primitive (`static mut` + helpers) and explains why no new crate is taken.
- Phase 1.3 wording — three-level walk, leaf at level 0.

[**Removed**]

- C-18 (old): "`dump`'s `sample_load` reads one usize from `_hyp_start` through the mapping; the value must be nonzero." Superseded.
- G-4 (old): "Issue one HS-mode load through the mapping as a smoke signal." Superseded by G-5.
- Validation: `xvisor: mm sample_load=0x<hex>` line. Removed. V-IT-1 now expects seven lines, not eight.
- V-F-2 (old) `scause=0x15` claim — same root cause as R-001. Removed.

[**Unresolved**]

- None.

[**Response Matrix**]

| Source | ID | Decision | Resolution |
|--------|----|----------|------------|
| Review | R-001 | Accepted | Took the reviewer's option (b): G-4 retired, NG-4 added, `sample_load` line dropped, C-18 retired, T-3 rewritten. The mm task no longer claims a hardware G-stage smoke signal. |
| Review | R-002 | Accepted | V-UT-4 fixture recomputed to `(vpn2=2, vpn1=1, vpn0=0, off=0)`. Added V-UT-5 with a second sample (`parts(0xC000_0000) = (vpn2=3, vpn1=0, vpn0=0, off=0)`). |
| Review | R-003 | Accepted | Added cross-check step in the `mm-check` recipe: extract `hgatp` hex from the log, mask MODE bits (top nibble), compare against `root_ppn`. New C-21 records the invariant. |
| Review | R-004 | Accepted | C-12 rewritten: `alloc_root` rounds the bump cursor up to the next multiple of 4 before reserving 4 pages; returns `None` only on exhaustion. C-10 documents up to 3 pages of slack. |
| Review | R-005 | Accepted | Replaced `OnceLock` with `static mut TABLE: Option<GStageTable>` plus an `install` / `table()` helper pair. No external crate added. C-20 rewritten; T-5 expanded. |
| Review | R-006 | Accepted | Added Implementation Phase 4 step: append a `[**CHANGELOG**]` entry to `.ark/specs/features/xvisor/hext/SPEC.md` noting that C-5 / `expected::HGATP` are superseded by `xvisor-mm`. |
| Review | R-007 | Accepted | Phase 1.3 wording corrected ("three-level walk … leaf at level 0"). Added a Summary note flagging the PRD-vs-PLAN line-count discrepancy for the eventual VERIFY reader. |
| Review | TR-1 | Accepted | T-1 augmented with a sentence reaffirming that the `alloc_page` / `alloc_root` signatures stay stable across the future P4 DTB refactor. |
| Review | TR-2 | Accepted | No change required. |
| Review | TR-3 | Accepted | T-3 rewritten — see R-001 row. |
| Review | TR-4 | Accepted | Paired with R-003 cross-check + R-006 CHANGELOG. |
| Review | TR-5 | Accepted | T-5 names the chosen primitive (`static mut` + helpers) and the rejection of new crates (framework C-11). |
| Review | TR-6 | Accepted | No change required. |

---

## Spec

[**Goals**]

- G-1: Build a Sv39x4 G-stage table identity-mapping `_hyp_start.._hyp_end`.
- G-2: Program `hgatp` with `MODE=Sv39x4` and the root PPN at boot.
- G-3: Walk the table back from HS-mode and dump root PPN + a leaf PTE.
- G-4: Hand out 4 KiB and 16 KiB frames from a static page arena.
- G-5: Cross-validate `hgatp.PPN` equals `root_ppn` at the Makefile layer.

[**Non-goals**]

- NG-1: No `sret`, no guest entry, no VS-mode CSRs touched.
- NG-2: No VS-stage (Sv39) translation; `vsatp` is left at reset.
- NG-3: No huge-page (2 MiB / 1 GiB) leaves; every leaf is a 4 KiB page.
- NG-4: No hardware G-stage traversal exercised here; that lands with `xvisor-guest`.

[**Architecture**]

```
xvisor/
├── Cargo.toml                                no new features, no new deps
├── Makefile                                  `mm-check` target: build + run + tee + grep + awk cross-check
└── src/
    ├── main.rs                               rust_main calls hal::arch::mm::dump after hext::dump
    └── hal/arch/riscv/
        ├── boot.rs                           calls mm::init() after hext::init()
        ├── csr.rs                            hgatp wrappers already present from hext
        └── mm/
            ├── mod.rs                        init() / dump() / install() / table(); re-exports below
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
/// Read `hgatp` back, walk the stored table for the canary GPA, emit two lines on the UART.
pub fn dump();
/// Move the constructed table into the global slot. Panics if already installed.
/// `unsafe` because it writes to a `static mut`.
pub unsafe fn install(table: GStageTable);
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
- C-13: `dump` emits exactly two new lines after the existing banner + four hext lines.
- C-14: New unsafe blocks live only in `hal/arch/riscv/{boot.rs, mm/arena.rs, mm/mod.rs}`; extends framework C-16.
- C-15: `hext::expected::HGATP` is removed; `hext-check`'s hgatp grep is widened to any hex value.
- C-16: `make mm-check` builds with default features, runs QEMU, tees stdout, greps the seven expected lines.
- C-17: `make mm-check` exits non-zero if any expected line is missing or any value is malformed.
- C-18: `dump` walks the installed table for `gpa = _hyp_start as usize` and prints the leaf PTE + flag mask.
- C-19: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time.
- C-20: `GStageTable` lives in `static mut TABLE: Option<GStageTable>`; access via `install` / `table()` helpers.
- C-21: `mm-check` recipe asserts `(hgatp_hex & 0x0FFFFFFFFFFFFFFF) == root_ppn_hex` via awk arithmetic.
- C-22: Implementation Phase 4 appends a `[**CHANGELOG**]` entry to `.ark/specs/features/xvisor/hext/SPEC.md`.

---

## Runtime

[**Main Flow**]

1. `_start` (existing) zeroes BSS, sets `tp`, stashes DTB, installs the trap vector, calls `hext::init`.
2. `_start` calls `mm::init` (new). `mm::init`:
    - allocates the 16 KiB root via `arena::alloc_root`,
    - constructs `GStageTable`,
    - reads `_hyp_start` / `_hyp_end` linker symbols (extern `static u8`),
    - iterates 4 KiB-aligned addresses across the range, calling `map_4k(addr, addr, LeafFlags { r:true, w:true, x:true })`,
    - writes `hgatp = HGATP_MODE_SV39X4 | root_ppn`,
    - issues `hfence.gvma` to flush any stale G-stage TLB state,
    - calls `unsafe { install(table) }`.
3. `_start` calls `rust_main` (unchanged signature).
4. `rust_main` runs the existing banner write, then `hext::dump` (existing), then `mm::dump` (new).
5. `mm::dump` reads `hgatp`, decodes the `PPN` field, walks the installed table for `gpa=_hyp_start`, prints two lines:
   - `xvisor: mm root_ppn=0x<hex>`
   - `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>`
6. `terminate(HaltCode::Success)` (existing).
7. The `mm-check` Makefile target greps the seven expected lines AND awk-extracts the `hgatp` hex value, masks the top nibble (MODE field), and asserts equality with the `root_ppn` hex (C-21).

[**Failure Flow**]

1. Arena exhaustion in `init` ⇒ `panic!` ⇒ panic handler prints, `terminate(Failure)`.
2. `map_4k` debug-assert (GPA ≥ 41 bits) under debug builds ⇒ panic.
3. `install` called twice ⇒ panic ("mm table already installed").
4. Missing `-cpu rv64,h=true` ⇒ trapped in `hext::init` already (hext SPEC C-14a/b).

[**State Transitions**]

- `hgatp` MODE: `Bare (0)` → `Sv39x4 (8)` once, in `mm::init`. Never written again this iteration.
- `PageArena.next`: monotone increasing from 0; no reset.
- `TABLE`: `None` → `Some(_)` once in `install`; never cleared.

---

## Implementation

[**Phase 1 — Arena + PTE plumbing]

1. `mm/arena.rs`: declare `Page4K`, `static mut ARENA: [Page4K; ARENA_PAGES]`, `static NEXT: AtomicUsize`. Implement `alloc_page`, `alloc_root`. `alloc_root` first CAS-rounds the cursor up to a multiple of 4, then reserves 4 contiguous pages.
2. `mm/sv39x4.rs`: PTE bit constants, `HGATP_MODE_SV39X4`, `GPA_BITS`, `Pte`, `LeafFlags`, `GpaParts`, `parts(gpa)`. Compile-time asserts (V-UT-1, V-UT-2, V-UT-3).
3. `mm/gstage.rs`: `GStageTable::{new, map_4k, root_ppn, walk}`. Three-level walk (vpn2 root → vpn1 → vpn0 leaf), leaf at level 0 only.
4. `cargo build --release --target riscv64gc-unknown-none-elf` — types compile, no behaviour change.

[**Phase 2 — Boot integration]

1. `mm/mod.rs`: `init()` reads `_hyp_start` / `_hyp_end` via `extern "C"` symbols, builds the table, programs `hgatp`, issues `hfence.gvma`, calls `install`. Define `static mut TABLE: Option<GStageTable> = None`, plus `pub unsafe fn install` (panics if Some) and `pub fn table() -> Option<&'static GStageTable>`.
2. `boot.rs`: call `mm::init` via an `init_mm` trampoline (same pattern as `init_hext`) after `init_hext`.
3. Update `hext::expected` to drop `HGATP`; update `hext::dump` doc comment that `hgatp` is now nonzero post-`mm::init`.
4. `make run` boots; banner + 4 hext lines still print; no traps.

[**Phase 3 — Dump + canary + grep]

1. `mm::dump`: read `hgatp` via `csr::read_hgatp`, decode PPN (mask off MODE in the top nibble), walk the installed table for `gpa = _hyp_start as usize`, print:
   - `xvisor: mm root_ppn=0x<hex>`
   - `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>`
2. `main.rs`: invoke `mm::dump` after `hext::dump`.
3. `Makefile`: add `MM_LOG`, `MM_ROOT_RE`, `MM_PTE_RE`, and the `mm-check` target. Update `HEXT_HGATP_RE` to `^xvisor: hext hgatp=0x[0-9a-f]+$`. After the grep lines, run an awk cross-check that extracts both hex values, strips MODE (top nibble of hgatp), and asserts equality.
4. `make mm-check` passes; `make hext-check` passes under the widened grep; `make trap-test` is unaffected.

[**Phase 4 — SPEC CHANGELOG + cleanups]

1. Append to `.ark/specs/features/xvisor/hext/SPEC.md`:
   ```
   [**CHANGELOG**]

   - `2026-05-22` `xvisor-mm`: `expected::HGATP = 0` and C-5 ("hgatp is written
     as zero") are superseded. `hgatp` is now programmed by `xvisor-mm`'s
     `init` to `HGATP_MODE_SV39X4 | root_ppn`. `hext-check`'s hgatp grep is
     widened accordingly. See `specs/features/xvisor/mm/SPEC.md`.
   ```
2. `cargo fmt --all`; `cargo clippy --target riscv64gc-unknown-none-elf --bins -- -D warnings`.
3. Doc-comment every new `pub` item.
4. `cargo build --release` final.

---

## Trade-offs

- T-1: **Static `[Page4K; N]` arena vs DTB-parsed RAM region.** Static arena keeps boot self-contained (no DTB parser needed yet), trivially passes the no-heap discipline (framework C-11), and gives deterministic layout. Downside: fixed cap (~256 KiB); a larger guest address space will force a refactor in P3+ when we need to map a real Linux GPA range. Accepted: P3.5 / P4 / P5 will reach for the DTB anyway, and refactoring the allocator at that point is cheaper than building DTB-parse infrastructure now. The `alloc_page` / `alloc_root` signatures are designed to stay stable across that refactor — only the backing storage changes.
- T-2: **4 KiB-only leaves vs huge pages.** 4 KiB leaves keep the builder code small and the walk uniform — every leaf at vpn0-level. For an identity map of a small (<256 KiB) hypervisor image, the page-table memory cost is negligible (one root + a handful of intermediates). Cost: more PTE writes during `init`. Accepted: P3 may want a 2 MiB leaf for the guest image, but the time to add that is when there *is* a guest image.
- T-3: **Identity-mapping the hypervisor image vs leaving the table empty.** A populated table costs little, exercises every code path in the builder (vpn2 → vpn1 → vpn0 with at least one allocated intermediate), and gives the future `xvisor-guest` author a reference HS↔HPA range to compare against when constructing the guest's mapping. An empty root would compile but exercise zero of `map_4k`. The previous iteration claimed this gives a runtime "smoke signal" — that claim is wrong; G-stage applies only to VS-stage outputs (R-001), so a HS-mode load bypasses `hgatp` entirely. The defensible reason for the identity map is builder coverage + future-ergonomics, not a hardware-traversal signal.
- T-4: **`hext` SPEC drift (HGATP) handled here.** `hext` pinned `expected::HGATP = 0`; this task supersedes that. Carrying a dead constant whose documented value is wrong is worse than the small code churn of deleting it. The widened `hext-check` grep is fine *because* `mm-check` carries the strict assertion: C-21's awk cross-check pins `(hgatp & ~MODE) == root_ppn`. Accepted: drop the constant, widen `hext-check`, tighten `mm-check`.
- T-5: **`static mut TABLE: Option<GStageTable>` vs a synchronisation primitive.** xvisor is `no_std`, so `std::sync::OnceLock` is unavailable (R-005). The alternatives are (a) a `static mut` with two small helpers `install` / `table()` and the `unsafe` site already in the framework C-14 allow-list, or (b) a third-party crate (`spin::Once`, `once_cell::race::OnceBox`) which framework C-11 forbids. Accepted: option (a). Single writer is enforced by the `install`-once-or-panic invariant; reads are `&'static` and `Sync` because writes are confined to the boot path. When multi-hart bring-up arrives, this is the natural cut-over point to a typed primitive — but a multi-hart cut-over needs more than `OnceLock` anyway (per-VM tables), so deferring is the right call.
- T-6: **`HGATP_MODE_SV39X4 = 8 << 60` vs a typed builder.** A typed builder (struct with `mode: Mode`, `vmid: u16`, `ppn: u64`, `into_raw()`) would catch field-encoding bugs but is overkill for one call site. Accepted: numeric `usize` until a second caller exists.

---

## Validation

[**Unit Tests**]

- V-UT-1: Compile-time `const _ = assert!(PTE_V == 1 && PTE_R == 2 && PTE_W == 4 && PTE_X == 8 && PTE_U == 16 && PTE_A == 64 && PTE_D == 128);` pins the PTE bit layout.
- V-UT-2: Compile-time `const _ = assert!(HGATP_MODE_SV39X4 == 8 << 60);` pins the MODE field encoding.
- V-UT-3: Compile-time `const _ = assert!(GPA_BITS == 41);` pins the Sv39x4 GPA width.
- V-UT-4: `parts(0x80200000)` returns `vpn2=2, vpn1=1, vpn0=0, off=0`. Asserted via a `#[cfg(test)]` host-side unit. Math: `(0x80200000 >> 30) & 0x7FF = 2`, `(>> 21) & 0x1FF = 1`, `(>> 12) & 0x1FF = 0`.
- V-UT-5: `parts(0xC000_0000)` returns `vpn2=3, vpn1=0, vpn0=0, off=0`. Defends V-UT-4's single-point fixture against mask typos.

[**Integration Tests**]

- V-IT-1: `make mm-check` boots xvisor under QEMU, exits zero, and `/tmp/xvisor-mm.log` matches seven lines in order:
  - `^xvisor: hello from HS-mode \(hartid=0, dtb=0x[0-9a-f]+\)$` (banner — unchanged)
  - `^xvisor: hext hedeleg=0x0$`, `^xvisor: hext hideleg=0x444$`, `^xvisor: hext hgatp=0x[0-9a-f]+$`, `^xvisor: hext hstatus=0x[0-9a-f]+$`
  - `^xvisor: mm root_ppn=0x[0-9a-f]+$`
  - `^xvisor: mm pte\[gpa=0x80200000\]=0x[0-9a-f]+ flags=0x[0-9a-f]+$`
  AND the recipe's awk step verifies `(hgatp_hex & 0x0FFFFFFFFFFFFFFF) == root_ppn_hex` (top nibble of hgatp masks the MODE field).
- V-IT-2: `make hext-check` continues to pass after the hgatp regex widening (no value pin on hgatp).
- V-IT-3: `make trap-test` continues to pass — trap-canary path is untouched by mm.

[**Failure / Robustness**]

- V-F-1: Arena exhaustion: deliberately set `ARENA_PAGES = 2` in a local diff, build, run; observe `xvisor: panic: page arena exhausted` then `terminate(Failure)`. Revert after the manual check.
- V-F-2: Double-install: deliberately call `mm::install` twice from a debug branch; observe panic `"mm table already installed"`.

[**Edge Cases**]

- V-E-1: `gpa` at the 41-bit boundary (`(1 << 41) - 4096`) is rejected by `map_4k`'s debug-assert.
- V-E-2: `_hyp_end` rounded up to 4 KiB lands within the arena's reserve; `mm::init` does not under-map the last page.
- V-E-3: `alloc_root` called after one `alloc_page` rounds the cursor up by 3 (worst case); the returned root is 16 KiB-aligned.

[**Acceptance Mapping**]

| Goal / Constraint | Validation |
|-------------------|------------|
| G-1 | V-IT-1 (pte line + flags), V-UT-4, V-UT-5, V-E-2 |
| G-2 | V-IT-1 (root_ppn line, hgatp widened) |
| G-3 | V-IT-1 (root_ppn + pte lines) |
| G-4 | V-UT-1, V-F-1, V-E-3 |
| G-5 | V-IT-1 (awk cross-check), C-21 |
| C-1 | inspection of `boot.rs` (Phase 2.2) |
| C-2 | inspection of `arena.rs::alloc_root` (Phase 1.1) |
| C-3 | V-UT-4, V-UT-5 |
| C-4 | V-E-1 |
| C-5 | V-IT-1 (`flags` contains `0x10`) |
| C-6 | V-IT-1 (`flags` contains `0xC0`) |
| C-7 | inspection of `mm/mod.rs::init` (Phase 2.1) |
| C-8 | V-IT-1 (hgatp regex), V-IT-1 (awk cross-check) |
| C-9 | inspection of `arena.rs` (Phase 1.1) |
| C-10 | inspection of `arena.rs::ARENA_PAGES` (Phase 1.1) |
| C-11 | inspection of `arena.rs::alloc_page` (Phase 1.1) |
| C-12 | V-E-3 |
| C-13 | V-IT-1 line count (two new mm lines) |
| C-14 | grep of `unsafe` introduced under `xvisor/src/` (Phase 4.2) |
| C-15 | V-IT-2 |
| C-16 | V-IT-1 |
| C-17 | V-IT-1 (and inspection of `mm-check` recipe) |
| C-18 | V-IT-1 (pte line is the walked PTE) |
| C-19 | `cargo clippy -- -D warnings` (Phase 4.2) |
| C-20 | inspection of `mm/mod.rs` (Phase 2.1), V-F-2 |
| C-21 | V-IT-1 (awk cross-check) |
| C-22 | inspection of `.ark/specs/features/xvisor/hext/SPEC.md` post-execution (Phase 4.1) |
