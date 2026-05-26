# `guest` REVIEW `00`

> Status: Open
> Feature: `guest`
> Iteration: `00`
> Owner: Reviewer
> Target Plan: `00_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: `0`
- Non-blocking: `10`

## Summary

The PLAN is technically sound and well-aligned with the research, with sane SBI / VS-mode / G-stage choices that follow `riscv-hypervisor`'s minimum-viable shape. However, several substantive issues need a re-plan pass before EXECUTE: V-IT-3 over-promises `trap-ecall PASS` and `uart-putc PASS` against am-tests whose ABI is M-mode-specific (the existing test framework writes `mcause`/`mepc`, init_trap programs `mtvec` — these cannot work under VS-mode without xam-level changes the PLAN does not own); the guest-tests suite's `hext-dump` / `mm-dump` cannot validate xvisor's host-side CSR posture because VS-mode only sees shadow VS-CSRs (a real coverage regression from the deleted `hext-check`/`mm-check`); `mm::map_range_4k` cannot mutate the table published by the existing mm SPEC without a supersede that the PLAN does not declare; several Constraint items embed *why* or are procedure-shaped, and the 37-constraint surface is over-large. No CRITICAL findings — the architecture is correct and no SPEC contradictions exist *if* the supersedes are declared explicitly; the re-plan is to scope V-IT-3 honestly, fix the regression-coverage story, declare the mm-API supersede, and tighten Spec discipline.

---

## Findings

### R-001 `V-IT-3 promises am-tests passes that the test ABI forbids`

- **Severity:** HIGH
- **Section:** `## Validation` / `V-IT-3` plus `[**Outcome**]` PRD bullet "every X in {am-tests,...}"
- **Problem:** `xkernels/tests/am-tests/include/test.h:42-52` defines `TrapFrame { ... unsigned long mepc; unsigned long mcause; }` and `init_trap` programs `mtvec` (see `xam/xhal/src/platform/xemu/trap.rs:59` — `csrw mtvec, ...`). The `trap-ecall.c:6-8` handler asserts `tf->mcause == 11` (EcallFromM) and writes `tf->mepc += 4`. Under `PLATFORM=xvisor-guest`, the guest runs in VS-mode: it cannot write `mtvec` (M-mode CSR — would trap as illegal-instruction), an `ecall` from VS-mode produces `scause = 10` (not `mcause = 11`), and the field names `mepc`/`mcause` would have to be type-punned to hold S-mode `sepc`/`scause`. The PLAN's C-5 correctly specifies S-mode trap entry inside the xvisor-guest xam platform, but the existing am-tests' `TrapFrame` ABI is M-mode-named throughout. V-IT-3 therefore cannot pass `trap-ecall` as the test is written today. The PLAN owns neither the test source nor the test framework's TrapFrame layout.
- **Why it matters:** V-IT-3 is the load-bearing acceptance test for G-1 (per `## Acceptance Mapping`), G-4, and Constraints C-1/C-2/C-4/C-5/C-18. If V-IT-3 cannot be satisfied without xam-side test changes the PLAN does not call out, EXECUTE will discover this mid-implementation and either silently mutate am-tests (against project memory `feedback_test_integrity.md`), or re-plan reactively. Same issue applies in principle to `csr-warl` (M-mode CSRs — correctly tagged `KNOWN_FAIL` by the PLAN) but the PLAN miscategorises `trap-ecall` as `PASS`.
- **Recommendation:** In the next iteration's `## Spec`, replace V-IT-3's `trap-ecall PASS` with one of: (i) `trap-ecall KNOWN_FAIL` (M-mode ABI; not portable to VS-mode without test redesign) — minimum disruption; (ii) explicitly scope an am-tests TrapFrame/handler rename (`mcause`→`cause`, `mepc`→`epc`, drop `init_trap` mtvec write under xvisor-guest) as a dedicated Constraint in this task; (iii) have the xvisor-guest xam platform's `init_trap` route VS-ecall (`scause=10`) into the existing handler with `mcause` field overloaded to hold `scause` — least credible but preserves the test surface. Whichever is chosen, the Acceptance Mapping row for G-1 must update, and a Constraint must pin the chosen behavior.

### R-002 `mm::map_range_4k vs. mm SPEC's single-writer-by-construction publish`

- **Severity:** HIGH
- **Section:** `## Spec` / `[**Constraints**]` C-15 plus `## API Surface` `mm::map_range_4k`
- **Problem:** The `xvisor/mm` SPEC C-20 declares: "Global slot is `UnsafeCell<Option<GStageTable>>` paired with `AtomicPtr<GStageTable>`; install CASes from null." `mm/mod.rs:122` exposes `pub fn table() -> Option<&'static GStageTable>` — *immutable* `&'static`. mm `gstage::GStageTable::map_4k` takes `&mut self`. This PLAN's C-15 says: "`mm::map_range_4k` populates the *same* `GStageTable` published by `mm::install`; the hyp-identity mapping installed in `mm::init` remains intact." After `install`, the only public path to the table is `mm::table() -> Option<&'static GStageTable>` — which cannot return `&mut`. There is no published path from `&GStageTable` → `&mut GStageTable` without `unsafe` casts that violate the mm SPEC's "single-writer-by-construction" contract. The PLAN's `## Log` is "None in 00_PLAN" — no supersede declared for the immutable `table()` accessor.
- **Why it matters:** This is the mandatory-rejection-trigger candidate flagged in the brief ("HIGH if SPEC promoted that contradicts existing SPEC without explicit Removed/Changed Log entry"). EXECUTE will be unable to call `map_range_4k` against the published table without either (a) adding `pub fn table_mut() -> Option<&'static mut GStageTable>` (mm SPEC change), (b) reordering Zone::create_default to run before `mm::install` (changes mm SPEC C-1 "init runs once during boot ... installs the table"), or (c) carrying a separate `static mut TABLE_GUEST: GStageTable` and walking two tables (changes the data model). None of these is declared.
- **Recommendation:** Pick one explicitly. Recommended: (b) — `mm::init` builds the hyp identity but does *not* call `install`; `Zone::create_default` calls `mm::map_range_4k` on the still-`&mut` table and *then* calls `mm::install`. Add a `## Log` entry: "Changed: mm SPEC C-1 — `mm::init` no longer calls `install`; publication is moved to `Zone::create_default` after guest mappings are added. Rationale: G-stage table mutation after publication violates `AtomicPtr` single-writer invariant; delay publication to once-only." This is also the smallest mm-API surface change.

### R-003 `Deleting hext-check / mm-check creates a real regression-coverage gap`

- **Severity:** HIGH
- **Section:** `## Spec` / Constraints C-28 + C-30; PRD `[**Related Specs**]` hext + mm bullets
- **Problem:** `make hext-check` (hext SPEC C-11/C-12) asserts `hedeleg=0x0`, `hideleg=0x444`, `hgatp_ppn`, `hstatus.SPV`. `make mm-check` (mm SPEC C-16/C-17/C-21) asserts `hgatp_ppn == root_ppn` via grep back-reference. These are *host-side* (HS-mode) assertions — they grep xvisor's own boot-time UART dumps of actually-programmed CSRs. The PLAN proposes deleting both targets in favor of `xkernels/tests/guest-tests/hext-dump` and `mm-dump`. But those guests run in VS-mode and read **VS-CSRs**, which are shadow registers — by design, the guest sees its own VS view, not the host's hedeleg/hideleg/hgatp/hstatus.SPV. The guest cannot read `hedeleg` at all (attempting to from VS-mode raises illegal-instruction, which gets delegated). `mm-dump.c` walking its own page table prints `vsatp` (zero this iteration per C-21) — telling us nothing about xvisor's `hgatp`. The new guest-tests cannot replace the deleted host-side checks; the assertions migrate from "verifies xvisor programmed CSRs correctly" to "verifies guest sees the VS-shadow defaults", a different (much weaker) property.
- **Why it matters:** Regression mechanism for P2 (hext) and P2-mm is silently weakened. If a future change miswrites `hedeleg`, the new guest-tests will not catch it because the guest doesn't see it; the user only finds out when an unrelated guest workload misbehaves. The PRD frames the replacement as "supersede" but it's actually a coverage *deletion*. mm SPEC C-21 ("dump prints hgatp_ppn; mm-check asserts byte-identity via paste+grep -E back-reference") becomes unverifiable post-deletion.
- **Recommendation:** Either (i) keep `hext-check` and `mm-check` Makefile targets — they don't conflict with the `X_GUEST` entry, they boot a known guest (e.g. `banner.bin`) and grep host-side log lines that xvisor emits *during boot before VS-mode entry* — only delete `trap-test` (whose canary semantics genuinely transfer to `trap-canary.c` per the PLAN); OR (ii) re-architect the guest-tests as round-trip probes: `hext-dump` issues a custom SBI EID asking xvisor to dump its host-side CSRs; xvisor reads hedeleg/hideleg/hgatp and returns them in a0/a1; the guest then prints them. Option (i) is minimum-disruption. Option (ii) adds one custom EID outside the 5-EID surface in C-16. Choose one explicitly in `## Spec`; add the corresponding Constraint.

### R-004 `Spec not self-contained for cross-SPEC supersedes`

- **Severity:** HIGH
- **Section:** `## Spec` / `[**Constraints**]` C-32, C-34; `## Log` "None in 00_PLAN"
- **Problem:** C-32 reads "framework C-16 + trap C-15 + hext C-13 + mm C-14 are extended" — referencing external SPEC IDs without restating them. C-34 says "framework SPEC's banner emission ... is removed from `rust_main`" — this is a supersede of framework SPEC's C-19 (banner regex) but no `## Log` entry declares it; `## Log` is empty ("None in 00_PLAN"). When this PLAN's `## Spec` is promoted to `specs/features/xvisor/guest/SPEC.md`, future readers will be unable to determine what was changed in the upstream SPECs. Mandatory-rejection rule per the review brief: HIGH if `## Spec` references prior SPECs rather than restating in full, and the PLAN's promoted SPEC must be self-contained.
- **Why it matters:** The whole point of feature-SPEC promotion is durable single-file documents. Without restated text and explicit Log entries, the next reviewer cannot tell whether C-32's "extended" means "appended to" or "rewrote", and the framework C-19 banner regex remains a live test target with no record of being removed.
- **Recommendation:** Populate `## Log` with explicit entries: "Changed: framework SPEC C-19 — `rust_main`'s banner regex is removed; the banner relocates to `xkernels/tests/guest-tests/banner.c` which emits a different sentinel `GOOD TRAP\n`. Rationale: post-handoff, xvisor's stdout is the guest's." "Changed: framework SPEC C-16 unsafe-allowlist — extended with `xvisor/src/{vcpu/, vm/, sbi/, hal/arch/riscv/{trap/, mm/mod.rs}}` and `xam/xhal/src/platform/xvisor_guest/`." "Changed: trap SPEC C-9 / C-10 — `Cause::Exception(10)` is now a serviced cause (routes to SBI dispatch); the per-trap log line in C-10 still applies for unhandled causes only." "Removed: trap SPEC C-11..C-17 (trap-canary cargo feature + `make trap-test`); replaced by `xkernels/tests/guest-tests/trap-canary`." (And per R-003, decide hext/mm supersede content.) Then rewrite C-15 to restate the mm publish contract inline so the guest SPEC reads standalone.

### R-005 `Constraint C-18: "both clear hvip.VSTIP via csrc hvip, t0" over-specifies and may be incorrect for P3`

- **Severity:** MEDIUM
- **Section:** `## Spec` / `[**Constraints**]` C-18
- **Problem:** C-18 says `time::set_timer` and legacy `set_timer` "both clear `hvip.VSTIP` via `csrc hvip, t0`". When the guest issues SBI `set_timer`, the expectation is: (a) prior VS-timer pending state cleared, (b) host's `mtimecmp` reprogrammed via OpenSBI. The PLAN forwards via `sbi_rt::set_timer` — which already triggers OpenSBI to clear host's mtimer pending and reprogram mtimecmp. Whether `hvip.VSTIP` needs explicit `csrc` clearing depends on whether xvisor *itself* injected a VS-timer via `hvip.VSTIP=1`. For P3 with no interrupt injection (NG-2), xvisor never sets `hvip.VSTIP` to 1, so the `csrc` is a no-op. The Constraint pins behavior that isn't yet needed.
- **Why it matters:** Over-specified Constraints tie the executor's hands without justifying the cost. If hvisor-style injection lands in P4, the timer dispatch will need re-design anyway. Pinning now risks the executor adding the `csrc` and then needing to remove it; worse, an unexamined `csrc hvip` could mask a real bug in P4 by clearing a state that *was* meaningful.
- **Recommendation:** Delete "both clear `hvip.VSTIP` via `csrc hvip, t0`" from C-18. Replace with "forwards directly to host SBI; injection of `hvip.VSTIP` is out of scope this iteration (see NG-2)."

### R-006 `Constraint count = 37 — collapse opportunities`

- **Severity:** MEDIUM
- **Section:** `## Spec` / `[**Constraints**]` (all)
- **Problem:** Workflow §2.3 guidance is ≤25 for a typical deep-tier PLAN. 37 here, with collapse candidates:
  - C-1 ("mirror 7 files") and C-5 ("init_trap writes stvec; trap.S saves ...") are procedure-shaped; merge into one capability constraint, push the per-file detail into `## Implementation` Phase 1.
  - C-21, C-22, C-23 are three Constraints for one entry-state contract; collapse to "VS-mode entry programs CSR/GPR state per the recipe in `## Data Structure` GuestRegs and `## Runtime` step 3d."
  - C-27 ("Cargo.toml adds sbi_rt") + C-35 ("trap-canary feature deleted") are Cargo mechanics; fold into one "Cargo.toml: adds `sbi_rt`; removes `trap-canary` feature."
  - C-36 (`make test` placeholder with zero tests) is an admission, not a constraint. Delete or relocate to a `## Implementation` note.
  - C-37 belongs in `## Validation` as part of V-IT-4 scope, not the design surface.
- **Why it matters:** The Spec is what gets promoted; the longer it is, the higher the maintenance cost when only some survives future refactors. 28-ish high-value constraints survive review better than 37 mixed-quality ones.
- **Recommendation:** Tighten to ≤30. Specifically: drop C-36; move C-37 into Validation scope; collapse C-1+C-5; collapse C-21+C-22+C-23; collapse C-27+C-35. Estimated final count: ~30.

### R-007 `Goal G-4 contradicts Constraint C-37; G-5 is mechanism not capability`

- **Severity:** MEDIUM
- **Section:** `## Spec` / `[**Goals**]` G-4 and G-5
- **Problem:** Workflow §2.3: Goals are "verb-led capabilities, what-not-how, ≤80 chars". G-4 ("Every `xkernels/tests/<X>/` suite passes under `PLATFORM=xvisor-guest`") collides with C-37 (which explicitly says only am-tests' subset is runtime-required; the other three suites are build-only). The Goal claims one thing, the Constraint disclaims it. G-5 ("`xkernels/tests/guest-tests/` replaces `trap-test`/`hext-check`/`mm-check`") is a replacement-mechanic, not a capability — what *capability* is being added?
- **Why it matters:** A Goal that contradicts a Constraint at face value forces the executor and reviewer to bridge the gap mentally. The G-4↔C-37 conflict is the kind of ambiguity that produces "well, we sort of passed" status reports.
- **Recommendation:** Reword G-4: "Every `xkernels/tests/<X>/` suite builds under PLATFORM=xvisor-guest; am-tests' in-scope subset additionally passes at runtime." Reword G-5: "Validate xvisor's framework/trap/hext/mm features by running guest-mode probe programs." Update Acceptance Mapping rows.

### R-008 `Validation does not cover G-stage table content — V-UT-4 likely deferred to V-IT-1`

- **Severity:** MEDIUM
- **Section:** `## Validation` / V-UT-4 + Acceptance Mapping rows for C-12/C-13/C-15
- **Problem:** V-UT-4 is conditional: "Asserted as a host-runnable test once `mm::table` is host-portable; if not portable, defer to V-IT-1." The mm SPEC's G-stage table types depend on hypervisor-image linker symbols (`_hyp_start`/`_hyp_end`) and a static page arena tied to xvisor's BSS — not host-portable. V-UT-4 effectively *is* deferred to V-IT-1. But V-IT-1 only asserts the guest enters VS-mode and runs to SRST — it does not validate that `walk(0x10000000)` actually maps the UART or that `walk(0x80200000)` actually points at the guest RAM. C-12, C-13, C-15 then have no direct validation: the guest may happen to not access the misconfigured mapping, and the bug surfaces unpredictably later.
- **Why it matters:** If the loader miscomputes a G-stage entry (wrong PPN shift, wrong flag mask), V-IT-1 may still pass (the guest's first instruction may not exercise the broken mapping); the bug surfaces unpredictably in V-IT-3 with no diagnostic.
- **Recommendation:** Add `V-IT-1b`: "After `Zone::create_default` returns, xvisor performs a self-check that `mm::table().walk(0x80200000)` and `walk(0x10000000)` return non-zero PTEs with the expected flags; emits `xvisor: guest-mm self-check OK` on the UART; V-IT-1 greps for this sentinel." OR add a guest-tests entry `mm-walk-canary` that issues a custom SBI call asking xvisor to dump the leaf PTE for a known GPA (dovetails with R-003 option (ii)).

### R-009 `_putch's i8 ABI vs. sbi_rt::legacy::console_putchar's usize parameter — pin the cast`

- **Severity:** LOW
- **Section:** `## Architecture` / `xvisor_guest/console.rs` + `## Spec` C-2
- **Problem:** xemu's `console.rs:7` defines `pub extern "C" fn _putch(c: i8)`. C-2 says `xvisor-guest::_putch` issues `sbi_rt::legacy::console_putchar(c)`. `sbi_rt::legacy::console_putchar` takes `usize`. A naive `console_putchar(c as usize)` sign-extends a negative `i8` (e.g. `\x80` becomes `0xFFFF_FFFF_FFFF_FF80`) — OpenSBI's legacy putchar will mask but the intermediate `usize` is wrong-valued.
- **Why it matters:** Low — `make clippy` may flag the cast, and the bug is invisible for ASCII. But the project memory `feedback_use_make_run` and AGENTS.md's "clean, concise, elegant" standard argue for pinning.
- **Recommendation:** In C-2: "`xvisor-guest::_putch(c: i8)` issues `sbi_rt::legacy::console_putchar(c as u8 as usize)`; the double cast prevents sign-extension."

### R-010 `Trade-off T-3 understates the arena draw`

- **Severity:** LOW
- **Section:** `## Trade-offs` / T-3
- **Problem:** T-3: "8 MiB needs only 4 vpn0 tables + 1 vpn1 table = 5 pages of arena (well under ARENA_PAGES=64)". The 16 KiB Sv39x4 root consumes 4 of those 64 (mm SPEC C-2 + arena C-12). The existing `mm::init` already draws several pages for hyp identity intermediates. Adding the guest's RAM (8 MiB = 2048 × 4 KiB leaves; needs 4 vpn0 + 1 vpn1 intermediates ≈ 5 pages) *and* the UART (separate vpn1 stripe at 0x1000_0000 ≈ 2 more pages) brings the new draw to ~7 pages. Still well under 64, but T-3's arithmetic is misleading; the root is counted as "new" when it's shared.
- **Why it matters:** Low — budget still fits. But if a future feature adds another guest, the executor will look at T-3's "5 pages" estimate and under-budget.
- **Recommendation:** Restate T-3's math: "Guest mapping reuses the existing 4-page Sv39x4 root. New intermediates: ~5 pages for the 8 MiB RAM mapping (1 vpn1 + 4 vpn0), ~2 pages for the UART (1 vpn1 + 1 vpn0). Existing hyp identity already drew ~3. Headroom under ARENA_PAGES=64: ~50 pages."

---

## Trade-off Advice

### TR-1 `Build-system cleanup: full delete vs. keep host-side regression targets`

- **Related Plan Item:** Phase 2 / C-28
- **Topic:** Compatibility vs Clean Design
- **Reviewer Position:** Prefer A (bundle the cleanup but partially)
- **Advice:** Bundle the cleanup in this task, but keep `hext-check` and `mm-check` Makefile targets alive until R-003's coverage-gap is resolved. Delete only `trap-test` plus the `trap-canary` cargo feature.
- **Rationale:** The PLAN bundles the cleanup per the user's explicit choice — agreed. Splitting would leave an awkward two-target world for the next PR. But the PLAN deletes both `hext-check` and `mm-check` simultaneously with introducing guest-tests that don't actually replace them (R-003). Keep the targets; they're cheap to run and they preserve the only coverage we have for xvisor's host-side CSR posture.
- **Required Action:** Adopt with revision — revise C-28 to delete only `trap-test`; keep `hext-check` and `mm-check` until the coverage gap can be closed by either the host-side log sentinel (R-008) or a custom SBI dump EID.

### TR-2 `Per-EID file split vs. single sbi/mod.rs`

- **Related Plan Item:** T-5 + C-16 + Architecture `sbi/mod.rs`
- **Topic:** Flexibility vs Simplicity
- **Reviewer Position:** Prefer B (single file)
- **Advice:** Single `sbi/mod.rs` (the PLAN's choice). Strongly endorsed.
- **Rationale:** 5 EIDs × ~10 lines = ~80 lines. riscv-hypervisor uses a 62-line single file. Per-EID files only pay when each EID carries ≥5 FIDs (HSM, RFENCE) and the PLAN's NG-1/NG-2 explicitly exclude those.
- **Required Action:** Keep with clarification — add to T-5 the future-shape note: "When HSM/RFENCE land in P4+, expect a split into `sbi/{base.rs, time.rs, hsm.rs, rfence.rs, mod.rs}` so the next-task author knows the upgrade path."

### TR-3 `include_bytes!(env!(...)) vs. include!($OUT_DIR/guest_blob.rs) fallback`

- **Related Plan Item:** T-1 + C-9 + C-10
- **Topic:** Compatibility vs Clean Design
- **Reviewer Position:** Need more justification
- **Advice:** Verify `include_bytes!(env!("XVISOR_GUEST_BIN"))` works with a `build.rs`-set env var in our Cargo edition before committing to it (research file D's own caveat: "I did not verify that include_bytes!(env!(...)) works with paths from build.rs-generated env vars"). If it fails, fall back to the OUT_DIR pattern: `build.rs` writes `$OUT_DIR/guest_blob.rs` containing `pub static GUEST_BLOB: &[u8] = include_bytes!("/abs/path.bin");` and `vm/loader.rs` does `include!(concat!(env!("OUT_DIR"), "/guest_blob.rs"));`.
- **Rationale:** The five-hop wiring (xam.mk → xvisor Makefile X_GUEST → build.rs → rustc-env XVISOR_GUEST_BIN → include_bytes!) has one fragile link: whether `include_bytes!` accepts a path supplied via `env!` set by `build.rs`. Cargo docs are ambiguous; the OUT_DIR-fallback is bulletproof and is exactly what riscv-hypervisor uses (research file A § 3). Worth pinning in Phase 2 step 5.
- **Required Action:** Justify — add a Phase 1 (or Phase 2) smoke step that verifies the `env!` approach; document the OUT_DIR fallback in T-1.

---
