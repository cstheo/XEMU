# `xvisor-mm` REVIEW `03`

> Status: Closed
> Feature: `xvisor-mm`
> Iteration: `03`
> Owner: Reviewer
> Target Plan: `03_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: `0`
- Non-blocking: `2`

## Summary

The Response Matrix accounts for every 02_REVIEW finding (R-001..R-005 + TR-1..TR-3) and the headline fixes land cleanly: the single-pass `paste -sd' ' | grep -E '… \1'` back-reference verifies against system BSD grep on both the positive case and a mismatched-hex negative case; the `SlotWrapper(UnsafeCell<Option<GStageTable>>)` declaration is now explicit and internally consistent; `HGATP_MODE_STRIP_MASK` is renamed with a candid doc-comment ("NOT a PPN-only mask: it leaves VMID intact"); `V-IT-1c` is labelled and cited; and `C-23` records the `hfence.gvma` ordering as a durable invariant.

One regression slipped in while implementing R-003: the rewritten V-UT-6 invariant `HGATP_MODE_STRIP_MASK | HGATP_MODE_SV39X4 == usize::MAX` is arithmetically false (`0x0FFF_… | 0x8000_… = 0x8FFF_…`, bits 60/61/62 stay zero). The compile-time `const _ = assert!(…)` will fail to build the first time the executor runs `cargo build`. The fix is one-line — pin the invariant against the MODE-*field* mask (`0xF << 60`) instead of the MODE *value* (`8 << 60`) — but it must land before EXECUTE. One LOW polish item (C-21 wording now lags Runtime/Implementation wording on `paste`) rounds out the list. No CRITICAL findings, no spec contradictions, no unaddressed prior findings; design is Executor-ready aside from the one-line V-UT-6 math fix.

Constraint budget audited locally: longest is C-20 at 119 chars (under the 120 cap), longest goal is G-1 at 76 chars (under the 80 cap). `## Spec` is self-contained.

---

## Findings

### R-001 `V-UT-6 invariant is arithmetically false; assert!() will fail to compile`

- **Severity:** HIGH
- **Section:** `## Validation` V-UT-6; `## Spec` API Surface (`HGATP_MODE_SV39X4`, `HGATP_MODE_STRIP_MASK`); Acceptance Mapping C-21 row
- **Problem:** V-UT-6 reads `const _ = assert!(HGATP_MODE_STRIP_MASK | HGATP_MODE_SV39X4 == usize::MAX)`. Substituting the API Surface values:
  - `HGATP_MODE_STRIP_MASK = 0x0FFF_FFFF_FFFF_FFFF` (bits 0..59 set)
  - `HGATP_MODE_SV39X4 = 8 << 60 = 0x8000_0000_0000_0000` (bit 63 set only)
  - Bitwise-or: `0x8FFF_FFFF_FFFF_FFFF` — bits 60, 61, 62 are zero.
  - `usize::MAX` (on RV64) is `0xFFFF_FFFF_FFFF_FFFF`. The asserted equality is false.

  The intent in 02_REVIEW R-003 was to pin the *dual-mask* invariant: "the MODE field mask and the strip mask jointly cover all 64 bits." That invariant holds only if the first operand is the MODE *field mask* (`0xF << 60`), not the MODE *value* (`8 << 60`, which encodes Sv39x4 in that field). The PLAN substituted the value where the mask was needed.

  On RV64 the `const _ = assert!(…)` will hit `error[E0080]: evaluation of constant value failed` (and `cargo clippy -D warnings` fails earlier). This will be the first thing EXECUTE sees when running `cargo build --release`.
- **Why it matters:** The compile-time assert is the only thing pinning the relationship between `HGATP_MODE_STRIP_MASK` and the MODE field — without it, a future renumbering (e.g. introducing `HGATP_MODE_FIELD_MASK = 0xF << 60`) could silently break the cross-check at C-21. R-003 was the entire reason V-UT-6 was rewritten; shipping a broken assert is worse than the original tautology because the build breaks before the canary can run.
- **Recommendation:** Pick one of the following equivalent fixes (any single line suffices):
  - **(a)** Add `pub const HGATP_MODE_FIELD_MASK: usize = 0xF << 60;` to the API Surface and rewrite V-UT-6 as `assert!(HGATP_MODE_STRIP_MASK | HGATP_MODE_FIELD_MASK == usize::MAX && HGATP_MODE_FIELD_MASK & HGATP_MODE_STRIP_MASK == 0);` — pins coverage and disjointness in one expression.
  - **(b)** Rewrite V-UT-6 inline against the field mask, no new constant: `assert!(HGATP_MODE_STRIP_MASK == !(0xFusize << 60));` — single equality, no false invariant about `HGATP_MODE_SV39X4`.
  - **(c)** Rewrite V-UT-6 to pin only the SV39X4 *value*'s placement inside the MODE field: `assert!(HGATP_MODE_SV39X4 & HGATP_MODE_STRIP_MASK == 0 && HGATP_MODE_SV39X4 >> 60 == 8);` — pins that SV39X4 lives entirely in the MODE bits and decodes to 8.

  Option (a) reads cleanest and matches the R-003 intent ("dual-mask invariant"). Whichever you pick, update the Acceptance Mapping C-21 row if the citation changes, and re-confirm with the executor that `const _ = assert!(…)` evaluates true.

### R-002 `C-21 wording now trails Runtime/Implementation; mentions "grep" but the actual tool is paste + grep -E back-reference`

- **Severity:** LOW
- **Section:** `## Spec` C-21
- **Problem:** C-21 reads "`dump` prints `hgatp_ppn` already MODE-stripped; recipe asserts string equality with `root_ppn`." Runtime Main Flow step 7 and Implementation Phase 3.3 both correctly name `paste -sd' '` + `grep -E` back-reference. C-21's "string equality" wording is technically accurate (the back-reference is a literal-match equivalence within a regex), but a reader of `## Spec` alone won't know whether the asserter is awk, sed, grep, or hand-rolled. Once promoted, the SPEC's Constraints section is the durable contract; leaving the tool unnamed there mildly understates the recipe portability commitment that TR-3 was about.
- **Why it matters:** Minor traceability hygiene. The Acceptance Mapping cites `V-IT-1c` which does name the tool, so VERIFY won't be confused. But a future maintainer reading C-21 in isolation could swap the back-reference for an awk arithmetic check (which is what 01_PLAN tried and 02_REVIEW R-001 rejected) without knowing C-21 was supposed to forbid that.
- **Recommendation:** Tighten C-21 to e.g. "`dump` prints `hgatp_ppn` already MODE-stripped; `mm-check` asserts byte-identity with `root_ppn` via a `paste -sd' '` + `grep -E` back-reference." (118 chars — still under the 120 cap.) Optional polish.

---

## Trade-off Advice

### TR-1 `V-UT-6 phrasing: dual-mask invariant vs SV39X4 placement invariant`

- **Related Plan Item:** `R-001` / V-UT-6 / API Surface
- **Topic:** Invariant breadth vs Single-purpose precision
- **Reviewer Position:** Prefer option (a) — add `HGATP_MODE_FIELD_MASK` and pin both coverage and disjointness.
- **Advice:** R-003's stated intent ("dual-mask invariant") is most faithfully captured by `STRIP | FIELD == MAX && STRIP & FIELD == 0`. That phrasing makes the constants self-describing: anyone touching either of them gets a compile error if they break the partition. Option (b) is half as wide (only pins STRIP); option (c) is a different invariant (pins SV39X4 within the field).
- **Rationale:** When future tasks introduce additional `HGATP_MODE_*` values (Sv48x4 = `9 << 60`, Sv57x4 = `10 << 60`, …), the field-mask constant becomes load-bearing. Naming it explicitly is cheaper than discovering it via grep on `0xF << 60` magic numbers.
- **Required Action:** Adopt option (a) — one new `pub const`, one rewritten V-UT-6 line — or justify rejection in 03_PLAN's Response Matrix if the team prefers (b)/(c).
