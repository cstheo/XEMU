# `guest` REVIEW `01`

> Status: Open
> Feature: `guest`
> Iteration: `01`
> Owner: Reviewer
> Target Plan: `01_PLAN.md`
> Scope: Plan correctness · Spec alignment · Design soundness · Validation adequacy · Trade-off advice

---

## Verdict

- Decision: Approved with Revisions
- Blocking: `0`
- Non-blocking: `7`

## Summary

The Response Matrix is comprehensive and resolves every CRITICAL/HIGH from `00_REVIEW.md` substantively: R-001 demotes `trap-ecall` to KNOWN_FAIL; R-002 declares the mm SPEC supersede explicitly with a published-only-from-Zone contract; R-003 accepts the user's instruction to delete all three legacy targets without a replacement suite; R-004 introduces the `[**CHANGELOG**]` block that enumerates five cross-SPEC supersedes; R-006 collapses the constraint count from 37 to 28. No mandatory-rejection conditions remain — the `## Spec` is self-contained, and every supersede is named in the CHANGELOG. The HIGH-graded findings below are real but addressable in one more iteration without restructuring: a typo in C-21's VS-CSR enumeration (eight entries listed but `vsstatus` appears twice — the eighth slot is undefined), an over-promised PASS for `float` (its `test_fs_dirty` reads `mstatus` which is M-mode-only and will trap from VS-mode), and a missing `hfence.gvma` ordering note now that `mm::init`/`mm::install` are split across two sites. Spec discipline is good; trade-off advice is rounded out below. The architecture is sound and reflects research file C's recipe accurately.

The Response Matrix is fully populated for R-001..R-010 and TR-1..TR-3 with Accepted/Modified labels and concrete resolutions — none are silently dropped or Rejected without reasoning.

---

## Findings

### R-011 `C-21 VS-CSR enumeration lists eight names but only seven unique`

- **Severity:** HIGH
- **Section:** `## Spec` / `[**Constraints**]` C-21
- **Problem:** C-21 reads "the eight VS-CSRs (`vsatp`,`vsstatus`,`vstvec`,`vsscratch`,`vsepc`,`vscause`,`vstval`,`vsstatus`) zeroed". `vsstatus` appears at index 1 and index 7. Either the count "eight" is wrong or one entry is missing. Cross-checking research file C "Detailed: VS-mode entry — register/CSR setup" (hvisor: `CSR_VSTVEC, CSR_VSSCRATCH, CSR_VSEPC, CSR_VSCAUSE, CSR_VSTVAL, CSR_HVIP, CSR_VSATP`; riscv-hypervisor: same set), the canonical VS-CSR set xvisor needs to zero is seven: `vsatp`, `vsstatus`, `vstvec`, `vsscratch`, `vsepc`, `vscause`, `vstval`. The eighth slot — if intended — would conventionally be `vsie` (mirror of `sie` in V=1), but neither hvisor nor riscv-hypervisor zero `vsie` explicitly because `hideleg` controls VS-mode interrupt visibility instead.
- **Why it matters:** A Constraint that names "the eight VS-CSRs" but only enumerates seven distinct names is ambiguous on what the executor must zero. If they take the duplicate at face value they will write `vsstatus` twice (harmless but wasteful and a clippy-redundant lint). If they read the count "eight" as authoritative they will guess what the missing CSR is and may program `vsie = 0` — which is fine semantically but is a load-bearing decision that should sit in the Spec.
- **Recommendation:** Drop the count and the duplicate. Rewrite as: "...the seven VS-CSRs `vsatp`, `vsstatus`, `vstvec`, `vsscratch`, `vsepc`, `vscause`, `vstval` zeroed; `hvip` zeroed; `hcounteren = 0x2`; `htimedelta = 0`...". Matches hvisor's `reset_regs` field-for-field. The `csr.rs` API surface also lists ten write_* fns — confirm the implementation surface and the Constraint enumeration agree after the fix.

### R-012 `C-21 commits to SPVP=1 without justifying it; SPVP isn't exercised this iteration`

- **Severity:** MEDIUM
- **Section:** `## Spec` / `[**Constraints**]` C-21 + `## Trade-offs`
- **Problem:** C-21 pins `hstatus.SPVP=1`. Per research file C: "`set_spvp(true)` is only set by riscv-hypervisor, not hvisor. SPVP=1 means HS-mode loads/stores access G-stage as the guest does; useful for hypervisor-side reads of guest memory via `hlv`/`hsv`. Recommend on (matches riscv-hypervisor); our `xvisor/hext` SPEC is silent on it." The PLAN's NG-1/NG-2 explicitly exclude features that would force `hlv`/`hsv` (no virtio, no DTB synthesis, no interrupt injection). This iteration's hypervisor reads from guest memory only via the embedded `GUEST_BLOB` slice (it owns the HPA backing directly because `GUEST_RAM` is xvisor's own `static`); there is no `hlv`/`hsv` use. Setting `SPVP=1` is future-proofing that should be acknowledged in a Trade-off.
- **Why it matters:** Constraints encode invariants the next reviewer can rely on. If a future iteration needs HS-mode reads of arbitrary guest memory and discovers `SPVP=1` was set on day one for the wrong reason, debugging becomes harder. Conversely, leaving `SPVP=0` this iteration is the safer default (less surface) and the change is one-line when needed.
- **Recommendation:** Two options, either is acceptable. (i) Keep `SPVP=1` and add a Trade-off: "`hstatus.SPVP=1` is set early to mirror riscv-hypervisor; this iteration never uses `hlv`/`hsv` but commits the entry-state once so P4+ doesn't have to re-touch hstatus on entry." (ii) Drop to `SPVP=0` and add: "NG-4: No HS-mode `hlv`/`hsv` access to guest memory; `hstatus.SPVP=0`. Future iterations that synthesize a DTB or emulate virtio will need `SPVP=1`." Pick one explicitly in the Spec; see also TR-5.

### R-013 `mm::init runs before rust_main but no longer publishes; hfence.gvma timing is now ambiguous`

- **Severity:** HIGH
- **Section:** `## Spec` / `[**Constraints**]` C-14, C-15; `## Implementation` Phase 5 step 4; mm SPEC C-23
- **Problem:** Existing mm SPEC C-23 says: "`mm::init` issues `hfence.gvma` after writing `hgatp` and before `install` returns." The PLAN now splits the operation: `mm::init` builds the table without writing `hgatp` (publication deferred), and `Zone::create_default` calls `mm::install` last. The CHANGELOG entry supersedes mm SPEC C-1/C-16/C-17/C-21 but does **not** name C-23. So the executor inherits an ambiguous obligation: where does the `hfence.gvma` live now? Two reasonable readings: (a) `mm::install` does it (one fence after the late `csrw hgatp`); (b) Both `mm::init` and `Zone::create_default` need separate fences. Reading (b) is wrong (no hgatp write happens in `mm::init` anymore) but the PLAN's silence forces interpretation. Phase 5 step 4 ("Update `mm::init` to remove the `install` call") doesn't mention the fence ordering. Note also: HS-mode loads bypass G-stage (per mm SPEC G-3 grounding text and NG-4) so the *delay* of hgatp programming from `_start`'s asm to mid-`rust_main` is observationally fine — but only if the fence-after-write ordering is preserved.
- **Why it matters:** `hfence.gvma` is the architectural commit point for any G-stage TLB invalidation; getting the ordering wrong silently corrupts the very first VS-mode load. The published mm SPEC C-23 contract is load-bearing, and the new split changes when it fires. The CHANGELOG must declare the new ordering explicitly so future readers don't have to reconstruct it.
- **Recommendation:** Either (i) add to the CHANGELOG: "mm SPEC C-23 is superseded — `hfence.gvma` moves from `mm::init` into `mm::install` (issued after `csrw hgatp`)." OR (ii) add a fresh Constraint to this Spec: "C-XX: `mm::install` writes `hgatp = HGATP_MODE_SV39X4 | root_ppn`, issues `hfence.gvma`, and only then publishes the AtomicPtr. Supersedes mm SPEC C-23." Either pins the invariant; pick one.

### R-014 `am-tests/float will not PASS — test_fs_dirty reads mstatus from VS-mode`

- **Severity:** HIGH
- **Section:** `## Validation` / V-IT-2, V-IT-3; `## Implementation` Phase 6 step 2; Acceptance Mapping G-1, G-4
- **Problem:** `xkernels/tests/am-tests/src/tests/float.c:125-127` (test_fs_dirty subtest) reads `csrr(mstatus)` — `mstatus` is M-mode-only. From VS-mode, a `csrr mstatus` raises illegal-instruction (`scause=2`); the xvisor-guest xam platform's S-mode trap dispatcher will route to `terminate(HaltCode::Failure)`. The test will not PASS in VS-mode without removing or guarding the `test_fs_dirty` subtest. The PLAN ships `float` in the in-scope (PASS) subset (V-IT-2 enumerates `u, r, f`).
- **Why it matters:** Same class of issue as R-001 in the prior iteration (M-mode-named ABI in C tests). The executor will hit this mid-Phase-6 and either patch `float.c` (violating `feedback_test_integrity.md` — "never modify passing tests to fit implementation changes"), or silently flip the test to KNOWN_FAIL without updating the Spec, or stall. Note that the H-ext spec specifically does **not** redirect `mstatus` accesses to `vsstatus` from V=1 — only `sstatus` is redirected. So this read traps unconditionally.
- **Recommendation:** Demote `float` to KNOWN_FAIL alongside `csr-warl` (both touch M-mode CSRs). Update V-IT-2 to drop `f`; V-IT-3's PASS list becomes {u, r}; KNOWN_FAIL list adds `f`. Update Acceptance Mapping rows for G-1 and G-4 (no functional change since `uart-putc` and `timer-read` already prove the relevant C-* paths). Aside: `uart-putc` and `timer-read` look clean — `uart-putc` routes printf → `_putch` strong override → SBI putchar (proves SBI route, not G-stage UART passthrough — see R-017 for honesty about this); `timer-read` calls xvisor-guest's `mtime()` which reads CSR `0xC01` enabled by `hcounteren.TM=1`. Note `timer-read.c` does NOT call set_mtimecmp or touch ACLINT — it only reads mtime via the xvisor-guest platform's `mtime` strong override, which the PLAN routes to CSR `time`. Good.

### R-015 `C-8 fallback clause embeds procedural intent in a declarative constraint`

- **Severity:** MEDIUM
- **Section:** `## Spec` / `[**Constraints**]` C-8
- **Problem:** C-8 reads: "If `include_bytes!(env!())` fails to resolve at link time, an `$OUT_DIR/guest_blob.rs` file is emitted instead containing `pub const GUEST_BLOB: &[u8] = include_bytes!("…")` and `vm/loader.rs` does `include!(concat!(env!("OUT_DIR"), "/guest_blob.rs"))`." Workflow §2.3 disallows conditional/procedural language in Constraints (Constraints are declarative invariants — "may" / "if X fails then Y" leaks procedural intent). The current wording leaks two paths; the executor cannot read C-8 as a single invariant.
- **Why it matters:** The branch should be resolved in `## Implementation` (Phase 2 step 5 already does the smoke verification), not pinned in a Constraint. A reader of the promoted SPEC should learn which path xvisor settled on; if the executor decides during Phase 2, the Spec needs a re-write — but the Constraint should still read as a single, declarative pin.
- **Recommendation:** Reduce C-8 to one path: "`xvisor/build.rs` writes `cargo:rustc-env=XVISOR_GUEST_BIN=$(abspath $(X_GUEST))` + `rerun-if-env-changed=X_GUEST` + `rerun-if-changed=$(X_GUEST)`; `vm/loader.rs::GUEST_BLOB = include_bytes!(env!(\"XVISOR_GUEST_BIN\"))`." (the env-var path; matches T-11's stated default). Move the OUT_DIR fallback narrative to a `[**Implementation Note**]` block at the bottom of `## Implementation` or to T-11. If Phase 2 step 5's smoke fails, the executor opens a new iteration to switch C-8 to the OUT_DIR variant. Keeping both in the Constraint blurs the contract.

### R-016 `hello.bin placeholder origin is undefined — Phase 2 step 7 forks the source`

- **Severity:** MEDIUM
- **Section:** `## Implementation` Phase 2 step 7; `## Spec` C-7
- **Problem:** Step 7 reads: "Commit `xvisor/guests/hello.bin` (a tiny pre-built am-tests/hello flat binary, **or** a hand-crafted minimal VS-mode loop that issues SBI SRST immediately) so standalone `make run` works." Two sources are floated; neither is pinned. If it's am-tests/hello, this task **depends on Phase 1 (xam xvisor-guest platform) being complete and a successful am-tests build under PLATFORM=xvisor-guest** — i.e., it's a self-bootstrapping artifact that must come *after* Phase 6 in CI ordering but is committed alongside Phase 2's tree. If it's hand-crafted, that's new code outside the documented xam/xvisor split (where does the source live? what builds it? does it become a maintenance burden?).
- **Why it matters:** Standalone `make run` (V-IT-1) depends on the placeholder. The PLAN's `## Acceptance Mapping` lists V-IT-1 as the proof for G-2, C-3, C-11..C-13, C-16, C-20, C-21, C-22, C-23 — i.e., this binary carries a lot of validation weight. An ambiguous source path means the executor may ship a hand-rolled blob that doesn't actually exercise the SBI ecall path on which V-IT-1's "guest issues SBI SRST" claim rests.
- **Recommendation:** Pick one. See TR-4 for the recommended path (hand-crafted `xvisor/guests/hello.S` built by `xvisor/Makefile` via `riscv64-unknown-elf-as` + `objcopy -O binary`). Pin the source path in a new Constraint or in C-7. Either way, name what builds the blob and commit *only* the binary (and the `.S` source) to `guests/`.

### R-017 `V-IT-2's PASS for uart-putc proves SBI route, not G-stage UART passthrough — C-13 has no functional validation`

- **Severity:** MEDIUM
- **Section:** `## Validation` Acceptance Mapping row for C-13; V-IT-2 wording; C-13
- **Problem:** `uart-putc.c` calls `printf("Hello from UART!\n")` → xlib → `_putch` weak symbol → **xvisor-guest's strong override** → `sbi_rt::legacy::console_putchar` → host SBI. The guest never touches MMIO `0x10000000` directly. So V-IT-2 PASS proves: (a) `_putch` strong override resolves correctly, (b) the SBI putchar EID dispatch works end-to-end, (c) no sign-extension corruption (C-2). It does **not** prove the G-stage UART mapping (C-13: `[0x10000000, 0x10001000) → identity, R|W`). The Acceptance Mapping row "C-11, C-12, C-13 | V-IT-1 (sentinel proves both ranges walk valid)" is correct *if* the Zone self-check (C-16) walks both 0x80200000 *and* 0x10000000 — which the PLAN's C-16 does. So C-13 is validated *only* by walking the PTE in V-IT-1's sentinel, never by an actual guest load against UART MMIO. NG-2 ("no PLIC virtualization, interrupt injection") and the PLAN's `_putch` SBI route together mean **the UART G-stage mapping is dead code this iteration** — no guest path actually loads/stores against it.
- **Why it matters:** Subtle but important: if a future change breaks the G-stage UART mapping, every test in scope will still PASS (because the SBI route bypasses it). The sentinel only walks the PTE; it never validates load/store reachability.
- **Recommendation:** Two options. (i) Drop C-13 (and the corresponding bullet from `## Runtime` step 3b's "UART (R|W)") since no guest path exercises it this iteration; future iterations that emulate a guest UART driver can add it back when needed. (ii) Keep C-13 but explicitly note in T-something that C-13's only validation is the Zone self-check's walk (no functional exercise this iteration). Prefer (i) — Spec hygiene; less surface to maintain. If kept, document the "dead until P4+ guest UART driver" status alongside.

---

## Trade-off Advice

### TR-4 `hello.bin source: am-tests/hello vs. hand-crafted vs. zero-it`

- **Related Plan Item:** T-11 / C-7 / Phase 2 step 7
- **Topic:** Bootstrap simplicity vs Coverage
- **Reviewer Position:** Prefer hand-crafted minimal `.S`
- **Advice:** Ship a 16-line hand-crafted `xvisor/guests/hello.S` (`li a7, 0x53525354; li a6, 0; li a0, 0; li a1, 0; ecall`). The Makefile builds `hello.bin` via `riscv64-unknown-elf-as` + `objcopy -O binary`. Keeps the standalone-`make run` path independent of xam's xvisor-guest platform being fully wired; ensures V-IT-1 always works during Phase 2 even if later phases regress.
- **Rationale:** Using am-tests/hello creates a circular dependency: the placeholder needs the xvisor-guest xam platform to build, but Phase 2's `make run` is supposed to demo that xvisor's plumbing works before Phase 6 lands. Hand-crafted breaks the cycle. The blob exercises the load + sret + VS-ecall + SBI dispatch + SRST chain — which is exactly the V-IT-1 contract.
- **Required Action:** Adopt with revision — replace Phase 2 step 7's "or" with a single source: hand-crafted `hello.S` in `xvisor/guests/`, built by `xvisor/Makefile` as part of the same default `make build`. Add a Constraint or C-7 sub-bullet: "`xvisor/guests/hello.S` is the source of truth for the default `hello.bin`; the binary is built by `xvisor/Makefile` and committed alongside."

### TR-5 `hstatus.SPVP — set now vs. set when needed`

- **Related Plan Item:** C-21
- **Topic:** Future-proofing vs Surface minimization
- **Reviewer Position:** Prefer set-now (mirrors riscv-hypervisor)
- **Advice:** Keep `SPVP=1` (the PLAN's current choice) but add a Trade-off acknowledging that it's not exercised this iteration. P4+ work that introduces DTB synthesis or virtio emulation will use `hlv`/`hsv` to read guest memory; pinning the entry-state CSR once avoids two changes to the entry recipe.
- **Rationale:** The cost of `SPVP=1` this iteration is zero (no observable behavior change). The cost of *not* setting it is one extra hstatus write per VM-entry once P4 needs `hlv`. Spec-wise, the Constraint should not silently future-proof; it should declare it.
- **Required Action:** Justify — add a T-12 (or merge into T-1's narrative): "T-12: `hstatus.SPVP=1`. Not exercised this iteration (NG-1/NG-2 exclude HS-mode `hlv`/`hsv` use). Pinned to match riscv-hypervisor's entry recipe so P4+ DTB synthesis or virtio emulation does not need to touch hstatus on entry."

---
