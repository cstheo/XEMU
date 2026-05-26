# `guest` PLAN `02`

> Status: Draft
> Feature: `guest`
> Iteration: `02`
> Owner: Executor
> Depends on:
> - Previous Plan: `01_PLAN.md`
> - Review: `01_REVIEW.md`

---

## Summary

Bundle roadmap phases P2.5 (xam `xvisor-guest` HAL platform) and P3 (xvisor
guest loader + vCPU + first VS-mode entry + minimal SBI shim) into one
deep-tier task. Demo bar is `xkernels/tests/` building under
`PLATFORM=xvisor-guest` (all four suites) and am-tests' in-scope subset
(`uart-putc`, `timer-read`) passing at runtime. Collapse `xvisor/Makefile`
to the xemu-style minimal shape with `X_GUEST=<path>` entry; delete the
legacy `trap-test`/`hext-check`/`mm-check` targets unconditionally — the
runtime guest is the new regression suite. No new test suite is added.

## Log

[**Added**]

- C-22: mm SPEC C-23 supersede — `hfence.gvma` moves from `mm::init` into `mm::install`, issued after the `csrw hgatp` that is itself moved into `mm::install`. Resolves R-013.
- New `xvisor/guests/hello.S` source-of-truth artifact per TR-4 (R-016 resolution); hand-crafted minimal VS-mode SRST loop, built by `xvisor/Makefile` via `riscv64-unknown-elf-as` + `objcopy -O binary`.
- T-12: justification for `hstatus.SPVP=1` per R-012 / TR-5.

[**Changed**]

- C-20: VS-CSR enumeration corrected to the canonical seven (`vsatp`, `vsstatus`, `vstvec`, `vsscratch`, `vsepc`, `vscause`, `vstval`); duplicate `vsstatus` removed. Per R-011.
- C-7: include the hand-crafted `hello.S` build step; pin the source path. Per R-016.
- C-8: collapsed to one path (env-var) per R-015; OUT_DIR fallback moved to T-11.
- V-IT-2 / V-IT-3: `float` moved from in-scope PASS to out-of-scope KNOWN_FAIL per R-014.
- V-IT-1 sentinel content: walks only `0x80200000` (guest RAM) per R-017; UART range removed.
- CHANGELOG: add mm SPEC C-23 supersede entry per R-013.

[**Removed**]

- Prior C-13 (Guest UART MMIO identity-mapped passthrough) — UART passthrough mapping is unused this iteration (guest writes route through SBI putchar, not raw MMIO). Per R-017. Constraints renumbered C-13..C-28 (down from C-13..C-28; net unchanged count: 28 because C-22 is new).
- Prior C-16's second self-check walk for `0x10000000` (C-13 removed; nothing to walk). Per R-017.

[**Unresolved**]

- None.

[**Response Matrix**]

| Source | ID | Decision | Resolution |
|--------|----|----------|------------|
| Review | R-011 | Accepted | C-20 enumerates the 7 canonical VS-CSRs explicitly; "eight" wording deleted; no implicit `vsie`. |
| Review | R-012 | Accepted | Keep `hstatus.SPVP=1`; new T-12 justifies it as a future-proofing pin matching riscv-hypervisor's entry recipe so P4+ doesn't have to re-touch hstatus. |
| Review | R-013 | Accepted | CHANGELOG gains a new entry: mm SPEC C-23 superseded — `hfence.gvma` moves from `mm::init` into `mm::install` (issued *after* the `csrw hgatp` that is also relocated to `mm::install`). New C-22 names the invariant. |
| Review | R-014 | Accepted | `float` demoted from in-scope to KNOWN_FAIL alongside `csr-warl`/`smc`/etc. V-IT-2's PASS list shrinks to `{u, r}`; V-IT-3's KNOWN_FAIL list gains `f`. Acceptance Mapping G-1, G-4 updated. |
| Review | R-015 | Accepted | C-8 collapsed to one path (the env-var route); the OUT_DIR fallback narrative moves to T-11 + Phase 2 step 5's smoke-verify note. |
| Review | R-016 | Accepted | Hand-crafted `xvisor/guests/hello.S` is the source of truth (per TR-4). `xvisor/Makefile` builds it via `riscv64-unknown-elf-as` + `objcopy -O binary` as part of `make build`. New C-7 sub-bullet pins the source path. |
| Review | R-017 | Accepted | C-13 (UART G-stage passthrough) dropped entirely; C-15's UART walk removed; the UART G-stage passthrough mapping is not built this iteration. Acceptance Mapping rows updated. |
| Review | TR-4 | Accepted | Hand-crafted `hello.S` per the reviewer's recommendation. |
| Review | TR-5 | Accepted | Keep SPVP=1 with T-12 justification. |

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
├── Makefile                            collapses: run / fmt / clippy / test / clean only + hello.bin build
├── build.rs                            reads X_GUEST → rustc-env XVISOR_GUEST_BIN
├── guests/
│   ├── hello.S                         NEW source: minimal VS-mode → SBI SRST loop
│   └── hello.bin                       NEW built artifact (committed; reproducible from .S)
└── src/
    ├── main.rs                         rust_main builds Zone; runs to SRST; no banner
    ├── hal/arch/riscv/
    │   ├── boot.rs                     unchanged (mm::init still runs in _start; no longer publishes)
    │   ├── csr.rs                      + hcounteren / htimedelta / hvip + seven VS-CSR wrappers
    │   ├── trap/
    │   │   ├── mod.rs                  scause=10 routes to sbi::dispatch(vcpu)
    │   │   └── trap.S                  + VM_ENTRY / VM_EXIT macros + _vm_entry symbol
    │   └── mm/mod.rs                   + map_range_4k + table_mut_pre_publish; install moves hgatp+fence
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
    /// Build a default zone: RAM at `0x80200000` (8 MiB). Populates G-stage;
    /// copies blob; initialises vCPU CSR shadows; calls `mm::install` last
    /// (which writes `hgatp`, issues `hfence.gvma`, and publishes the table);
    /// runs the self-check sentinel; returns.
    pub fn create_default() -> Self;
}

// xvisor/src/vcpu/run.rs
/// Bootstrap into VS-mode. Programs the H-extension entry-state CSRs from
/// `vcpu.guest`, loads `x1..x31` from the same source, then `sret`s into
/// the guest. Diverges; subsequent guest↔hypervisor round-trips run
/// entirely inside the HS-mode trap pipe (no explicit Rust-side loop).
pub fn run(vcpu: &mut VCpu) -> !;

// xvisor/src/sbi/mod.rs
/// Service one SBI exit operating directly on the in-memory [`TrapFrame`]
/// that the HS-mode trap entry already saves. Reads SBI args from the
/// frame, services the call, writes the `SbiRet { error, value }` pair
/// into `regs[10]` / `regs[11]`, and advances `sepc += 4`. Called from
/// `trap_handler` on `Exception(VS_ECALL)`.
pub fn dispatch_frame(frame: &mut TrapFrame, eid: usize, fid: usize);

// Companion VCpu-shaped helper, retained as vocabulary for explicit
// run-loop variants and `#[cfg(test)]` fixtures. Not in the live path.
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
- C-7: `xvisor/Makefile` exports `X_GUEST` (default `guests/hello.bin`); `xvisor/guests/hello.S` is the **only committed source of truth** for the default blob; `hello.bin` is a build artifact, gitignored, regenerated on every `make build` via `riscv64-unknown-elf-as` + `objcopy -O binary` before invoking cargo.
- C-8: `xvisor/build.rs` writes `cargo:rustc-env=XVISOR_GUEST_BIN=$(abspath $(X_GUEST))` and `cargo:rerun-if-env-changed=X_GUEST` + `cargo:rerun-if-changed=$(X_GUEST)`; `vm/loader.rs::GUEST_BLOB = include_bytes!(env!("XVISOR_GUEST_BIN"))`.
- C-9: `vm/loader.rs::GUEST_BLOB` is the only `include_bytes!` site in xvisor; the blob's first four bytes are asserted ≠ `0x7F` `'E'` `'L'` `'F'` at load time.
- C-10: `vm/loader.rs::GUEST_BLOB` length must not exceed `Zone::ram_size` (`0x800000`); `Zone::create_default` panics with the size in the message if exceeded.
- C-11: Guest RAM is identity-mapped: GPA `[0x80200000, 0x80200000 + ALIGN_UP(GUEST_BLOB.len(), 4 KiB))` → same HPA range; flags `R|W|X` (U/A/D forced true per mm SPEC).
- C-12: Guest RAM HPA backing is a fresh `static GUEST_RAM: Page4K-newtype` array of 2048 entries (8 MiB) in `vm/loader.rs`, 4 KiB-aligned via `#[repr(C, align(4096))]`.
- C-13: `mm::init` builds the hyp-identity table but does *not* publish it; publication is deferred to `Zone::create_default` via `mm::install` after all guest mappings are populated. Supersedes mm SPEC C-1 (see CHANGELOG).
- C-14: `mm::map_range_4k` operates on the pre-publish in-memory table via `mm::table_mut_pre_publish()`; calling it after `mm::install` panics. Supersedes mm SPEC C-20's "single-writer" framing (see CHANGELOG).
- C-15: `Zone::create_default` self-checks `mm::table().walk(0x80200000).is_valid()` after `mm::install` returns; on success prints `xvisor: guest-mm ok` and proceeds; on failure panics with the failing GPA.
- C-16: `sbi::dispatch` recognizes exactly 5 EIDs: BASE (0x10) FIDs {0, 3, 4, 5, 6}, TIME (0x54494D45) FID 0, LEGACY_CONSOLE_PUTCHAR (0x01), LEGACY_SET_TIMER (0x00), SRST (0x53525354) FID 0.
- C-17: `base.get_spec_version` returns `0x02000000`; `base.probe_extension` returns 1 for the 5 EIDs in C-16, 0 otherwise; `base.{mvendorid,marchid,mimpid}` return 0.
- C-18: `time::set_timer` and legacy `set_timer` both forward to `sbi_rt::set_timer`; injection of `hvip.VSTIP` is out of scope this iteration (NG-2).
- C-19: `srst::system_reset` forwards to `sbi_rt::system_reset` and never returns.
- C-20: VS-mode entry programs the following state before `sret`: `hstatus.SPV=1`, `hstatus.SPVP=1`, `sstatus.SPP=1`, `hcounteren=0x2` (expose `time`), `htimedelta=0`, `hvip=0`, the seven VS-CSRs (`vsatp`, `vsstatus`, `vstvec`, `vsscratch`, `vsepc`, `vscause`, `vstval`) zeroed, `vcpu.guest.sepc = Zone.entry_gpa`, `vcpu.guest.x[10] = 0` (a0 = hartid), `vcpu.guest.x[11] = 0` (a1 = dtb).
- C-21: VM-entry asm lives in `xvisor/src/vcpu/run.rs` as a single inline `core::arch::asm!` block (one-shot bootstrap, never returns). VM-exit is implicit in the existing HS-mode `trap_entry` save/restore in `trap/trap.S`, which handles both HS-mode-origin and VS-mode-origin traps uniformly (the existing 288-byte TrapFrame is sufficient). No new `.S` file or `_vm_entry` symbol exists.
- C-22: `mm::install` writes `hgatp = HGATP_MODE_SV39X4 | root_ppn`, issues `hfence.gvma`, and only then publishes the AtomicPtr. Supersedes mm SPEC C-23 (`mm::init` no longer issues `hfence.gvma`).
- C-23: `trap.rs::trap_handler` routes `Cause::Exception(10)` (VS-mode ecall) to `sbi::dispatch_frame(frame, eid, fid)`, operating directly on the in-memory `TrapFrame`. (`sbi::dispatch(vcpu, eid, fid)` exists as a companion API for unit tests and future explicit run-loops.) The existing `Cause::Exception(3)` Breakpoint path remains for HS-mode debugging only.
- C-24: `sbi::dispatch` advances `vcpu.guest.sepc` by 4 after every call; unhandled EIDs (any not in C-16) return `SbiRet { error: -2, value: 0 }` and still advance `sepc` by 4.
- C-25: New unsafe blocks live only under `xvisor/src/{vcpu/, vm/, sbi/, hal/arch/riscv/{csr.rs, trap/, mm/mod.rs}}` and `xam/xhal/src/platform/xvisor_guest/`; framework C-16 + trap C-15 + hext C-13 + mm C-14 unsafe-block allowlists are extended (see CHANGELOG).
- C-26: `xvisor/Cargo.toml` adds `sbi_rt = "0.0.3"` as a runtime dependency and removes the `trap-canary` cargo feature.
- C-27: `xvisor/Makefile`'s `trap-test`, `hext-check`, `mm-check` targets and the `xvisor: hello from HS-mode …` banner emission from `rust_main` are deleted unconditionally; no replacement targets ship.
- C-28: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time.

[**CHANGELOG**]

- `2026-05-24` `xvisor-guest`: framework SPEC C-19 (banner regex `^xvisor: hello from HS-mode …`) is superseded; `rust_main` no longer emits the banner. The Zone self-check sentinel (`xvisor: guest-mm ok`) is the new boot-time UART sign of life. See `specs/features/xvisor/guest/SPEC.md`.
- `2026-05-24` `xvisor-guest`: framework SPEC C-16 unsafe-block allowlist is extended with `xvisor/src/{vcpu/, vm/, sbi/, hal/arch/riscv/{csr.rs (additions), trap/ (VM_*), mm/mod.rs (map_range_4k, table_mut_pre_publish, install adjustments)}}` and `xam/xhal/src/platform/xvisor_guest/`.
- `2026-05-24` `xvisor-guest`: trap SPEC C-9..C-17 (trap-canary cargo feature + `make trap-test` target + `^xvisor: trap cause=0x3 …` log line) are superseded; the `trap-canary` cargo feature is deleted and the `make trap-test` target is removed. The VS-mode ecall (`Cause::Exception(10)`) join point in `trap_handler` is the new live trap-pipeline test.
- `2026-05-24` `xvisor-guest`: hext SPEC C-11..C-12 (`make hext-check`) are superseded; the host-side hext CSR dump and grep are removed. Coverage migrates to runtime: any xkernels guest that ecalls successfully and SRSTs cleanly evidences that hext::init programmed the CSRs correctly.
- `2026-05-24` `xvisor-guest`: mm SPEC C-1 ("`init` ... publishes the table"), C-16, C-17, C-21 (host-side grep) are superseded. `mm::init` builds the hyp-identity table without publishing; publication happens once in `Zone::create_default` after guest mappings are populated. The Zone self-check (C-15 of this Spec) replaces the host-side back-reference grep. mm SPEC C-20's "single-writer-by-construction" framing is restated as "single-writer pre-publish, single-publish, immutable post-publish."
- `2026-05-24` `xvisor-guest`: mm SPEC C-23 (`mm::init` issues `hfence.gvma` after writing `hgatp`) is superseded. Per C-22 of this Spec, both the `csrw hgatp` and the `hfence.gvma` move into `mm::install`, which is now called from `Zone::create_default` rather than `mm::init`.
- `2026-05-24` `xvisor-guest`: xlib SPEC remains unchanged; `_putch` weak symbol gets a new strong override under the xvisor-guest xam platform issuing SBI `console_putchar`.

---

## Runtime

[**Main Flow**]

1. OpenSBI fw_jump → `_start` in HS-mode at `0x80200000`.
2. `_start` zeros BSS, sets `tp`, installs `stvec`, runs `hext::init`, runs `mm::init` (now: builds hyp-identity table but does NOT write `hgatp` or publish), tail-calls `rust_main`.
3. `rust_main` calls `Zone::create_default()`:
   a. Reserves the 8 MiB `static GUEST_RAM` region.
   b. Calls `mm::map_range_4k` on the pre-publish table — guest RAM (R|W|X). UART is not mapped (the guest reaches the console via SBI, not raw MMIO).
   c. `core::ptr::copy_nonoverlapping`s `GUEST_BLOB` into `GUEST_RAM` at offset 0.
   d. Initialises `vcpu` CSR shadows per C-20.
   e. Calls `mm::install`: writes `hgatp = HGATP_MODE_SV39X4 | root_ppn`, issues `hfence.gvma`, publishes the AtomicPtr.
   f. Walks the published table for `0x80200000`; emits `xvisor: guest-mm ok` on success or panics on failure.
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
3. `Zone::create_default` self-check failure (post-install walk returns `Pte(0)` for `0x80200000`) → panic with the failing GPA.
4. ELF magic in `GUEST_BLOB` → panic in `Zone::create_default` with "xvisor: guest blob is ELF, expected raw binary; rebuild with objcopy -O binary".
5. Guest blob exceeds `Zone::ram_size` → panic in `Zone::create_default` with size in message.
6. SBI EID not in C-16 → `dispatch` writes `SbiRet { error: -2, value: 0 }` and advances `sepc`; guest's `sbi_rt` returns "extension not supported" to its caller.

[**State Transitions**]

- HS-mode boot → HS-mode init done when `Zone::create_default` returns post-self-check (now also includes hgatp programming + hfence.gvma).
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
5. Add `xvisor/build.rs` that reads `X_GUEST` env, emits `cargo:rustc-env=XVISOR_GUEST_BIN=...` + `rerun-if-*`. **Smoke-verify** `include_bytes!(env!())` resolves a build.rs-set env on this Cargo edition (Cargo 2024); if it fails, the fallback path recorded in T-11 (`build.rs` writes `$OUT_DIR/guest_blob.rs`; `vm/loader.rs` does `include!(concat!(env!("OUT_DIR"), "/guest_blob.rs"))`) requires a re-PLAN to update C-8 — do not adopt it silently mid-EXECUTE.
6. Add `xvisor/guests/hello.S` — a minimal VS-mode SBI-SRST loop (`li a7, 0x53525354; li a6, 0; li a0, 0; li a1, 0; ecall; 1: j 1b`).
7. Update `xvisor/Makefile` to accept `X_GUEST ?= guests/hello.bin`, export it, and build `guests/hello.bin` from `guests/hello.S` via `riscv64-unknown-elf-as` + `objcopy -O binary` as a prerequisite of `build`. The rule is `hello.bin: hello.S` (timestamp-driven rebuild on a clean checkout where `hello.bin` is absent).
8. Add `xvisor/guests/hello.bin` to `xvisor/.gitignore` (or extend a project-level `.gitignore` if one exists). The `.bin` is a build artifact; only `hello.S` is committed.

[**Phase 3 — xvisor SBI shim + CSR wrappers**]

1. Extend `xvisor/src/hal/arch/riscv/csr.rs` with the new VS-CSR + hcounteren/htimedelta/hvip wrappers (7 VS-CSR write fns + hcounteren read/write + htimedelta write + hvip write).
2. Implement `xvisor/src/sbi/mod.rs::dispatch` per C-16..C-19.
3. Wire `Cause::Exception(10)` in `xvisor/src/hal/arch/riscv/trap/mod.rs::trap_handler` to call `sbi::dispatch(vcpu, eid, fid)`.

[**Phase 4 — xvisor vCPU + VM_ENTRY/VM_EXIT**]

1. Implement `vcpu/context.rs` per the Data Structure section.
2. Append `VM_ENTRY` and `VM_EXIT` macros + `_vm_entry` symbol to `trap/trap.S`. `VM_ENTRY` loads guest GPRs, writes CSRs from `vcpu.guest`, `sret`s. `VM_EXIT` saves guest GPRs into the VCpu struct on the next trap and jumps back into Rust via host_ra.
3. Implement `vcpu/run.rs::run_once` per Runtime section steps 5-9.

[**Phase 5 — xvisor VM loader + zone**]

1. Implement `vm/loader.rs::GUEST_BLOB` per C-8/C-9.
2. Implement `vm/zone.rs::Zone::create_default` per Runtime section step 3.
3. Implement `mm::map_range_4k` and `mm::table_mut_pre_publish` per C-13/C-14.
4. Migrate the `csrw hgatp` + `hfence.gvma` (the `.4byte 0x62000073` encoding) + `install(table)` triple from `mm::init`'s closing `unsafe` block into `mm::install`'s body in a single transactional edit, retaining the same ordering (write hgatp → fence → CAS publish). After the migration, `mm::init` is purely table-construction (no `install`, no `hgatp`, no fence); `mm::install` is the sole site of the hgatp write and the hfence, called once from `Zone::create_default`.
5. Update `rust_main` to drop the banner/dump calls and instead build the Zone and loop on `run_once` per Runtime section steps 4-10.

[**Phase 6 — xkernels integration validation**]

1. Build every existing `xkernels/tests/<X>/` under `PLATFORM=xvisor-guest`. Fix compile errors only.
2. Run `xkernels/tests/am-tests/` under `PLATFORM=xvisor-guest`. The tests that exercise raw MMIO (`plic-access`), M-mode CSRs (`csr-warl`, `trap-ecall`, `float`), interrupts (`timer-irq`, `soft-irq`), or self-modifying-code (`smc`) are out of scope and marked `KNOWN_FAIL` in the aggregator. `uart-putc` and `timer-read` must PASS.

[**Phase 7 — VERIFY harness**]

1. `make fmt && make clippy && make run X_GUEST=<sample> && make test` all pass in `xvisor/`.
2. `make` (build-only) succeeds in every `xkernels/tests/<X>/` under `PLATFORM=xvisor-guest`.
3. `make -C xkernels/tests/am-tests run PLATFORM=xvisor-guest` reports the in-scope subset PASS, the out-of-scope subset KNOWN_FAIL.

---

## Trade-offs

- T-1: **`include_bytes!` vs. QEMU `-device loader`**. Chose `include_bytes!` (mirrors xemu's `FILE=` convention; auto-rebuild on guest change; matches riscv-hypervisor). QEMU `-device loader` is the documented post-P3 upgrade for multi-guest. Per research file D §B.
- T-2: **Raw `.bin` vs. ELF**. Chose raw `.bin` (no parser; `objcopy -O binary` is one Makefile line; matches hvisor/riscv-hypervisor). Per research file B §B.1.
- T-3: **G-stage page-table arena draw**. Guest mapping reuses the existing 4-page Sv39x4 root. New intermediates: ~5 pages for the 8 MiB RAM mapping (1 vpn1 + 4 vpn0). UART range removed per R-017 — saves ~2 pages. Existing hyp identity already drew ~3 pages. Headroom under ARENA_PAGES=64: ~52 pages.
- T-4: **Identity-mapping GPA == HPA**. Chose identity. Indirection is needed only for multi-guest. Per research file B §B.3.
- T-5: **One file `sbi/mod.rs` vs. per-EID files**. Chose one file. With 5 EIDs and ~10 lines each (~80 lines total), per-EID files are over-engineered. When HSM/RFENCE land in P4+, expect a split into `sbi/{base, time, hsm, rfence, mod}.rs` — the next-task author knows the upgrade path.
- T-6: **`sbi_rt` dep vs. inline raw ecall asm**. Chose `sbi_rt`. The framework's preference for raw ops applies when *semantics* are non-obvious; SBI ecalls have a stable upstream Rust API, so reinventing them is needless risk. Per user direction.
- T-7: **vCPU register file as `[usize; 32]` vs. named fields**. Chose array. Trap.S indexes by offset; a struct of 32 named fields just renames the same memory layout. Matches every reference.
- T-8: **Zone abstraction for one guest**. Ship the `Zone` vocabulary but only ever instantiate one — gives us the abstraction the roadmap needs without committing to scheduler / multi-tenancy.
- T-9: **Build-only gate for alu-tests / cpu-tests / cpu-tests-rs vs. runtime pass**. Build-only. Many will trap on raw MMIO or M-mode CSR access; runtime correctness is P3.5+ work per the roadmap.
- T-10: **No replacement regression suite vs. host-side log sentinels vs. custom SBI EID**. Chose no replacement (user direction). Per R-003 resolution from iteration 00: `trap-test`/`hext-check`/`mm-check` and the proposed `guest-tests/` suite are all deleted. The runtime xkernels guest *is* the regression suite — if hext/mm/trap are wrong, no guest will boot. The Zone self-check sentinel (C-15) covers the one place where a silent miswire could still hide.
- T-11: **`include_bytes!(env!())` (C-8) vs. `include!(OUT_DIR)` fallback**. C-8 commits to the env-var route (mirrors xemu's `FILE=` cleanly). Phase 2 step 5 verifies it works at link-time on the current Cargo edition; if it does not, the fallback path — `build.rs` writes `$OUT_DIR/guest_blob.rs` containing `pub const GUEST_BLOB: &[u8] = include_bytes!("/abs/path.bin");` and `vm/loader.rs` does `include!(concat!(env!("OUT_DIR"), "/guest_blob.rs"))` — is the recorded fallback design. Adopting the fallback triggers a re-PLAN (Spec change), not a silent in-EXECUTE switch. The fallback is the path riscv-hypervisor uses (research file A §3) so the design is well-trodden.
- T-12: **`hstatus.SPVP=1` pinned now vs. set-when-needed**. Pinned (C-20). NG-1/NG-2 exclude this iteration's use of `hlv`/`hsv`, so SPVP=1 is dead-bit-set today. Future iterations that synthesize a DTB or emulate virtio will use `hlv`/`hsv` to read guest memory; pinning the entry-state CSR once matches riscv-hypervisor's recipe and avoids two changes to the entry path in P4+. Cost today is zero (no observable behavior change); benefit later is one less hstatus toggle on entry. The Constraint declares the pin so future readers know it's deliberate, not vestigial.

---

## Validation

[**Unit Tests**]

- V-UT-1: `sbi::dispatch` returns `SBI_ERR_NOT_SUPPORTED (-2)` for an unknown EID and advances `sepc += 4`. `#[cfg(test)]` block in `sbi/mod.rs` with a mocked `VCpu`.
- V-UT-2: `base.probe_extension` returns 1 for each of {BASE, TIME, 0x01, 0x00, SRST} and 0 for `0xDEAD`. Same fixture.
- V-UT-3: `base.get_spec_version` returns exactly `0x02000000`. Same fixture.

[**Integration Tests**]

- V-IT-1: `make -C xvisor run` with the committed `guests/hello.bin` (built from `guests/hello.S`) boots xvisor, prints `xvisor: guest-mm ok`, enters VS-mode, the guest immediately issues SBI SRST, xvisor terminates with exit code 0.
- V-IT-2: `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest TEST=u run` (uart-putc) PASS. Same for TEST=r (timer-read).
- V-IT-3: `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest run` aggregates: in-scope X ∈ {u, r} report PASS; out-of-scope X ∈ {c, p, t, s, e, f, m} report KNOWN_FAIL.
- V-IT-4: `make -C xkernels/tests/<X> PLATFORM=xvisor-guest` (build-only) exits 0 for X ∈ {am-tests, alu-tests, cpu-tests, cpu-tests-rs}.

[**Failure / Robustness**]

- V-F-1: `make -C xvisor run X_GUEST=<an-actual-ELF>` panics in `Zone::create_default` with the documented "guest blob is ELF" message; exit code non-zero.
- V-F-2: `make -C xvisor run X_GUEST=/nonexistent.bin` fails at `cargo build` with the missing-file path in the build error.
- V-F-3: Guest issues unsupported SBI EID → xvisor does not crash; `dispatch` returns `-2` and advances `sepc`. Asserted via V-UT-1 + observed-no-crash in V-IT-1.

[**Edge Cases**]

- V-E-1: Guest binary exactly a multiple of 4 KiB long — `ALIGN_UP` does not over-map by an extra page.
- V-E-2: Guest binary exceeding the 8 MiB RAM cap — `Zone::create_default` panics with the size in the message.
- V-E-3: Missing `xvisor: guest-mm ok` sentinel → `Zone::create_default`'s post-publish walk failed for `0x80200000`; documented failure mode for build regressions.

[**Acceptance Mapping**]

| Goal / Constraint | Validation |
|-------------------|------------|
| G-1 | V-IT-2, V-IT-3 (am-tests in-scope subset PASS under PLATFORM=xvisor-guest) |
| G-2 | V-IT-1 (placeholder enters VS-mode and runs to SRST) |
| G-3 | V-UT-1, V-UT-2, V-UT-3, V-F-3, V-IT-1 |
| G-4 | V-IT-3, V-IT-4 |
| C-1 | V-IT-4 (am-tests + alu-tests + cpu-tests + cpu-tests-rs all build) |
| C-2 | V-IT-2 (uart-putc passes — proves SBI putchar route + no sign-extension corruption) |
| C-3 | V-IT-1 (xvisor terminates cleanly via SRST) |
| C-4 | V-IT-2 (timer-read passes — proves `time` CSR access) |
| C-5 | inspection (toml present, contents match) |
| C-6 | V-IT-2 (delegation chain works end-to-end) |
| C-7 | V-IT-1 (hello.bin built from hello.S at every cargo build; .gitignore hides .bin) |
| C-8 | V-F-2 (rerun-if-changed works; missing file is a build error) |
| C-9, C-10 | V-F-1, V-E-2 |
| C-11, C-12 | V-IT-1 (sentinel proves guest RAM range walks valid) |
| C-13 | inspection (mm::init has no install call; mm::map_range_4k via table_mut_pre_publish) |
| C-14 | inspection (table_mut_pre_publish returns None after install) |
| C-15 | V-IT-1, V-E-3 |
| C-16 | V-UT-1, V-UT-2 |
| C-17 | V-UT-2, V-UT-3 |
| C-18 | V-IT-2 (timer-read passes; no hvip writes from set_timer) |
| C-19 | V-IT-1 |
| C-20 | V-IT-1 (first VS-mode instruction executes; otherwise SRST never reached) |
| C-21 | V-IT-1 (round-trip works) |
| C-22 | V-IT-1 (no stale-G-stage-TLB faults during guest entry) |
| C-23 | V-IT-1 (VS-ecall lands in trap_handler and dispatches) |
| C-24 | V-F-3, V-UT-1 |
| C-25 | clippy clean + inspection |
| C-26 | inspection (Cargo.toml diff: +sbi_rt, -trap-canary feature) |
| C-27 | inspection (legacy targets removed; no banner; main.rs reduced) |
| C-28 | clippy clean (-D missing_docs) |
