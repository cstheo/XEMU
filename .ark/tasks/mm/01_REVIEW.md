# `xvisor-mm` REVIEW `01`

> Status: Closed
> Feature: `xvisor-mm`
> Iteration: `01`
> Owner: Reviewer
> Target Plan: `01_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: `0`
- Non-blocking: `4`

## Summary

The Response Matrix accounts for every 00_REVIEW finding (R-001..R-007, TR-1..TR-6) and the substantive changes deliver what was asked: G-4 retired, NG-4 added, `sample_load` dropped, V-UT-4 recomputed and V-UT-5 added, C-12 alignment policy made explicit, C-21 records the cross-check, C-22 stages the hext CHANGELOG, and `OnceLock` is replaced by the `static mut` + helper pair that the no-std target actually supports. Constraint and goal length budgets are clean (longest is C-14 at 114 chars; G-1 at 76). The `## Spec` is self-contained. Two HIGH items remain: C-21's awk cross-check uses `&` syntax that doesn't survive POSIX/BSD `awk`, and the `static mut TABLE` access path produces `static_mut_refs` warnings under modern Rust that `make clippy -D warnings` will catch — both fixable in one more pass without restructuring. Plus two lower-severity items (constraint vs. step phrasing on C-22; one stray Acceptance Mapping row).

---

## Findings

### R-001 `C-21 awk cross-check is not portable and the value will not fit in awk's 53-bit mantissa`

- **Severity:** HIGH
- **Section:** `## Spec` C-21; `## Implementation` Phase 3.3; `## Runtime` Main Flow step 7; `## Validation` V-IT-1 (final paragraph)
- **Problem:** C-21 asserts `(hgatp_hex & 0x0FFFFFFFFFFFFFFF) == root_ppn_hex` "via awk arithmetic". Three concrete obstacles:
  1. **No `&` operator in POSIX `awk`.** macOS ships BSD `awk` which has neither the `&` operator nor a `and()` function. Only gawk (Linux GNU `awk`) has `and()`. The CI / developer host for this project is macOS (`darwin25.5.0`); `gawk` is not installed (`command not found: gawk`).
  2. **53-bit mantissa.** Even with gawk's `and()`, `hgatp = HGATP_MODE_SV39X4 | root_ppn = 0x8000000000000000 | root_ppn`. Numbers above `2^53` are stored as IEEE doubles in awk and lose low-order bits; the mask result would silently differ from the integer truth.
  3. **Phase 3.3 wording.** "awk-extracts both hex values, strips MODE (top nibble of hgatp), and asserts equality" — even string-level top-nibble stripping needs a tool that handles 16 hex chars losslessly. A bash arithmetic context (`$((16#$hex & ...))`) handles 64-bit on a 64-bit shell, but the mask still has to be expressed as a constant the shell can parse.
- **Why it matters:** This is the headline correctness check added in response to R-003 from 00_REVIEW. As specified, on the actual development machine the awk invocation either errors out (`syntax error near '&'`) or, if rewritten to use gawk's `and()`, produces a wrong answer because the top bit pushes the value past awk's integer range. C-21's invariant cannot be evaluated by the recipe as written.
- **Recommendation:** Replace the awk cross-check with a string-level grep: print one combined line such as `xvisor: mm hgatp_mode=0x8 hgatp_ppn=0x<hex> root_ppn=0x<hex>` and pin a regex with a back-reference so the two PPN fields are identical (e.g. `^xvisor: mm hgatp_mode=0x8 hgatp_ppn=0x([0-9a-f]+) root_ppn=0x\1$`, evaluated with `grep -E` or `awk` `match`). Alternatively, do the masking in Rust (`mm::dump` prints `hgatp_minus_mode=0x<hex>` already masked) and grep equality with `root_ppn`. Either keeps the cross-check, removes the 64-bit arithmetic dependency, and works on POSIX `grep`/`awk`. Update C-21, V-IT-1's awk clause, and Phase 3.3 to match.

### R-002 `static mut TABLE access fails clippy -D warnings under static_mut_refs`

- **Severity:** HIGH
- **Section:** `## Spec` C-20, API Surface (`install` / `table`); `## Implementation` Phase 2.1, Phase 4.2
- **Problem:** The chosen primitive is `static mut TABLE: Option<GStageTable>` with `pub unsafe fn install(table)` and `pub fn table() -> Option<&'static GStageTable>`. Two soundness/lint issues:
  1. Reading `static mut TABLE` to produce a `&GStageTable` (whether `&'static` or otherwise) triggers the `static_mut_refs` lint, which has been warn-by-default since Rust 1.77 and is on the path to deny-by-default. Phase 4.2 runs `cargo clippy -- -D warnings`, so the build will fail.
  2. `pub fn table()` is not marked `unsafe`, but obtaining a reference from a `static mut` requires `unsafe`. The PLAN's "unsafe site is already in the C-14 allow-list" claim relies on the unsafe being inside `mm/mod.rs`, but the call site (from `dump()`) reads the static reference too. Either the helper has to perform the read inside an `unsafe { addr_of!(...) }` block and never materialize a `&` to the static, or the API has to acknowledge the lint exception.
  3. The `GStageTable` itself owns `&'static mut [Pte; 2048]` — placing it in a `static` and handing out `&'static GStageTable` aliases that internal mutable reference. The aliasing is fine because nothing mutates after `install`, but the compiler cannot prove this from `static mut`.
- **Why it matters:** The phase-2 boot will compile but the project's mandatory `make clippy` gate (project CLAUDE.md) will reject it; the Executor will either disable the lint, downgrade `-D warnings`, or rewrite the primitive. Any of those needs to land in the SPEC, not as silent EXECUTE drift.
- **Recommendation:** Pick one and write it into C-20 explicitly:
  - **(a)** Use `core::cell::SyncUnsafeCell<Option<GStageTable>>` (stable since 1.78 — verify) inside a `static`, with `unsafe { &mut *cell.get() }` confined to `install` and `unsafe { &*cell.get() }` confined to `table()` — neither materializes a `&` to a `static mut`.
  - **(b)** Use `AtomicPtr<GStageTable>` with the constructed table leaked into `&'static`; `install` does a single `compare_exchange`, `table()` does `load(Acquire)` and dereferences. No new crate, no `static mut`, no lint exposure.
  - **(c)** Keep `static mut` but use `core::ptr::addr_of!(TABLE)` / `addr_of_mut!(TABLE)` everywhere and have `table()` return `Option<*const GStageTable>` — but then callers need `unsafe` and `dump`'s call site shifts the unsafe burden anyway.
  Option (a) or (b) is cleanest. Update C-20, the API surface signatures (esp. whether `table()` is `unsafe`), and T-5's discussion.

### R-003 `C-22 is a procedural step phrased as a Constraint`

- **Severity:** MEDIUM
- **Section:** `## Spec` C-22
- **Problem:** C-22 reads "Implementation Phase 4 appends a `[**CHANGELOG**]` entry to `.ark/specs/features/xvisor/hext/SPEC.md`." Per the reviewer rubric, Constraints are declarative invariants of the system; a step the executor performs ("Phase 4 appends …") is procedural and belongs in `## Implementation`. The action *is* already in Phase 4.1 — C-22 is duplication that frames a task step as a permanent invariant. Compare with C-15 ("`hext::expected::HGATP` is removed"), which declares the post-state and is appropriate as a constraint.
- **Why it matters:** Once this `## Spec` is promoted to `specs/features/xvisor/mm/SPEC.md`, C-22 will read as a permanent rule about *this iteration's* Phase 4 — a load-bearing reference to the PLAN that doesn't survive promotion (Phase 4 is a PLAN concept, not a SPEC concept). The self-containment rule is borderline broken: a future reader of the SPEC has no `Phase 4` to consult.
- **Recommendation:** Replace C-22 with a declarative invariant about the post-state, e.g. "The hext SPEC carries a `[**CHANGELOG**]` entry naming `xvisor-mm` as the supersede authority for `expected::HGATP` and C-5." Keep the actual append action in Phase 4.1 of `## Implementation` (already present). Update the Acceptance Mapping row for C-22 to point at the same inspection.

### R-004 `Acceptance Mapping row for G-4 references a unit test that exercises PTE bit constants, not the arena`

- **Severity:** LOW
- **Section:** `## Validation` Acceptance Mapping (G-4 row)
- **Problem:** G-4 reads "Hand out 4 KiB and 16 KiB frames from a static page arena." The mapping cites `V-UT-1, V-F-1, V-E-3`. V-UT-1 is the PTE-bit compile-time assertion (`PTE_V==1 && PTE_R==2 …`); it has nothing to do with the arena. V-F-1 (arena exhaustion) and V-E-3 (16 KiB alignment) do cover G-4. The row probably meant to cite an inspection of `arena.rs` (Phase 1.1) for the basic alloc_page handout path, the same way C-11 maps to it.
- **Why it matters:** Coverage is fine in practice (V-F-1 + V-E-3 already exercise both the 4 KiB and 16 KiB primitives), but the wrong V-UT-1 citation leaves a paper trail that VERIFY would have to second-guess.
- **Recommendation:** Replace V-UT-1 in the G-4 row with `inspection of arena.rs (Phase 1.1)` or with `V-IT-1 (root_ppn line is the arena-allocated root)`.

---

## Trade-off Advice

### TR-1 `Awk vs grep-back-reference vs Rust-side masking for the hgatp ↔ root_ppn cross-check`

- **Related Plan Item:** `T-4` / C-21
- **Topic:** Toolchain portability vs Recipe simplicity
- **Reviewer Position:** Prefer B (grep with back-reference) or C (Rust-side mask)
- **Advice:** Drop the awk-arithmetic route. Either (B) print one combined line with both PPNs already in HPA form and pin a back-reference regex, or (C) have `mm::dump` print the already-masked `hgatp_ppn` so the recipe only has to grep for string equality. Both eliminate the 64-bit arithmetic dependency that BSD/macOS `awk` cannot honour.
- **Rationale:** The point of C-21 is to detect a botched MODE shift or a byte-swapped PPN. Neither needs arithmetic — string equality on two hex fields catches both. Doing the mask in Rust also keeps the SPEC honest: there is exactly one definition of "hgatp without MODE".
- **Required Action:** Expand comparison — pick one of (B)/(C), write it into C-21 and Phase 3.3, and adjust V-IT-1's final paragraph.

### TR-2 `static mut + helpers vs SyncUnsafeCell vs AtomicPtr for the one-shot table slot`

- **Related Plan Item:** `T-5` / C-20
- **Topic:** Lint posture vs Idiomatic stable no-std
- **Reviewer Position:** Prefer SyncUnsafeCell or AtomicPtr over raw `static mut`
- **Advice:** Replace the raw `static mut` with one of the two safer-by-construction primitives (R-002 spelled them out). All three keep the unsafe site inside the C-14 allow-list; only `static mut` flunks `static_mut_refs` under `clippy -D warnings`.
- **Rationale:** The 00_REVIEW asked the PLAN to pick *a* primitive and pin it; the choice picked is the one that the project's mandatory clippy gate rejects. Keeping the spirit (no new crate, single unsafe site) while choosing a primitive that the lint accepts is a small edit that prevents an EXECUTE-phase scramble.
- **Required Action:** Expand comparison — pick one of `SyncUnsafeCell` / `AtomicPtr` / `addr_of!`-only access pattern; update C-20, API signatures (esp. `table()`'s unsafe-ness), and T-5.

### TR-3 `C-22 as Constraint vs as Implementation step`

- **Related Plan Item:** `T-4` follow-on
- **Topic:** Spec hygiene
- **Reviewer Position:** Prefer Implementation step
- **Advice:** Demote C-22 from a Constraint to an Implementation step (already redundantly in Phase 4.1). If a declarative invariant is desired, phrase it as "the hext SPEC carries a CHANGELOG entry naming this task as the supersede authority for `expected::HGATP`" (post-state, not action).
- **Rationale:** Once promoted, the `## Spec` block becomes the durable contract; "Phase 4 does X" is not a contract the SPEC can keep. Declarative form survives promotion cleanly.
- **Required Action:** Adopt — rewrite C-22 declaratively or drop it (the Phase 4.1 step suffices).
