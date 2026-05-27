# `sbi` REVIEW `00`

> Status: Closed
> Feature: `sbi`
> Iteration: `00`
> Owner: Reviewer
> Target Plan: `00_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: 0
- Non-blocking: 9

## Summary

The PLAN is structurally sound, spec-cited, self-contained, and the supersede story
for guest/hext/mm/framework SPECs is mechanically complete. The Sstc-required
trade-off, the per-EID file split, and the unhandled-(EID,FID) printer are
defensible against the research artifacts. Several HIGH findings need attention
before EXECUTE: V-IT-4 references an undeclared `X_QEMU_EXTRA` Makefile knob;
the `static mut MISSES` is deprecated on edition 2024 toolchains and needs a
`SyncUnsafeCell`-shaped pattern compatible with framework C-11 ("no heap");
the Sstc precondition placement (hext::init vs sbi::time::init) deserves an
explicit rationale block; V-IT-5's busy-spin needs a timeout machinery so a
hung test doesn't pin CI; and the `sbi-tests/srst.c` lifecycle within an
ALL-aggregator is undefined (srst never returns). The remaining MEDIUM/LOW
items are clarifications and internal consistency.

---

## Findings

### R-001 `X_QEMU_EXTRA Makefile knob referenced but not declared`

- **Severity:** HIGH
- **Section:** `[**Validation**] V-IT-4`; not declared in `[**Constraints**]` or `[**Implementation**] Phase 1..5`.
- **Problem:** V-IT-4 says "Drive via `make run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'` (Makefile gains optional `X_QEMU_EXTRA` passthrough)" but no Constraint declares this Makefile addition, and no Implementation phase calls out the edit to `xvisor/Makefile`'s `QEMU_FLAGS`. The current Makefile (xvisor/Makefile:42-49) builds `QEMU_FLAGS` from fixed `QEMU_CPU ?= rv64,h=true` with no extension point. Without a declared C-* + an implementation phase, V-IT-4 either becomes a manual procedure (untracked, regressable) or quietly bloats Phase 1's scope mid-EXECUTE.
- **Why it matters:** V-IT-4 is the *only* validation for C-13 (the Sstc-required-or-panic boot-time precondition). If it cannot be driven mechanically, the panic message regression-tests are at risk for the lifetime of the project. Also, "make run" goal expectations (CLAUDE.md: must run `make fmt && make clippy && make run && make test`) cross V-IT-4's path.
- **Recommendation:** Add a new Constraint, e.g. `C-31: xvisor/Makefile defines QEMU_CPU ?= rv64,h=true and appends $(X_QEMU_EXTRA) to QEMU_FLAGS; V-IT-4 drives it as make run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'`, and add a bullet to Implementation Phase 1 (CSR & mm primitives) or Phase 5 (regression) that edits the Makefile and confirms the QEMU_FLAGS interpolation order overrides the default `-cpu`. Alternatively, demote V-IT-4 to a manual one-shot smoke check, document it in `[**Failure / Robustness**]` only, and remove the Makefile-passthrough claim.

### R-002 `static mut MISSES violates edition 2024 lint and lacks SyncUnsafeCell pattern`

- **Severity:** HIGH
- **Section:** `[**Data Structure**] MissTracker`, `[**Constraints**] C-3`, `[**Failure Flow**] step 2/3`.
- **Problem:** The PLAN's `static mut MISSES: MissTracker = ...` is deprecated in Rust 2024 and lints under `static_mut_refs` (already a hard error in some toolchains with `-D warnings`). Framework C-11 forbids heap; framework C-16 already encodes a per-file unsafe-block allowlist. The PLAN extends that allowlist to `sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy}.rs` (C-27) but does *not* address `sbi/mod.rs`, which is where MISSES lives. There is no description of how the `MissTracker` is mutated safely from a fixed-call-site (`miss(eid, fid)`), nor whether it is `Send + Sync`. The PLAN must commit to one of: (a) `static MISSES: SyncUnsafeCell<MissTracker>` with a clearly documented "single-hart, dispatch is sequential" invariant; (b) `AtomicUsize len + UnsafeCell<[(usize,usize); 16]>`; (c) explicit `static mut` plus a CHANGELOG-recorded exemption from the lint via `#[allow(static_mut_refs)]` justification. The current PLAN picks none and leaves the executor to invent.
- **Why it matters:** `make clippy` runs with `-D warnings` (xvisor/Makefile:67). Hitting the `static_mut_refs` lint will halt Phase 2 of Implementation, and the executor will resolve it without spec guidance — silent design drift. Single-hart property is also assumed but never written down; future multi-hart will surface a real data race here.
- **Recommendation:** Add a Constraint pinning the data-race story for `MissTracker`, e.g. `C-32: sbi::MISSES is wrapped in core::cell::SyncUnsafeCell (or equivalent); access is single-threaded by virtue of single-hart dispatch (framework C-17 MAX_HARTS=1); the unsafe block is in sbi/mod.rs and is added to framework C-16's allowlist via this PLAN's CHANGELOG.` Also extend the CHANGELOG entry for framework SPEC to name `sbi/mod.rs` (currently only the per-EID files are listed in C-27).

### R-003 `Sstc precondition placement: hext::init vs sbi::time::init not justified`

- **Severity:** MEDIUM
- **Section:** `[**Constraints**] C-13`; `[**Implementation**] Phase 1`.
- **Problem:** C-13 places the `henvcfg.STCE=1` write-and-panic in `hext::init`. The PLAN does not state the rationale vs. an alternative `sbi::time::init` that would run on first guest use. Two real trade-offs: (a) hext::init runs unconditionally at boot — fast failure even when the guest never calls set_timer; (b) sbi::time::init runs lazily — startup tolerates Sstc-absent hosts that never need it (theoretically). The PRD picks hext-init. The PLAN does not echo this in [**Trade-offs**] (T-1..T-8 cover unrelated topics), so future re-readers cannot tell whether the choice is load-bearing or accidental. Also, hext::init currently has *no* CSR-readback panic pattern (existing file: just three writes, no checks); the new C-13 introduces the pattern. Worth a paragraph.
- **Why it matters:** Without a written rationale, a future executor refactoring boot order may relocate the panic to `sbi::time::init` and silently weaken the fast-failure signal that Sstc-absent hosts surface. Spec discipline.
- **Recommendation:** Add a new trade-off entry (e.g. T-9 in Trade-offs section) stating the choice explicitly, citing research/A_sstc.md §11 "fail-at-boot" rationale, and naming the alternative ("lazy probe in sbi::time::init") as rejected. Mention that hext::init runs unconditionally per existing hext SPEC C-1, which makes the precondition observable on every boot.

### R-004 `MissTracker overflow silently drops new diagnostics`

- **Severity:** MEDIUM
- **Section:** `[**Failure Flow**] step 3`; `[**Validation**] V-F-2`.
- **Problem:** When `MISSES.len == 16` and a 17th distinct (EID, FID) pair arrives, the PLAN says "drops the print (silent) but still returns NOT_SUPPORTED." This is exactly the failure mode the PRD wanted to eliminate ("a single missing FID becomes a silent NOT_SUPPORTED ... a half-hour of bisecting"). V-F-2 asserts the silent drop is the desired behaviour. The cap is documented in T-5 with rationale ("steady-state guests emit 5-10 distinct misses"), but if it's ever exceeded in practice (e.g. during P5 Linux bring-up, where the unknown surface is exactly what's unknown), the regression is silent.
- **Why it matters:** The cap was picked to keep the tracker small (`16 * 16 = 256 bytes in .bss`); raising it costs nearly nothing. The asymmetric pain (one missed diagnostic costs a half-hour) is exactly what the PRD frames the whole feature around.
- **Recommendation:** Either (a) raise the cap to 64 (still 1 KiB) and add a Constraint reflecting the new value, or (b) on overflow, emit one final "miss tracker full" line before going silent (a single extra `print_line` call gated on `len == 16` at the moment of overflow). Adopt (b) in C-3 and add V-UT-12 asserting the overflow message appears exactly once.

### R-005 `sbi-tests/srst.c is in ALL but srst never returns — aggregator semantics undefined`

- **Severity:** HIGH
- **Section:** `[**Architecture**] xkernels/tests/sbi-tests/`; `[**Implementation**] Phase 4`; `[**Validation**] V-IT-1`.
- **Problem:** Architecture lists `ALL = base time dbcn ipi rfence hsm srst` and notes `src/srst.c LAST test — issues SBI_SRST shutdown; never returns`. But the standard am-tests aggregator iterates over ALL and greps each test's output for `HIT GOOD TRAP`. If srst runs LAST and never returns, only its `HIT GOOD TRAP` print before the shutdown is observable; if srst is *not* last (e.g. alphabetical ordering by some Makefile rule), every subsequent test gets skipped silently and the suite passes a false positive. The PLAN's "LAST test" intent is stated in the Architecture comment but not pinned by a Constraint or by the Makefile rule shape; the V-IT-1 grep-for-HIT-GOOD-TRAP contract doesn't notice the missing tests because the aggregator only greps the runs it actually performed.
- **Why it matters:** False-positive green builds are worse than red builds. The whole sbi-tests suite is the regression net for P5.
- **Recommendation:** Add a Constraint, e.g. `C-33: xkernels/tests/sbi-tests/Makefile orders srst LAST in ALL; the aggregator's per-test loop runs each test in its own QEMU lifecycle (one QEMU per test) so srst's no-return is contained; the aggregator's success criterion is "every test in ALL printed HIT GOOD TRAP in its own run-log".` Also add V-IT-6 asserting that re-ordering ALL so srst is first causes the aggregator to fail (negative test for the ordering invariant).

### R-006 `gpa_to_hpa Option<usize> collapses two failure modes — future ext extensibility`

- **Severity:** MEDIUM
- **Section:** `[**API Surface**] mm::gpa_to_hpa`; `[**Constraints**] C-17, C-26`.
- **Problem:** `pub fn gpa_to_hpa(gpa: usize, need_write: bool) -> Option<usize>` collapses two distinct failure modes ("GPA unmapped" and "leaf lacks W when need_write=true") into a single `None`. For DBCN's `SBI_ERR_INVALID_PARAM` return path this is fine — both map to the same error code. But the SBI spec separates `INVALID_PARAM` (range fails shared-memory-physical-address rules) from `DENIED` (access type not permitted). A future extension that needs `DENIED` distinct from `INVALID_PARAM` would need to redesign `gpa_to_hpa`. The PLAN does not surface this as a deliberate trade-off; T-3 only addresses the per-byte walk.
- **Why it matters:** `mm::gpa_to_hpa` is the new G-stage walk primitive; its signature ripples through every future ext that translates GPA buffers (PMU, NACL, virtio). Designing it now to return `Result<usize, GpaWalkError>` with an enum `{ Unmapped, NotWritable, NotReadable }` costs one line and keeps the option open.
- **Recommendation:** Either (a) change the signature to `Result<usize, GpaWalkError>` with a `GpaWalkError { Unmapped, ReadDenied, WriteDenied }` enum, mapping `Unmapped` and `WriteDenied` both to `SBI_ERR_INVALID_PARAM` in dbcn's caller (so the externally observable behaviour is unchanged); or (b) explicitly state in T-3 (or a new T-9) that the `Option<usize>` collapse is deliberate, document the future redesign cost, and accept it. Either is acceptable; the worst case is leaving it unargued.

### R-007 `RFENCE FID layout inconsistency between PRD, PLAN, and test stub`

- **Severity:** MEDIUM
- **Section:** `[**Architecture**] sbi-tests/src/rfence.c`; cross-reference with `[**Constraints**] C-20`.
- **Problem:** C-20 specifies (spec-correct per SBI v2.0): FID 0 = `remote_fence_i`, FID 1/2 = `remote_sfence_vma{,_asid}`, FID 3/4 = `remote_hfence_gvma{_vmid,}`, FID 5/6 = `remote_hfence_vvma{_asid,}`. But the Architecture comment for `src/rfence.c` says `remote_sfence_vma(0,0,0,0); assert SUCCESS for each FID` — `remote_sfence_vma` is FID 1, not the natural example call for FID 0 (which would be `remote_fence_i`). The test stub's chosen example call name does not match the FID-0 entry in C-20. Also (orthogonal: PRD has its own off-by-one — PRD lists "FID 0 = remote_sfence_vma, FID 1 = remote_sfence_vma_asid, ..." — but PLAN's C-20 is spec-correct, so the PLAN's choice supersedes PRD here, and the CHANGELOG should record that the PRD ordering is corrected). Within the PLAN itself, the inconsistency is between C-20's mapping and the test stub's naming.
- **Why it matters:** The test stub guides the executor's per-FID assertions in Phase 4; an off-by-one in the FID-to-helper-name mapping produces a green build that asserts the wrong FID services. Internal consistency.
- **Recommendation:** Rewrite the rfence test stub line as `remote_fence_i(0,0); remote_sfence_vma(0,0,0,0); remote_hfence_gvma(...); ... — one representative call per FID 0..6; assert SUCCESS for each.` Add a Constraint mirroring C-20's FID numbering in the test's expected coverage (e.g. `C-34: sbi-tests/src/rfence.c invokes one ecall per FID in {0..6} of EID 0x52464E43, in FID order, and asserts SbiRet { error: SUCCESS } for each`). Also note in the CHANGELOG that the PRD's listed FID ordering is corrected here to match SBI v2.0 §"RFENCE Extension".

### R-008 `probe_extension constant-table duplication risks drift`

- **Severity:** LOW
- **Section:** `[**Constraints**] C-9`; `[**Implementation**] Phase 3 (base.rs)`.
- **Problem:** C-9 enumerates the 9-EID set; `base::probe_extension` re-implements that set as a match arm. If a future EID lands without touching both places, `probe_extension` silently lies. The current `xvisor/src/sbi/mod.rs` already has this shape (uses `matches!(probed, EID_BASE | EID_TIME | ...)`); the per-EID file split makes the constant-list problem slightly worse because each EID constant now lives in its module, not in `mod.rs`. There is no shared `const SUPPORTED_EIDS: &[usize] = &[...]` to anchor both `dispatch_frame`'s outer match (which uses each EID exactly once) and `base::probe_extension`.
- **Why it matters:** Drift cost is low (a missing probe response causes Linux to skip an extension; recoverable). But the deduplication is cheap.
- **Recommendation:** Optional. Either add `xvisor/src/sbi/mod.rs::SUPPORTED_EIDS: [usize; 9]` (or per-module `EID` constants re-exported and consumed by both `mod.rs` outer match and `base::probe_extension`), or document in T-1 that per-module isolation is preferred to a shared table (each module's `EID` const is its source of truth, and `base.rs` imports nine of them). Either is acceptable; pick one and write it down.

### R-009 `V-IT-5 busy-spin Sstc smoke test needs explicit timeout machinery`

- **Severity:** MEDIUM
- **Section:** `[**Validation**] V-IT-5`.
- **Problem:** V-IT-5 says: "reads time CSR, calls set_timer(time + interval), spins until time >= deadline. Without Sstc this would loop forever; with Sstc the deadline is hit and the test passes within timeout." The test's failure mode (Sstc broken or not delivering VSTIP) is a hard hang, not a printed failure. No timeout machinery is named: QEMU has no per-test wall-clock kill, and `make run` will sit forever. The "spin until time >= deadline" loop has no escape; if Sstc is broken, the test hangs the CI.
- **Why it matters:** A hung make-run pins CI and obscures the actual failure. CLAUDE.md requires `make run` to pass; a hang here is indistinguishable from "still running."
- **Recommendation:** Add a bound on the spin: e.g. `for (int i = 0; i < SPIN_MAX; i++) { if (rdtime() >= deadline) { print_line("HIT GOOD TRAP"); break; } } if (rdtime() < deadline) print_line("HIT BAD TRAP: Sstc deadline not reached after SPIN_MAX iterations");` with `SPIN_MAX` chosen as ~10x the expected `interval / iteration_cost`. Add V-F-4 covering the spin-bound exhaustion path. Alternatively, mark V-IT-5 as a manual smoke test (move it under `[**Failure / Robustness**]`) and have V-UT-12 assert the write-vstimecmp call path in a Rust-side unit test.

### R-010 `Trade-offs missing: per-byte DBCN walk vs page-batched and printer-line-formatting choice`

- **Severity:** LOW
- **Section:** `[**Trade-offs**] T-3`.
- **Problem:** T-3 covers "G-stage walk vs identity-map shortcut" but does not address the obvious follow-up: per-byte walk vs per-page walk (one walk per page boundary, then sequential reads within the page). Research B §10.1 explicitly flags this. For Linux printk bursts (typically 32-256 bytes/call), the per-byte walk costs ~3x the page-batched walk. T-3's text says "per-page batching is a future optimization" — this is fine, but should be a named trade-off entry, not buried in T-3.
- **Why it matters:** Performance is acceptable now but P5 Linux dmesg traffic will surface this. Documenting it as a deferred optimization is cheaper than rediscovering it.
- **Recommendation:** Split T-3 into T-3a (G-stage walk vs identity-map) and T-3b (per-byte walk vs page-batched walk). Or leave as a one-line addition to T-3. Minor.

---

## Trade-off Advice

### TR-1 `Sstc required vs probe-and-fallback`

- **Related Plan Item:** `T-2`
- **Topic:** Compatibility vs Clean Design
- **Reviewer Position:** Prefer A (current choice: Sstc required)
- **Advice:** Keep the Sstc-required posture. The cost of the legacy fallback (host `set_timer` + `hvip.VSTIP` injection + state tracking) genuinely is ~3x the Sstc path, and the deployment target (QEMU virt 8.1+, OpenSBI v1.3+) provides Sstc unconditionally per research/A_sstc.md §10. Defensive fallback for "an old QEMU" is not a customer; we run xvisor on a known stack.
- **Rationale:** Research/A_sstc.md §11 demonstrates the panic pattern is trivially driveable (`-cpu rv64,sstc=false`); the diagnostic is loud; the path forward (lazy fallback) is reversible if a real customer materialises. The PRD calls this out explicitly and the trade-off is the right one.
- **Required Action:** Keep with clarification — adopt R-003's recommendation to add the rationale paragraph naming the alternative explicitly.

### TR-2 `MissTracker fixed-cap dedup vs unbounded log`

- **Related Plan Item:** `T-5`
- **Topic:** Performance vs Diagnostic Completeness
- **Reviewer Position:** Prefer B (raise cap or emit overflow line)
- **Advice:** The 16-pair cap is too tight for P5 Linux bring-up where the unknown surface is exactly the unknown. Either raise to 64 or emit a single "miss tracker full at N pairs" overflow line.
- **Rationale:** The whole PRD frames this feature around "missing diagnostic costs a half-hour of bisect." A silent overflow re-introduces the failure mode the printer was supposed to eliminate. Cost of raising the cap is trivial (.bss bytes); cost of the overflow line is one extra print.
- **Required Action:** Adopt — see R-004.

### TR-3 `gpa_to_hpa Option vs Result`

- **Related Plan Item:** `[**API Surface**]` declaration
- **Topic:** Flexibility vs Simplicity
- **Reviewer Position:** Prefer A (Result with typed error)
- **Advice:** Change `Option<usize>` to `Result<usize, GpaWalkError>` now while there is exactly one caller. Future extensions that need `SBI_ERR_DENIED` distinct from `SBI_ERR_INVALID_PARAM` will not have to redesign the primitive.
- **Rationale:** The DBCN caller still collapses both arms to `INVALID_PARAM`, so externally observable behaviour is unchanged. The primitive is set up correctly for the second consumer. One enum + four lines of code now vs. an API break later.
- **Required Action:** Adopt OR justify rejection in T-* explicitly — see R-006.

### TR-4 `Per-EID file split vs flat match`

- **Related Plan Item:** `T-1`
- **Topic:** Maintenance vs File-Count
- **Reviewer Position:** Prefer A (current choice: split)
- **Advice:** Keep the per-EID file split. The spec-citation doc blocks alone justify it; future P5+ extensions (PMU, NACL) drop in cleanly without ballooning `mod.rs`.
- **Rationale:** The PLAN's argument is sound. Eight ~100-line files beat one ~800-line file for review diff hygiene and onboarding.
- **Required Action:** Keep with clarification — none needed.

---
