# `hext` VERIFY

> Status: Closed. Maintained by the implementer during EXECUTE → COMMIT.
> Feature: `hext`
> Target Task: `hext`
> Tier: `deep`
>
> Each checklist item resolves to PASS | FAIL (with explanation) | N/A (with explanation). Findings (`V-NNN`) capture cross-cutting observations with a Resolution. **No verdict line — completion = no `PENDING`.** Deep tier: `/ark:commit` refuses on any `PENDING`. Standard: warns and proceeds.

---

## Project Spec Compliance

> Auto-seeded from `.ark/specs/project/INDEX.md` at `task verify` time, walked recursively. Renders two subsections: `Index integrity` (one PENDING per discovered `INDEX.md` — does it enumerate all on-disk children?) and `Leaf SPECs` (one rolled-up PENDING for `LAYOUT.md` conformance plus a traceability sublist of every leaf).

### Index integrity

- [x] `INDEX.md` enumerates all children of `specs/project/`: PASS — `.ark/specs/project/` has no leaf entries on disk (only the placeholder template `INDEX.md` itself); the index's table is the user-authored template and has no concrete rows to enumerate. Vacuously complete.

### Leaf SPECs

- (none discovered): N/A — `.ark/specs/project/` ships only the placeholder `INDEX.md`; no `<name>/SPEC.md` or `<name>/INDEX.md` children exist.

## Related Feature Spec Compliance

> Auto-seeded from PRD's `[**Related Specs**]`. Empty when none.

- [x] `.ark/specs/features/xvisor/framework/SPEC.md`: PASS
    - C-4 (H-ext presence trusted from OpenSBI handoff): respected — `hext::init()` performs the first H-ext CSR write without a `misa` probe; absence surfaces as `cause=0x2` through the trap dispatcher per framework C-10 (`xvisor/src/hal/arch/riscv/hext/mod.rs:46-62`).
    - C-16 (unsafe-block allowlist `{boot.rs, cpu.rs, csr.rs, qemu/uart.rs, qemu/halt.rs}`): extended by trap SPEC C-15 (`trap/mod.rs`, gated `main.rs`) and this PLAN's C-13a (`hext/mod.rs`). A grep confirms every `unsafe {` block in `xvisor/src/` lives inside that union — no leak (`xvisor/src/hal/arch/riscv/hext/mod.rs:56`, `xvisor/src/hal/arch/riscv/hext/mod.rs:71`, plus `boot.rs:134` and the existing files).
    - C-18 (`#![deny(missing_docs)]` + `clippy::missing_docs_in_private_items`): respected — every new `pub` item carries a `///` doc; `make clippy` is green (`xvisor/src/main.rs:5-6`).
    - C-19 (banner regex `^xvisor: hello from HS-mode \(hartid=[0-9]+, dtb=0x[0-9a-f]+\)$`): unchanged — `xvisor/src/main.rs:43-48` retains the original banner; `make hext-check` boots produce the literal banner line confirmed by grep.
- [x] `.ark/specs/features/xvisor/trap/SPEC.md`: PASS
    - C-9 (default match arm calls `terminate(HaltCode::Failure)` for non-breakpoint causes): preserved (`xvisor/src/hal/arch/riscv/trap/mod.rs:75-80`). This is the path C-14b of 03_PLAN relies on for missing-H-ext failure mode.
    - C-15 (unsafe allowlist `{boot.rs, trap/mod.rs}` + gated `main.rs`): extended by 03_PLAN C-13a (`hext/mod.rs`); no new sites outside the union.
    - Regression: `make trap-test` was run; both required lines (`xvisor: trap cause=0x3 …` and the banner) appear in stdout. Trap-canary flow still works with `hext::init` in the boot path.

## PRD Constraints

> Auto-seeded from PRD's `[**Outcome**]` (and `[**Constraints**]` when present). One bullet per criterion.

- [x] Outcome 1: `make hext-check` produces banner + four `xvisor: hext <csr>=0x<hex>` lines with the expected hypervisor posture: PASS with EXECUTE-time correction. Observed: `hedeleg=0x0`, `hideleg=0x444`, `hgatp=0x0`, `hstatus=0x200000080` (bit 7 = SPV is set). Note: PRD literally specifies `hedeleg = 0xf00400`; 03_PLAN's `## Log` records the EXECUTE-time correction inverting the original semantics and justifying `hedeleg = 0`. PRD text was *not* updated post-correction — see V-001.
- [x] Outcome 2: `make hext-check` greps stdout via `tee` and exits non-zero on missing/wrong value: PASS — `xvisor/Makefile:44-68` defines `HEXT_LOG = /tmp/xvisor-hext.log` and the `hext-check` recipe tees QEMU stdout, then runs five `grep -E` calls; pipefail is set globally (`xvisor/Makefile:17`).
- [x] Outcome 3: `make run` continues to print the banner; H-ext setup runs unconditionally: PASS — `xvisor/src/hal/arch/riscv/boot.rs:51` calls `init_hext` unconditionally inside the `_start` naked asm body; `xvisor/src/main.rs:49` calls `hext::dump()` after the banner with no cfg gate. Observed `make run` produces banner + 4 hext lines.
- [x] Outcome 4: `hal::arch::csr` gains typed wrappers (`write_hedeleg`, `write_hideleg`, `write_hgatp`, `read_hstatus`, `set_hstatus_spv`) using numeric CSR addresses: PASS — all five plus the `read_*` companions exist at `xvisor/src/hal/arch/riscv/csr.rs:13..187`; every asm body uses `0x600/0x602/0x603/0x680`, not mnemonics (`grep -nE 'csr[wrrs]+ +(hedeleg|hideleg|hgatp|hstatus)' src/hal/arch/riscv/csr.rs` returns no matches).
- [x] Outcome 5: Framework SPEC C-4 trust model stands; misconfigured `-cpu` traps via P1's dispatcher as `terminate(HaltCode::Failure)`: PASS — code review confirms `hext::init` does not probe `misa`; failure mode is the default arm at `xvisor/src/hal/arch/riscv/trap/mod.rs:79`. Not exercised under `make hext-check` since the default `QEMU_CPU = rv64,h=true`; V-IT-1 is the observable path, V-F-1 the documented failure path.

## Plan Fidelity

> Auto-seeded from the latest `NN_PLAN.md`'s `## Spec` Goals (`G-N`). PASS when delivered, FAIL when not, N/A when withdrawn (PLAN's Log explains).

- [x] G-1: Program `hedeleg`, `hideleg`, `hgatp=0`, `hstatus.SPV=1` once during boot: PASS — `hext::init` (`xvisor/src/hal/arch/riscv/hext/mod.rs:52-62`) issues exactly four writes in the documented order, invoked once from the `_start` naked asm body (`xvisor/src/hal/arch/riscv/boot.rs:51`). Observed dump: `hstatus=0x200000080` confirms bit 7 set after init.
- [x] G-2: Expose typed H-ext CSR wrappers in `hal::arch::csr` like `write_stvec`: PASS — `xvisor/src/hal/arch/riscv/csr.rs:28..187` defines `write_hedeleg`, `read_hedeleg`, `write_hideleg`, `read_hideleg`, `write_hgatp`, `read_hgatp`, `read_hstatus`, `set_hstatus_spv`. Style mirrors the existing `write_stvec` (`unsafe fn`, `#[inline]`, `core::arch::asm!`, `options(nomem, nostack, preserves_flags)`).
- [x] G-3: `make hext-check` asserts each CSR reads back the expected value post-boot: PASS — `xvisor/Makefile:62-68` runs five `grep -E` assertions; observed exit code zero with all five matches (`make hext-check` succeeded under QEMU).
- [x] G-4: Missing `-cpu rv64,h=true` surfaces as a visible illegal-instruction trap: PASS by design — `hext::init`'s first `csrw 0x602` would trap on a CPU without H-ext; the trap dispatcher's default arm (`trap/mod.rs:79`) emits the trap log line and calls `terminate(HaltCode::Failure)`. Not exercised dynamically (the test rig always passes `-cpu rv64,h=true`), but the control flow is statically obvious.

### PLAN Constraints

- [x] C-1: `hext::init` runs before `rust_main`, invoked from `boot.rs` after `install_trap_vector`: PASS — `xvisor/src/hal/arch/riscv/boot.rs:47-56` shows the order `install_trap_vector` → `init_hext` → `rust_main` inside the `_start` naked asm. Implementation detail: the call is wrapped in an `unsafe extern "C" fn init_hext` trampoline (`boot.rs:134-136`) because `naked_asm!` cannot directly resolve a `sym crate::hal::arch::riscv::hext::init` path; functionally equivalent to a direct call.
- [x] C-2: `init` writes `hedeleg = HEDELEG`, `hideleg = HIDELEG`, `hgatp = HGATP`, then sets `hstatus.SPV`: PASS — `hext/mod.rs:56-61` enumerates the four operations in that exact order.
- [x] C-3: `hedeleg` is zero: every VS-mode exception exits to HS-mode so xvisor sees it: PASS — `expected::HEDELEG = 0` (`hext/mod.rs:34`); written via `write_hedeleg(0)` (`hext/mod.rs:57`); observed in QEMU stdout as `hext hedeleg=0x0`. EXECUTE-time correction propagated.
- [x] C-4: `hideleg` mask is exactly bits {2, 6, 10}; value `0x444`: PASS — `expected::HIDELEG = (1 << 2) | (1 << 6) | (1 << 10)` (`hext/mod.rs:37`) which is `0x444`; observed in stdout.
- [x] C-5: `hgatp` is written as zero; no G-stage translation this iteration: PASS — `expected::HGATP = 0` (`hext/mod.rs:40`); observed.
- [x] C-6: `set_hstatus_spv` is implemented as a single `csrrs 0x600, x0, t<reg>` op whose set-mask is exactly `1 << 7`: PASS — `csr.rs:181-185` matches the contract; the immediate `1usize << 7` is loaded into a `reg`-class operand, the destination is hardcoded `x0`. Static assert `const _: () = assert!(expected::HSTATUS_SPV == 1 << 7);` (`hext/mod.rs:27`) pins the two literals together.
- [x] C-7: H-ext CSR wrappers in `csr.rs` use numeric CSR addresses (0x600/0x602/0x603/0x680), not assembler mnemonics: PASS — grep for `csr[wr]+ +(hedeleg|hideleg|hgatp|hstatus)` returns no matches; only `csrw 0x602` / `csrr 0x602` / `csrw 0x603` / `csrr 0x603` / `csrw 0x680` / `csrr 0x680` / `csrr 0x600` / `csrrs x0, 0x600, …` appear.
- [x] C-8: `dump` emits exactly four lines, one per CSR, format `^xvisor: hext (hedeleg|hideleg|hgatp|hstatus)=0x[0-9a-f]+$`: PASS — `hext/mod.rs:81-84` emits exactly four `writeln!` calls in `hedeleg / hideleg / hgatp / hstatus` order; observed stdout matches the regex shape.
- [x] C-9: `rust_main` calls `hext::dump` after the existing banner line; banner regex unchanged: PASS — `main.rs:43-49` writeln-s the banner first, then calls `hext::dump()`. Banner format string unchanged.
- [x] C-10: H-ext setup runs unconditionally on every boot; no cargo feature gate: PASS — no `#[cfg(feature = "…")]` guards `hext::init` or `hext::dump`; `Cargo.toml` adds no new feature; `make hext-check` uses default features (`Makefile:62-63`).
- [x] C-11: `make hext-check` boots xvisor in QEMU, tees stdout to `/tmp/xvisor-hext.log`, and greps the five expected lines: PASS — `Makefile:62-68` defines `HEXT_LOG := /tmp/xvisor-hext.log`, tees `$(QEMU_SYSTEM) $(QEMU_FLAGS)` into it, and runs five `grep -E` calls (banner + four hext lines).
- [x] C-12: `make hext-check` exits non-zero if any of the five expected lines is missing or carries the wrong value: PASS — `Makefile:17` sets `SHELL := /bin/bash` and `.SHELLFLAGS := -e -o pipefail -c`; every `grep -E` runs unprefixed (no leading `-` to suppress failure), so the recipe aborts on the first non-matching grep.
- [x] C-13a: Unsafe blocks added by this feature live only in `hal/arch/riscv/{boot.rs, csr.rs, hext/mod.rs}`: PASS — grep finds new unsafe blocks only at `csr.rs:31/52/73/94/115/136/158/179`, `hext/mod.rs:56/71`, and `boot.rs:134` (the `unsafe extern "C" fn init_hext` trampoline). No new unsafe outside that set.
- [x] C-13b: Framework SPEC C-16's unsafe-block allowlist is extended by C-13a: PASS — see related-SPEC analysis above; the union of framework C-16 + trap C-15 + 03_PLAN C-13a covers every `unsafe` block in the tree.
- [x] C-14a: Missing `-cpu rv64,h=true` causes the first H-ext CSR write to raise illegal-instruction with `scause=0x2`: PASS by design — the first write is `csrw 0x602` in `write_hedeleg` (called from `hext::init`); absent H-ext, RISC-V hardware raises `scause=0x2` (Illegal Instruction). Static guarantee; not exercised dynamically.
- [x] C-14b: P1's trap dispatcher routes `scause=0x2` to `terminate(HaltCode::Failure)` after one log line: PASS — `trap/mod.rs:67-80` writeln-s the trap line then falls into the `_ => terminate(HaltCode::Failure)` default arm for any `Cause::Exception(x)` other than 3 (breakpoint). `cause=0x2` hits the default arm.
- [x] C-15: `hext::init` / `hext::dump` are arch-local; no cross-arch `hal::hext` re-export: PASS — `hal/mod.rs:11-13` re-exports only `arch` and `platform`; `hext` is reachable only via `hal::arch::hext::*` because `riscv::mod.rs:7` declares `pub mod hext;` without re-export through `hal/mod.rs`. The `loongarch/mod.rs` stub does not name `hext`.
- [x] C-16: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time: PASS — every new `pub fn` / `pub mod` / `pub const` carries a `///` block (`csr.rs:7..187`, `hext/mod.rs:29..67`); `make clippy` is green with `-D warnings` and the crate's `#![deny(missing_docs)]`.

## SPEC Drift

- [x] Modified feature SPECs have CHANGELOG entries: N/A — no feature SPEC was modified. `git status` and `git diff HEAD --stat .ark/specs/` confirm zero changes under `.ark/specs/`. SPEC promotion happens at commit time, not during EXECUTE.

## Findings

> Cross-cutting observations that don't map to a single seeded item. Each Finding has a Resolution; `/ark:commit` requires every Resolution to be non-PENDING.

## Severity Summary: 0 CRITICAL · 0 HIGH · 1 MEDIUM · 1 LOW
## Verification: build PASS · tests PASS (no-op, host harness not in scope) · lint PASS · format PASS · hext-check PASS · trap-test PASS (regression)

### V-001 PRD `[**Outcome**]` text still cites the pre-correction `hedeleg = 0xf00400`

- **Severity:** MEDIUM
- **Location:** `.ark/tasks/hext/PRD.md:15`
- **Problem:** The PRD's Outcome bullet specifies `hedeleg = 0xf00400 (causes 10, 20, 21, 22, 23)`. The EXECUTE-time correction (recorded in `03_PLAN.md` `## Log`, lines 19-32) inverted the design: `hedeleg = 0` is correct for a Type-1 hypervisor (every VS exception exits up to HS). Code, Makefile grep, `03_PLAN.md` Spec/Constraints, and the `expected::HEDELEG` const all reflect the corrected value. The PRD text alone was not retroactively updated, so it now describes a value the implementation deliberately does *not* produce.
- **Why it matters:** Future readers (or `/ark:design --revisit`) will see a conflict between PRD (`0xf00400`) and PLAN (`0`). The contract that wins is the PLAN's Spec, but the PRD is the user-authored entry point and risks misleading anyone who reads only PRD + code. This is a documentation-drift issue, not a functional defect — the implementation is correct.
- **Recommendation:** Either (a) amend the PRD Outcome bullet to read `hedeleg = 0x0` and add a one-line note "(corrected during EXECUTE; see `03_PLAN.md` ## Log)", or (b) leave the PRD as the historical-intent record and add a `[**Status**]` footnote pointing at the PLAN's `## Log`. The user-facing convention is to keep PRDs as the as-shipped contract, so (a) is the cleaner repair.
- **Resolution:** Resolved — took option (a): PRD Outcome bullet now reads `hedeleg = 0x0` with an inline pointer to `03_PLAN.md` `## Log` for the EXECUTE-time correction context.

### V-002 Under `trap-canary`, the post-`sret` `hstatus` dump no longer shows `SPV=1`

- **Severity:** LOW
- **Location:** `make trap-test` stdout (observed `hstatus=0x200000000`) vs `make hext-check` stdout (`hstatus=0x200000080`)
- **Problem:** When the trap-canary `ebreak` fires before the banner in `rust_main`, the trap-handler's `sret` clears `hstatus.SPV` per RISC-V H-ext semantics (SRET from HS-mode clears SPV). The subsequent `hext::dump` therefore prints `hstatus=0x200000000` (bit 33 only) instead of `0x200000080` (bit 33 + bit 7). Functionally this is correct hardware behavior, and the dump regex (`^xvisor: hext hstatus=0x[0-9a-f]+$`, C-8) still matches; `make trap-test` does not grep on the hext lines, only on the trap line + banner.
- **Why it matters:** It is a subtle invariant that a casual reader inspecting `trap-test`'s log might mistake for a bug ("why is SPV cleared?"). The clearing is the correct H-ext semantics, but the code has no comment naming the interaction, and a future contributor who runs `make trap-test` for an unrelated reason may file a phantom bug. No SPEC or PLAN constraint is violated.
- **Recommendation:** Add a one-line `//` comment near the trap-canary `ebreak` site (`xvisor/src/main.rs:35-41`) or in `hext/mod.rs::dump` noting that `sret` from HS-mode clears `hstatus.SPV` per the H-ext spec, so the dump line under `trap-canary` shows `SPV=0`. Optional; this is cosmetic documentation.
- **Resolution:** Resolved — added a doc-comment paragraph to `hext::dump` (`xvisor/src/hal/arch/riscv/hext/mod.rs`) noting that `sret` from HS-mode clears `hstatus.SPV`, so the trap-canary dump shows the bit cleared while `make hext-check`'s dump shows it set.

## Notes

- Re-verification commands run (all from `xvisor/`): `make fmt` (no-op after format), `cargo fmt --all -- --check` (clean), `make clippy` (green, `-D warnings`), `make build` (release, riscv64gc target), `make test` (no-op message), `make run` (banner + 4 hext lines), `make hext-check` (banner + 4 grep matches), `make trap-test` (trap line + banner present — regression PASS).
- File sizes: `boot.rs` 143 lines, `csr.rs` 187 lines, `hext/mod.rs` 85 lines, `trap/mod.rs` 95 lines, `main.rs` 59 lines — all comfortably under the 800-line ceiling and within the project's existing norm.
- Every new `unsafe { … }` block carries a paired `// SAFETY:` comment; total of 15 new unsafe blocks across `csr.rs` (9), `hext/mod.rs` (2), and `boot.rs` (4 — `_start`, `clear_bss`, `arch_setup`, `install_trap_vector` retained, plus the new `init_hext` trampoline). All justified.
- No `.unwrap()` / `.expect()` calls in production code; consistent with the framework's deliberate avoidance.
- The `unsafe extern "C" fn init_hext` trampoline (`boot.rs:134-136`) is the smallest necessary glue to satisfy `naked_asm!`'s `sym <fn>` resolution; the unsafe attribute is required because `extern "C"` functions called from a naked asm body inherit the naked-context's unsafety obligations. Functionally a single `hext::init();` call.
- T-2 in `03_PLAN.md:202` makes the inversion correction explicit and adds the QEMU-WARL note as additional safety net. The `## Log` Changed entry on lines 26-27 captures the same content. Internally consistent.
- The static assert in `hext/mod.rs:27` is good defensive engineering: it makes a drift between `expected::HSTATUS_SPV` and the hardcoded `1 << 7` in `set_hstatus_spv` a compile error, which is the right tier for a load-bearing invariant.
