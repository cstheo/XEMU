# `guest` PLAN `01`

> Status: Draft
> Feature: `guest`
> Iteration: `01`
> Owner: Executor
> Depends on:
> - Previous Plan: `00_PLAN.md`
> - Review: `00_REVIEW.md`

---

## Summary

Bundle roadmap phases P2.5 (xam `xvisor-guest` HAL platform) and P3 (xvisor
guest loader + vCPU + first VS-mode entry + minimal SBI shim) into one
deep-tier task. Demo bar is the existing `xkernels/tests/` suites running
under `PLATFORM=xvisor-guest`: am-tests' in-scope subset passes at runtime;
the other three suites build-gate. Collapse `xvisor/Makefile` to the
xemu-style minimal shape with `X_GUEST=<path>` entry; delete the legacy
`trap-test`/`hext-check`/`mm-check` targets unconditionally — the runtime
guest tests *are* the new regression suite. No new test suite is added.

## Log

[**Added**]

- C-12: xvisor reserves a `static GUEST_RAM` and identity-maps it with `R|W|X`.
- C-16: `Zone::create_default` self-checks the G-stage walk for `0x80200000` + `0x10000000` and emits a single `xvisor: guest-mm ok` sentinel before `sret`. Resolves R-008's coverage gap without re-introducing host-side grep targets.
- T-11: include_bytes! verification step in Phase 2 with OUT_DIR fallback documented per TR-3.

[**Changed**]

- G-4 is restated as a build/runtime split; G-5 retired.
- C-14, C-15 restated as a complete contract for table mutation; mm SPEC C-1/C-20 superseded explicitly via `[**CHANGELOG**]` entry (declared below).
- C-2 pins the `c as u8 as usize` cast per R-009.
- C-19 dropped the `csrc hvip` over-specification per R-005.
- C-21 collapsed (was C-21..C-23) per R-006.
- C-26 collapsed (was C-27+C-35) per R-006.
- T-3 arithmetic corrected per R-010.

[**Removed**]

- G-5 (guest-tests replacement) — no replacement suite is being shipped; runtime xkernels apps are the regression suite (user direction; resolves R-003).
- All references to `xkernels/tests/guest-tests/` — the new suite is *not* created.
- 00_PLAN C-30, C-31, C-34 (guest-tests-related constraints) — irrelevant now.
- 00_PLAN C-36 (`make test` placeholder) — admission, not invariant (R-006).
- 00_PLAN C-37 (xkernels integration scope) — moved to Validation V-IT-4 only (R-006).
- All inline cross-SPEC supersede references — moved to `[**CHANGELOG**]` block.

[**Unresolved**]

- None.

[**Response Matrix**]

| Source | ID | Decision | Resolution |
|--------|----|----------|------------|
| Review | R-001 | Accepted | `trap-ecall` demoted to KNOWN_FAIL in V-IT-3 (alongside csr-warl, plic-access, timer-irq, soft-irq, smc). M-mode-named TrapFrame stays untouched. Acceptance Mapping G-1 row updated. |
| Review | R-002 | Accepted | mm SPEC C-1 + C-20 superseded by this task's Spec: `mm::init` no longer calls `install`; publication moves to `Zone::create_default` after guest mappings are populated. Explicit `[**CHANGELOG**]` entry in this Spec. |
| Review | R-003 | Accepted with revision | User direction: *remove* all three Makefile targets AND skip the `xkernels/tests/guest-tests/` suite the prior iteration proposed. No replacement coverage. The Zone self-check sentinel (new C-16) preserves the bare minimum signal that the G-stage map is built; everything else collapses into "the runtime guest is the regression suite." |
| Review | R-004 | Accepted | `## Log` declares every cross-SPEC supersede (this section). `[**CHANGELOG**]` block at the bottom of `## Spec` enumerates supersede targets for promotion. |
| Review | R-005 | Accepted | `csrc hvip, t0` dropped from set_timer constraint (now C-19); replaced with reference to NG-2. |
| Review | R-006 | Accepted | C-21+C-22+C-23 collapsed into one C-21; C-27+C-35 collapsed into C-26; C-36, C-37 removed; final constraint count = 28. |
| Review | R-007 | Accepted | G-4 restated as build/runtime split; G-5 retired. Acceptance Mapping rows updated. |
| Review | R-008 | Accepted | New C-16: Zone self-check emits `xvisor: guest-mm ok` before `sret`; V-IT-1 greps for it. Closes the table-content gap without resurrecting host-side targets. |
| Review | R-009 | Accepted | C-2 pins the `c as u8 as usize` double cast. |
| Review | R-010 | Accepted | T-3 arithmetic restated per the reviewer's corrected page-budget breakdown. |
| Review | TR-1 | Modified | User-directed: delete all three Makefile targets *and* skip the guest-tests suite. Stronger than TR-1's "keep two targets, delete one." |
| Review | TR-2 | Accepted | T-5 gains the upgrade-path note: HSM/RFENCE land would split sbi/{base,time,hsm,rfence,mod}.rs. |
| Review | TR-3 | Accepted | Phase 2 step 5 includes the include_bytes!(env!()) verification; T-11 documents the OUT_DIR fallback. |

---

## Spec

[**Goals**]

- G-1: xam emits VS-mode-ready binaries under `PLATFORM=xvisor-guest`.
- G-2: xvisor loads a raw `.bin` guest into G-stage memory and `sret`s into VS-mode.
- G-3: xvisor services 5 SBI EIDs (BASE / TIME / putchar / set_timer / SRST).
- G-4: Every xkernels/tests/<X>/ suite builds under PLATFORM=xvisor-guest; am-tests' in-scope subset additionally passes at runtime.

[**Non-goals**]

- NG-1: No multi-guest, multi-vCPU, or multi-hart (one vCPU per system).
- NG-2: No PLIC virtualization, interrupt injection (`hvip`), virtio, or DTB synthesis.
- NG-3: No huge-page (2 MiB / 1 GiB) G-stage leaves; every leaf is 4 KiB.

[**Architecture**]

```
xam/
├── xconfig/configs/platforms/
│   └── xvisor-guest.toml               kernel-base=0x80200000, mem-size=0x800000
├── scripts/platforms/
│   └── xvisor-guest.mk                 delegates: make -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)
└── xhal/src/platform/
    └── xvisor_guest/
        ├── mod.rs                      re-exports + global_asm!(mainargs weak)
        ├── boot.rs                     stack + _trm_init (mirrors xemu/boot.rs)
        ├── console.rs                  _putch via sbi_rt::legacy::console_putchar(c as u8 as usize)
        ├── misc.rs                     halt via sbi_rt::system_reset (SRST)
        ├── timer.rs                    mtime via `time` CSR; set_mtimecmp via sbi_rt::set_timer
        ├── trap.rs                     S-mode init_trap writes stvec; trap.S dispatches via sret
        └── trap.S                      S-mode trap entry (sepc/scause, not mepc/mcause)

xvisor/
├── Cargo.toml                          + sbi_rt = "0.0.3"; remove trap-canary feature
├── Makefile                            collapses: run / fmt / clippy / test / clean only
├── build.rs                            reads X_GUEST → rustc-env XVISOR_GUEST_BIN (with OUT_DIR fallback)
├── guests/
│   └── hello.bin                       committed placeholder so standalone `make run` works
└── src/
    ├── main.rs                         rust_main builds Zone; runs to SRST; no banner
    ├── hal/arch/riscv/
    │   ├── boot.rs                     unchanged (mm::init's hyp-identity step retained)
    │   ├── csr.rs                      + hcounteren / htimedelta / hvip + ten VS-CSR wrappers
    │   ├── trap/
    │   │   ├── mod.rs                  scause=10 routes to sbi::dispatch(vcpu)
    │   │   └── trap.S                  + VM_ENTRY / VM_EXIT macros + _vm_entry symbol
    │   └── mm/mod.rs                   + map_range_4k + table_mut_pre_publish; install moves to Zone
    ├── vcpu/
    │   ├── mod.rs                      re-exports
    │   ├── context.rs                  GuestRegs (x[32] + sepc + sstatus + hstatus)
    │   └── run.rs                      run_once(&mut VCpu) → VmExit
    ├── vm/
    │   ├── mod.rs                      re-exports
    │   ├── loader.rs                   GUEST_BLOB = include_bytes!(env!("XVISOR_GUEST_BIN"))
    │   └── zone.rs                     Zone { vcpu, ram_*, entry_gpa }; create_default()
    └── sbi/
        └── mod.rs                      flat dispatch — 5 EIDs
```

[**Data Structure**]

```rust
// xvisor/src/vcpu/context.rs

/// VS-mode guest register state, saved/restored across VM-entry / VM-exit.
/// Field order matches `trap.S`'s VM_ENTRY / VM_EXIT macros; `offset_of!`
/// const-asserts in vcpu/mod.rs pin the layout at build time.
#[repr(C)]
pub struct GuestRegs {
    pub x:        [usize; 32],
    pub sepc:     usize,
    pub sstatus:  usize,
    pub hstatus:  usize,
}

/// One vCPU per system this iteration. Holds GuestRegs and the hypervisor's
/// scratch save area so VM-exit can return into Rust.
#[repr(C)]
pub struct VCpu {
    pub guest:    GuestRegs,
    pub host_sp:  usize,
    pub host_ra:  usize,
}

// xvisor/src/vm/zone.rs

/// Configured guest extent. One per system.
pub struct Zone {
    pub vcpu:         VCpu,
    pub ram_base_gpa: usize,    // 0x80200000
    pub ram_size:     usize,    // 8 MiB
    pub entry_gpa:    usize,    // = ram_base_gpa
    pub dtb_gpa:      usize,    // 0 — no DTB this iteration
}

/// Result of a single VM-entry round-trip.
pub enum VmExit {
    SbiCall { eid: usize, fid: usize, args: [usize; 6] },
    Unhandled { scause: usize, sepc: usize, stval: usize },
}
```

[**API Surface**]

```rust
// xvisor/src/vm/loader.rs
/// Compile-time embedded guest blob. Path injected by build.rs via the
/// `XVISOR_GUEST_BIN` env var. The const is the only `include_bytes!`
/// site in xvisor. Rejects ELF blobs at load time.
pub const GUEST_BLOB: &[u8] = include_bytes!(env!("XVISOR_GUEST_BIN"));

// xvisor/src/vm/zone.rs
impl Zone {
    /// Build a default zone: RAM at `0x80200000` (8 MiB), UART MMIO at
    /// `0x10000000` (4 KiB passthrough). Populates G-stage; copies blob;
    /// initialises vCPU CSR shadows; calls `mm::install` last; runs the
    /// self-check sentinel; returns.
    pub fn create_default() -> Self;
}

// xvisor/src/vcpu/run.rs
/// Enter VS-mode; return on the next VM-exit. Mutates `vcpu.guest`.
pub fn run_once(vcpu: &mut VCpu) -> VmExit;

// xvisor/src/sbi/mod.rs
/// Service one SBI exit. Writes return into `vcpu.guest.x[10..=11]` (a0/a1)
/// and advances `vcpu.guest.sepc += 4`.
pub fn dispatch(vcpu: &mut VCpu, eid: usize, fid: usize);

// xvisor/src/hal/arch/riscv/csr.rs (additions)
pub unsafe fn write_hcounteren(v: usize); pub unsafe fn read_hcounteren() -> usize;
pub unsafe fn write_htimedelta(v: usize);
pub unsafe fn write_hvip(v: usize);
pub unsafe fn write_vsatp(v: usize);
pub unsafe fn write_vsstatus(v: usize);
pub unsafe fn write_vstvec(v: usize);
pub unsafe fn write_vsscratch(v: usize);
pub unsafe fn write_vsepc(v: usize);
pub unsafe fn write_vscause(v: usize);
pub unsafe fn write_vstval(v: usize);

// xvisor/src/hal/arch/riscv/mm/mod.rs (additions)
/// 4 KiB-leaf identity-map of `[gpa, gpa + size)` with `flags`. Operates
/// on the *pre-publish* in-memory table; must be called before `install`.
pub fn map_range_4k(gpa_base: usize, hpa_base: usize, size: usize, flags: LeafFlags);

/// Borrow the unpublished, mutable G-stage table built by `mm::init`.
/// Returns `None` once `install` has run (publication is one-way).
pub fn table_mut_pre_publish() -> Option<&'static mut GStageTable>;
```

[**Constraints**]

- C-1: `xam/xhal/src/platform/xvisor_guest/` adds the seven sibling files of `xemu/`; trap entry uses `stvec`/`sret`/`sepc`/`scause` exclusively. No M-mode CSR access from the xvisor-guest platform.
- C-2: `xvisor-guest::_putch(c: i8)` issues `sbi_rt::legacy::console_putchar(c as u8 as usize)`; the double cast prevents sign-extension corruption.
- C-3: `xvisor-guest::halt` issues `sbi_rt::system_reset(SHUTDOWN, NO_REASON)` and never returns.
- C-4: `xvisor-guest::set_mtimecmp` issues `sbi_rt::set_timer(val)`; `mtime` reads via the `time` CSR (CSR `0xC01`); no ACLINT MMIO.
- C-5: `xam/xconfig/configs/platforms/xvisor-guest.toml` declares `kernel-base = 0x80200000`, `mem-size = 0x800000` (8 MiB), and no devices block.
- C-6: `xam/scripts/platforms/xvisor-guest.mk` fails fast if `XVISOR_HOME` is unset; on success delegates to `make -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)`.
- C-7: `xvisor/Makefile` exports `X_GUEST` (default `guests/hello.bin`) to the cargo build env; the only QEMU-launching target is `run`.
- C-8: `xvisor/build.rs` writes `cargo:rustc-env=XVISOR_GUEST_BIN=$(abspath $(X_GUEST))` and `cargo:rerun-if-env-changed=X_GUEST` + `cargo:rerun-if-changed=$(X_GUEST)`. If `include_bytes!(env!())` fails to resolve at link time, an `$OUT_DIR/guest_blob.rs` file is emitted instead containing `pub const GUEST_BLOB: &[u8] = include_bytes!("…")` and `vm/loader.rs` does `include!(concat!(env!("OUT_DIR"), "/guest_blob.rs"))`.
- C-9: `vm/loader.rs::GUEST_BLOB` is the only `include_bytes!` site in xvisor; the blob's first four bytes are asserted ≠ `0x7F` `'E'` `'L'` `'F'` at load time.
- C-10: `vm/loader.rs::GUEST_BLOB` length must not exceed `Zone::ram_size` (`0x800000`); load_default panics with the size in the message if exceeded.
- C-11: Guest RAM is identity-mapped: GPA `[0x80200000, 0x80200000 + ALIGN_UP(GUEST_BLOB.len(), 4 KiB))` → same HPA range; flags `R|W|X` (U/A/D forced true per mm SPEC).
- C-12: Guest RAM HPA backing is a fresh `static GUEST_RAM: Page4K-newtype` array of 2048 entries (8 MiB) in `vm/loader.rs`, 4 KiB-aligned via `#[repr(C, align(4096))]`.
- C-13: Guest UART MMIO is identity-mapped: GPA `[0x10000000, 0x10001000)` → same HPA range; flags `R|W` (passthrough; X off).
- C-14: `mm::init` builds the hyp-identity table but does *not* publish it; publication is deferred to `Zone::create_default` via `mm::install` after all guest mappings are populated. Supersedes mm SPEC C-1 (see CHANGELOG).
- C-15: `mm::map_range_4k` operates on the pre-publish in-memory table via `mm::table_mut_pre_publish()`; calling it after `mm::install` panics. Supersedes mm SPEC C-20's "single-writer" framing (see CHANGELOG).
- C-16: `Zone::create_default` self-checks `mm::table().walk(0x80200000).is_valid()` and `walk(0x10000000).is_valid()` after publication; on success prints `xvisor: guest-mm ok` and proceeds; on failure panics with the failing GPA.
- C-17: `sbi::dispatch` recognizes exactly 5 EIDs: BASE (0x10) FIDs {0, 3, 4, 5, 6}, TIME (0x54494D45) FID 0, LEGACY_CONSOLE_PUTCHAR (0x01), LEGACY_SET_TIMER (0x00), SRST (0x53525354) FID 0.
- C-18: `base.get_spec_version` returns `0x02000000`; `base.probe_extension` returns 1 for the 5 EIDs in C-17, 0 otherwise; `base.{mvendorid,marchid,mimpid}` return 0.
- C-19: `time::set_timer` and legacy `set_timer` both forward to `sbi_rt::set_timer`; injection of `hvip.VSTIP` is out of scope this iteration (NG-2).
- C-20: `srst::system_reset` forwards to `sbi_rt::system_reset` and never returns.
- C-21: VS-mode entry programs the following state before `sret`: `hstatus.SPV=1`, `hstatus.SPVP=1`, `sstatus.SPP=1`, `hcounteren=0x2` (expose `time`), `htimedelta=0`, `hvip=0`, the eight VS-CSRs (`vsatp`,`vsstatus`,`vstvec`,`vsscratch`,`vsepc`,`vscause`,`vstval`,`vsstatus`) zeroed, `vcpu.guest.sepc = Zone.entry_gpa`, `vcpu.guest.x[10] = 0` (a0 = hartid), `vcpu.guest.x[11] = 0` (a1 = dtb).
- C-22: VM-entry and VM-exit asm live in `xvisor/src/hal/arch/riscv/trap/trap.S` as `VM_ENTRY` / `VM_EXIT` macros + `_vm_entry` symbol; no new `.S` file. The existing `trap_entry` continues to handle HS-mode-origin traps.
- C-23: `trap.rs::trap_handler` routes `Cause::Exception(10)` (VS-mode ecall) to `sbi::dispatch`; the existing `Cause::Exception(3)` Breakpoint path remains for HS-mode debugging only.
- C-24: `sbi::dispatch` advances `vcpu.guest.sepc` by 4 after every call; unhandled EIDs (any not in C-17) return `SbiRet { error: -2, value: 0 }` and still advance `sepc` by 4.
- C-25: New unsafe blocks live only under `xvisor/src/{vcpu/, vm/, sbi/, hal/arch/riscv/{csr.rs, trap/, mm/mod.rs}}` and `xam/xhal/src/platform/xvisor_guest/`; framework C-16 + trap C-15 + hext C-13 + mm C-14 unsafe-block allowlists are extended (see CHANGELOG).
- C-26: `xvisor/Cargo.toml` adds `sbi_rt = "0.0.3"` as a runtime dependency and removes the `trap-canary` cargo feature.
- C-27: `xvisor/Makefile`'s `trap-test`, `hext-check`, `mm-check` targets and the `xvisor: hello from HS-mode …` banner emission from `rust_main` are deleted unconditionally; no replacement targets ship. xvisor's stdout is the guest's now (per the SBI passthrough route).
- C-28: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time.

[**CHANGELOG**]

- `2026-05-24` `xvisor-guest`: framework SPEC C-19 (banner regex `^xvisor: hello from HS-mode …`) is superseded; `rust_main` no longer emits the banner. The Zone self-check sentinel (`xvisor: guest-mm ok`) is the new boot-time UART sign of life. See `specs/features/xvisor/guest/SPEC.md`.
- `2026-05-24` `xvisor-guest`: framework SPEC C-16 unsafe-block allowlist is extended with `xvisor/src/{vcpu/, vm/, sbi/, hal/arch/riscv/{csr.rs (additions), trap/ (VM_*), mm/mod.rs (map_range_4k, table_mut_pre_publish)}}` and `xam/xhal/src/platform/xvisor_guest/`.
- `2026-05-24` `xvisor-guest`: trap SPEC C-9..C-17 (trap-canary cargo feature + `make trap-test` target + `^xvisor: trap cause=0x3 …` log line) are superseded; the `trap-canary` cargo feature is deleted and the `make trap-test` target is removed. The VS-mode ecall (`Cause::Exception(10)`) join point in `trap_handler` is the new live trap-pipeline test.
- `2026-05-24` `xvisor-guest`: hext SPEC C-11..C-12 (`make hext-check`) are superseded; the host-side hext CSR dump and grep are removed. Coverage migrates to runtime: any xkernels guest that ecalls successfully and SRSTs cleanly evidences that hext::init programmed the CSRs correctly.
- `2026-05-24` `xvisor-guest`: mm SPEC C-1 ("`init` ... publishes the table"), C-16, C-17, C-21 (host-side grep) are superseded. `mm::init` builds the hyp-identity table without publishing; publication happens once in `Zone::create_default` after guest mappings are populated. The Zone self-check (C-16 of this Spec) replaces the host-side back-reference grep. mm SPEC C-20's "single-writer-by-construction" framing is restated as "single-writer pre-publish, single-publish, immutable post-publish."
- `2026-05-24` `xvisor-guest`: xlib SPEC remains unchanged; `_putch` weak symbol gets a new strong override under the xvisor-guest xam platform issuing SBI `console_putchar`.

---

## Runtime

[**Main Flow**]

1. OpenSBI fw_jump → `_start` in HS-mode at `0x80200000`.
2. `_start` zeros BSS, sets `tp`, installs `stvec`, runs `hext::init`, runs `mm::init` (now: builds hyp-identity table but does NOT publish), tail-calls `rust_main`.
3. `rust_main` calls `Zone::create_default()`:
   a. Reserves the 8 MiB `static GUEST_RAM` region.
   b. Calls `mm::map_range_4k` twice on the pre-publish table — guest RAM (R|W|X), UART MMIO (R|W).
   c. `core::ptr::copy_nonoverlapping`s `GUEST_BLOB` into `GUEST_RAM` at offset 0.
   d. Initialises `vcpu` CSR shadows per C-21.
   e. Calls `mm::install` to publish the now-complete table; subsequent `table_mut_pre_publish` calls return None.
   f. Walks the published table for `0x80200000` and `0x10000000`; emits `xvisor: guest-mm ok` on success or panics on failure.
4. `rust_main` calls `vcpu::run_once(&mut zone.vcpu)` in a loop.
5. `run_once` saves host callee-saved + sp + ra into the VCpu host slots, executes `VM_ENTRY` (loads guest GPRs, writes hstatus/sstatus/sepc, `sret`).
6. Guest runs in VS-mode at `0x80200000`. Eventually issues `ecall` from VS-mode → `scause = 10` → trap lands in `trap_entry`.
7. `trap_handler` reads `scause`, classifies as `Exception(10)`, reads `a7=eid`, `a6=fid`, calls `sbi::dispatch(vcpu, eid, fid)`.
8. `dispatch` matches EID; forwards via `sbi_rt`; writes return into `vcpu.guest.x[10..=11]`; advances `sepc += 4`.
9. `trap_entry` restores CSRs from `vcpu.guest` and `sret`s back into the guest at the advanced sepc.
10. Loop continues until the guest issues SRST → `sbi_rt::system_reset` halts the machine cleanly.

[**Failure Flow**]

1. Unhandled `scause` (anything other than `Exception(10)` after entry) → `trap_handler` calls `terminate(HaltCode::Failure)` with the cause logged.
2. `mm::map_range_4k` arena exhaustion → panic with the failing GPA in the message.
3. `Zone::create_default` self-check failure (post-install walk returns `Pte(0)` for either canary GPA) → panic with the failing GPA.
4. ELF magic in `GUEST_BLOB` → panic in `load_default` with "xvisor: guest blob is ELF, expected raw binary; rebuild with objcopy -O binary".
5. Guest blob exceeds `Zone::ram_size` → panic in `load_default` with size in message.
6. SBI EID not in C-17 → `dispatch` writes `SbiRet { error: -2, value: 0 }` and advances `sepc`; guest's `sbi_rt` returns "extension not supported" to its caller.

[**State Transitions**]

- HS-mode boot → HS-mode init done when `Zone::create_default` returns post-self-check.
- HS-mode → VS-mode on `sret` from `run_once` (per `hstatus.SPV=1 + sstatus.SPP=1`).
- VS-mode → HS-mode on any trap (delegations from hext SPEC honored).
- HS-mode terminates when SBI SRST forwarded to host SBI executes.

---

## Implementation

[**Phase 1 — xam `xvisor-guest` platform**]

1. Create `xam/xhal/src/platform/xvisor_guest/{mod.rs, boot.rs, console.rs, misc.rs, timer.rs, trap.rs, trap.S}` by copying `xemu/` and adapting per C-1..C-4.
2. Create `xam/xconfig/configs/platforms/xvisor-guest.toml` per C-5.
3. Create `xam/scripts/platforms/xvisor-guest.mk` per C-6.
4. Register the platform in `xam/xhal/src/platform/mod.rs` (cfg-arm).
5. Add `sbi_rt` to `xam/xhal/Cargo.toml` under a cfg-arm gated on the xvisor-guest platform.

[**Phase 2 — xvisor build-system cleanup**]

1. Delete `xvisor/Makefile`'s `trap-test`, `hext-check`, `mm-check` targets.
2. Delete the `trap-canary` cargo feature from `xvisor/Cargo.toml`; delete the `cfg(feature = "trap-canary")` branch from `main.rs`.
3. Delete the `xvisor: hello from HS-mode ...` banner emission from `rust_main`.
4. Add `sbi_rt = "0.0.3"` to `xvisor/Cargo.toml`.
5. Add `xvisor/build.rs` that reads `X_GUEST` env, emits `cargo:rustc-env=XVISOR_GUEST_BIN=...` + `rerun-if-*`. **Smoke-verify** `include_bytes!(env!())` resolves a build.rs-set env on this Cargo edition before committing to it; if it fails, switch to the OUT_DIR fallback per C-8.
6. Update `xvisor/Makefile` to accept `X_GUEST ?= guests/hello.bin` and export it.
7. Commit `xvisor/guests/hello.bin` (a tiny pre-built am-tests/hello flat binary, or a hand-crafted minimal VS-mode loop that issues SBI SRST immediately) so standalone `make run` works.

[**Phase 3 — xvisor SBI shim + CSR wrappers**]

1. Extend `xvisor/src/hal/arch/riscv/csr.rs` with the new VS-CSR + hcounteren/htimedelta/hvip wrappers.
2. Implement `xvisor/src/sbi/mod.rs::dispatch` per C-17..C-20.
3. Wire `Cause::Exception(10)` in `xvisor/src/hal/arch/riscv/trap/mod.rs::trap_handler` to call `sbi::dispatch(vcpu, eid, fid)`.

[**Phase 4 — xvisor vCPU + VM_ENTRY/VM_EXIT**]

1. Implement `vcpu/context.rs` per the Data Structure section.
2. Append `VM_ENTRY` and `VM_EXIT` macros + `_vm_entry` symbol to `trap/trap.S`. `VM_ENTRY` loads guest GPRs, writes CSRs from `vcpu.guest`, `sret`s. `VM_EXIT` saves guest GPRs into the VCpu struct on the next trap and jumps back into Rust via host_ra.
3. Implement `vcpu/run.rs::run_once` per Runtime section steps 5-9.

[**Phase 5 — xvisor VM loader + zone**]

1. Implement `vm/loader.rs::GUEST_BLOB` per C-9.
2. Implement `vm/zone.rs::Zone::create_default` per Runtime section step 3.
3. Implement `mm::map_range_4k` and `mm::table_mut_pre_publish` per C-14/C-15.
4. Update `mm::init` to remove the `install` call.
5. Update `rust_main` to drop the banner/dump calls and instead build the Zone and loop on `run_once` per Runtime section steps 4-10.

[**Phase 6 — xkernels integration validation**]

1. Build every existing `xkernels/tests/<X>/` under `PLATFORM=xvisor-guest`. Fix compile errors only.
2. Run `xkernels/tests/am-tests/` under `PLATFORM=xvisor-guest`. The tests that exercise raw MMIO (`plic-access`), M-mode CSRs (`csr-warl`, `trap-ecall` per R-001), interrupts (`timer-irq`, `soft-irq`), or self-modifying-code (`smc`) are out of scope and marked `KNOWN_FAIL` in the aggregator. `uart-putc`, `timer-read`, `float` must PASS.

[**Phase 7 — VERIFY harness**]

1. `make fmt && make clippy && make run X_GUEST=<sample> && make test` all pass in `xvisor/`.
2. `make` (build-only) succeeds in every `xkernels/tests/<X>/` under `PLATFORM=xvisor-guest`.
3. `make -C xkernels/tests/am-tests run PLATFORM=xvisor-guest` reports the in-scope subset PASS, the out-of-scope subset KNOWN_FAIL.

---

## Trade-offs

- T-1: **`include_bytes!` vs. QEMU `-device loader`**. Chose `include_bytes!` (mirrors xemu's `FILE=` convention; auto-rebuild on guest change; matches riscv-hypervisor). QEMU `-device loader` is the documented post-P3 upgrade for multi-guest. Per research file D §B.
- T-2: **Raw `.bin` vs. ELF**. Chose raw `.bin` (no parser; `objcopy -O binary` is one Makefile line; matches hvisor/riscv-hypervisor). Per research file B §B.1.
- T-3: **G-stage page-table arena draw**. Guest mapping reuses the existing 4-page Sv39x4 root. New intermediates: ~5 pages for the 8 MiB RAM mapping (1 vpn1 + 4 vpn0), ~2 pages for the UART (1 vpn1 + 1 vpn0). Existing hyp identity already drew ~3 pages. Headroom under ARENA_PAGES=64: ~50 pages. Comfortable.
- T-4: **Identity-mapping GPA == HPA**. Chose identity. Indirection is needed only for multi-guest. Per research file B §B.3.
- T-5: **One file `sbi/mod.rs` vs. per-EID files**. Chose one file. With 5 EIDs and ~10 lines each (~80 lines total), per-EID files are over-engineered. When HSM/RFENCE land in P4+, expect a split into `sbi/{base, time, hsm, rfence, mod}.rs` — the next-task author knows the upgrade path.
- T-6: **`sbi_rt` dep vs. inline raw ecall asm**. Chose `sbi_rt`. The framework's preference for raw ops applies when *semantics* are non-obvious; SBI ecalls have a stable upstream Rust API, so reinventing them is needless risk. Per user direction.
- T-7: **vCPU register file as `[usize; 32]` vs. named fields**. Chose array. Trap.S indexes by offset; a struct of 32 named fields just renames the same memory layout. Matches every reference.
- T-8: **Zone abstraction for one guest**. Ship the `Zone` vocabulary but only ever instantiate one — gives us the abstraction the roadmap needs without committing to scheduler / multi-tenancy.
- T-9: **Build-only gate for alu-tests / cpu-tests / cpu-tests-rs vs. runtime pass**. Build-only. Many will trap on raw MMIO or M-mode CSR access; runtime correctness is P3.5+ work per the roadmap.
- T-10: **No replacement regression suite vs. host-side log sentinels vs. custom SBI EID**. Chose no replacement (user direction). Per R-003 resolution: `trap-test`/`hext-check`/`mm-check` and the proposed `guest-tests/` suite are all deleted. The runtime xkernels guest *is* the regression suite — if hext/mm/trap are wrong, no guest will boot. The Zone self-check sentinel (C-16) covers the one place where a silent miswire could still hide.
- T-11: **`include_bytes!(env!())` vs. `include!(OUT_DIR)` fallback**. Default to `include_bytes!(env!())` (mirrors xemu's `FILE=` cleanly). Phase 2 step 5 verifies it works; if not, swap to `build.rs` writes `$OUT_DIR/guest_blob.rs` and `vm/loader.rs` does `include!(concat!(env!("OUT_DIR"), "/guest_blob.rs"))`. The OUT_DIR fallback is what riscv-hypervisor uses.

---

## Validation

[**Unit Tests**]

- V-UT-1: `sbi::dispatch` returns `SBI_ERR_NOT_SUPPORTED (-2)` for an unknown EID and advances `sepc += 4`. `#[cfg(test)]` block in `sbi/mod.rs` with a mocked `VCpu`.
- V-UT-2: `base.probe_extension` returns 1 for each of {BASE, TIME, 0x01, 0x00, SRST} and 0 for `0xDEAD`. Same fixture.
- V-UT-3: `base.get_spec_version` returns exactly `0x02000000`. Same fixture.

[**Integration Tests**]

- V-IT-1: `make -C xvisor run` with the committed `guests/hello.bin` placeholder boots xvisor, prints `xvisor: guest-mm ok`, enters VS-mode, the guest issues SBI SRST, xvisor terminates with exit code 0.
- V-IT-2: `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest TEST=u run` (uart-putc) PASS. Same for TEST=r (timer-read) and TEST=f (float).
- V-IT-3: `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest run` aggregates: in-scope X ∈ {u, r, f} report PASS; out-of-scope X ∈ {c, p, t, s, e, m} report KNOWN_FAIL.
- V-IT-4: `make -C xkernels/tests/<X> PLATFORM=xvisor-guest` (build-only) exits 0 for X ∈ {am-tests, alu-tests, cpu-tests, cpu-tests-rs}.

[**Failure / Robustness**]

- V-F-1: `make -C xvisor run X_GUEST=<an-actual-ELF>` panics in `load_default` with the documented "guest blob is ELF" message; exit code non-zero.
- V-F-2: `make -C xvisor run X_GUEST=/nonexistent.bin` fails at `cargo build` with the missing-file path in the build error.
- V-F-3: Guest issues unsupported SBI EID → xvisor does not crash; `dispatch` returns `-2` and advances `sepc`. Asserted via V-UT-1 + observed-no-crash in V-IT-1.

[**Edge Cases**]

- V-E-1: Guest binary exactly a multiple of 4 KiB long — `ALIGN_UP` does not over-map by an extra page.
- V-E-2: Guest binary exceeding the 8 MiB RAM cap — `load_default` panics with the size in the message.
- V-E-3: Missing `xvisor: guest-mm ok` sentinel → `Zone::create_default`'s post-publish walk failed for a canary GPA; documented failure mode for build regressions.

[**Acceptance Mapping**]

| Goal / Constraint | Validation |
|-------------------|------------|
| G-1 | V-IT-2, V-IT-3 (am-tests subset PASS under PLATFORM=xvisor-guest) |
| G-2 | V-IT-1 (placeholder enters VS-mode and runs to SRST) |
| G-3 | V-UT-1, V-UT-2, V-UT-3, V-F-3, V-IT-1 |
| G-4 | V-IT-3, V-IT-4 |
| C-1 | V-IT-4 (am-tests + alu-tests + cpu-tests + cpu-tests-rs all build) |
| C-2 | V-IT-2 (uart-putc passes — proves SBI putchar route + no sign-extension corruption) |
| C-3 | V-IT-1 (xvisor terminates cleanly via SRST) |
| C-4 | V-IT-2 (timer-read passes — proves `time` CSR access) |
| C-5 | inspection (toml present, contents match) |
| C-6 | V-IT-2 (delegation chain works end-to-end) |
| C-7, C-8 | V-F-2 (rerun-if-changed works; missing file is a build error) |
| C-9, C-10 | V-F-1, V-E-2 |
| C-11, C-12, C-13 | V-IT-1 (sentinel proves both ranges walk valid) |
| C-14, C-15 | inspection (mm::init has no install call; mm::map_range_4k via table_mut_pre_publish) |
| C-16 | V-IT-1, V-E-3 |
| C-17 | V-UT-1, V-UT-2 |
| C-18 | V-UT-2, V-UT-3 |
| C-19 | V-IT-2 (timer-read passes; no hvip writes from set_timer) |
| C-20 | V-IT-1 |
| C-21 | V-IT-1 (first VS-mode instruction executes; otherwise SRST never reached) |
| C-22, C-23 | V-IT-1 (round-trip works) |
| C-24 | V-F-3, V-UT-1 |
| C-25 | clippy clean + inspection |
| C-26 | inspection (Cargo.toml diff: +sbi_rt, -trap-canary feature) |
| C-27 | inspection (legacy targets removed; no banner; main.rs reduced) |
| C-28 | clippy clean (-D missing_docs) |
