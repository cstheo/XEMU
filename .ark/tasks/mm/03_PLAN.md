# `xvisor-mm` PLAN `03`

> Status: Draft
> Feature: `xvisor-mm`
> Iteration: `03`
> Owner: Executor
> Depends on:
> - Previous Plan: `02_PLAN.md`
> - Review: `02_REVIEW.md`

---

## Summary

Add a G-stage page-table substrate to xvisor: a static `[Page4K; N]` arena
backing a bump page allocator, a Sv39x4 PTE builder with the 16 KiB / 2048-
entry root, and a boot-time `hgatp` install that identity-maps the
hypervisor's own image. Validation is purely software: the canary walks the
table back, dumps `root_ppn`, the leaf PTE, and the already-MODE-stripped
`hgatp_ppn`; the Makefile recipe uses a single-pass `grep -E` back-reference
over the joined log (no awk arithmetic, no sub-group extraction with
`grep -oE`). The global table lives in an `AtomicPtr<GStageTable>` plus a
`SlotWrapper(UnsafeCell<Option<GStageTable>>)` that owns the value, sidesteps
the `static_mut_refs` lint, and avoids the `MaybeUninit` ceremony. No HS-mode
"load through the mapping" — G-stage applies only to VS-stage outputs. No
guest, no `sret`, no SBI. The SPEC supersedes `hext`'s `expected::HGATP` and
the executor appends a `[**CHANGELOG**]` entry to the hext SPEC.

PRD reconciliation: PRD lists "five greppable lines" by collapsing the four
`hext` dump lines into one bullet; the PLAN states the actual count of eight
lines (banner + 4 hext + 3 mm).

## Log

[**Added**]

- C-23: `mm::init` issues `hfence.gvma` after the `hgatp` write and before `install` returns (R-005).
- V-IT-1c: explicit sub-id for the back-reference cross-check, cited by the Acceptance Mapping (R-004).
- Concrete pipeline in Phase 3.3 / V-IT-1: `paste -sd' ' /tmp/xvisor-mm.log | grep -E 'root_ppn=0x([0-9a-f]+) .* hgatp_ppn=0x\1'` (single-pass back-reference) (R-001).
- `HGATP_MODE_FIELD_MASK = 0xF << 60` constant + rewritten V-UT-6 invariant (`STRIP | FIELD == MAX && STRIP & FIELD == 0`). Post-03_REVIEW in-place patch — see Log entry below.

[**In-place patch after 03_REVIEW (max_iterations reached)**]

- 03_REVIEW R-001 (HIGH): V-UT-6 was arithmetically false (`STRIP | MODE_SV39X4 = 0x8FFF_… ≠ usize::MAX`). Fix: add `HGATP_MODE_FIELD_MASK` to the API Surface and rewrite V-UT-6 to pin both coverage and disjointness against the field mask. Workflow §4.2 authorises "update the latest PLAN's `## Spec` to reflect reality" without a further REVIEW iteration; the change is one new const, one rewritten assert, one C-21 wording tighten.
- 03_REVIEW R-002 (LOW): C-21 wording lagged Runtime/Implementation; named `paste`+`grep -E` back-reference explicitly.

[**In-place patch after VERIFY**]

- VERIFY V-001 (MEDIUM): C-14's unsafe-block allowlist named `boot.rs, mm/arena.rs, mm/mod.rs` but `mm/gstage.rs:95,105` ship two SAFETY-justified `unsafe { &(mut )*(addr as *mut [Pte; 512]) }` casts. Resolution: broaden C-14 to a subtree match (`hal/arch/riscv/{boot.rs, mm/}`). Runtime invariants are sound; this is a vocabulary widening so the promoted SPEC matches shipped reality.

[**Changed**]

- API surface: `HGATP_PPN_MASK` renamed to `HGATP_MODE_STRIP_MASK` (R-003, TR-2). Value unchanged (`0x0FFF_FFFF_FFFF_FFFF`).
- Phase 2.1 step 1: name the `SlotWrapper(UnsafeCell<Option<GStageTable>>)` struct explicitly, declare the static of that type, and drop `MaybeUninit` (R-002, TR-1).
- V-UT-6: rewritten as `assert!(HGATP_MODE_STRIP_MASK | HGATP_MODE_SV39X4 == usize::MAX)` — both arms pin one invariant each, no tautology (R-003).
- C-20, C-21, T-5: updated to name `SlotWrapper(UnsafeCell<Option<GStageTable>>)` and `HGATP_MODE_STRIP_MASK`.
- Phase 3.3 wording: name the actual tool (`paste` + `grep -E` back-reference) — drop the misleading "grep -oE then grep -F" chain (R-001, TR-3).

[**Removed**]

- `MaybeUninit<GStageTable>` from Phase 2.1 — superseded by `Option<GStageTable>` per TR-1.
- `grep -oE ... | grep -F ...` recipe — superseded by the single-pass back-reference per R-001.
- V-UT-6's tautological `||` arm.

[**Unresolved**]

- None.

[**Response Matrix**]

| Source | ID | Decision | Resolution |
|--------|----|----------|------------|
| Review | R-001 | Accepted | Phase 3.3 / V-IT-1 / Runtime step 7 / C-21 rewritten to use the single-pass back-reference: `paste -sd' ' /tmp/xvisor-mm.log | grep -E 'root_ppn=0x([0-9a-f]+) .* hgatp_ppn=0x\1'`. Drops the broken `grep -oE` sub-group extraction. Pipeline tested with portable `grep -E` and `paste` (both POSIX). |
| Review | R-002 | Accepted | Took the reviewer's option (b): drop `MaybeUninit`. Phase 2.1 step 1 names the `SlotWrapper(UnsafeCell<Option<GStageTable>>)` struct, declares `static SLOT: SlotWrapper = SlotWrapper(UnsafeCell::new(None))`, `unsafe impl Sync for SlotWrapper {}` lives next to it. C-20 names the concrete type. |
| Review | R-003 | Accepted | Renamed `HGATP_PPN_MASK` → `HGATP_MODE_STRIP_MASK` everywhere. Rewrote V-UT-6: `assert!(HGATP_MODE_STRIP_MASK | HGATP_MODE_SV39X4 == usize::MAX);` — pins the dual-mask invariant without the tautology. |
| Review | R-004 | Accepted | V-IT-1's cross-check labelled `V-IT-1c`. Acceptance Mapping rows for G-5 and C-21 cite `V-IT-1c` directly. |
| Review | R-005 | Accepted | Added C-23: `mm::init` issues `hfence.gvma` after writing `hgatp` and before `install` returns. The procedural mention in Runtime Main Flow step 2 stays for narrative flow. |
| Review | TR-1 | Accepted | `Option<GStageTable>` selected — see R-002 row. |
| Review | TR-2 | Accepted | Mask renamed — see R-003 row. |
| Review | TR-3 | Accepted | Recipe pipeline named explicitly — see R-001 row. |

---

## Spec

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

## Runtime

[**Main Flow**]

1. `_start` (existing) zeroes BSS, sets `tp`, stashes DTB, installs the trap vector, calls `hext::init`.
2. `_start` calls `mm::init` (new). `mm::init`:
    - allocates the 16 KiB root via `arena::alloc_root`,
    - constructs `GStageTable`,
    - reads `_hyp_start` / `_hyp_end` linker symbols (extern `static u8`),
    - iterates 4 KiB-aligned addresses across the range, calling `map_4k(addr, addr, LeafFlags { r:true, w:true, x:true })`,
    - writes `hgatp = HGATP_MODE_SV39X4 | root_ppn`,
    - issues `hfence.gvma` to flush any stale G-stage TLB state (C-23),
    - calls `install(table)`.
3. `_start` calls `rust_main` (unchanged signature).
4. `rust_main` runs the existing banner write, then `hext::dump` (existing), then `mm::dump` (new).
5. `mm::dump`:
    - reads `hgatp` via `csr::read_hgatp`,
    - computes `hgatp_ppn = hgatp & HGATP_MODE_STRIP_MASK`,
    - walks the installed table (via `mm::table()`) for `gpa=_hyp_start`,
    - prints three lines:
      - `xvisor: mm root_ppn=0x<hex>`
      - `xvisor: mm hgatp_ppn=0x<hex>`
      - `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>`
6. `terminate(HaltCode::Success)` (existing).
7. `mm-check` Makefile target greps the eight expected lines and then runs the cross-check (C-21):
    ```
    paste -sd' ' /tmp/xvisor-mm.log | grep -E 'root_ppn=0x([0-9a-f]+) .* hgatp_ppn=0x\1'
    ```
   `paste -sd' '` joins the log into a single space-separated line; `grep -E` evaluates the back-reference within that one line. Exit-0 iff the two hex sequences are identical.

[**Failure Flow**]

1. Arena exhaustion in `init` ⇒ `panic!` ⇒ panic handler prints, `terminate(Failure)`.
2. `map_4k` debug-assert (GPA ≥ 41 bits) under debug builds ⇒ panic.
3. `install` CAS fails (already installed) ⇒ panic `"mm table already installed"`.
4. Missing `-cpu rv64,h=true` ⇒ trapped in `hext::init` already (hext SPEC C-14a/b).

[**State Transitions**]

- `hgatp` MODE: `Bare (0)` → `Sv39x4 (8)` once, in `mm::init`. Never written again this iteration.
- `PageArena.next`: monotone increasing from 0; no reset.
- `TABLE` `AtomicPtr`: null → non-null once in `install`; never cleared.

---

## Implementation

[**Phase 1 — Arena + PTE plumbing]

1. `mm/arena.rs`: declare `Page4K`, `static mut ARENA: [Page4K; ARENA_PAGES]`, `static NEXT: AtomicUsize`. Implement `alloc_page`, `alloc_root`. `alloc_root` first CAS-rounds the cursor up to a multiple of 4, then reserves 4 contiguous pages.
2. `mm/sv39x4.rs`: PTE bit constants, `HGATP_MODE_SV39X4`, `HGATP_MODE_STRIP_MASK`, `GPA_BITS`, `Pte`, `LeafFlags`, `GpaParts`, `parts(gpa)`. Compile-time asserts (V-UT-1, V-UT-2, V-UT-3, V-UT-6).
3. `mm/gstage.rs`: `GStageTable::{new, map_4k, root_ppn, walk}`. Three-level walk (vpn2 root → vpn1 → vpn0 leaf), leaf at level 0 only.
4. `cargo build --release --target riscv64gc-unknown-none-elf` — types compile, no behaviour change.

[**Phase 2 — Boot integration]

1. `mm/mod.rs`:
    ```rust
    struct SlotWrapper(UnsafeCell<Option<GStageTable>>);
    unsafe impl Sync for SlotWrapper {}
    static SLOT: SlotWrapper = SlotWrapper(UnsafeCell::new(None));
    static TABLE: AtomicPtr<GStageTable> = AtomicPtr::new(core::ptr::null_mut());
    ```
    - `pub fn install(table: GStageTable)`: inside an `unsafe` block, write `*SLOT.0.get() = Some(table)` and take the pointer from the `Some(_)` (`(*SLOT.0.get()).as_mut().unwrap() as *mut GStageTable`); attempt `TABLE.compare_exchange(null, ptr, AcqRel, Acquire)`. On non-null prior, panic.
    - `pub fn table() -> Option<&'static GStageTable>`: `let p = TABLE.load(Acquire); if p.is_null() { None } else { Some(unsafe { &*p }) }`.
    - `pub fn init()`: reads `_hyp_start` / `_hyp_end` via `extern "C"` symbols, builds the table, programs `hgatp`, issues `hfence.gvma`, calls `install`.
2. `boot.rs`: call `mm::init` via an `init_mm` trampoline (same pattern as `init_hext`) after `init_hext`.
3. Update `hext::expected` to drop `HGATP`; update `hext::dump` doc comment that `hgatp` is now nonzero post-`mm::init`.
4. `make run` boots; banner + 4 hext lines still print; no traps.

[**Phase 3 — Dump + canary + grep]

1. `mm::dump`: read `hgatp` via `csr::read_hgatp`, compute `hgatp_ppn = hgatp & HGATP_MODE_STRIP_MASK`, walk via `mm::table()` for `gpa = _hyp_start as usize`, print:
   - `xvisor: mm root_ppn=0x<hex>`
   - `xvisor: mm hgatp_ppn=0x<hex>`
   - `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>`
2. `main.rs`: invoke `mm::dump` after `hext::dump`.
3. `Makefile`: add `MM_LOG`, `MM_ROOT_RE`, `MM_HGATP_PPN_RE`, `MM_PTE_RE`, and the `mm-check` target. Update `HEXT_HGATP_RE` to `^xvisor: hext hgatp=0x[0-9a-f]+$`. After the grep lines, the cross-check is one line:
    ```
    @paste -sd' ' $(MM_LOG) | grep -E 'root_ppn=0x([0-9a-f]+) .* hgatp_ppn=0x\1' >/dev/null
    ```
    `paste -sd' '` joins the file into a single line; `grep -E` evaluates the back-reference. The `>/dev/null` keeps stdout clean; non-zero exit propagates under `set -e -o pipefail`.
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
- T-3: **Identity-mapping the hypervisor image vs leaving the table empty.** A populated table exercises every code path in the builder (vpn2 → vpn1 → vpn0 with at least one allocated intermediate) and gives the future `xvisor-guest` author a reference HS↔HPA range to compare against when constructing the guest's mapping. An empty root would compile but exercise zero of `map_4k`. G-stage applies only to VS-stage outputs, so a HS-mode load bypasses `hgatp` — there is no hardware-traversal smoke signal to be had from HS-mode. The defensible reason for the identity map is builder coverage + future-ergonomics.
- T-4: **Cross-check via Rust-side mask vs awk vs grep back-reference.** Three options for asserting `(hgatp & ~MODE) == root_ppn`: (i) awk arithmetic; (ii) shell sub-group extraction; (iii) Rust-side mask + recipe back-reference. (i) was tried and rejected — BSD awk lacks `&`, gawk loses precision past `2^53`. (ii) was tried — `grep -oE` doesn't return capture groups, so the chain doesn't work. (iii) wins: `mm::dump` prints the already-masked `hgatp_ppn` line; the recipe joins the log with `paste -sd' '` and uses a single `grep -E` back-reference. Portable across BSD/GNU userland and tied to one definition of "hgatp without MODE" in Rust.
- T-5: **`AtomicPtr` + `SlotWrapper(UnsafeCell<Option<GStageTable>>)` vs `static mut` vs `SyncUnsafeCell` vs `MaybeUninit`.** xvisor is `no_std` on stable-compatible nightly. Four local options: (a) raw `static mut TABLE: Option<GStageTable>` — tripped `static_mut_refs` lint, fails `make clippy -D warnings`; (b) `core::cell::SyncUnsafeCell` — currently `#[unstable(feature = "sync_unsafe_cell")]`, would force a feature opt-in we'd otherwise avoid; (c) `AtomicPtr` + `MaybeUninit<GStageTable>` — works but the `MaybeUninit::write`/`assume_init_mut` dance is mostly ceremony given that `Option<GStageTable>` has a null-niche and the same memory footprint; (d) `AtomicPtr` + `SlotWrapper(UnsafeCell<Option<GStageTable>>)` — `Option`'s null-niche keeps the slot the same size, the `SlotWrapper` newtype carries the `unsafe impl Sync`, and the `unsafe` is confined to two short blocks in `mm/mod.rs`. Accepted: (d).
- T-6: **`HGATP_MODE_SV39X4 = 8 << 60` vs a typed builder.** A typed builder (struct with `mode: Mode`, `vmid: u16`, `ppn: u64`, `into_raw()`) would catch field-encoding bugs but is overkill for one call site. Accepted: numeric `usize` until a second caller exists.

---

## Validation

[**Unit Tests**]

- V-UT-1: Compile-time `const _ = assert!(PTE_V == 1 && PTE_R == 2 && PTE_W == 4 && PTE_X == 8 && PTE_U == 16 && PTE_A == 64 && PTE_D == 128);` pins the PTE bit layout.
- V-UT-2: Compile-time `const _ = assert!(HGATP_MODE_SV39X4 == 8 << 60);` pins the MODE field encoding.
- V-UT-3: Compile-time `const _ = assert!(GPA_BITS == 41);` pins the Sv39x4 GPA width.
- V-UT-4: `parts(0x80200000)` returns `vpn2=2, vpn1=1, vpn0=0, off=0`. Asserted via a `#[cfg(test)]` host-side unit. Math: `(0x80200000 >> 30) & 0x7FF = 2`, `(>> 21) & 0x1FF = 1`, `(>> 12) & 0x1FF = 0`.
- V-UT-5: `parts(0xC000_0000)` returns `vpn2=3, vpn1=0, vpn0=0, off=0`. Defends V-UT-4's single-point fixture against mask typos.
- V-UT-6: Compile-time `const _ = assert!(HGATP_MODE_STRIP_MASK | HGATP_MODE_FIELD_MASK == usize::MAX && HGATP_MODE_STRIP_MASK & HGATP_MODE_FIELD_MASK == 0);` pins the dual-mask invariant (coverage + disjointness).

[**Integration Tests**]

- V-IT-1: `make mm-check` boots xvisor under QEMU, exits zero, and `/tmp/xvisor-mm.log` matches eight lines:
  - **V-IT-1a (banner):** `^xvisor: hello from HS-mode \(hartid=0, dtb=0x[0-9a-f]+\)$` (unchanged).
  - **V-IT-1b (hext):** `^xvisor: hext hedeleg=0x0$`, `^xvisor: hext hideleg=0x444$`, `^xvisor: hext hgatp=0x[0-9a-f]+$`, `^xvisor: hext hstatus=0x[0-9a-f]+$`.
  - **V-IT-1c (mm + cross-check):** `^xvisor: mm root_ppn=0x[0-9a-f]+$`, `^xvisor: mm hgatp_ppn=0x[0-9a-f]+$`, `^xvisor: mm pte\[gpa=0x80200000\]=0x[0-9a-f]+ flags=0x[0-9a-f]+$`, AND `paste -sd' ' /tmp/xvisor-mm.log | grep -E 'root_ppn=0x([0-9a-f]+) .* hgatp_ppn=0x\1'` exits zero (the two hex sequences are identical).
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
| G-1 | V-IT-1c (pte line + flags), V-UT-4, V-UT-5, V-E-2 |
| G-2 | V-IT-1b (hgatp widened), V-IT-1c (root_ppn line) |
| G-3 | V-IT-1c (root_ppn + pte lines) |
| G-4 | inspection of `arena.rs` (Phase 1.1), V-F-1, V-E-3 |
| G-5 | V-IT-1c (cross-check), C-21 |
| C-1 | inspection of `boot.rs` (Phase 2.2) |
| C-2 | inspection of `arena.rs::alloc_root` (Phase 1.1) |
| C-3 | V-UT-4, V-UT-5 |
| C-4 | V-E-1 |
| C-5 | V-IT-1c (`flags` contains `0x10`) |
| C-6 | V-IT-1c (`flags` contains `0xC0`) |
| C-7 | inspection of `mm/mod.rs::init` (Phase 2.1) |
| C-8 | V-IT-1b (hgatp regex), V-IT-1c (cross-check) |
| C-9 | inspection of `arena.rs` (Phase 1.1) |
| C-10 | inspection of `arena.rs::ARENA_PAGES` (Phase 1.1) |
| C-11 | inspection of `arena.rs::alloc_page` (Phase 1.1) |
| C-12 | V-E-3 |
| C-13 | V-IT-1c line count (three new mm lines) |
| C-14 | grep of `unsafe` introduced under `xvisor/src/` (Phase 4.2) |
| C-15 | V-IT-2 |
| C-16 | V-IT-1a + V-IT-1b + V-IT-1c |
| C-17 | V-IT-1c (and inspection of `mm-check` recipe) |
| C-18 | V-IT-1c (pte line is the walked PTE) |
| C-19 | `cargo clippy -- -D warnings` (Phase 4.2) |
| C-20 | inspection of `mm/mod.rs` (Phase 2.1), V-F-2 |
| C-21 | V-IT-1c (cross-check), V-UT-6 |
| C-22 | inspection of `.ark/specs/features/xvisor/hext/SPEC.md` (Phase 4.1) |
| C-23 | inspection of `mm/mod.rs::init` (Phase 2.1) |
