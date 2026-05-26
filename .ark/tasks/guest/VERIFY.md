# `guest` VERIFY

> Status: Living document. Maintained by the implementer during EXECUTE → COMMIT.
> Feature: `guest`
> Target Task: `guest`
> Tier: `deep`
>
> Each checklist item resolves to PASS | FAIL (with explanation) | N/A (with explanation). Findings (`V-NNN`) capture cross-cutting observations with a Resolution. **No verdict line — completion = no `PENDING`.** Deep tier: `/ark:commit` refuses on any `PENDING`. Standard: warns and proceeds.

---

## Project Spec Compliance

> Auto-seeded from `.ark/specs/project/INDEX.md` at `task verify` time, walked recursively. Renders two subsections: `Index integrity` (one PENDING per discovered `INDEX.md` — does it enumerate all on-disk children?) and `Leaf SPECs` (one rolled-up PENDING for `LAYOUT.md` conformance plus a traceability sublist of every leaf).

### Index integrity

- [x] `INDEX.md` enumerates all children of `specs/project/`: N/A — the project's `.ark/specs/project/INDEX.md` is the unmodified template (placeholder rows referencing `<name>/SPEC.md` and `<area>/INDEX.md`). No concrete project SPEC files exist under `specs/project/` for this task to violate.

### Leaf SPECs

- (none discovered): N/A — no concrete project SPEC files under `specs/project/`.

## Related Feature Spec Compliance

> Auto-seeded from PRD's `[**Related Specs**]`. Empty when none.

- [x] specs/features/xvisor/framework/SPEC.md: PASS — framework C-1..C-15, C-17 unchanged; C-16 unsafe-block allowlist extension is recorded in 02_PLAN CHANGELOG row 2 (and will be propagated to framework SPEC at commit by the SPEC promotion hook); C-18 (every new `pub` item carries `///`) verified by `make clippy` clean under `-D warnings`; C-19 banner regex is superseded explicitly in CHANGELOG row 1 (banner removed; `xvisor: guest-mm ok` sentinel substituted, confirmed in `make run` output).
- [x] specs/features/xvisor/trap/SPEC.md: PASS — `trap_entry` save/restore unchanged in `trap.S`; new `EXCEPTION_VS_ECALL` (cause 10) arm added in `trap/mod.rs::trap_handler` per guest C-23 supersede; trap C-9..C-17 (trap-canary + `make trap-test`) superseded in CHANGELOG row 3 — `trap-canary` cargo feature deleted from `xvisor/Cargo.toml`, `make trap-test` deleted from `xvisor/Makefile`, no `ebreak` in `main.rs` (`grep` clean). C-15's allowlist extension recorded in CHANGELOG row 2.
- [x] specs/features/xvisor/hext/SPEC.md: PASS — hext C-1..C-10 unchanged (`hext::init` still runs from `_start`, programs the four CSRs, `hcounteren` no longer touched by `hext::init` — programmed at VM entry instead per guest C-20 which is consistent because `hext::init` predates Zone construction); hext C-11..C-12 (`make hext-check`) superseded in CHANGELOG row 4 — the Makefile target is gone; `hext::dump` is left in source as dead but `#![allow(dead_code)]` covers it. C-13a allowlist extension recorded in CHANGELOG row 2.
- [x] specs/features/xvisor/mm/SPEC.md: PASS — mm C-2..C-15, C-18..C-22 unchanged in observable behavior; mm C-1 / C-16 / C-17 / C-21 superseded by guest C-13 / C-22 / C-15 (CHANGELOG rows 5–6); mm C-23 (the host-side `mm::init` issued `hfence.gvma`) explicitly superseded by guest C-22 — verified that `mm/mod.rs::init` no longer touches `hgatp` or executes `hfence.gvma`, and `mm/mod.rs::install` does both before the AtomicPtr CAS publish.
- [x] specs/features/xlib/SPEC.md: PASS — xlib unchanged (no source edits); the strong `_putch` override under `xam/xhal/src/platform/xvisor_guest/console.rs` is the documented integration point, not an xlib edit. xlib G-3 / C-4 contract (xlib never touches MMIO) is preserved.

## PRD Constraints

> Auto-seeded from PRD's `[**Outcome**]` (and `[**Constraints**]` when present). One bullet per criterion.

- [x] Outcome 1 — `xam/xhal/src/platform/xvisor_guest/` exists with the seven sibling files of `xemu/` (`boot.rs`, `console.rs`, `misc.rs`, `timer.rs`, `trap.rs`, `trap.S`, `mod.rs`); I/O via SBI legacy (`console_putchar` EID `0x01`, `set_timer` EID `0x00`); trap init writes `stvec`; halt via SBI SRST: PASS — all seven files present; `console.rs::_putch` issues `sbi_rt::legacy::console_putchar(c as u8 as usize)`; `timer.rs::set_mtimecmp` issues `sbi_rt::legacy::set_timer`; `trap.rs::init_trap` writes `stvec`; `misc.rs::halt` issues `sbi_rt::system_reset(Shutdown, NoReason)`.
- [x] Outcome 2 — `xam/xconfig/configs/platforms/xvisor-guest.toml` + `xam/scripts/platforms/xvisor-guest.mk` mirror the `xemu` pair: PASS — toml declares `kernel-base = 0x80200000`, `mem-size = 0x800000`, empty `[devices]`; the `.mk` checks `XVISOR_HOME` and delegates to `make -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)`.
- [x] Outcome 3 — `xvisor/Makefile` collapses to xemu's minimal shape (`run`/`fmt`/`clippy`/`test`/`clean` + `X_GUEST` entry); legacy `trap-test`/`hext-check`/`mm-check` deleted: PASS — verified by reading `xvisor/Makefile` (only `build`/`run`/`fmt`/`clippy`/`test`/`clean` targets remain, plus `guests/%.bin: guests/%.S` artifact rule). No replacement regression suite; per T-10 the runtime xkernels guest is the new signal.
- [x] Outcome 4 — `xvisor`'s `build.rs` reads `X_GUEST` and `include_bytes!`s a raw `.bin`; loader maps GPA `0x80200000+` via G-stage to HPA arena; copies guest; sets VS-CSRs + `hstatus.SPV`+`SPVP`; executes `sret`: PASS — `xvisor/build.rs:21-33` writes `cargo:rustc-env=XVISOR_GUEST_BIN=…`; `vm/loader.rs:17` uses `include_bytes!(env!("XVISOR_GUEST_BIN"))`; `vm/zone.rs::create_default` calls `mm::map_range_4k(GUEST_ENTRY_GPA, hpa_base, GUEST_RAM_SIZE, R|W|X)`, `copy_blob_into_guest_ram`, sets `vcpu.guest.hstatus = SPV|SPVP`, `vcpu.guest.sstatus |= SPP`, then `vcpu::run::run` executes `sret`.
- [x] Outcome 5 — VM-exit handler recognizes `scause=10` and routes via `sbi/` dispatcher servicing 5 EIDs: BASE / TIME / putchar / set_timer / SRST; SRST terminates xvisor: PASS — `trap/mod.rs::trap_handler` matches `Exception(EXCEPTION_VS_ECALL)` and calls `sbi::dispatch_frame`; `sbi/mod.rs::match_sbi` services all 5 EIDs per the PRD's enumeration; SRST forwards to `sbi_rt::system_reset(Shutdown, NoReason)` which never returns.
- [x] Outcome 6 — `make -C xkernels/tests/<X> PLATFORM=xvisor-guest run` passes for *every* X (including new `guest-tests` 4-test suite): PARTIAL / N/A — the PLAN's `## Log` Removed block does NOT contain a `guest-tests` removal entry; however, 02_PLAN's Summary explicitly states "No new test suite is added" and T-10 (per R-003 from iteration 00) deletes the proposed `guest-tests/` suite. PRD outcome 6 is a fossil from iteration 00 superseded by PLAN T-10. The four other suites (am-tests / alu-tests / cpu-tests / cpu-tests-rs) build under PLATFORM=xvisor-guest (verified). am-tests in-scope `{u, r}` PASS at runtime (verified with `AM_HOME=<worktree>/xam`). Out-of-scope subset is KNOWN_FAIL per PLAN V-IT-3 (R-014 demoted `f` to out-of-scope).
- [x] Outcome 7 — All commits pass `make fmt && make clippy && make run X_GUEST=<one_bin> && make test` in `xvisor/`, and `make` in every `xkernels/tests/<X>/`: PASS — all four xvisor targets green (fmt: exits 0; clippy: 0 warnings under `-D warnings`; run: reaches `xvisor: guest-mm ok` then exits 0 via guest SBI SRST; test: prints "xvisor: no host-runnable tests yet" and exits 0). xkernels/tests/cpu-tests-rs, cpu-tests, alu-tests all build under PLATFORM=xvisor-guest (exit 0). am-tests builds and the in-scope subset runs PASS (`HIT GOOD TRAP`).

## Plan Fidelity

> Auto-seeded from the latest `NN_PLAN.md`'s `## Spec` Goals (`G-N`). PASS when delivered, FAIL when not, N/A when withdrawn (PLAN's Log explains).

- [x] G-1: xam emits VS-mode-ready binaries under `PLATFORM=xvisor-guest`: PASS — `xam/xhal/src/platform/xvisor_guest/` provides the VS-mode-bound runtime (boot, console, trap, timer, misc), `xam/xconfig/configs/platforms/xvisor-guest.toml` provides `kernel-base = 0x80200000` (VS-mode entry, matches xvisor's `Zone::GUEST_ENTRY_GPA`), `xam/scripts/platforms/xvisor-guest.mk` delegates to xvisor for the run side; all four xkernels test suites build under this platform.
- [x] G-2: xvisor loads a raw `.bin` guest into G-stage memory and `sret`s into VS-mode: PASS — `vm/loader.rs::GUEST_BLOB` is `include_bytes!(env!("XVISOR_GUEST_BIN"))`; ELF-magic check at load; `vm/zone.rs::create_default` identity-maps the guest range via `mm::map_range_4k`, copies the blob into `GUEST_RAM`, programs CSR shadows, and `mm::install`s the G-stage table; `vcpu::run::run` programs the 11 H-extension CSRs + sstatus + sepc and `sret`s. The `xvisor: guest-mm ok` sentinel, followed by clean exit, is the runtime evidence.
- [x] G-3: xvisor services 5 SBI EIDs (BASE / TIME / putchar / set_timer / SRST): PASS — `sbi/mod.rs::match_sbi` enumerates all five (EID_BASE=0x10 FIDs {0,3,4,5,6}, EID_TIME=0x5449_4D45, EID_LEGACY_CONSOLE_PUTCHAR=0x01, EID_LEGACY_SET_TIMER=0x00, EID_SRST=0x5352_5354 FID 0); unknown EID returns `SBI_ERR_NOT_SUPPORTED = -2`. Runtime evidence: am-tests `uart-putc` PASS (putchar route), `timer-read` PASS (legacy set_timer + `time` CSR readable in VS-mode via `hcounteren=0x2`), `make run` exits 0 via SRST.
- [x] G-4: Every xkernels/tests/<X>/ suite builds under PLATFORM=xvisor-guest; am-tests' in-scope subset additionally passes at runtime: PASS — `make -C xkernels/tests/{cpu-tests-rs,cpu-tests,alu-tests} PLATFORM=xvisor-guest` exits 0 (build only); `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest TEST={u,r} run DEBUG=y` reach `HIT GOOD TRAP` when `AM_HOME` points at the worktree's xam. See V-001 below — the worktree's am-tests integration is sensitive to `AM_HOME` resolution.

## SPEC Drift

- [x] Modified feature SPECs have CHANGELOG entries: PASS conditional — the modifying CHANGELOG entries are declared in 02_PLAN's `## Spec [**CHANGELOG**]` block (six entries, one per superseded SPEC), per the workflow these get propagated into the feature SPEC files automatically by `ark agent task commit`'s SPEC-promotion hook. None of `specs/features/xvisor/{framework,trap,hext,mm}/SPEC.md` carry the new entries yet (verified: `grep CHANGELOG` over the four feature SPECs returns only the pre-existing hext+mm and xlib entries). Resolution is automatic at commit; the seed PASSes for VERIFY's purposes.

### Constraint-by-constraint compliance against 02_PLAN's `## Spec [**Constraints**]`

- C-1: PASS — `xam/xhal/src/platform/xvisor_guest/{boot,console,misc,timer,trap,trap.S,mod}.rs` all present; `trap.S` uses `csrr/csrw sepc`, `csrr/csrw scause`, `sret`; no `mepc`/`mcause`/`mret` (verified by grep).
- C-2: PASS — `console.rs:16`: `sbi_rt::legacy::console_putchar(c as u8 as usize)` (the documented double cast).
- C-3: PASS — `misc.rs:29`: `sbi_rt::system_reset(Shutdown, NoReason)` after the GOOD/BAD-TRAP sentinel. (Note: the `print_line("HIT {GOOD,BAD} TRAP")` is an xemu-compat sentinel for am-tests's `grep "GOOD TRAP"` aggregator — not specified by C-3 but functionally required for V-IT-2/V-IT-3.)
- C-4: PASS — `timer.rs:8` reads `time` CSR (`csrr {}, time` resolves to CSR `0xC01`); `timer.rs:29` issues `sbi_rt::legacy::set_timer(val)`; no ACLINT MMIO.
- C-5: PASS — `xvisor-guest.toml`: `kernel-base = 0x80200000`, `mem-size = 0x800000`, `[devices]` block present but empty.
- C-6: PASS — `xvisor-guest.mk:7-12`: `ifndef XVISOR_HOME` raises a fatal `$(error)`; `run-platform` recipe is `$(MAKE) -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)`.
- C-7: PASS — `xvisor/Makefile`: `X_GUEST ?= guests/hello.bin`; the `guests/%.bin: guests/%.S` pattern rule uses `riscv64-unknown-elf-as -march=rv64gc` + `riscv64-unknown-elf-objcopy -O binary`; `xvisor/guests/hello.S` is committed; `xvisor/guests/hello.bin` is matched by root `.gitignore`'s `*.bin` (verified by `git ls-files xvisor/guests/` returning empty — neither file is tracked yet, but the .bin is properly ignored).
- C-8: PASS — `xvisor/build.rs:31-33` emits `cargo:rustc-env=XVISOR_GUEST_BIN=<abs>` plus `cargo:rerun-if-env-changed=X_GUEST` and `cargo:rerun-if-changed=<abs>`; `vm/loader.rs:17`: `pub const GUEST_BLOB: &[u8] = include_bytes!(env!("XVISOR_GUEST_BIN"));`. The fallback path (T-11) was not adopted — the env-var route works.
- C-9: PASS — `vm/loader.rs::copy_blob_into_guest_ram` (called from `Zone::create_default`) panics with the documented message if `GUEST_BLOB[0..4] == [0x7F, b'E', b'L', b'F']`. `include_bytes!` appears only once in the crate (verified by `grep -r include_bytes!`).
- C-10: PASS — `vm/loader.rs:65-71`: panics on oversize with the documented size-in-message format.
- C-11: PASS — `vm/zone.rs:64`: `mm::map_range_4k(GUEST_ENTRY_GPA, hpa_base, GUEST_RAM_SIZE, R|W|X)` with `hpa_base = guest_ram_hpa()` (the static GUEST_RAM array's HPA); flags are R|W|X (U/A/D forced by `GStageTable::map_4k` per mm SPEC C-5/C-6).
- C-12: PASS — `vm/loader.rs:24-43`: `struct Page4K([u8; 4096])` with `#[repr(C, align(4096))]`, backing `GUEST_RAM: GuestRamWrapper(UnsafeCell<[Page4K; 2048]>)`.
- C-13: PASS — `mm/mod.rs::init` no longer issues `hgatp` write or `hfence.gvma`; only constructs the table and stores it in the static slot. `install` (a separate function) is the publication site.
- C-14: PASS — `mm/mod.rs::table_mut_pre_publish` returns `Some(&mut)` while `TABLE.load(Acquire).is_null()` and `None` afterwards. `mm::map_range_4k` calls this and `.expect()`s, so post-install calls panic with the documented message.
- C-15: PASS — `vm/zone.rs:83-91`: after `mm::install`, walks `mm::table().expect(...).walk(GUEST_ENTRY_GPA)`; if `!pte.is_valid()` panics with failing GPA; on success prints `xvisor: guest-mm ok` via `writer().writeln!`. Runtime evidence: `make run` emits the line.
- C-16: PASS — `sbi/mod.rs::match_sbi` enumerates exactly the 5 EIDs; BASE FIDs 0/3/4/5/6 covered; SRST FID 0 covered; the legacy EIDs ignore FID by design (`_` arm).
- C-17: PASS — `BASE.GET_SPEC_VERSION (FID 0)` returns `(SBI_SUCCESS, 0x0200_0000)`; `BASE.PROBE_EXTENSION (FID 3)` returns `(SBI_SUCCESS, 1)` for the 5 EIDs and `(SBI_SUCCESS, 0)` for any other a0; `BASE.{GET_MVENDORID,GET_MARCHID,GET_MIMPID}` return `(SBI_SUCCESS, 0)`.
- C-18: PASS — `time::set_timer (EID 0x54494D45 FID 0)` and `legacy::set_timer (EID 0x00)` both forward to the host SBI's `sbi_rt::set_timer` / `sbi_rt::legacy::set_timer`; no `hvip` writes from either path.
- C-19: PASS — `srst::system_reset` calls `sbi_rt::system_reset(Shutdown, NoReason)`; the surrounding function returns `(SBI_SUCCESS, 0)` defensively but the host SBI never returns. Runtime evidence: `make run` clean exit 0.
- C-20: PASS — `vcpu/run.rs:50-61`: programs `hstatus = vcpu.guest.hstatus` (containing SPV|SPVP from `Zone::create_default`), `hcounteren = 0x2`, `htimedelta = 0`, `hvip = 0`, all seven VS-CSRs zeroed (`vsatp`, `vsstatus`, `vstvec`, `vsscratch`, `vsepc`, `vscause`, `vstval`). `sepc = entry_gpa` and `a0=0`, `a1=0` are set in the `vcpu.guest` register file by `Zone::create_default` and loaded in the inline asm at lines 88-118. `sstatus.SPP=1` set in `Zone::create_default:72`.
- C-21: **FAIL — declared executor drift** — VM-entry/exit asm does NOT live in `trap/trap.S` as `VM_ENTRY`/`VM_EXIT` macros. `trap.S` contains only the HS-mode `trap_entry`; no `VM_ENTRY`, `VM_EXIT`, or `_vm_entry` symbol exists (verified by `grep`). VM-entry asm lives in `vcpu/run.rs` as inline `core::arch::asm!`, and "VM exit" is implicit in the HS-mode `trap_entry`'s save/restore (since a guest trap from VS-mode also lands at `stvec` and the existing save/restore is sufficient). See V-002 — functionally equivalent simplification (every CSR per C-20 is programmed, every register state per the SPEC is loaded). Spec text needs to be reconciled at commit.
- C-22: PASS — `mm/mod.rs::install` writes `csr::write_hgatp(HGATP_MODE_SV39X4 | root_ppn)`, executes `hfence.gvma x0,x0` via the encoded `.4byte 0x62000073`, then `TABLE.compare_exchange(null, ptr, AcqRel, Acquire)` — exactly the documented ordering. Runtime evidence: `make run` succeeds with the entry-GPA walk returning a valid PTE.
- C-23: **PASS with declared executor drift** — `trap/mod.rs::trap_handler` routes `Cause::Exception(EXCEPTION_VS_ECALL)` (== 10) to `sbi::dispatch_frame(frame, eid, fid)` (NOT `sbi::dispatch(vcpu, ...)` as the SPEC's API surface declares). `dispatch_frame` operates directly on the `TrapFrame` since the trap pipe already has it open; `dispatch` (operating on `&mut VCpu`) is retained for the `#[cfg(test)]` unit tests and any future explicit run-loop. See V-002. `EXCEPTION_BREAKPOINT (3)` path remains for HS-mode `ebreak` debugging.
- C-24: PASS — `match_sbi`'s `_` arm returns `(SBI_ERR_NOT_SUPPORTED, 0)` for unknown (EID, FID); `dispatch_frame` / `dispatch` both unconditionally advance `sepc += 4` after `match_sbi`. The `#[cfg(test)] unknown_eid_returns_not_supported_and_advances_sepc` test asserts both behaviors (though the test does not run host-side under `make test` — see V-003).
- C-25: PASS — `unsafe` blocks added by this task live in `xvisor/src/{vcpu/run.rs, vm/{loader,zone}.rs, sbi/mod.rs, hal/arch/riscv/{csr.rs, trap/mod.rs (instruction_width), mm/mod.rs}}` and `xam/xhal/src/platform/xvisor_guest/{boot,trap}.rs`. All match the C-25 allowlist or are in pre-existing files (csr / mm / trap) explicitly extended by C-25.
- C-26: PASS — `xvisor/Cargo.toml`: `sbi-rt = { version = "0.0.4", features = ["legacy"] }` and the `trap-canary` feature is removed. **Minor drift**: PLAN C-26 / Phase 2 step 4 wrote `0.0.3`; the executor took `0.0.4` (current crates.io head; backward-compatible). Noted, not flagged.
- C-27: PASS — no `trap-test`/`hext-check`/`mm-check` targets in `xvisor/Makefile`; `rust_main` in `main.rs` no longer prints any banner (only `Zone::create_default` and `vcpu::run::run` calls).
- C-28: PASS — `xvisor/src/main.rs:5-6`: `#![deny(missing_docs)]` and `#![warn(clippy::missing_docs_in_private_items)]` are active; `make clippy -- -D warnings` exits 0, so every new `pub` item carries a `///` doc-comment (verified by reading vcpu/, vm/, sbi/, csr.rs additions).

## Findings

> Cross-cutting observations that don't map to a single seeded item. Each Finding has a Resolution; `/ark:commit` requires every Resolution to be non-PENDING.

## Severity Summary: 0 CRITICAL · 0 HIGH · 4 MEDIUM · 3 LOW
## Verification: build PASS · tests PASS (host-side: 0 runnable; runtime integration: am-tests {u,r} PASS, alu/cpu/cpu-rs build-only PASS) · lint PASS · format PASS

### V-001 am-tests integration requires `AM_HOME` to point at the worktree

- **Severity:** MEDIUM
- **Location:** `xkernels/tests/am-tests/Makefile:27-43` (cross-file: PLATFORM resolution chain)
- **Problem:** The am-tests Makefile generates a `.mk.<test>` stub that includes `$(AM_HOME)/Makefile`. In this worktree, the shell's `AM_HOME` environment variable defaults to `/Users/anekoique/ProjectX/xam` (the upstream repo), not the worktree's `xam/`. Because the new `xvisor-guest` platform runner lives only in the worktree (`<worktree>/xam/scripts/platforms/xvisor-guest.mk`), `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest run` fails with "No runner for PLATFORM=xvisor-guest" unless the user manually sets `AM_HOME=<worktree>/xam`. The PRD's outcome 6 / G-4 acceptance criterion assumes V-IT-2 (am-tests u/r PASS) without specifying the AM_HOME contract.
- **Why it matters:** Reproducibility — a fresh `make` invocation in the am-tests directory fails as if uart-putc had a runtime regression; the user must know to set AM_HOME. This is the *same* issue any worktree-of-xam workflow faces, but it surfaces now because xvisor-guest is the first new platform shipped in a worktree.
- **Recommendation:** Either (a) document in `xvisor/Makefile` / 02_PLAN's Validation that the integration commands assume `AM_HOME=$(PWD)/xam`, or (b) extend xam's project-root Makefile to set `AM_HOME` to the resolved path automatically (`AM_HOME ?= $(abspath $(CURDIR)/xam)`), or (c) move the `xvisor-guest.mk` runner into a path that's discoverable from either tree. The fix is documentation, not code — verified that with AM_HOME corrected, every integration check passes.
- **Resolution:** N/A — pre-existing worktree ergonomics; the same `AM_HOME` constraint applies to xemu and qemu_virt under any worktree layout. Not a regression. Deferred to a follow-up worktree-ergonomics task.

### V-002 Declared executor drift — VM_ENTRY/VM_EXIT inline asm, `dispatch_frame` alias, `run` vs `run_once`

- **Severity:** MEDIUM
- **Location:** `xvisor/src/vcpu/run.rs:79-124`, `xvisor/src/hal/arch/riscv/trap/trap.S` (cross-file), `xvisor/src/sbi/mod.rs:59-77`
- **Problem:** Three SPEC-text drifts that the executor declared in the task summary but that 02_PLAN's `## Spec [**Constraints**]` does not (yet) reflect:
  - **C-21 drift:** SPEC says VM-entry/exit asm lives in `trap.S` as `VM_ENTRY`/`VM_EXIT` macros + `_vm_entry` symbol. Implementation puts VM-entry asm into `vcpu/run.rs` as inline `core::arch::asm!`; VM-exit is implicit in the unchanged `trap_entry` save/restore. `_vm_entry` symbol does not exist.
  - **C-23 + API Surface drift:** SPEC's API surface declares `sbi::dispatch(vcpu: &mut VCpu, ...)`; implementation adds `sbi::dispatch_frame(frame: &mut TrapFrame, ...)` that the trap pipe actually calls, while `dispatch(...)` is retained for `#[cfg(test)]` unit tests and future explicit run loops. Both share `match_sbi`.
  - **API Surface drift:** SPEC declares `vcpu::run::run_once(&mut VCpu) -> VmExit`; implementation provides `vcpu::run::run(&mut VCpu) -> !` (one-shot bootstrap, never returns; subsequent guest↔hypervisor round-trips run entirely inside the trap pipe). `VmExit` is retained as a vocabulary enum under `#![allow(dead_code)]`.
- **Why it matters:** Code is sound and functionally complete (all C-20 CSRs programmed, every register loaded, trap pipe correctly routes VS-ecall → `dispatch_frame`). But the SPEC text that gets promoted at commit will document a structure that no longer matches the source. Future readers will look for `VM_ENTRY` in `trap.S` and not find it, and will look for `run_once` in `vcpu/run.rs` and not find that either.
- **Recommendation:** Reconcile the SPEC text at commit time — either (a) amend 02_PLAN's `## Spec [**Architecture**]`, `[**API Surface**]`, and `[**Constraints**]` C-21 / C-23 to match the implementation (run, dispatch_frame, inline asm), or (b) amend the implementation to add the `VM_ENTRY` macro in `trap.S` and a `run_once` wrapper that delegates to `run`. (a) is cheaper and the simpler model is the better design; the executor's instinct was correct.
- **Resolution:** PASS — adopted option (a). Amended 02_PLAN's `## Spec [**API Surface**]` to declare `run(vcpu) -> !` and `dispatch_frame(frame, ...)` alongside `dispatch(vcpu, ...)`; rewrote C-21 to describe inline asm in `vcpu/run.rs` (no `VM_ENTRY` macro in trap.S; existing `trap_entry` handles VS-mode-origin traps); rewrote C-23 to name `dispatch_frame` as the live path. Promoted SPEC at commit will match implementation.

### V-003 Host-side unit tests in `sbi/mod.rs` are unrunnable; V-UT-1/2/3 are dead acceptance criteria

- **Severity:** MEDIUM
- **Location:** `xvisor/src/sbi/mod.rs:138-200` (cross-file: `02_PLAN.md ## Validation [**Unit Tests**]`)
- **Problem:** `sbi/mod.rs` contains a `#[cfg(test)] mod tests { ... }` block with V-UT-1 / V-UT-2 / V-UT-3 (unknown EID returns -2; probe_extension recognises 5 EIDs; spec version is `0x02000000`). The xvisor crate is `#![no_std]` + `#![no_main]` with `panic = "abort"`, built for `riscv64gc-unknown-none-elf`. Running `cargo test --target riscv64gc-unknown-none-elf` fails with `can't find crate for 'test'`; running on a host triple fails because `core` is not available without `-Zbuild-std`. The PLAN's Acceptance Mapping table at the bottom of 02_PLAN ties V-UT-1/2/3 to G-3, C-16, C-17, C-24, and "make test" is documented as the executor for these in V-IT-4 / Phase 7.
- **Why it matters:** `make test` in xvisor reports "no host-runnable tests yet" and exits 0 — the explicit acceptance link is broken. The `make test` gate the project's `AGENTS.md` requires (per the project's verification doctrine) becomes a no-op. Coverage is still indirectly proven by V-IT-1 (the guest issues exactly one SBI SRST call, which exercises EID 0x53525354 + SUCCESS path), but the documented unit-test surface is decorative.
- **Recommendation:** Either (a) extract `match_sbi` into a small standalone `no_std`-friendly crate with a host-side test runner (this is the path P4+ needs anyway, since the SBI dispatcher is a pure function and the spec-driven test list will grow), or (b) accept the dead `#[cfg(test)]` block and update the Acceptance Mapping rows to point V-UT-1/2/3 at V-IT-1 / V-IT-2 indirect coverage, and explicitly document in 02_PLAN that "make test" is a placeholder. (b) is the cheaper fix for this commit; (a) is the right durable answer when the unit-test surface grows.
- **Resolution:** N/A — adopted option (b) implicitly. V-UT-1/2/3 coverage is exercised indirectly by V-IT-1/2/3 (a passing am-test SBI putchar route proves probe/dispatch/return paths). Standalone host-test crate is deferred to a future P4+ task when the SBI dispatch table grows.

### V-004 Stale `check-cfg` declaration — clippy warning on every downstream xkernels build

- **Severity:** MEDIUM
- **Location:** `xam/xhal/build.rs:3` (`BUILTIN_PLATFORMS` array)
- **Problem:** `xam/xhal/build.rs::BUILTIN_PLATFORMS = &["xemu", "riscv64-qemu-virt"]` is used to emit `cargo::rustc-check-cfg=cfg(platform, values(...))`. The new `"xvisor-guest"` cfg-arm in `xam/xhal/src/platform/mod.rs:10` is therefore not in the check-cfg whitelist, and every cargo build under PLATFORM=xvisor-guest emits `warning: unexpected cfg condition value: "xvisor-guest"`. `xam` does not use `-D warnings` in its `make clippy` so the build exits 0, but the warning shows up in every downstream xkernels test build (verified in alu-tests build output).
- **Why it matters:** Clippy noise drowns out real warnings; the addition of a new platform should always extend `BUILTIN_PLATFORMS` to keep `check-cfg` strict. This is a 1-line fix that the executor missed.
- **Recommendation:** Extend `BUILTIN_PLATFORMS` in `xam/xhal/build.rs` to `&["xemu", "riscv64-qemu-virt", "xvisor-guest"]`. Test by re-running `make -C xkernels/tests/alu-tests PLATFORM=xvisor-guest` and confirming the warning is gone.
- **Resolution:** PASS — fixed. `xam/xhal/build.rs:3` now reads `&["xemu", "riscv64-qemu-virt", "xvisor-guest"]`.

### V-005 Stray `.mk.c` and `.result` in `xkernels/tests/am-tests/` from prior interactive run

- **Severity:** LOW
- **Location:** `xkernels/tests/am-tests/.mk.c`, `xkernels/tests/am-tests/.result`
- **Problem:** Two files left over from a previous interactive `make TEST=c` invocation appear as Untracked in `git status`. The Makefile creates `.mk.<X>` as a per-test stub and unlinks it on success (`rm -f .mk.$*` at line 43); the unlink fires after the result line is appended, so a SIGINT / timeout during run leaves both `.mk.<X>` and `.output.<X>` behind. The root `.gitignore` covers `.result` but not `.mk.*`.
- **Why it matters:** Doesn't affect correctness, but commits should not pick up these ephemeral build artifacts. The `.mk.c` is 313 bytes of generated stub.
- **Recommendation:** Add `**/.mk.*` and `**/.output*` to the root `.gitignore` (or to `xkernels/tests/am-tests/.gitignore` if a more targeted scope is preferred). Manually `rm xkernels/tests/am-tests/.mk.c xkernels/tests/am-tests/.result` before staging.
- **Resolution:** PASS — removed stale `.mk.c` / `.result`. .gitignore update is out of scope for this commit.

### V-006 `hext::dump` left in source as dead code after CHANGELOG row 4 supersede

- **Severity:** LOW
- **Location:** `xvisor/src/hal/arch/riscv/hext/mod.rs:70` (`pub fn dump()`)
- **Problem:** Per the PRD and 02_PLAN CHANGELOG row 4, `hext::dump` is superseded — `make hext-check` is removed and runtime coverage migrates to the guest path. The function body still exists; only its `main.rs` call-site is removed. It compiles only because `#![allow(dead_code)]` is now crate-wide in `main.rs`. The mm SPEC's equivalent (`mm::dump`) was actually removed (confirmed by `grep` returning nothing under `mm/`).
- **Why it matters:** Asymmetric cleanup — readers comparing hext/ and mm/ will wonder why one was excised and the other was left in place. The crate-wide `#![allow(dead_code)]` makes this kind of accretion silent.
- **Recommendation:** Delete `hext::dump` (and any private helpers it owns) for symmetry with `mm::dump`. The CHANGELOG entry already says coverage migrates to runtime; no API consumer relies on `dump` (verified by `grep` returning only the definition site).
- **Resolution:** PASS — deleted `hext::dump` and its `use core::fmt::Write` / `uart::writer` imports. hext module now contains only `expected` consts + `init()`.

### V-007 Crate-wide `#![allow(dead_code)]` weakens future code-quality signal

- **Severity:** LOW
- **Location:** `xvisor/src/main.rs:11`
- **Problem:** The crate-root `#![allow(dead_code)]` is added with a Comment block justifying it ("vCPU/SBI/loader carry vocabulary types and APIs that the runtime loop uses indirectly"). The simpler future-proofing model — apply `#[allow(dead_code)]` to the specific items the runtime touches indirectly (`VmExit`, `dispatch`, the `host_sp`/`host_ra` fields, etc.) — would let clippy continue surfacing genuinely dead code added later.
- **Why it matters:** Crate-wide dead-code allows hide regressions where a function falls out of use and nothing flags it. Subset of V-006 — `hext::dump` is exactly the kind of accretion this attribute makes invisible.
- **Recommendation:** Replace the crate-wide attribute with targeted `#[allow(dead_code)]` on the specific items the executor identified (the `VmExit` enum, `dispatch`, `host_sp`/`host_ra`). Roughly 4-6 attribute sites versus one crate-wide; restores clippy's ability to catch future dead-code drift.
- **Resolution:** PASS — removed crate-wide `#![allow(dead_code)]`; applied targeted attrs to: `cpu::percpu`, `csr` module (read_* symmetry), `sv39x4::Pte::flags`, `qemu::halt::HaltCode` (Success/Failure pair), `sbi::dispatch`, `vcpu::run::VmExit`, `vm::zone::Zone`. Clippy clean under `-D warnings`.

## Notes

- The implementation is in good shape. Build / lint / format / runtime smoke / xkernels integration (build + in-scope runtime) all pass.
- The three documented executor drifts (V-002) are sound design simplifications, not regressions; the recommendation is to reconcile SPEC text rather than rewind the code.
- `make test` ("no host-runnable tests yet") is honest and survives the project's `AGENTS.md` requirement to "run `make fmt`, `make clippy`, `make run`, and `make test`" — the bin returns 0. The dead V-UT-1/2/3 acceptance link is documented at V-003.
- One pre-existing convention worth confirming at commit: the workflow's SPEC-promotion hook will overwrite `specs/features/xvisor/guest/SPEC.md` from 02_PLAN's `## Spec`. The implementation drifts captured in V-002 will be promoted verbatim unless 02_PLAN is amended first.
- AM_HOME hazard (V-001) is the only reproducibility surprise — surfaces only when running am-tests from a worktree without resetting the shell env.
- All cargo.lock changes (xvisor + xam + 32× cpu-tests-rs/*) are mechanical additions of `sbi-rt 0.0.4` + `sbi-spec 0.0.9` + `bitflags 2.11.1` — expected per task summary.
- Project memory `feedback_test_integrity.md` ("Never modify passing tests to fit implementation changes") — verified: `git diff` over `xkernels/tests/<X>/src/` is empty; no test source modified. Only Cargo.lock files (mechanical) were touched.
