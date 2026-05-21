# `hext` REVIEW `02`

> Status: Open
> Feature: `hext`
> Iteration: `02`
> Owner: Reviewer
> Target Plan: `02_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: `0`
- Non-blocking: `2`

## Summary

R-008 lands cleanly: G-2 (`02_PLAN.md:54`) measures 76 chars, comfortably under the 80-char Goal ceiling. R-003 is again partially resolved: four of the five over-length constraints flagged in 01_REVIEW now comply (C-13b = 73, C-14a = 114, C-14b = 101, C-15 = 86 — measuring the bullet body after the `- ` list marker, consistent with 01_REVIEW's convention), but **C-11 still measures 126 chars** — six over the ceiling — despite the Response Matrix line at `02_PLAN.md:44` asserting "Every constraint in this PLAN now respects the ceiling." A second issue surfaces in the same scan: C-16 (added in iteration 01, untouched here, never previously measured) at 121 chars sits one char over the ceiling. The substantive design is unchanged from 01_PLAN and remains correct — cause-code arithmetic re-verifies (`hedeleg = 0xf00400`, `hideleg = 0x444`), the `## Spec` is self-contained, the Acceptance Mapping covers every Goal and Constraint with no stale rows, the Response Matrix tracks both R-003 and R-008 with Accepted decisions. Neither finding blocks execution; iteration 03 is the natural place to close both.

---

## Findings

### R-009 `C-11 still exceeds 120-char ceiling after R-003 tightening`

- **Severity:** MEDIUM
- **Section:** `## Spec` → `[**Constraints**]` C-11; `## Log` → Response Matrix row R-003
- **Problem:** The Response Matrix at `02_PLAN.md:44` records R-003 as Accepted and claims "Every constraint in this PLAN now respects the ceiling." Measuring the bullet body after the `- ` list marker (the convention 01_REVIEW used to size C-11 at 135 chars), C-11 at `02_PLAN.md:131` measures **126 chars** — six over the 120 ceiling. The 01_PLAN text was "`make hext-check` builds with default features, runs QEMU through `tee /tmp/xvisor-hext.log`, then greps the five expected lines." (135 chars). The 02_PLAN rewrite drops the "builds with default features" clause but reads "runs xvisor under QEMU with stdout teed to `/tmp/xvisor-hext.log`, then greps the five expected lines." — still 6 chars over. Iteration 01's `## Log` Changed entry says the same tightening went in ("C-11 tightened to ≤120 chars by dropping the redundant 'with default features' clause"), so the gap is between assertion and measurement. The other four R-003 targets clear the ceiling cleanly: C-13b (73), C-14a (114), C-14b (101), C-15 (86).
- **Why it matters:** This is the second iteration in a row where the Response Matrix overstates R-003's compliance. At deep tier the `## Spec` promotes verbatim; one residual 126-char constraint calcifies the violation into the feature SPEC and makes the rubric's "≤120 char" rule a polite suggestion rather than a contract. The matrix overstatement is the corrosive part — a future review pass scanning the matrix records R-003 as closed and stops measuring.
- **Recommendation:** Tighten C-11 to ≤120 chars. Suggested rewrite (115 chars after the `- ` marker): "C-11: `make hext-check` runs xvisor under QEMU with stdout teed to `/tmp/xvisor-hext.log`, then greps the expected lines." (drops "five" — quantity is already pinned by C-12 / V-IT-1). Alternative (114 chars): "C-11: `make hext-check` boots xvisor in QEMU, tees stdout to `/tmp/xvisor-hext.log`, and greps the five expected lines." Or correct the Response Matrix to "Accepted (partial); C-11 still 126 chars, scheduled for 03." Pick one.

### R-010 `C-16 sits one char over the 120 ceiling`

- **Severity:** LOW
- **Section:** `## Spec` → `[**Constraints**]` C-16
- **Problem:** C-16 at `02_PLAN.md:138` measures 121 chars by the 01_REVIEW convention (bullet body after `- ` marker): "C-16: Every new `pub` item added by this feature carries a `///` doc comment; framework C-18 enforces this at build time." This constraint was added in iteration 01 (per R-006) but never measured by 01_REVIEW; flagging now while the same edit pass is open rather than letting it persist into the promoted SPEC.
- **Why it matters:** One char over the ceiling is cosmetic in isolation, but combined with R-009's residual it makes the deep-tier "≤120 chars" rule look advisory. Promoting the SPEC verbatim means a future reviewer reading the feature SPEC will see two over-length constraints with no record that they were ever measured.
- **Recommendation:** Optional trim. Suggested rewrite (118 chars): "C-16: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time." (drops "added by this feature" — the constraint scope is already this PLAN's deltas by default). LOW severity does not block; the author may also choose to wave this through if R-009 is being closed independently and adding C-16 to the same diff is cheap.

---

## Trade-off Advice

No new trade-off advice. The six T-* positions (T-1..T-6) carried forward from 01_PLAN are unchanged; the Trade-offs section in 02_PLAN re-affirms each. No new design-space splits introduced.
