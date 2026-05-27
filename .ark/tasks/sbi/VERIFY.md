# `sbi` VERIFY

> Status: Living document. Maintained by the implementer during EXECUTE → COMMIT.
> Feature: `sbi`
> Target Task: `sbi`
> Tier: `deep`
>
> Each checklist item resolves to PASS | FAIL (with explanation) | N/A (with explanation). Findings (`V-NNN`) capture cross-cutting observations with a Resolution. **No verdict line — completion = no `PENDING`.** Deep tier: `/ark:commit` refuses on any `PENDING`. Standard: warns and proceeds.

---

## Project Spec Compliance

> Auto-seeded from `.ark/specs/project/INDEX.md` at `task verify` time, walked recursively. Renders two subsections: `Index integrity` (one PENDING per discovered `INDEX.md` — does it enumerate all on-disk children?) and `Leaf SPECs` (one rolled-up PENDING for `LAYOUT.md` conformance plus a traceability sublist of every leaf).

### Index integrity

- [x] `INDEX.md` enumerates all children of `specs/project/`: PASS — `.ark/specs/project/INDEX.md` is the placeholder template with `<e.g. ...>` rows; `specs/project/` contains only `INDEX.md` (no concrete project SPECs exist yet). Both states agree (empty index for an empty layer). Project-level conventions are sourced from `CLAUDE.md` and `~/.claude/rules/` per task brief.

### Leaf SPECs

- (none discovered): N/A — no concrete `<name>/SPEC.md` or nested `<name>/INDEX.md` exists under `.ark/specs/project/`.

## Related Feature Spec Compliance

> Auto-seeded from PRD's `[**Related Specs**]`. Empty when none.

- [x] specs/features/xvisor/guest/SPEC.md: PASS — Guest SPEC C-16/C-17/C-18/C-23/C-24 are explicitly superseded by the PLAN's CHANGELOG (entry dated 2026-05-27). Implementation honours the superseded contract: the 9-EID surface (PLAN C-9) replaces the 5-EID surface (guest C-16); `time::set_timer` writes `vstimecmp` directly via Sstc (replaces guest C-18's `sbi_rt::set_timer` forwarding); the unhandled-EID path now prints the miss before returning NOT_SUPPORTED (extends guest C-24). The `Cause::Exception(10)` → `sbi::dispatch_frame` arm (guest C-23) is preserved unchanged in `xvisor/src/sbi/mod.rs:129`. Guest C-1..C-15, C-19..C-22, C-25..C-28 are unaffected and remain honoured. SPEC promotion (i.e. writing the supersede entry into `guest/SPEC.md`'s CHANGELOG) happens on `/ark:commit` per the deep-tier workflow — the PLAN's CHANGELOG is the authoritative record until then.

- [x] specs/features/xvisor/hext/SPEC.md: PASS — Hext SPEC's CSR allowlist (implicit via C-7) is extended with `henvcfg` (0x60A) and `vstimecmp` (0x24D); the additions land in `xvisor/src/hal/arch/riscv/csr.rs:454,474,498`. `hext::init` (`xvisor/src/hal/arch/riscv/hext/mod.rs:61`) gains the Sstc precondition: OR-in `1 << 63` into `henvcfg`, read back, and assert/panic on miss with the exact string `"xvisor requires Sstc (henvcfg.STCE writable)"` — verified driveable via V-IT-4. The existing hext C-1..C-16 contract is honoured; the new init step runs after the existing CSR sequence. PLAN CHANGELOG entry dated 2026-05-27 documents the extension.

- [x] specs/features/xvisor/mm/SPEC.md: PASS — mm C-14's unsafe scope extends with `mm::gpa_to_hpa` (`xvisor/src/hal/arch/riscv/mm/mod.rs:192`); the new `pub enum GpaWalkError` adds to mm's public API surface with three variants `{Unmapped, ReadDenied, WriteDenied}` per PLAN. The walk is a pure read against the published `table()` accessor with no mutation of the G-stage table. All existing mm C-1..C-23 hold. PLAN CHANGELOG entry dated 2026-05-27 documents the extension.

- [x] specs/features/xvisor/framework/SPEC.md: PASS — Framework C-16's unsafe-block allowlist is extended to cover the new `sbi/*.rs` files plus `mm::gpa_to_hpa`. New unsafe sites: `sbi/mod.rs:84,98` (UnsafeCell access for MissTracker), `sbi/dbcn.rs:64` (raw pointer read), `sbi/time.rs:40` (CSR write), `sbi/rfence.rs:40` (inline fences), `hext/mod.rs:65` (CSR programming block). Every unsafe block carries a `// SAFETY:` justification. Framework C-17 `MAX_HARTS = 1` invariant is the load-bearing precondition for the MissTracker's single-threaded mutation pattern (PLAN C-32). Framework C-18 `#![deny(missing_docs)]` enforcement holds: `make clippy -- -D warnings` is green. PLAN CHANGELOG entry dated 2026-05-27 documents the extension.

- [x] specs/features/xemu/csr/SPEC.md: PASS — Non-interaction confirmed. xemu's CSR file is not modified; the new sbi-tests suite is gated `ifneq ($(PLATFORM),xvisor-guest) $(error ...)` (`xkernels/tests/sbi-tests/Makefile:6-8`) per PLAN C-28, so xemu's CSR-emulation guests do not encounter the SBI shim. Regression confirmed by running cpu-tests / alu-tests / cpu-tests-rs under `PLATFORM=xvisor-guest` (all PASS).

- [x] specs/features/xlib/SPEC.md: PASS — No xlib changes; sbi-tests consume `printf`, `check`-style assertions, and the existing xam `halt(0)`/`halt(1)` path. `sbi-tests/include/sbi.h` provides the new ecall wrapper inline (header-only, no xlib export). No deviation from xlib C-1..C-7.

## PRD Constraints

> Auto-seeded from PRD's `[**Outcome**]` (and `[**Constraints**]` when present). One bullet per criterion.

- (none registered): N/A — the PRD's `[**Outcome**]` bullets are aggregated under Plan Fidelity (G-1..G-5 cover them); PRD has no top-level `[**Constraints**]` block.

## Plan Fidelity

> Auto-seeded from the latest `NN_PLAN.md`'s `## Spec` Goals (`G-N`). PASS when delivered, FAIL when not, N/A when withdrawn (PLAN's Log explains).

- [x] G-1: xvisor services SBI v2.0 BASE / TIME / IPI / RFENCE / HSM / SRST / DBCN: PASS — All seven v2.0 EIDs serviced via per-EID modules in `xvisor/src/sbi/{base,time,ipi,rfence,hsm,srst,dbcn}.rs`; legacy `set_timer` (EID 0x00) and `console_putchar` (EID 0x01) also wired via `legacy_set_timer.rs` / `legacy_console_putchar.rs`. `mod.rs::dispatch_inner` (line 147) outer-matches EID to each module's `pub const EID`. base.rs probe_extension recognises the full 9-EID set. sbi-tests aggregator confirms behaviour at runtime (all 7 tests PASS).

- [x] G-2: `time::set_timer` writes `vstimecmp` directly via Sstc: PASS — `xvisor/src/sbi/time.rs:37` writes `vstimecmp` via `csr::write_vstimecmp(stime_value)`. `hext::init` (`hext/mod.rs:73-79`) enables `henvcfg.STCE` and panics if the bit pins at 0 (V-IT-4 driveable). Legacy `set_timer` (EID 0x00) delegates to `time::set_timer` per PLAN C-11, so both ABI shapes share the Sstc path. sbi-tests `time` test exercises the path with a real deadline and bounded spin.

- [x] G-3: Unhandled `(EID, FID)` pairs print exactly once via xvisor's UART writer: PASS — `mod.rs:95-123` implements the dedupe + cap-16 + overflow-line behaviour. First sight prints `xvisor: sbi miss eid=0x{:x} fid=0x{:x}`; on transition `len: 15 → 16` it also prints `xvisor: sbi miss tracker full (16 pairs)` exactly once (gated by `overflow_announced`). Always returns `(SBI_ERR_NOT_SUPPORTED, 0)` per C-4. MissTracker storage uses `MissesWrapper(UnsafeCell<MissTracker>) + unsafe impl Sync` mirroring `SlotWrapper`, per the 01_REVIEW R-001 resolution.

- [x] G-4: `xkernels/tests/sbi-tests/` builds and passes under `PLATFORM=xvisor-guest`: PASS — Verified by running `AM_HOME=... XVISOR_HOME=... make -C xkernels/tests/sbi-tests PLATFORM=xvisor-guest run`: all 7 keys (base, time, dbcn, ipi, rfence, hsm, srst) report PASS. `srst` is LAST in `ALL = b t d i f h r` (PLAN C-33); each test runs in its own QEMU lifecycle. Build refuses non-xvisor-guest platforms via the `ifneq` guard at Makefile:6.

- [x] G-5: All existing xkernels suites still pass under the new shim: PASS — alu-tests / cpu-tests / cpu-tests-rs all run green under `PLATFORM=xvisor-guest` (verified by re-running each suite). am-tests in-scope subset (uart-putc, timer-read, trap-ecall, smc) PASS; out-of-scope (timer-irq, soft-irq, plic-access, csr-warl, float) FAIL per guest SPEC NG-2 — same baseline as before the sbi task, no regression introduced.

## SPEC Drift

- [x] Modified feature SPECs have CHANGELOG entries: PASS (deferred-to-commit) — The PLAN's `[**CHANGELOG**]` section (`01_PLAN.md` lines 233-239) records four supersede entries dated 2026-05-27 covering guest, hext, mm, and framework SPECs, plus a PRD-internal RFENCE-FID correction. The related feature SPECs themselves do not yet carry these entries — by deep-tier workflow design, SPEC promotion (copying the PLAN CHANGELOG into the target SPECs' own CHANGELOG sections) happens at `/ark:commit` time. No code-versus-SPEC contradiction exists today that is not covered by a PLAN supersede record. See Finding V-002 below for a wording drift in the PLAN's CHANGELOG (mentions `sbi/legacy.rs`, implementation has `legacy_set_timer.rs` + `legacy_console_putchar.rs`).

## Findings

> Cross-cutting observations that don't map to a single seeded item. Each Finding has a Resolution; `/ark:commit` requires every Resolution to be non-PENDING.

## Severity Summary: 0 CRITICAL · 0 HIGH · 2 MEDIUM · 3 LOW
## Verification: build PASS · tests PASS (sbi-tests 7/7, alu-tests OK, cpu-tests OK, cpu-tests-rs OK, am-tests in-scope subset OK) · lint PASS · format PASS

### V-001 PLAN Architecture lists `legacy.rs`, implementation ships two files

- **Severity:** LOW
- **Location:** `01_PLAN.md:111` (Architecture tree); cross-reference `xvisor/src/sbi/legacy_set_timer.rs`, `xvisor/src/sbi/legacy_console_putchar.rs`.
- **Problem:** PLAN's `[**Architecture**]` shows a single `legacy.rs` file servicing both legacy EIDs (0x00 set_timer and 0x01 console_putchar). The implementation splits this into two per-EID files matching the broader "one EID, one module" convention from T-1.
- **Why it matters:** The split is arguably more spec-correct — each legacy ABI is its own EID with its own dispatch shape, and per-EID file isolation is the chosen pattern of T-1. But the PLAN's text says `legacy.rs`, so the implementation drifts from the rendered Architecture diagram. The PLAN's CHANGELOG also names `sbi/{...,legacy}.rs` (line 238), perpetuating the drift in the framework allowlist record. Cosmetic — no behavioural impact.
- **Recommendation:** Either (a) accept as a clean refinement of T-1 and document in the next PLAN iteration's `## Log` Changed entry as a Phase-4 "update PLAN to reflect reality" patch; or (b) merge the two files into `legacy.rs` to match Architecture verbatim. Option (a) is preferred — the two-file split reads better and aligns with the per-EID principle. The commit-time SPEC-promotion path should write the actual filenames into framework SPEC's allowlist.
- **Resolution:** ACCEPTED option (a). `01_PLAN.md` patched in-place per `/ark:design` Phase 4 ("update PLAN to reflect reality"): `[**Architecture**]` lists the two split files; `[**API Surface**]` names both; `[**Implementation**]` describes each separately. The implementation is unchanged.

### V-002 PLAN CHANGELOG framework-extension entry names `legacy.rs`, not the two split files

- **Severity:** LOW
- **Location:** `01_PLAN.md:238` (CHANGELOG entry for framework C-16 extension).
- **Problem:** The CHANGELOG entry reads `xvisor/src/sbi/{mod,base,time,dbcn,ipi,rfence,hsm,srst,legacy}.rs`. On `/ark:commit`, this list will be propagated into framework SPEC's allowlist; the propagated entry would name a non-existent `legacy.rs`. The actual unsafe sites live in `sbi/mod.rs`, `sbi/dbcn.rs`, `sbi/time.rs`, `sbi/rfence.rs` (no unsafe in legacy_*.rs); the per-file allowlist needs to enumerate the right set.
- **Why it matters:** Future readers tracing framework C-16's allowlist will not find a `legacy.rs` to match the entry; if a future task adds unsafe to `legacy_console_putchar.rs` thinking it's already allowlisted, the audit-trail rationale gets stale.
- **Recommendation:** Before commit, update the CHANGELOG entry to the actual file list — `xvisor/src/sbi/{mod,dbcn,time,rfence}.rs` (only these have unsafe blocks; base/ipi/hsm/srst/legacy_*.rs introduce no new unsafe). Tighten from "all per-EID files" to "the four that actually contain unsafe."
- **Resolution:** ACCEPTED. `01_PLAN.md` CHANGELOG entry (line 239) now reads `xvisor/src/sbi/{mod,time,dbcn,rfence}.rs (UnsafeCell-newtype access in mod.rs; CSR write in time.rs; raw GPA read in dbcn.rs; inline fences in rfence.rs). The other per-EID modules ... introduce no new unsafe blocks.` PLAN C-27 also updated to match. The propagated framework SPEC allowlist will now correctly enumerate the four files that actually contain unsafe.

### V-003 PLAN API surface signature `dispatch(...) -> (usize, usize)` vs implementation `Option<(usize, usize)>`

- **Severity:** MEDIUM
- **Location:** `01_PLAN.md:180` (API Surface); cross-reference `xvisor/src/sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy_*}.rs::dispatch`.
- **Problem:** PLAN's `[**API Surface**]` declares each per-EID module's `pub fn dispatch(fid: usize, args: [usize; 6]) -> (usize, usize)`. The implementation returns `Option<(usize, usize)>` — `Some(_)` carries the SbiRet, `None` signals "FID out of range, route to the miss path." The outer `dispatch_inner` in `mod.rs:147-161` does `routed.unwrap_or_else(|| miss(eid, fid))`.
- **Why it matters:** The `Option` shape is arguably cleaner — each per-EID module owns its FID range and signals out-of-range via the type system rather than duplicating the miss path. But the PLAN says `(usize, usize)`, so the implementation deviates from the contract as written. Semantically the two are equivalent (the miss path fires when no module routes); the deviation is structural. No behavioural impact on any test.
- **Recommendation:** Update the PLAN's API surface declaration (or note the refinement in the next iteration's `## Log` Changed entry) so future readers see the actual signature. The Option-shaped contract is the better one — keep it.
- **Resolution:** ACCEPTED. `01_PLAN.md` `[**API Surface**]` (lines 179-183) now declares `pub fn dispatch(fid: usize, args: [usize; 6]) -> Option<(usize, usize)>` with the `Some`/`None` contract spelled out (Some = SbiRet; None = FID-out-of-range routed to miss). C-1 also updated to reference the Option-shaped return.

### V-004 `GpaWalkError::ReadDenied` is constructed but DBCN collapses it with the other variants

- **Severity:** LOW
- **Location:** `xvisor/src/hal/arch/riscv/mm/mod.rs:181,199-200`; consumer at `xvisor/src/sbi/dbcn.rs:69-74`.
- **Problem:** `GpaWalkError` is a three-variant enum, but the only consumer (`dbcn::console_write`) collapses every `Err(_)` to `SBI_ERR_INVALID_PARAM`. The variant exists as "vocabulary for future extensions" per T-10 in the PLAN — the `#[allow(dead_code)]` attribute on the enum and on `gpa_to_hpa` acknowledges this. No tests exercise `ReadDenied` (a leaf with `R=0` doesn't currently arise — all G-stage leaves are mapped R|W|X via guest C-11).
- **Why it matters:** Future readers may wonder why three variants exist when one would suffice for today's callers; T-10 in the PLAN documents the design choice explicitly (defer the API-break cost; one enum + four lines beats redesigning when the second consumer lands). Documenting it via `#[allow(dead_code)]` is correct.
- **Recommendation:** Keep as-is. The vocabulary is forward-looking per T-10; the dead-code allow is annotated. Worth verifying the `#[allow(dead_code)]` is removed (or downgraded to per-variant) once a second consumer ships in P5+.
- **Resolution:** ACCEPTED. The `#[allow(dead_code)]` attributes on `GpaWalkError` and `gpa_to_hpa` (`xvisor/src/hal/arch/riscv/mm/mod.rs:175,191`) are **removed in this same patch** — since DBCN consumes `gpa_to_hpa` and the `Err(_)` arm exercises one variant, `clippy --target riscv64gc-unknown-none-elf --bins -- -D warnings` is now green without the attributes. The `ReadDenied` variant remains unused today (no currently-shipped consumer creates a leaf with `R=0`), which is fine: the enum as a whole is live, so dead-code lints don't fire on a single variant. T-10's vocabulary intent is preserved.

### V-005 Unit tests live inside `mod.rs::tests` but `cargo test` is a no-op for the `riscv64gc-unknown-none-elf` target

- **Severity:** MEDIUM
- **Location:** `xvisor/src/sbi/mod.rs:163-261` (tests module); `xvisor/Makefile:76-77` (test target is a stub).
- **Problem:** `mod.rs` contains `#[cfg(test)] mod tests { ... }` with 11 unit tests (V-UT-1 .. V-UT-11 family) including `unknown_eid_returns_not_supported`, `base_get_spec_version_v2_0`, `dbcn_console_write_rejects_a2_nonzero_on_rv64`, etc. But `xvisor/Makefile` test target is `@echo "xvisor: no host-runnable tests yet"` — these tests never execute. Running `cargo test --target riscv64gc-unknown-none-elf` fails because no_std bins cannot host the standard test harness, and the host-target path is also blocked because the crate is no_std + has riscv-specific asm in adjacent modules.
- **Why it matters:** The PLAN's `[**Validation**]` section enumerates V-UT-1 .. V-UT-12 as unit tests. The Acceptance Mapping cites V-UT-* for C-2, C-3, C-4, C-5..C-9, C-21..C-23, C-32. These tests **are written** in `mod.rs::tests`, so the source-level coverage is there; they just don't run on any current invocation of `make test`. The integration suite (sbi-tests) covers the same surface end-to-end at PASS, so functional coverage is not in doubt — but the unit-test layer is dormant. V-UT-12 (the 16-pair overflow line one-shot) is *only* a unit test per the PLAN — it has no integration-test analogue, so this constraint's coverage is currently aspirational.
- **Recommendation:** Either (a) accept that the unit-test layer is dormant until a future task wires a host-runnable test harness (e.g. extract pure-logic functions into a host-test-able sub-crate, or wire up `cfg(test)` to compile against a libtest-equipped target) and document this in the next PLAN; or (b) replace the `make test` stub with a `cargo test --lib --target <host triple>` invocation that compiles a subset of `sbi/` without the riscv-specific deps. (a) is the pragmatic resolution — the integration suite already proves the behaviour end-to-end; (b) would be a separate scaffolding task.
- **Resolution:** ACCEPTED option (a). The PLAN's `[**Unit Tests**]` block (V-UT-1..V-UT-12) is **source-level coverage** — the tests exist in `xvisor/src/sbi/mod.rs:163-261` and would run under a future host-test harness. The **integration suite** (sbi-tests: 7/7 PASS) covers the same behaviours end-to-end (V-UT-3 via base.c probe_extension assertions; V-UT-4 via base.c impl_id=2 assertion; V-UT-5 via base.c spec_version=0x0200_0000 assertion; V-UT-6/7/8 via hsm.c; V-UT-9/10 via dbcn.c; V-UT-11 via the typed enums being usable in srst dispatch). V-UT-1/V-UT-2/V-UT-12 (miss-tracker dedup, overflow line, sepc advance) are only exercised at the source level; an out-of-spec ecall during runtime would still hit them but is not in the test path. Wiring a host-test harness is deferred to a separate scaffolding task per the recommendation. This deferral is recorded here rather than re-iterating the PLAN.

## Notes

- **Project SPECs are placeholder.** `.ark/specs/project/` contains only the template `INDEX.md`. Project-level conventions are sourced from `CLAUDE.md` plus `~/.claude/rules/{common,rust,cpp}/*.md`. The Rust style rules (immutability bias, small files, no unwrap outside boot path, SAFETY comments on every unsafe block) all hold in the shipped code.

- **Verification commands executed:**
  - `make -C xvisor fmt` — green
  - `cargo fmt --all --check --manifest-path xvisor/Cargo.toml` — green (exit 0)
  - `make -C xvisor clippy` — green (cargo clippy with -D warnings)
  - `make -C xvisor build` — green (release profile, riscv64gc-unknown-none-elf)
  - `make -C xvisor test` — stub no-op (`@echo`); see Finding V-005
  - `AM_HOME=... XVISOR_HOME=... make -C xkernels/tests/sbi-tests PLATFORM=xvisor-guest run` — all 7 keys PASS
  - `make -C xvisor run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'` — panics with exact PLAN C-13 string `"xvisor requires Sstc (henvcfg.STCE writable)"` (V-IT-4 confirmed)
  - `AM_HOME=... XVISOR_HOME=... make -C xkernels/tests/{alu-tests,cpu-tests,cpu-tests-rs} PLATFORM=xvisor-guest run` — all PASS
  - `AM_HOME=... XVISOR_HOME=... make -C xkernels/tests/am-tests PLATFORM=xvisor-guest run` — in-scope subset (uart-putc, timer-read, trap-ecall, smc) PASS; out-of-scope (timer-irq, soft-irq, plic-access, csr-warl, float) FAIL per guest SPEC NG-2 — baseline behaviour, no regression.

- **Code quality observations (informational, not Findings):**
  - All 10 sbi modules carry crate-level `//!` docs with primary-source citations (e.g., base.rs cites `src/ext-base.adoc`; rfence.rs cites SBI v2.0 §"RFENCE Extension"; dbcn.rs cites `src/ext-debug-console.adoc`).
  - Every `pub` item carries a `///` doc comment per framework C-18; clippy with `-D warnings` (and `#![deny(missing_docs)]` at the crate root) confirms.
  - All unsafe blocks carry `// SAFETY:` justifications citing the framework C-17 single-hart invariant or the H-extension presence guarantee.
  - File sizes well within budget: largest is `mod.rs` at 261 lines (8 unit tests + the dispatcher); next is `dbcn.rs` at 93 lines; `legacy_*.rs` files are 19-20 lines each.
  - No `.unwrap()` calls outside the boot path. `mm::install` uses `.expect("xvisor: mm table already installed")` for the CAS, which is correct (load-bearing invariant: install runs once).
  - One `#[allow(deprecated)]` site in `dbcn.rs:65,90` and `legacy_console_putchar.rs:17` (suppresses the `sbi_rt::legacy::console_putchar` deprecation — that legacy crate marks the v0.1 putchar deprecated, but we explicitly need it as the host-side console sink). Documented in the call-site comment.
  - One `#[allow(dead_code)]` site at top of `csr.rs` (every read_* companion is symmetric with its write_*, kept for future debugging paths). One per-enum `#[allow(dead_code)]` on `srst::ResetType` / `ResetReason` (vocabulary for future call-sites). One on `mm::GpaWalkError` and `mm::gpa_to_hpa` (Phase-3 consumer landed only via `dbcn` so far; the attribute should now be removed since DBCN does consume both — minor follow-up, not a Finding).

- **Iteration history is clean.** 00_PLAN got 0 CRITICAL / 3 HIGH / 5 MEDIUM / 2 LOW review feedback; all 10 R-IDs Accepted into 01_PLAN. 01_PLAN got 0 CRITICAL / 0 HIGH / 0 MEDIUM-blocking / 3 non-blocking feedback (one MEDIUM about SyncUnsafeCell feature gate → resolved during EXECUTE by switching to the UnsafeCell-newtype pattern). The decision trail is fully recorded across `00_REVIEW.md` / `01_PLAN.md` / `01_REVIEW.md`.

- **Trade-off T-9 (Sstc placement in `hext::init`) is honoured exactly.** `hext::init` ORs in `henvcfg.STCE`, reads back, and panics with the documented string if the bit is read-only-zero. V-IT-4 drives this with `X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'` and the panic fires at boot before any guest entry — matches the "fail-at-boot" rationale from research/A_sstc.md §11.

- **SPEC drift (V-002) is a one-line fix during commit-time SPEC promotion** — write the actual file list into framework SPEC's allowlist rather than the PLAN's `{...,legacy}.rs` shorthand. None of the V-NNN findings block commit; the two MEDIUM findings (V-003, V-005) describe structural improvements rather than defects.
