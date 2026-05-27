# `sbi` REVIEW `01`

> Status: Closed
> Feature: `sbi`
> Iteration: `01`
> Owner: Reviewer
> Target Plan: `01_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved
- Blocking: 0
- Non-blocking: 3

## Summary

Iteration 01 cleanly absorbs every finding from `00_REVIEW.md`. All 10 R-IDs
appear in the Response Matrix as Accepted, and each one is genuinely
reflected in the new Constraints, Trade-offs, Implementation phases, and
Validation entries — not merely re-listed. The `## Spec` section is fully
self-contained (no "previous"/"iteration 0" references inside the contract
body), C-31's Makefile delta is compatible with the existing
`xvisor/Makefile` (`-cpu $(QEMU_CPU)` + appended `$(X_QEMU_EXTRA)` lets
the second `-cpu` override the first per QEMU semantics), C-33's per-test
isolated QEMU lifecycle is consistent with the am-tests aggregator pattern
(`.mk.$*` per-test scaffold + grep `GOOD TRAP` per output file), C-34
matches C-20's FID 0..6 ordering, and C-17's `Err(_)`→INVALID_PARAM
collapse is internally consistent with the new typed `GpaWalkError` (DBCN
calls with `need_write=false`, so `WriteDenied` is unreachable; future
exts may discriminate). The remaining notes below are non-blocking; none
warrants a third iteration.

---

## Findings

### R-001 `SyncUnsafeCell requires #![feature(sync_unsafe_cell)] — feature gate not declared`

- **Severity:** MEDIUM
- **Section:** `[**Data Structure**] MissTracker`; `[**Constraints**] C-32`; `[**Implementation**] Phase 2`.
- **Problem:** C-32 specifies `static MISSES: SyncUnsafeCell<MissTracker>` via `core::cell::SyncUnsafeCell`. The project toolchain is nightly (`rust-toolchain.toml`: `channel = "nightly-2026-03-15"`), so the type exists — but it is still gated behind `#![feature(sync_unsafe_cell)]`. `xvisor/src/main.rs` currently has no `#![feature(...)]` attributes; the executor will hit `error[E0658]: use of unstable library feature 'sync_unsafe_cell'` on first build. Meanwhile, the codebase already has a working pattern for the exact same problem — `mm::SlotWrapper(UnsafeCell<...>) + unsafe impl Sync`, `mm::arena::ArenaWrapper(UnsafeCell<...>)`, `vm::loader::GuestRamWrapper(UnsafeCell<...>)` — that achieves what `SyncUnsafeCell` does without a feature gate.
- **Why it matters:** Phase 2's gate (`make clippy && make test`) will fail until the executor either (a) adds `#![feature(sync_unsafe_cell)]` to `main.rs` or (b) switches to the existing newtype-around-`UnsafeCell` pattern. The PLAN does not commit to one of the two, so the executor will pick one without spec guidance.
- **Recommendation:** Either (a) extend C-32 to read "`static MISSES: SyncUnsafeCell<MissTracker>`; `#![feature(sync_unsafe_cell)]` is added to `xvisor/src/main.rs`" and note the feature gate in the CHANGELOG; or (b) restate C-32 in terms of the existing pattern: `static MISSES: MissesWrapper(UnsafeCell<MissTracker>); unsafe impl Sync for MissesWrapper {}` — mirroring `SlotWrapper`/`ArenaWrapper`/`GuestRamWrapper`. The single-hart invariant and edition-2024 cleanliness hold under either form. Resolvable inside EXECUTE if a one-line direction is chosen; flagging here so the choice is not silent.

### R-002 `V-F-4 vs V-IT-5 HIT BAD TRAP string drift`

- **Severity:** LOW
- **Section:** `[**Validation**] V-IT-5, V-F-4`.
- **Problem:** V-IT-5 says the test "prints `HIT BAD TRAP` if deadline not reached." V-F-4 says it prints `HIT BAD TRAP: Sstc deadline not reached after SPIN_MAX iterations`. The am-tests aggregator only greps `GOOD TRAP` to mark PASS (see `xkernels/tests/am-tests/Makefile:36` — `grep -q "GOOD TRAP"`), so the verbose suffix on V-F-4's string is harmless. But the two validation entries describe the same failure path with slightly different print strings; one is a substring of the other.
- **Why it matters:** Cosmetic. A future reader matching the V-F-4 string literally against test code may flag a drift that is intended. Easy to fix by aligning the two entries to the same wording.
- **Recommendation:** Optional. Either reword V-IT-5 to mirror V-F-4 exactly (`HIT BAD TRAP: Sstc deadline not reached after SPIN_MAX iterations`), or fold V-F-4 into a note under V-IT-5. Not blocking.

### R-003 `Response Matrix Acceptance correctly addresses iteration-0 findings — verification record`

- **Severity:** LOW
- **Section:** `[**Response Matrix**]`.
- **Problem:** Not a defect — this finding records the verification trace. Each R-NNN walked against PLAN 01's body: R-001 → C-31 + Phase 1 Makefile edit (verified `xvisor/Makefile` is compatible: `-cpu $(QEMU_CPU)` followed by appended `$(X_QEMU_EXTRA)` produces two `-cpu` flags, the latter wins per QEMU); R-002 → C-32 + Data Structure (see finding above re feature gate); R-003 → T-9 (Sstc placement rationale, with research/A_sstc.md §11 citation); R-004 → C-3 + V-UT-12 (overflow line wording + transition 15→16 trigger); R-005 → C-33 + V-IT-6 (verified am-tests pattern: per-test `.mk.$*` + per-test QEMU + per-test `.output.$*` grep); R-006 → API Surface + Data Structure + C-26 (typed `GpaWalkError`; DBCN's `console_write` uses `need_write=false` so `WriteDenied` is unreachable here, future exts may discriminate); R-007 → C-34 + Architecture (one ecall per FID 0..6 in FID order, matches C-20's FID numbering); R-008 → T-1 (per-module `EID` const re-exported is the chosen pattern; documented); R-009 → V-IT-5 SPIN_MAX bound + V-F-4 (no infinite hang); R-010 → T-3a/T-3b split.
- **Why it matters:** This is the verification line for the gate-decision. Recorded as a finding so the review trail shows each iteration-0 R-ID was substantively addressed, not just listed.
- **Recommendation:** None — Approve.

---

## Trade-off Advice

### TR-1 `SyncUnsafeCell vs UnsafeCell-newtype pattern`

- **Related Plan Item:** `C-32`, `[**Data Structure**] MissTracker`
- **Topic:** Idiom Consistency vs Feature-Gate Cost
- **Reviewer Position:** Prefer B (UnsafeCell-newtype, mirror existing pattern)
- **Advice:** Use the existing `SlotWrapper(UnsafeCell<...>) + unsafe impl Sync` pattern that `mm::mod`, `mm::arena`, and `vm::loader` already ship. The single-hart invariant per framework C-17 is documented identically; the codebase reads more uniformly; no `#![feature(...)]` gate is required.
- **Rationale:** `SyncUnsafeCell` is semantically nicer (single type vs newtype + unsafe impl), but the project has three live working precedents of the newtype pattern. Following them preserves grep-ability ("how does xvisor handle `static mut`?") and avoids opting into an unstable feature for one new use site.
- **Required Action:** Adopt OR explicitly justify the deviation in T-* in the next plan iteration; either is acceptable, but pick one before EXECUTE writes the code.
