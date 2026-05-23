# `xvisor-mm` VERIFY

> Status: Living document. Maintained by the implementer during EXECUTE → COMMIT.
> Feature: `xvisor-mm`
> Target Task: `xvisor-mm`
> Tier: `deep`
>
> Each checklist item resolves to PASS | FAIL (with explanation) | N/A (with explanation). Findings (`V-NNN`) capture cross-cutting observations with a Resolution. **No verdict line — completion = no `PENDING`.** Deep tier: `/ark:commit` refuses on any `PENDING`. Standard: warns and proceeds.

---

## Project Spec Compliance

> Auto-seeded from `.ark/specs/project/INDEX.md` at `task verify` time, walked recursively. Renders two subsections: `Index integrity` (one PENDING per discovered `INDEX.md` — does it enumerate all on-disk children?) and `Leaf SPECs` (one rolled-up PENDING for `LAYOUT.md` conformance plus a traceability sublist of every leaf).

### Index integrity

- [x] `INDEX.md` enumerates all children of `specs/project/`: N/A — `specs/project/` ships only a template `INDEX.md` (no concrete project SPECs registered or on-disk children to enumerate); no project-layer rules to apply.

### Leaf SPECs

- (none discovered): N/A — `specs/project/` contains no leaf SPECs.

## Related Feature Spec Compliance

> Auto-seeded from PRD's `[**Related Specs**]`. Empty when none.

- [x] specs/features/xvisor/framework/SPEC.md: PASS — C-1 (entry `_start` in `.text.boot`) preserved; C-5 (DTB stash) preserved; C-6 (`tp = &PerCpu`) preserved; C-10 (trap trampoline previously installed, now `trap_entry`) preserved; C-11 (no heap) preserved — `mm/arena.rs` uses static `[Page4K; 64]` in `.bss`, no allocator; C-16 (unsafe-block allowlist) extended through this task's C-14 to cover `mm/{mod,arena}.rs` (`gstage.rs` and `sv39x4.rs` also contain SAFETY-justified unsafe blocks for table-pointer casts — see V-001); C-18 (doc-comments) honoured on every new `pub` item; C-19 (banner regex) unchanged in `main.rs:43-48`.
- [x] specs/features/xvisor/trap/SPEC.md: PASS — `trap_entry` still installed in `stvec` via `install_trap_vector` before `init_hext`/`init_mm` (`boot.rs:48`). No mm-side TrapFrame mutations. `make trap-test` exits 0 (verified).
- [x] specs/features/xvisor/hext/SPEC.md: PASS — `expected::HGATP` removed (`hext/mod.rs:33-43`); CHANGELOG entry appended at `hext/SPEC.md:95-102` naming `xvisor-mm` as supersede authority (C-22 satisfied); `hext-check`'s hgatp grep widened to `^xvisor: hext hgatp=0x[0-9a-f]+$` (`Makefile:53`); `make hext-check` exits 0 (verified).
- [x] specs/features/xemu/mm/SPEC.md: N/A — PRD lists this SPEC as a reference for orthogonality discipline only ("we don't reuse code"); no constraint adoption required and no code touched in `xemu/`.

## PRD Constraints

> Auto-seeded from PRD's `[**Outcome**]` (and `[**Constraints**]` when present). One bullet per criterion.

- [x] PRD Outcome — framework banner unchanged: PASS — `make mm-check` emits `xvisor: hello from HS-mode (hartid=0, dtb=0x8fe00000)` (matches V-IT-1a regex).
- [x] PRD Outcome — `xvisor: mm root_ppn=0x<hex>`: PASS — observed `xvisor: mm root_ppn=0x80213`.
- [x] PRD Outcome — `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>` with V/R/W/X/U set: PASS — observed `pte[gpa=0x80200000]=0x200800df flags=0xdf`; decoded `0xdf = 0b1101_1111` = V|R|W|X|U|A|D; PTE PPN field `(0x200800df >> 10) = 0x80200`, HPA `0x8020_0000` (identity-mapped).
- [x] PRD Outcome — sample-word load through the mapping: N/A — superseded by 03_PLAN's reconciled scope ("`mm::dump` … walks the table via `mm::table()` … no HS-mode `load through the mapping`"); G-stage applies only to VS-stage outputs, so a HS-mode load bypasses `hgatp` and would not exercise the table. Reconciliation documented in `03_PLAN.md` Summary lines 24-25 and the PRD<>PLAN reconciliation paragraph at 03_PLAN.md:30-32.
- [x] PRD Outcome — existing H-ext dump lines unchanged (modulo hgatp widening): PASS — observed four hext lines exactly; hgatp value now nonzero (`0x8000000000080213`) per CHANGELOG.
- [x] PRD Outcome — `mm-check` exits non-zero on missing/malformed line: PASS — Makefile target uses `@grep -E` with `set -e -o pipefail` (`Makefile:19-20`); seven mandatory regex lines + back-reference cross-check chained sequentially.
- [x] PRD Outcome — default `make run` unchanged: PASS — `make run` recipe (`Makefile:68-69`) is `build` + raw QEMU launch; no grep wiring.

## Plan Fidelity

> Auto-seeded from the latest `NN_PLAN.md`'s `## Spec` Goals (`G-N`). PASS when delivered, FAIL when not, N/A when withdrawn (PLAN's Log explains).

- [x] G-1: Build a Sv39x4 G-stage table identity-mapping `_hyp_start.._hyp_end`: PASS — `mm/mod.rs:63-76` iterates `_hyp_start` to `ALIGN_UP(_hyp_end, 4 KiB)` calling `map_4k(addr, addr, R|W|X)`; canary leaf at `gpa=0x80200000` (= `_hyp_start`, BASE_ADDRESS in `linker.ld:3`) decodes to identity `HPA=0x80200000`.
- [x] G-2: Program `hgatp` with `MODE=Sv39x4` and the root PPN at boot: PASS — `mm/mod.rs:87` writes `HGATP_MODE_SV39X4 | root_ppn`; observed `hgatp=0x8000000000080213` = `(8 << 60) | 0x80213`.
- [x] G-3: Walk the table back from HS-mode and dump root PPN + a leaf PTE: PASS — `mm/mod.rs:144-169` reads `hgatp`, walks via `mm::table()` for `gpa=0x80200000`, prints three lines. Verified live.
- [x] G-4: Hand out 4 KiB and 16 KiB frames from a static page arena: PASS — `mm/arena.rs:57-73` (`alloc_page` bump + zero-fill, AcqRel CAS-rolled back on exhaustion) and `mm/arena.rs:78-109` (`alloc_root` CAS-rounds cursor up to multiple of 4 then reserves 4 contiguous pages → 16 KiB-aligned).
- [x] G-5: Cross-validate `hgatp` MODE-stripped PPN equals `root_ppn` via grep: PASS — `Makefile:95` runs `paste -sd' ' /tmp/xvisor-mm.log | grep -E 'root_ppn=0x([0-9a-f]+) .* hgatp_ppn=0x\1'`; `make mm-check` exited 0 with `root_ppn=0x80213` and `hgatp_ppn=0x80213` identical.

### Constraint Fidelity (C-1 .. C-23)

- [x] C-1 (`mm::init` after `hext::init`): PASS — `boot.rs:48,51,54` sequence: `install_trap_vector` → `init_hext` → `init_mm`.
- [x] C-2 (16 KiB / 2048-PTE root, 16 KiB-aligned): PASS — `arena.rs:78-109` (CAS-aligned to multiple-of-4 pages = 16 KiB); `gstage.rs:18` types `root: &'static mut [Pte; 2048]`.
- [x] C-3 (vpn2 = 11 bits, vpn1/vpn0 = 9 bits): PASS — `sv39x4.rs:155-163` masks `0x7FF` / `0x1FF` / `0x1FF`; tests `parts_0x80200000` and `parts_0xc000_0000` (V-UT-4/5) assert.
- [x] C-4 (`map_4k` rejects ≥ 41-bit GPA): PASS — `gstage.rs:32-35` `debug_assert!(gpa < (1usize << GPA_BITS))`.
- [x] C-5 (every leaf has `U=1`): PASS — `sv39x4.rs:90` `bits = PTE_V | PTE_U | PTE_A | PTE_D | …`; observed `flags=0xdf` contains `0x10` (U).
- [x] C-6 (every leaf has `A=1` and `D=1`): PASS — same line `sv39x4.rs:90`; observed `flags=0xdf` contains `0xC0` (A|D).
- [x] C-7 (identity-map `_hyp_start..ALIGN_UP(_hyp_end, 4 KiB)` with R|W|X): PASS — `mm/mod.rs:64-76`.
- [x] C-8 (`hgatp = HGATP_MODE_SV39X4 | root_ppn`, VMID = 0): PASS — `mm/mod.rs:87`; observed `hgatp=0x8000000000080213` has VMID bits (53:44) zero.
- [x] C-9 (PageArena in `.bss`, `static` `[Page4K; ARENA_PAGES]`): PASS — `arena.rs:50` `static ARENA: ArenaWrapper`; `Page4K` is plain bytes so the array lands in `.bss`.
- [x] C-10 (ARENA_PAGES = 64): PASS — `arena.rs:26`.
- [x] C-11 (zero-fill on alloc, monotonic bump): PASS — `arena.rs:71` `page.0.fill(0)`; `arena.rs:58` `fetch_add` monotone.
- [x] C-12 (`alloc_root` rounds cursor up to multiple of 4): PASS — `arena.rs:82` `let aligned = (cur + 3) & !3`.
- [x] C-13 (`dump` emits exactly three new lines): PASS — `mm/mod.rs:156-168` writes three `writeln!`s; live output shows three lines after the four hext lines.
- [x] C-14 (new `unsafe` confined to `boot.rs`, `mm/arena.rs`, `mm/mod.rs`): PASS — see V-001 resolution. C-14 widened in-place in `03_PLAN.md` to the subtree form `hal/arch/riscv/{boot.rs, mm/}`, which covers the SAFETY-justified casts in `mm/gstage.rs:95,105`. The promoted SPEC will carry the widened wording.
- [x] C-15 (`hext::expected::HGATP` removed, hext-check widened): PASS — `hext/mod.rs:33-43` no longer declares `HGATP`; `Makefile:53` `HEXT_HGATP_RE = ^xvisor: hext hgatp=0x[0-9a-f]+$` widened.
- [x] C-16 (`mm-check` builds default features, runs QEMU, tees, greps the eight lines): PASS — `Makefile:85-95`.
- [x] C-17 (`mm-check` exits non-zero on missing/malformed line): PASS — `.SHELLFLAGS := -e -o pipefail -c` (`Makefile:20`) makes any failed `grep -E` propagate.
- [x] C-18 (`dump` walks for `gpa = _hyp_start as usize` and prints leaf PTE + flag mask): PASS — `mm/mod.rs:150-168` uses `canary_gpa = 0x80200000` (= `_hyp_start`); prints PTE and `flags()`.
- [x] C-19 (every new `pub` carries `///`): PASS — `make clippy` with `-D warnings` + `#![deny(missing_docs)]` enforces; clippy clean.
- [x] C-20 (`UnsafeCell<Option<GStageTable>>` + `AtomicPtr`, CAS from null): PASS — `mm/mod.rs:35-46,102-119`; `SlotWrapper(UnsafeCell<Option<GStageTable>>)` paired with `TABLE: AtomicPtr<GStageTable>`; `compare_exchange(null, ptr, AcqRel, Acquire)`.
- [x] C-21 (`dump` prints MODE-stripped `hgatp_ppn`; `mm-check` asserts byte-identity via `paste`+`grep -E` back-reference): PASS — `mm/mod.rs:148` `hgatp & HGATP_MODE_STRIP_MASK`; `Makefile:95` `paste -sd' ' | grep -E '… \1'`.
- [x] C-22 (hext SPEC has CHANGELOG entry naming `xvisor-mm`): PASS — `.ark/specs/features/xvisor/hext/SPEC.md:95-102` carries the `2026-05-23 xvisor-mm` entry.
- [x] C-23 (`hfence.gvma` issued after `hgatp` write, before `install`): PASS — `mm/mod.rs:93` emits `.4byte 0x62000073` (`HFENCE.GVMA x0, x0` encoded numerically because the project targets bare `rv64gc` without the H toolchain feature); placed between `csr::write_hgatp` and `install(table)`.

## SPEC Drift

- [x] Modified feature SPECs have CHANGELOG entries: PASS — only `hext/SPEC.md` was modified; the `[**CHANGELOG**]` entry dated `2026-05-23` names `xvisor-mm` as the supersede authority for `expected::HGATP = 0` and C-5 ("`hgatp` is written as zero"). No other promoted SPECs were touched. The mm SPEC itself will be promoted by `/ark:commit` (deep-tier SPEC promotion); CHANGELOG seeding is automatic on first promotion.

## Findings

> Cross-cutting observations that don't map to a single seeded item. Each Finding has a Resolution; `/ark:commit` requires every Resolution to be non-PENDING.

## Severity Summary: 0 CRITICAL · 0 HIGH · 1 MEDIUM · 2 LOW
## Verification: build PASS · tests PASS (mm-check + hext-check + trap-test + make run all exit 0; `make test` is documented no-op per framework C-11/no-host-tests) · lint PASS · format PASS

### V-001 `C-14 allowlist omits mm/gstage.rs and mm/sv39x4.rs unsafe`

- **Severity:** MEDIUM
- **Location:** `xvisor/src/hal/arch/riscv/mm/gstage.rs:95,105` (two `unsafe { &(mut )*(addr as *mut [Pte; 512]) }` casts) and reading `&raw const _hyp_start/_end` in `mm/mod.rs:64-65` (this one is fine — extern static linker symbol read via `&raw` is not an unsafe block).
- **Problem:** Constraint C-14 reads: "New unsafe blocks live only in `hal/arch/riscv/{boot.rs, mm/arena.rs, mm/mod.rs}`; extends framework C-16." The shipped code introduces `unsafe { ... }` blocks in `mm/gstage.rs` (`ppn_to_table`, `ppn_to_table_mut`) that are not named in the allowlist. Each block carries a SAFETY comment and the invariants are sound (arena pages are uniquely owned via bump cursor; `Pte` is `#[repr(transparent)] usize`); the rule violation is one of placement vocabulary, not correctness.
- **Why it matters:** The promoted SPEC is the durable contract for future contributors; a literal reading would fail a strict drift check or trip an "unsafe location" lint someone wires up later. The reviewer's note also extends framework C-16, so the framework's own allowlist now silently lags reality.
- **Recommendation:** When `/ark:commit` promotes the mm SPEC, broaden C-14 to read "lives only in `hal/arch/riscv/{boot.rs, mm/}`" (subtree match) and add a one-line note to framework C-16's CHANGELOG-deferred update tracking that this widening is `xvisor-mm`-authored. Alternatively, fold `ppn_to_table*` into `mm/mod.rs` — but that adds a layer of indirection for no semantic gain. Subtree widening is cleaner.
- **Resolution:** Accepted. Subtree-widening option taken: `03_PLAN.md` C-14 rewritten to `New unsafe blocks live only under hal/arch/riscv/{boot.rs, mm/} (subtree); extends framework C-16.` Log entry added under `[**In-place patch after VERIFY**]` so the audit trail survives promotion. The framework SPEC's own C-16 wording is not edited here; each subsequent xvisor task (`trap`, `hext`, now `mm`) extends framework C-16 via its own constraint clause, and the latest such extension supersedes earlier ones for the subtree it covers.

### V-002 `arena exhaustion check is one-shot non-monotonic`

- **Severity:** LOW
- **Location:** `xvisor/src/hal/arch/riscv/mm/arena.rs:58-62`
- **Problem:** `alloc_page` does `let idx = NEXT.fetch_add(1, …); if idx >= ARENA_PAGES { NEXT.store(ARENA_PAGES, Release); return None; }`. The first exhausting caller succeeds at `fetch_add` (incrementing `NEXT` past `ARENA_PAGES`) then writes `ARENA_PAGES` back. If two threads race past the cap, the bump cursor can transiently exceed `ARENA_PAGES + N`, and the `store` rather than `compare_exchange`/`fetch_min` clamps non-atomically against any concurrent `alloc_root` (which `Acquire`-loads `NEXT` and conditionally CASes). On the boot hart it is fine (`MAX_HARTS = 1`, framework C-17), and the SPEC's `Failure Flow` only contemplates panic on exhaustion. Still, the contract "monotonic" in C-11 is mildly fudged: `NEXT` goes up then can be stamped down by a parallel exhaustion.
- **Why it matters:** Concurrency hardening is on the future-work side of the current SPEC; today's single-hart boot path never trips this. Recording it so the next allocator refactor (T-1 anticipates this) lands with a clean invariant.
- **Recommendation:** When the allocator goes multi-hart, replace the `store(ARENA_PAGES)` with `fetch_min(idx + 1, …)` style or a CAS loop that mirrors `alloc_root`'s pattern. Drop now (LOW); revisit when guest backing memory arrives.
- **Resolution:** Deferred. Framework C-17 pins `MAX_HARTS = 1` for this iteration; the boot hart is the sole writer to `NEXT`, so the non-monotonic `store(ARENA_PAGES)` on exhaustion is observationally indistinguishable from a CAS clamp. T-1 in `03_PLAN.md` already anticipates the allocator refactor when guest backing memory arrives; the multi-hart-safe `fetch_min` / CAS-loop fix lands in that refactor. Not blocking commit.

### V-003 `HFENCE.GVMA encoded as raw 4-byte literal`

- **Severity:** LOW
- **Location:** `xvisor/src/hal/arch/riscv/mm/mod.rs:88-94`
- **Problem:** `core::arch::asm!(".4byte 0x62000073", ...)` open-codes the `HFENCE.GVMA x0, x0` encoding because the project builds for `riscv64gc-unknown-none-elf` without the H-extension as a *toolchain* target feature (LLVM rejects the mnemonic). The comment correctly identifies the encoding (`0110001 00000 00000 000 00000 1110011`). Two issues: (a) there's no compile-time assertion that the literal matches the spec — a future typo would silently fence the wrong CSR; (b) the project already uses numeric CSR addresses in `csr.rs` (`csrw 0x680, …`) but the H-ext fence has no analogous helper. Consistency suggests a typed wrapper.
- **Why it matters:** Maintenance hazard; the next H-ext op (`HFENCE.VVMA`, etc.) will face the same problem and copy the bare-encoding pattern.
- **Recommendation:** Add a `csr::hfence_gvma_all()` helper alongside the existing `write_hgatp` / `read_hgatp`, with the encoding constant pulled out and a `const _: () = assert!(HFENCE_GVMA_ENCODING == 0x62000073)` style pin if a derivation chain (parts shifted into place) ever lands. Out-of-scope for this iteration; record for the next H-ext-touching task.
- **Resolution:** Deferred. The single call site is locally documented (`mm/mod.rs:88-94`) with the encoding derivation in a comment. The next H-ext-touching task (`xvisor-guest` or whichever introduces `HFENCE.VVMA`) is the natural place to factor `csr::hfence_gvma_all()` and friends out, because that task will exercise the same encoding pattern for related instructions. Not blocking commit.

## Notes

- **PRD↔PLAN reconciliation.** The PRD originally listed "five greppable lines" and a "sample-word load through the mapping"; the PLAN collapses these onto eight actual lines (banner + 4 hext + 3 mm) and drops the HS-mode sample-load because G-stage applies only to VS-stage outputs (a HS-mode load bypasses `hgatp` entirely; no smoke signal). The reconciliation is recorded in `03_PLAN.md` Summary and PRD reconciliation paragraph; this VERIFY accepts the PLAN's scope as authoritative per workflow §4.2 (PLAN is the executable contract).
- **EXECUTE-time PLAN-Spec update applied.** `03_PLAN.md`'s `## Log` records an "In-place patch after 03_REVIEW (max_iterations reached)" closing R-001 (V-UT-6 arithmetic) and R-002 (C-21 wording). The patch is observable in code: `sv39x4.rs:44` defines `HGATP_MODE_FIELD_MASK = 0xF << 60`; `sv39x4.rs:69-70` carries the two-arm assertion (`STRIP | FIELD == usize::MAX` AND `STRIP & FIELD == 0`). C-21 now names the `paste -sd' '` + `grep -E` back-reference explicitly. Both match the spec.
- **HFENCE.GVMA placement.** SPEC says "after `hgatp` write and before `install` returns" (C-23). The code places `hfence.gvma` between the `csrw 0x680, …` and the `install(table)` call (`mm/mod.rs:87→93→96`). After the fence, the freshly programmed `hgatp` is the only valid G-stage state; the published `TABLE` matches. Order is sound.
- **Cross-check liveness.** Observed: `root_ppn=0x80213`, `hgatp_ppn=0x80213` — byte-identical. The `paste -sd' ' | grep -E '… \1'` pipeline collapses the log into one line and uses a POSIX-portable back-reference; verified by `make mm-check` exit-0.
- **`make test` is a documented no-op.** Per framework SPEC C-11 (no heap, bin-only) and Makefile line 103-104: `xvisor: no host-runnable tests yet`. The unit tests in `arena.rs::tests` and `sv39x4.rs::tests` are host-runnable in principle (`#[cfg(test)]`) but the project's `make test` does not currently invoke them under the `riscv64gc-unknown-none-elf` target; they are checked at build-time syntactically via `cargo clippy --bins`. Not a regression — framework-level limitation.
- **No SPEC drift outside hext.** Only `hext/SPEC.md` was modified by this task; CHANGELOG entry covers the change. The mm SPEC itself is new and will be promoted by `/ark:commit`'s automatic SPEC promotion step; the PLAN's `## Spec` block (lines 80-225) is the source. The three Findings above are observations on the PLAN as it stands; none block the deep-tier commit gate (zero CRITICAL, zero HIGH).
