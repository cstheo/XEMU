# `xvisor-mm` PLAN `00`

> Status: Draft
> Feature: `xvisor-mm`
> Iteration: `00`
> Owner: Executor
> Depends on:
> - Previous Plan: `none`
> - Review: `none`

---

## Summary

Add a G-stage page-table substrate to xvisor: a static `[Page4K; N]` arena
backing a bump page allocator, a Sv39x4 PTE builder with the 16 KiB / 2048-
entry root, and a boot-time hgatp install that identity-maps the hypervisor's
own image so the canary can walk back a leaf PTE and observe a live G-stage
load. No guest, no sret, no SBI; the SPEC supersedes `hext`'s
`expected::HGATP = 0` and the `hext-check` grep updates accordingly.

## Log `None in 00_PLAN`

---

## Spec

[**Goals**]

- G-1: Build a Sv39x4 G-stage table identity-mapping `_hyp_start.._hyp_end`.
- G-2: Program `hgatp` with `MODE=Sv39x4` and the root PPN at boot.
- G-3: Walk the table back from HS-mode and dump root PPN + a leaf PTE.
- G-4: Issue one HS-mode load through the mapping as a smoke signal.
- G-5: Hand out 4 KiB and 16 KiB frames from a static page arena.

[**Non-goals**]

- NG-1: No `sret`, no guest entry, no VS-mode CSRs touched.
- NG-2: No VS-stage (Sv39) translation; `vsatp` is left at reset.
- NG-3: No huge-page (2 MiB / 1 GiB) leaves; every leaf is a 4 KiB page.

[**Architecture**]

```
xvisor/
├── Cargo.toml                                no new features
├── Makefile                                  `mm-check` target: build + run + tee + grep
└── src/
    ├── main.rs                               rust_main calls hal::arch::mm::dump after hext::dump
    └── hal/arch/riscv/
        ├── boot.rs                           calls mm::init() after hext::init()
        ├── csr.rs                            hgatp wrappers already present from hext
        └── mm/
            ├── mod.rs                        public init() + dump(); re-exports below
            ├── arena.rs                      PageArena: static [Page4K; ARENA_PAGES] + bump
            ├── sv39x4.rs                     PTE bits, GpaParts, 16 KiB root, leaf walk
            └── gstage.rs                     GStageTable builder: map_4k, root_ppn, walk
```

[**Data Structure**]

```rust
/// One 4 KiB physical frame, 4 KiB-aligned. Newtype around `[u8; 4096]`.
#[repr(C, align(4096))]
pub struct Page4K(pub [u8; 4096]);

/// Static-arena page allocator. Hands out 4 KiB pages (and a single 16 KiB
/// root) from a fixed-size .bss reservation. No free.
pub struct PageArena {
    /// `core::sync::atomic::AtomicUsize` bump cursor (index into `pages`).
    next: AtomicUsize,
}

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
/// nodes allocated from `PageArena`. `'static`; one per VM (one per system
/// for this iteration).
pub struct GStageTable {
    /// 16 KiB root (2048 PTEs). The 11-bit topmost VPN selects within this.
    root: &'static mut [Pte; 2048],
}

/// Decoded Sv39x4 41-bit GPA: vpn[2] is 11 bits, vpn[1]/vpn[0] are 9 bits each.
#[derive(Copy, Clone, Debug)]
pub struct GpaParts { pub vpn2: usize, pub vpn1: usize, pub vpn0: usize, pub off: usize }
```

[**API Surface**]

```rust
// xvisor/src/hal/arch/riscv/mm/arena.rs (re-exported as hal::arch::mm::arena::*)
/// Total pages reserved for the hypervisor page-table arena.
pub const ARENA_PAGES: usize = 64;
/// Acquire a fresh zero-initialised 4 KiB page from the arena. Returns `None` if exhausted.
pub fn alloc_page() -> Option<&'static mut Page4K>;
/// Acquire a contiguous 4-page (16 KiB) block aligned to 16 KiB; used by the Sv39x4 root.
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
    /// Install a 4 KiB leaf mapping `gpa -> hpa` with `flags` (U/A/D forced).
    pub fn map_4k(&mut self, gpa: usize, hpa: usize, flags: LeafFlags);
    /// `hgatp.PPN` value for this table (root HPA >> 12, low 2 bits zero by 16 KiB align).
    pub fn root_ppn(&self) -> usize;
    /// Read-only walk: return the leaf PTE for `gpa`, or `Pte(0)` if any level is unmapped.
    pub fn walk(&self, gpa: usize) -> Pte;
}

// xvisor/src/hal/arch/riscv/mm/mod.rs (re-exported as hal::arch::mm::*)
/// Build the G-stage identity table for the hypervisor image and program `hgatp`.
/// Called once during boot, after `hext::init`.
pub fn init();
/// Read `hgatp` back, walk the stored table for the canary GPA, perform a load
/// through the mapping, and emit four lines on the UART (root_ppn, pte, sample_load).
pub fn dump();
```

[**Constraints**]

- C-1: `hal::arch::mm::init` runs once during boot, invoked from `boot.rs` after `hext::init`.
- C-2: The Sv39x4 root is a single contiguous 16 KiB / 2048-PTE region 16 KiB-aligned (low 2 PPN bits zero).
- C-3: The topmost VPN field of a Sv39x4 GPA is 11 bits wide; the lower two levels are 9 bits each.
- C-4: Sv39x4 GPAs are 41 bits; `map_4k` rejects (debug_assert) addresses with bits >= 41 set.
- C-5: Every G-stage leaf carries `U=1`; G-stage accesses are treated as U-mode by the spec.
- C-6: Every G-stage leaf has `A=1` and `D=1` set; xvisor does not rely on hardware A/D update.
- C-7: Identity mapping covers `_hyp_start..=ALIGN_UP(_hyp_end, 4 KiB)` with `R|W|X` leaf flags.
- C-8: `hgatp` is programmed as `(HGATP_MODE_SV39X4) | (root_ppn)`; `VMID` field stays zero.
- C-9: `PageArena` lives in `.bss` as `static mut`; backing storage is `[Page4K; ARENA_PAGES]`.
- C-10: `ARENA_PAGES = 64`; sized for the root (4 pages) + identity mapping intermediates + slack.
- C-11: `alloc_page` zero-fills the returned page before handing it out; bump cursor is monotonic.
- C-12: `alloc_root` returns a 4-page contiguous slice aligned to 16 KiB or `None` if unaligned.
- C-13: `dump` emits exactly three new lines after the existing banner + four hext lines.
- C-14: New unsafe blocks live only in `hal/arch/riscv/{boot.rs, mm/arena.rs, mm/mod.rs}`; extends framework C-16.
- C-15: `hext::expected::HGATP` is removed; `hext-check`'s hgatp grep is widened to `^xvisor: hext hgatp=0x[0-9a-f]+$`.
- C-16: `make mm-check` builds with default features, runs QEMU, tees stdout, greps the eight expected lines.
- C-17: `make mm-check` exits non-zero if any expected line is missing or value is malformed.
- C-18: `dump`'s `sample_load` reads one usize from `_hyp_start` through the mapping; the value must be nonzero.
- C-19: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time.
- C-20: `GStageTable` is constructed once, stored in a `OnceLock<...>` static, and never freed.

---

## Runtime

[**Main Flow**]

1. `_start` (existing) zeroes BSS, sets `tp`, stashes DTB, installs the trap vector, calls `hext::init`.
2. `_start` calls `mm::init` (new). `mm::init`:
    - allocates the 16 KiB root via `PageArena::alloc_root`,
    - constructs `GStageTable`,
    - reads `_hyp_start` / `_hyp_end` linker symbols,
    - calls `map_4k(addr, addr, LeafFlags { r:true, w:true, x:true })` for every 4 KiB inside the range,
    - writes `hgatp = (MODE=8 << 60) | root_ppn`,
    - issues `hfence.gvma` to flush any stale G-stage TLB state,
    - stores `GStageTable` in a `OnceLock`.
3. `_start` calls `rust_main` (unchanged signature).
4. `rust_main` runs the existing banner write, then `hext::dump` (existing), then `mm::dump` (new).
5. `mm::dump` reads `hgatp`, walks the stored table for `gpa=_hyp_start`, reads through the mapping, prints three lines.
6. `terminate(HaltCode::Success)` (existing).

[**Failure Flow**]

1. Arena exhaustion in `init` ⇒ `panic!` ⇒ panic handler prints, `terminate(Failure)`.
2. `map_4k` debug-assert (GPA ≥ 41 bits or misaligned) under debug builds ⇒ panic.
3. Mis-programmed PTE causing guest-page-fault on `sample_load` ⇒ trap vector ⇒ `terminate(Failure)`.
4. Missing `-cpu rv64,h=true` (host has no H-ext) ⇒ trapped in `hext::init` already (hext SPEC C-14a/b).

[**State Transitions**]

- `hgatp` MODE: `Bare (0)` → `Sv39x4 (8)` once, in `mm::init`. Never written again this iteration.
- `PageArena.next`: monotone increasing from 0; no reset.

---

## Implementation

[**Phase 1 — Arena + PTE plumbing]

1. `mm/arena.rs`: declare `Page4K`, `static mut ARENA: [Page4K; ARENA_PAGES]`, `static NEXT: AtomicUsize`. Implement `alloc_page`, `alloc_root`.
2. `mm/sv39x4.rs`: PTE bit constants, `Pte`, `LeafFlags`, `GpaParts`, `parts(gpa)`.
3. `mm/gstage.rs`: `GStageTable::{new, map_4k, root_ppn, walk}`. Two-level walk (vpn2 → vpn1 → vpn0) with leaf at level 0 only this iteration.
4. `cargo build --release --target riscv64gc-unknown-none-elf` — types compile, no behavior change yet.

[**Phase 2 — Boot integration]

1. `mm/mod.rs`: `init()` reads `_hyp_start`/`_hyp_end` via `extern "C"` symbols, builds the table, programs `hgatp`, issues `hfence.gvma`, stores into a `OnceLock`.
2. `boot.rs`: call `mm::init` (via `init_mm` trampoline, same pattern as `init_hext`) after `init_hext`.
3. Update `hext::expected` to drop `HGATP`; update `hext::dump`'s comment that `hgatp` is now nonzero post-`mm::init`.
4. `make run` boots, banner + 4 hext lines still print; manually verify no traps.

[**Phase 3 — Dump + canary + grep]

1. `mm::dump`: read `hgatp` via `csr::read_hgatp`, decode PPN, walk the stored table for `gpa = _hyp_start as usize`, read one `usize` via `core::ptr::read_volatile`, print three lines:
   - `xvisor: mm root_ppn=0x<hex>`
   - `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>`
   - `xvisor: mm sample_load=0x<hex>`
2. `main.rs`: invoke `mm::dump` after `hext::dump`.
3. `Makefile`: add `MM_LOG`, `MM_ROOT_RE`, `MM_PTE_RE`, `MM_LOAD_RE`, and `HEXT_HGATP_RE_NEW`. Add `mm-check` target. Update `HEXT_HGATP_RE` to the widened form (no longer pinned to `0x0`).
4. `make mm-check` passes; `make hext-check` continues to pass under the widened grep; `make trap-test` is unaffected.

[**Phase 4 — Cleanups]

1. `cargo fmt --all`; `cargo clippy --target riscv64gc-unknown-none-elf --bins -- -D warnings`.
2. Doc-comment every new `pub` item.
3. `cargo build --release` final.

---

## Trade-offs

- T-1: **Static `[Page4K; N]` arena vs DTB-parsed RAM region.** Static arena keeps boot self-contained (no DTB parser needed yet), trivially passes the no-heap discipline (framework C-11), and gives deterministic layout. Downside: fixed cap (~256 KiB); a larger guest address space will force a refactor in P3+ when we need to map a real Linux GPA range. Accepted: P3.5 / P4 / P5 will reach for the DTB anyway, and refactoring the allocator at that point is cheaper than building DTB-parse infrastructure now.
- T-2: **4 KiB-only leaves vs huge pages.** 4 KiB leaves keep the builder code small and the walk uniform — every leaf at vpn0-level. For an identity map of a small (<256 KiB) hypervisor image, the page-table memory cost is negligible (one root + a handful of intermediates). Cost: more PTE writes during `init`. Accepted: P3 may want a 2 MiB leaf for the guest image, but the time to add that is when there *is* a guest image.
- T-3: **Identity-mapping the hypervisor itself vs leaving HPA bare.** Programming `hgatp` with `MODE=Sv39x4` and an empty root would force every HS-mode load to walk to a missing leaf — which, by Sv39x4 semantics, is undefined for HS-mode accesses (G-stage applies to VS-mode only). The risk is that some implementations cache the install and surprise us later. Identity-mapping the hypervisor image is harmless and the canary load gives a positive smoke signal that the format is correct. Accepted: the cost is one boot-time loop over ~64 pages.
- T-4: **`hext` SPEC drift (HGATP) handled here.** `hext` pinned `expected::HGATP = 0`; this task supersedes that. We could leave the `expected::HGATP` constant and document the supersession, or remove it. Removing is cleaner (no dead constant), but it does mean `mm-check` carries the responsibility for `hgatp` correctness instead. Accepted: drop the constant, widen the `hext-check` grep to accept any hex value, and let `mm-check` carry the strict assertion.
- T-5: **`OnceLock` for global `GStageTable` vs `static mut`.** `OnceLock` is the idiomatic choice and avoids `unsafe` at every call site. `static mut` would be one line shorter but adds `unsafe`. Accepted: `OnceLock`.
- T-6: **`HGATP_MODE_SV39X4 = 8 << 60` vs a typed builder.** A typed builder (struct with `mode: Mode`, `vmid: u16`, `ppn: u64`, `into_raw()`) would catch field-encoding bugs but is overkill for one call site. Accepted: numeric `usize` until a second caller exists.

---

## Validation

[**Unit Tests**]

- V-UT-1: Compile-time `const _ = assert!(PTE_V == 1 && PTE_R == 2 && PTE_W == 4 && PTE_X == 8 && PTE_U == 16 && PTE_A == 64 && PTE_D == 128);` pins the PTE bit layout.
- V-UT-2: Compile-time `const _ = assert!(HGATP_MODE_SV39X4 == 8 << 60);` pins the MODE field encoding.
- V-UT-3: Compile-time `const _ = assert!(GPA_BITS == 41);` pins the Sv39x4 GPA width.
- V-UT-4: `parts(0x80200000)` returns `vpn2=0, vpn1=4, vpn0=2, off=0` (manually computed from 41-bit GPA layout). Asserted via a `#[cfg(test)]` host-side unit.

[**Integration Tests**]

- V-IT-1: `make mm-check` boots xvisor under QEMU, exits zero, and `/tmp/xvisor-mm.log` matches:
  - `^xvisor: hello from HS-mode \(hartid=0, dtb=0x[0-9a-f]+\)$` (banner — unchanged)
  - `^xvisor: hext hedeleg=0x0$`, `^xvisor: hext hideleg=0x444$`, `^xvisor: hext hgatp=0x[0-9a-f]+$`, `^xvisor: hext hstatus=0x[0-9a-f]+$`
  - `^xvisor: mm root_ppn=0x[0-9a-f]+$`
  - `^xvisor: mm pte\[gpa=0x80200000\]=0x[0-9a-f]+ flags=0x[0-9a-f]+$`
  - `^xvisor: mm sample_load=0x[0-9a-f]+$`
- V-IT-2: `make hext-check` continues to pass after the hgatp regex widening (no value pin on hgatp).
- V-IT-3: `make trap-test` continues to pass — trap-canary path is untouched by mm.

[**Failure / Robustness**]

- V-F-1: Arena exhaustion: deliberately set `ARENA_PAGES = 2` in a local diff, build, run; observe `xvisor: panic: page arena exhausted` then `terminate(Failure)`. Revert after the manual check.
- V-F-2: Misprogrammed leaf (e.g. omit `U=1`) causes the canary load to fault with `scause=0x15` (load guest-page-fault); the existing trap dispatcher logs and terminates. Manually verified once during execution.

[**Edge Cases**]

- V-E-1: `gpa` at the 41-bit boundary (`1 << 41 - 4096`) is rejected by `map_4k`'s debug-assert.
- V-E-2: `_hyp_end` rounded up to 4 KiB lands within the arena's reserve; `mm::init` does not under-map the last page.

[**Acceptance Mapping**]

| Goal / Constraint | Validation |
|-------------------|------------|
| G-1 | V-IT-1 (pte line + flags), V-UT-4 (decode), V-E-2 |
| G-2 | V-IT-1 (root_ppn line, hgatp widened) |
| G-3 | V-IT-1 (root_ppn + pte lines) |
| G-4 | V-IT-1 (sample_load line) |
| G-5 | V-UT-1, V-F-1 |
| C-1 | inspection of `boot.rs` (Phase 2.2) |
| C-2 | inspection of `arena.rs::alloc_root` (Phase 1.1) |
| C-3 | V-UT-4 |
| C-4 | V-E-1 |
| C-5 | V-IT-1 (`flags` contains `0x10`), V-F-2 |
| C-6 | V-IT-1 (`flags` contains `0xC0`) |
| C-7 | V-IT-1 (sample_load is nonzero) |
| C-8 | V-IT-1 (hgatp regex), inspection of `mm/mod.rs` (Phase 2.1) |
| C-9 | inspection of `arena.rs` (Phase 1.1) |
| C-10 | inspection of `arena.rs::ARENA_PAGES` (Phase 1.1) |
| C-11 | inspection of `arena.rs::alloc_page` (Phase 1.1) |
| C-12 | inspection of `arena.rs::alloc_root` (Phase 1.1) |
| C-13 | V-IT-1 line count |
| C-14 | grep of `unsafe` introduced under `xvisor/src/` (Phase 4.2) |
| C-15 | V-IT-2 |
| C-16 | V-IT-1 |
| C-17 | V-IT-1 (and inspection of `mm-check` recipe) |
| C-18 | V-IT-1 (sample_load nonzero) |
| C-19 | `cargo clippy -- -D warnings` (Phase 4.1) |
| C-20 | inspection of `mm/mod.rs` (Phase 2.1) |
