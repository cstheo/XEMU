# `hext` REVIEW `01`

> Status: Open
> Feature: `hext`
> Iteration: `01`
> Owner: Reviewer
> Target Plan: `01_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: `0`
- Non-blocking: `2`

## Summary

The substantive resolutions for the seven prior findings landed correctly: R-001's `## Log` Removed block names framework NG-2 and trap NG-1 verbatim and preserves the trust model through NG-3; R-002 drops the procedural G-4 and the new G-4 carries the missing-`-cpu` capability; R-004 takes the relaxation path with C-6 pinning `csrrs 0x600, x0, t<reg>` and V-E-1 enforcing by grep; R-005 reads `hext::init();` without an unsafe wrap; R-006 adds C-16; R-007 cleans the Acceptance Mapping. The cause-code arithmetic (`hedeleg = 0xf00400`, `hideleg = 0x444`) re-checks out. Two non-blocking issues remain: R-003 was only partially resolved — C-11, C-13b, C-14a, C-14b still exceed 120 chars after the split despite the Response Matrix asserting "All ≤120 chars" — and C-15 (untouched, but ~135 chars) is in the same boat. Neither blocks execution.

---

## Findings

### R-003 `C-11/C-13b/C-14a/C-14b/C-15 still exceed 120-char constraint ceiling`

- **Severity:** MEDIUM
- **Section:** `## Spec` → `[**Constraints**]`; `## Log` → Response Matrix row R-003
- **Problem:** The Response Matrix at `01_PLAN.md:47` asserts "All ≤120 chars" after the C-13/C-14 splits. Measured lengths of the constraint text (the bullet body after the `- ` list marker):
  - C-11 (`01_PLAN.md:142`) — 135 chars. Trimmed from 00_PLAN's 145 but still over.
  - C-13b (`01_PLAN.md:145`) — 130 chars.
  - C-14a (`01_PLAN.md:146`) — 125 chars.
  - C-14b (`01_PLAN.md:147`) — 125 chars.
  - C-15 (`01_PLAN.md:148`) — 137 chars (untouched from 00_PLAN; not raised originally but in the same ceiling-violation cluster, worth flagging now while the same edit pass is open).
  C-13a, C-16, and the previously-flagged C-7/C-9 now comply. The R-003 acceptance is therefore partial, not complete as the matrix claims.
- **Why it matters:** Spec discipline at deep tier matters more because the SPEC promotes verbatim. The matrix overstating compliance is the part that bites: a future review pass scanning the matrix will record R-003 as closed and the lines will calcify. Each over-length constraint also tends to bundle two obligations (e.g., C-13b welds "extends framework C-16" + "durable record of that extension" together; C-14a/b are individually short enough but still over 120; C-15 conjoins "arch-local" + "no cross-arch re-export" + "RISC-V-only" with two em-dashes).
- **Recommendation:** Either tighten each over-length constraint to ≤120 chars (suggested splits below) or correct the Response Matrix to record R-003 as "Accepted (partial)" with the residual line numbers enumerated. Suggested tightenings:
  - C-11: drop "with default features" (covered by C-10 implicitly) and drop "QEMU through `tee /tmp/xvisor-hext.log`" → "`make hext-check` builds, runs xvisor under QEMU with stdout teed to `/tmp/xvisor-hext.log`, then greps the five lines."
  - C-13b: split into "C-13b: Framework SPEC C-16's unsafe-block allowlist is extended by C-13a." and let the "durable record" phrasing live as a one-liner Architecture comment, not a separate constraint.
  - C-14a: drop the parenthetical `(`scause = 0x2`)` → state it once in C-14a, drop from C-14b; e.g., "C-14a: Missing `-cpu rv64,h=true` causes the first H-ext CSR write to raise illegal-instruction (scause=0x2)." (118 chars).
  - C-14b: "C-14b: P1's trap dispatcher routes scause=0x2 to `terminate(HaltCode::Failure)` after one log line." (104 chars).
  - C-15: split em-dash → "C-15: `hext::init`/`hext::dump` are arch-local; no cross-arch `hal::hext` re-export." (90 chars) and let "H-extension is RISC-V-only" live in the Trade-offs section if needed.

### R-008 `G-2 borderline over 80-char Goal ceiling`

- **Severity:** LOW
- **Section:** `## Spec` → `[**Goals**]`
- **Problem:** G-2 at `01_PLAN.md:65` reads "Expose typed H-ext CSR wrappers in `hal::arch::csr` matching `write_stvec` style." — measured at 86 chars including the leading `- ` list marker, 84 chars without it. The rubric ceiling is ≤80 chars. The 00 reviewer did not flag the same line in 00_PLAN; raising it now as LOW for completeness rather than as a regression.
- **Why it matters:** Goals are the SPEC's headline contract; the ceiling exists so reviewers can scan them at speed. One borderline goal is cosmetic but worth a one-token trim while the constraint pass is open.
- **Recommendation:** Optional. "Expose typed H-ext CSR wrappers in `hal::arch::csr` like `write_stvec`." (76 chars) keeps the meaning and lands under the ceiling. Reject this if the author considers it noise — LOW severity does not block.

---

## Trade-off Advice

No new trade-off advice. The five TR-* positions from 00_REVIEW (numeric CSR addresses, conservative `hedeleg`, standalone `hext-check`, `hstatus.SPV` set in P2, `hext/` subdirectory) were all Adopted in 01_PLAN's Response Matrix and re-affirmed by the Trade-offs section (T-1..T-5 plus a new T-6 documenting the R-004 relaxation path). No new design-space splits were introduced that warrant fresh reviewer position.
