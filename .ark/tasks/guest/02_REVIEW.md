# `guest` REVIEW `02`

> Status: Open
> Feature: `guest`
> Iteration: `02`
> Owner: Reviewer
> Target Plan: `02_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved
- Blocking: `0`
- Non-blocking: `3`

## Summary

Every HIGH finding from `01_REVIEW.md` is genuinely closed, not merely acknowledged. R-011's eight/seven typo is fixed verbatim in C-20 (exactly seven distinct VS-CSR names; the API surface shows seven matching `write_vs*` fns). R-013's `hfence.gvma` ordering is now pinned by new C-22 ("writes `hgatp = HGATP_MODE_SV39X4 | root_ppn`, issues `hfence.gvma`, and only then publishes the AtomicPtr") and a fresh CHANGELOG row supersedes mm SPEC C-23; Phase 5 steps 4-5 mirror the migration on both sides. R-014's `float` demotion is reflected in V-IT-2's PASS list `{u, r}` and V-IT-3's KNOWN_FAIL list `{c, p, t, s, e, f, m}`. R-017's UART G-stage passthrough is fully excised — prior C-13 removed, C-15's `0x10000000` walk dropped, T-3 reflects the saved ~2 pages, Runtime step 3b explicitly says "UART is not mapped." The `## Spec` is self-contained; the CHANGELOG names every supersede; the constraint count is exactly 28 as claimed. Remaining findings are all MEDIUM/LOW and concern hello.bin reproducibility ergonomics and one minor validation-mapping subtlety; none warrant a third iteration.

The Response Matrix covers R-011..R-017 plus TR-4 and TR-5 with Accepted decisions and concrete resolutions; nothing is silently deferred. Architectural soundness checks out: hgatp programming relocates to `mm::install` is fine because HS-mode loads bypass G-stage when hgatp.MODE=Bare (delaying programming until `Zone::create_default` is observationally equivalent for HS-mode); the existing `mm::install` CAS-from-null guard is unchanged (only `mm::init` no longer calls `install`, so the CAS still observes a single transition from null to the published pointer).

---

## Findings

### R-018 `hello.bin commit + Makefile auto-build creates a brittle reproducibility loop`

- **Severity:** MEDIUM
- **Section:** `## Spec` C-7; `## Implementation` Phase 2 steps 7-8
- **Problem:** C-7 pins that `xvisor/Makefile`'s `build` target "builds `hello.bin` from `hello.S` via `riscv64-unknown-elf-as` + `objcopy -O binary` *before invoking cargo*". Phase 2 step 7 wires the Makefile rule as `hello.bin: hello.S` (timestamp-driven rebuild). Phase 2 step 8 commits `xvisor/guests/hello.bin` to git. The result on a clean checkout: `make build` sees the checked-out `hello.bin`'s mtime *equal to or earlier than* `hello.S`'s, and either rebuilds (touching the working tree, making `git status` non-empty in CI/EXECUTE harness) or no-ops depending on filesystem mtime resolution. Worse, if a contributor lacks `riscv64-unknown-elf-as` (toolchain not installed), the unconditional Makefile prerequisite chain `build: hello.bin` fails even though a perfectly good `hello.bin` is already on disk.
- **Why it matters:** V-IT-1 is the load-bearing acceptance test for G-2 plus C-3, C-7, C-11..C-15, C-19..C-24. A flaky "is the toolchain installed?" gate in front of `make run` makes V-IT-1's pass/fail interpretation unstable; the user's `verify` step then becomes "did the .S rebuild produce the same byte sequence as the committed .bin?" — a question the PLAN does not answer.
- **Recommendation:** Two viable patches; either is acceptable, the executor picks. (a) Commit only `hello.S`, treat `hello.bin` as a build artifact (drop "Commit `hello.bin`" from Phase 2 step 8, add `xvisor/guests/hello.bin` to `.gitignore`); standalone `make run` then strictly depends on the toolchain but has no reproducibility gap. (b) Keep both committed but make the Makefile rule order-only (`hello.bin: | hello.S`) so a committed `.bin` is honored when present, and document that the `riscv64-unknown-elf` toolchain is optional for clean checkouts. Recommend (a) — cleaner; mirrors how other binary artifacts are typically treated. This is patch-in-place class; no re-PLAN required.

### R-019 `C-7 Acceptance row over-claims "hello.S → hello.bin → embed → boot works"`

- **Severity:** LOW
- **Section:** `## Validation` Acceptance Mapping row for C-7
- **Problem:** Row "C-7 | V-IT-1 (hello.S → hello.bin → embed → boot works) + inspection (hello.S committed)" reads as if V-IT-1 validates the full source-of-truth chain. But under the PLAN as written (Phase 2 step 8 commits the .bin, Phase 2 step 7 wires `hello.bin: hello.S`), V-IT-1 normally embeds the *committed* .bin — the as/objcopy step only runs if mtimes say so. So V-IT-1 in practice validates "committed .bin → embed → boot works"; the .S → .bin half is exercised only when a contributor *intentionally* deletes the committed .bin or modifies .S. The acceptance mapping over-claims slightly.
- **Why it matters:** Pure documentation honesty — no functional risk. A future change to `hello.S` that doesn't update the committed .bin would silently regress without V-IT-1 catching it.
- **Recommendation:** Either tighten the row to "V-IT-1 + inspection (rerun `riscv64-unknown-elf-as guests/hello.S -o /tmp/h.o && riscv64-unknown-elf-objcopy -O binary /tmp/h.o /tmp/h.bin && cmp /tmp/h.bin xvisor/guests/hello.bin`)" or — if R-018(a) is taken — simplify to "V-IT-1 (hello.bin built from hello.S at every cargo build)". One-line tweak.

### R-020 `Phase 5 step 4/5 split risks half-applied edit of the mm::init → mm::install migration`

- **Severity:** LOW
- **Section:** `## Implementation` Phase 5 steps 4 and 5
- **Problem:** Phase 5 step 4 reads: "Update `mm::init` to remove the `install` call AND the `hgatp` write AND the `hfence.gvma` — all three relocate to `mm::install` per C-22." Step 5 reads: "Update `mm::install` to write `hgatp` and issue `hfence.gvma` *before* publishing the AtomicPtr." The PLAN states the migration correctly, but the existing `xvisor/src/hal/arch/riscv/mm/mod.rs:60-97`'s `init` does *both* the hgatp write *and* the inline `hfence.gvma` (the `.4byte 0x62000073` encoding) inside one `unsafe` block adjacent to the call to `install(table)`. An executor reading step 4 alone could delete the call to `install` but leave the hgatp + fence in place; or move the hgatp but forget the fence encoding. The two-step phrasing makes the atomicity of the migration implicit.
- **Why it matters:** Low — both steps must be applied for `make run` to succeed, so an incomplete edit surfaces at V-IT-1 time (either no G-stage activation, or stale-TLB faults on first VS-mode load). But the executor's mental model is clearer if the migration is presented as a single transactional edit.
- **Recommendation:** Consolidate Phase 5 steps 4-5 into one bullet: "Migrate the `csrw hgatp` + `hfence.gvma` (the `.4byte 0x62000073`) + `install(table)` triple from `mm::init`'s closing `unsafe` block into `mm::install`'s body, retaining the same ordering (write hgatp → fence → CAS publish). After the migration, `mm::init` ends with `install(table)` and nothing else; `mm::install` is the sole site of the hgatp write and the hfence." One-line consolidation.

---

## Trade-off Advice

### TR-6 `hello.bin in git: build artifact vs. committed binary`

- **Related Plan Item:** C-7 / Phase 2 steps 7-8
- **Topic:** Reproducibility vs. toolchain-free clean checkouts
- **Reviewer Position:** Prefer build artifact (don't commit hello.bin)
- **Advice:** Drop `hello.bin` from the commit; treat it as a build artifact rebuilt from `hello.S` on every clean checkout. The `riscv64-unknown-elf` toolchain is already a hard requirement for every other bare-metal target in the project; adding `as` + `objcopy` to the dependency set is incremental, not new.
- **Rationale:** Binary artifacts in git produce three known failure modes: (1) drift between source and binary (.S edited but .bin not regenerated — exactly R-019 above), (2) noisy diffs on rebuild (binary delta from build-time entropy in metadata sections), (3) merge conflicts that can't be auto-resolved. The committed-.bin path here is small enough (~few bytes) that the diffs are negligible, but the .S-as-source-of-truth contract is cleaner when only the source ships.
- **Required Action:** Optional patch-in-place. Either adopt (commit only .S; .gitignore hello.bin; document the toolchain dep in a `## Implementation` note) or keep current (commit both; tighten R-019's acceptance row). Executor's call — both work.

### TR-7 `mm::install responsibility expansion: bundle vs. layered`

- **Related Plan Item:** C-22 / Phase 5 step 5
- **Topic:** Constraint cohesion
- **Reviewer Position:** Neutral — current bundling is fine
- **Advice:** C-22 bundles three operations into `mm::install`: (1) write hgatp, (2) hfence.gvma, (3) AtomicPtr CAS publish. The bundled form is correct because the three form an indivisible publication contract (publishing without the fence is a TLB-coherency bug; fencing without publishing is wasted work; writing hgatp without either is the broken prior state). Bundling enforces order at the API boundary rather than relying on caller discipline.
- **Rationale:** Matches how single-publisher concurrent data structures are typically built — atomic publish is one operation that encapsulates ordering, not three calls a caller could reorder. Future multi-vCPU work extends this with hartmask + per-VMID `hfence.gvma`, but the publication API stays a single function.
- **Required Action:** Keep with clarification — no change required; the bundling is the right choice and the PLAN can ship as-is on this axis.

---
