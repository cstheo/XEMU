# `hext` REVIEW `00`

> Status: Open
> Feature: `hext`
> Iteration: `00`
> Owner: Reviewer
> Target Plan: `00_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: `0`
- Non-blocking: `7`

## Summary

The substantive design is sound: the four CSR values are arithmetically correct (`hedeleg = 0xf00400`, `hideleg = 0x444`), the boot ordering correctly leverages P1's `trap_entry` to catch missing-H-ext as illegal-instruction (`scause=0x2`), and the Spec is self-contained with no back-references to prior iterations. The Acceptance Mapping covers every Goal and Constraint, the unsafe-allowlist extension follows the precedent set by trap SPEC C-15, and the trade-offs section honestly explores real alternatives. Findings cluster around (a) a missing `## Log` supersede entry for framework SPEC NG-2 and trap SPEC NG-1, both of which forbid H-extension CSR writes — the contradiction is intentional and roadmap-scheduled, but the supersede must be declared explicitly per the deep-tier contract; (b) G-4 reads as a constraint (procedural posture), not a verb-led capability; (c) several constraints exceed the 120-char declarative-sentence ceiling; and (d) C-6's "other `hstatus` fields untouched" claim has no validation that would actually catch a regression. None blocks execution if the Response Matrix in the next iteration addresses the HIGH item.

---

## Findings

### R-001 `Log lacks explicit supersede entry for framework NG-2 / trap NG-1`

- **Severity:** HIGH
- **Section:** `## Log`
- **Problem:** `00_PLAN.md:17` records the Log as `` `None in 00_PLAN` ``. The PLAN directly contradicts two existing feature non-goals: framework SPEC NG-2 — `No H-extension CSR writes (\`hgatp\`, \`hstatus\`, \`hedeleg\`, \`hideleg\`); H-extension presence is taken on trust from the OpenSBI handoff` (`.ark/specs/features/xvisor/framework/SPEC.md:13`) and trap SPEC NG-1 — `No H-extension CSR writes (\`hedeleg\`, \`hideleg\`, \`hstatus\`, \`hgatp\`) — P2` (`.ark/specs/features/xvisor/trap/SPEC.md:12`). The hext PLAN unambiguously adds those writes, which under the mandatory deep-tier review rule is a SPEC contradiction. Under the strict letter of the contract this is CRITICAL; severity is reduced to HIGH because both source NGs are explicit scheduled deferrals (trap NG-1 literally ends `— P2`), the PRD itself acknowledges the supersede (`PRD.md:23` — "tightens NG-2 by closing the P2 deferral"), and the substantive design is correct. The supersede is intentional; it is simply not declared in the document.
- **Why it matters:** Without a `## Log` Removed/Changed entry, downstream maintainers reading framework/trap SPECs in isolation still see "No H-ext CSR writes" as an active non-goal. The hext SPEC becomes the durable record only if the supersede is enumerated where reviewers will see it during the next promotion. Future tasks may otherwise re-litigate the decision or, worse, propagate the obsolete trust model.
- **Recommendation:** Replace the placeholder Log line with a real `## Log` block carrying a `### Removed/Changed` subsection listing two rows: (i) framework SPEC NG-2 — superseded; H-ext CSR writes now performed at boot, trust model preserved by NG-3 (no `misa.H` probe); (ii) trap SPEC NG-1 — superseded; the P2 deferral marker is now closed. No other `## Log` content is needed for a 00 iteration (no prior review to respond to).

### R-002 `G-4 is procedural, belongs in Constraints`

- **Severity:** MEDIUM
- **Section:** `## Spec` → `[**Goals**]`
- **Problem:** `00_PLAN.md:28` declares G-4 as `H-ext setup runs unconditionally in every boot; no cargo feature gate.` Per the rubric, "A 'procedure that controls X' is a Constraint, not a Goal." This sentence is declarative posture about *how* the feature is wired, not a verb-led capability the SPEC delivers. C-10 (`00_PLAN.md:103`) already restates the same rule as a constraint — verbatim, in fact. Goals should describe what the CPU/binary can now do; constraints govern how the rule is enforced.
- **Why it matters:** G-4 inflates the Goal count without naming a new capability and creates a duplicate-constraint hazard: a future PLAN editing C-10 may accidentally diverge from G-4. Spec discipline matters more at deep tier because the SPEC is what gets promoted.
- **Recommendation:** Delete G-4. Keep C-10 unchanged; it already carries the intent. Renumber acceptance-mapping rows that referenced G-4 to point at C-10 instead (or drop them — C-10's row already exists at `00_PLAN.md:217`).

### R-003 `Several constraints exceed the 120-char declarative ceiling`

- **Severity:** MEDIUM
- **Section:** `## Spec` → `[**Constraints**]`
- **Problem:** The rubric requires constraints to be "one declarative sentence (≤120 chars)." The following exceed: C-7 (`00_PLAN.md:100`, ~140 chars), C-9 (`00_PLAN.md:102`, ~155 chars), C-11 (`00_PLAN.md:104`, ~145 chars), C-13 (`00_PLAN.md:106`, ~190 chars), C-14 (`00_PLAN.md:107`, ~205 chars). C-13 in particular packs the unsafe-allowlist extension and the "durable record" attestation into one sentence.
- **Why it matters:** Long constraints are harder to grep, harder to validate one-to-one against tests, and tend to bundle multiple obligations that should each be enforceable independently. Trap SPEC C-15 set the precedent for slightly long unsafe-allowlist constraints, but C-14 in particular is two sentences welded together.
- **Recommendation:** Split each over-limit constraint into ≤120-char declarative sentences. Suggested splits: C-13 → one sentence for the unsafe-block file set, a second sentence for the framework-C-16 extension claim; C-14 → one sentence stating "missing `-cpu` causes illegal-instruction at the first H-ext CSR write", a second stating the dispatcher routes to `terminate(Failure)`. The "durable record" phrasing can become a single closing constraint that names both extensions at once.

### R-004 `C-6 invariant ("other hstatus fields untouched") has no enforceable validation`

- **Severity:** MEDIUM
- **Section:** `## Spec` → `[**Constraints**]` C-6; `## Validation` → V-E-1
- **Problem:** C-6 (`00_PLAN.md:99`) claims `set_hstatus_spv` touches only bit 7. V-E-1 (`00_PLAN.md:197`) acknowledges that the grep regex `hstatus=0x[0-9a-f]+` does not pin specific bit values because OpenSBI's pre-handoff `hstatus` is not deterministic. The Acceptance Mapping points C-6 → V-E-1, but V-E-1 explicitly does not test the invariant — it documents that the test cannot.
- **Why it matters:** Validation Completeness requires every Constraint to have ≥1 enforcing entry, with "real tests beat code review for anything string-scannable." A `csrrs` op with immediate `1<<7` is correct by construction, but the SPEC encodes the invariant as a check-able property; if a future refactor swaps `csrrs` for `csrw <full mask>`, no test catches it. The two natural enforcements are (a) a unit-test-by-inspection static assert that the wrapper uses `csrrs` (string-scannable), or (b) a dump-and-readback that captures `hstatus` *before* `init`, then after, and asserts only bit 7 flipped.
- **Recommendation:** Either change V-E-1 to enforce the property — capture pre-init `hstatus` (add a fifth dump line for `hstatus_pre`), then assert `(hstatus_post ^ hstatus_pre) == (1 << 7)` in the grep harness — or relax C-6 to "`set_hstatus_spv` is implemented via `csrrs` with immediate `1<<7`" and validate by grep over the asm body. Either path makes the constraint enforceable.

### R-005 `Implementation Phase 3 wraps a safe call in unsafe`

- **Severity:** LOW
- **Section:** `## Implementation` → Phase 3 step 1
- **Problem:** `00_PLAN.md:156` says: "add `unsafe { hext::init(); }` before the call to `rust_main`. (init contains the unsafe CSR writes; the wrapper function itself can be safe but the body uses unsafe.)" The API surface at `00_PLAN.md:85` declares `pub fn init();` (no `unsafe`). Wrapping a safe call in an `unsafe { }` block is a clippy warning under `-D warnings` (specifically `clippy::unnecessary_safety_block` is not enabled, but `unused_unsafe` is on by default in rustc and would fire).
- **Why it matters:** Inconsistency between the API surface declaration and the Implementation step is the kind of small drift that bites during `make clippy`. The `_unused_unsafe_` warning would fail the build under `#![deny(warnings)]` or `-D warnings`.
- **Recommendation:** Drop the `unsafe { ... }` wrap. Call site reads `hext::init();` exactly. If the author prefers the unsafe block (to flag that `init` is doing unsafe work internally), then declare `pub unsafe fn init()` instead and update C-13's unsafe-block list to include `boot.rs` for this specific reason. Pick one path.

### R-006 `Public doc-comments for new items not explicitly required by Spec`

- **Severity:** LOW
- **Section:** `## Spec` → `[**API Surface**]`
- **Problem:** Framework SPEC C-18 (`.ark/specs/features/xvisor/framework/SPEC.md:123`) enforces `#![deny(missing_docs)]` + `#![warn(clippy::missing_docs_in_private_items)]` at the crate root, so doc comments are de-facto required. The hext PLAN adds eight new public items in `csr.rs` plus `expected`, `init`, `dump`, and an `hext` module, but does not call out that each must carry a `///` doc comment. The build will enforce this, but the SPEC should make the obligation visible.
- **Why it matters:** Reviewer experience: a future task author should not need to rebuild to discover that every new `pub` symbol needs documentation. A one-line constraint pinning the rule prevents iteration loss.
- **Recommendation:** Add a single constraint after C-15: "Every public item added by this feature carries a `///` doc comment; the crate-root `#![deny(missing_docs)]` from framework C-18 enforces this at build time." Optional; the build already enforces it.

### R-007 `Acceptance Mapping omits G-4 row after removal of G-4`

- **Severity:** LOW
- **Section:** `## Validation` → `[**Acceptance Mapping**]`
- **Problem:** Forward-looking note tied to R-002: if G-4 is dropped per that finding, the acceptance row `G-4 | V-IT-2` at `00_PLAN.md:206` becomes orphaned. Independently, the current G-4 → V-IT-2 mapping is sound (V-IT-2 explicitly says `make run` also exercises the unconditional path).
- **Why it matters:** Bookkeeping; ensures the matrix stays in sync with the Goals list.
- **Recommendation:** When applying R-002, also remove the G-4 row from the Acceptance Mapping. The V-IT-2 validation entry stays in place — it still proves C-10.

---

## Trade-off Advice

### TR-1 `Numeric CSR addresses vs assembler mnemonics`

- **Related Plan Item:** `T-1`
- **Topic:** Compatibility vs Self-documentation
- **Reviewer Position:** Prefer A (numeric)
- **Advice:** Keep the numeric choice. The wrapper function names (`write_hedeleg`) carry the documentation at the call site, and `0x602`/`0x603`/`0x680`/`0x600` are taken directly from the RISC-V Privileged Spec H-ext chapter — they are the canonical identifiers, not magic numbers.
- **Rationale:** Mnemonic recognition for H-ext CSRs has shifted across LLVM versions; `llvm-mc` 14 and earlier reject `hedeleg` outright. Numeric addresses make the asm body invariant under toolchain bumps. The legibility cost is paid once at the wrapper-name level and recovered everywhere else.
- **Required Action:** Keep with clarification — annotate each wrapper's asm with a short comment naming the CSR (e.g., `// 0x602 = hedeleg`) so a reader doesn't have to cross-reference the privileged spec to decode the address.

### TR-2 `Conservative hedeleg vs maximalist`

- **Related Plan Item:** `T-2`
- **Topic:** Future-proofing vs Smallest Defensible Surface
- **Reviewer Position:** Prefer A (conservative)
- **Advice:** Adopt the conservative mask as planned. The five H-ext-specific causes (10 = ecall-from-VS, 20/21/22/23 = guest page faults + virtual-instruction) are exactly the events that *only HS-mode can handle*. Other causes have meaningful HS-mode default handling already provided by P1's classifier.
- **Rationale:** A maximalist mask would route causes that we are not yet equipped to service (e.g., supervisor ecalls from VS-mode would land before there is a guest-call dispatcher). The conservative mask fails closed — anything unexpected stays in its native handler — and P3 can widen one cause at a time as guest-side need surfaces.
- **Required Action:** Adopt.

### TR-3 `Standalone make hext-check vs cfg feature`

- **Related Plan Item:** `T-3`
- **Topic:** Build symmetry vs Conditional surface
- **Reviewer Position:** Prefer A (standalone target)
- **Advice:** Keep `hext-check` as a Makefile target without a feature gate. The asymmetry of gating `dump` while keeping `init` unconditional would create two divergent boot paths for no real gain.
- **Rationale:** Unlike the `trap-canary` case (where `ebreak` is a real disruption — it would always trap if compiled in unconditionally), `hext::dump` is four read-only UART writes, free in production, and provides forensic value for any future boot-time investigation. Cargo features should gate behavior that is intentionally inert in non-canary builds; `dump` is not inert by design.
- **Required Action:** Adopt.

### TR-4 `hstatus.SPV set in P2 vs deferred to P3`

- **Related Plan Item:** `T-4`
- **Topic:** Posture completeness vs Defer-until-needed
- **Reviewer Position:** Prefer A (set in P2)
- **Advice:** Set SPV now. It is one of the four CSR fields named by the roadmap as part of "hypervisor posture" and asserting its value in `make hext-check` proves the full pre-guest configuration. The accidental-`sret`-into-VS hazard mentioned in T-4 is real but mitigated: with `hgatp = 0` the first guest fetch will take an instruction-guest-page-fault (cause 20), `hedeleg` bit 20 is set so it lands in HS-mode, and P1's default arm calls `terminate(Failure)`. Visible failure, not silent corruption.
- **Rationale:** Splitting the SPV write to P3 would leave P2 with an incomplete `hext-check` (only three of four fields asserted) and force a second SPEC supersede in P3 to flip the same bit. Doing it now keeps the supersede count at one.
- **Required Action:** Adopt.

### TR-5 `hext module placement (hal/arch/riscv/hext/) vs flatten into csr.rs`

- **Related Plan Item:** `T-5`
- **Topic:** Policy/mechanism separation
- **Reviewer Position:** Prefer A (subdirectory)
- **Advice:** Keep the `hext/` subdirectory. The split mirrors trap SPEC's layout — `csr.rs` holds the *primitive* (read/write a CSR by address), `hext/` holds the *policy* (which masks, in what order, when to dump). Co-locating policy with primitive would expand `csr.rs` past its single-responsibility role.
- **Rationale:** Codebase consistency matters for navigability. Trap chose the same split for the same reason (`csr.rs` for `write_stvec`, `trap/` for the dispatcher). Future arch backends will plug into `hext/` in the same shape.
- **Required Action:** Adopt.
