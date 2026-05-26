# `guest` PLAN `00`

> Status: Draft
> Feature: `guest`
> Iteration: `00`
> Owner: Executor
> Depends on:
> - Previous Plan: `none`
> - Review: `none`

---

## Summary

Bundle roadmap phases P2.5 (xam `xvisor-guest` HAL platform) and P3 (xvisor
guest loader + vCPU + first VS-mode entry + minimal SBI shim) into one
deep-tier task. Add `xkernels/tests/guest-tests/` as the regression suite
that replaces the legacy `make trap-test`/`hext-check`/`mm-check` Makefile
targets. Clean up `xvisor/Makefile` into a minimal `xemu`-style shape that
accepts the guest binary via an `X_GUEST=<path>` Makefile variable.

## Log `None in 00_PLAN`

---

## Spec

[**Goals**]

- G-1: xam emits VS-mode-ready binaries under `PLATFORM=xvisor-guest`.
- G-2: xvisor loads a raw `.bin` guest into G-stage memory and `sret`s into VS-mode.
- G-3: xvisor services 5 SBI EIDs (BASE / TIME / putchar / set_timer / SRST).
- G-4: Every `xkernels/tests/<X>/` suite passes under `PLATFORM=xvisor-guest`.
- G-5: `xkernels/tests/guest-tests/` replaces `trap-test`/`hext-check`/`mm-check`.

[**Non-goals**]

- NG-1: No multi-guest, multi-vCPU, or multi-hart (one vCPU per system).
- NG-2: No PLIC virtualization, interrupt injection, virtio, or DTB synthesis.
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
        ├── console.rs                  _putch via sbi_rt::legacy::console_putchar
        ├── misc.rs                     halt via sbi_rt::system_reset (SRST)
        ├── timer.rs                    mtime via `time` CSR; set_mtimecmp via sbi_rt::set_timer
        ├── trap.rs                     init_trap writes stvec; trap.S dispatches
        └── trap.S                      S-mode trap entry (sepc/scause not mepc/mcause)

xkernels/tests/guest-tests/             NEW suite — sibling of am-tests/, etc.
├── Makefile                            am-tests-style result aggregator
├── include/guest_test.h
└── src/
    ├── banner.c                        prints xvisor-banner sentinel; halts
    ├── trap-canary.c                   issues `ebreak`; prints scause; halts
    ├── hext-dump.c                     reads back H-CSRs via SBI; prints values; halts
    └── mm-dump.c                       walks own page table; prints root_ppn; halts

xvisor/
├── Cargo.toml                          + sbi_rt = "0.0.3" (or current); drop trap-canary feature
├── Makefile                            collapses: run / fmt / clippy / test / clean only
├── build.rs                            reads X_GUEST → rustc-env XVISOR_GUEST_BIN
└── src/
    ├── main.rs                         rust_main builds VM; runs to SRST
    ├── hal/arch/riscv/
    │   ├── boot.rs                     unchanged (mm::init still hyp-only identity)
    │   ├── csr.rs                      + write_hcounteren / vs_csrs (vsatp etc.)
    │   ├── trap/
    │   │   ├── mod.rs                  scause=10 routes to sbi::dispatch(frame)
    │   │   └── trap.S                  + VM_ENTRY / VM_EXIT (asm-only; reused by vcpu)
    │   └── mm/mod.rs                   + map_range_4k helper exposed via mm::table()
    ├── vcpu/
    │   ├── mod.rs                      re-exports
    │   ├── context.rs                  GuestRegs (x1..x31 + sepc + sstatus + hstatus)
    │   └── run.rs                      run_once(&mut VCpu) → VmExit
    ├── vm/
    │   ├── mod.rs                      re-exports
    │   ├── loader.rs                   include_bytes!(env!("XVISOR_GUEST_BIN")) + memcpy
    │   └── zone.rs                     Zone { gstage_extent, vcpu }; create_default()
    └── sbi/
        └── mod.rs                      flat dispatch — 5 EIDs (BASE / TIME / 0x01 / 0x00 / SRST)
```

[**Data Structure**]

```rust
// xvisor/src/vcpu/context.rs
/// VS-mode guest register state, saved/restored across VM-entry / VM-exit.
/// Field order matches `trap.S`'s VM_ENTRY / VM_EXIT macros; `offset_of!`
/// const-asserts in vcpu/mod.rs pin the layout at build time.
#[repr(C)]
pub struct GuestRegs {
    pub x:        [usize; 32],  // x0 slot zero; x1..x31 saved
    pub sepc:     usize,        // guest pc at exit / entry target
    pub sstatus:  usize,        // SPP=1, SPVP=1 on entry
    pub hstatus:  usize,        // SPV=1 on entry
}

/// One vCPU = one GuestRegs + a stash of the hypervisor's callee-saved
/// regs (so VM_ENTRY can return-into-Rust after sret/trap round-trip).
#[repr(C)]
pub struct VCpu {
    pub guest:    GuestRegs,
    pub host_sp:  usize,        // host stack pointer captured at VM_ENTRY
    pub host_ra:  usize,        // host return address (run_once's continuation)
}

// xvisor/src/vm/zone.rs
/// Configured guest extent. One per system this iteration.
pub struct Zone {
    pub vcpu:        VCpu,
    pub ram_base_gpa: usize,    // 0x80200000
    pub ram_size:    usize,     // ARENA-driven cap; 8 MiB nominal
    pub entry_gpa:   usize,     // = ram_base_gpa
    pub dtb_gpa:     usize,     // 0 — no DTB this iteration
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
/// Compile-time embedded guest blob. Path injected by build.rs via `XVISOR_GUEST_BIN`.
pub const GUEST_BLOB: &[u8] = include_bytes!(env!("XVISOR_GUEST_BIN"));

/// Copy `GUEST_BLOB` to the HPA backing `entry_gpa` and identity-map the
/// guest's RAM + UART MMIO into the global G-stage table.
pub fn load_default() -> Zone;

// xvisor/src/vm/zone.rs
impl Zone {
    /// Build a default zone: RAM at `0x80200000` (8 MiB), UART MMIO at
    /// `0x10000000` (4 KiB passthrough). Populates G-stage; copies blob;
    /// initialises vCPU CSR shadows.
    pub fn create_default() -> Self;
}

// xvisor/src/vcpu/run.rs
/// Enter VS-mode; return on the next VM-exit. Modifies `vcpu.guest`
/// in place (entry registers in, post-exit registers out).
pub fn run_once(vcpu: &mut VCpu) -> VmExit;

// xvisor/src/sbi/mod.rs
/// Service one SBI exit. Mutates `vcpu.guest.x[10..=11]` (a0/a1) with
/// the SbiRet pair and advances `vcpu.guest.sepc += 4`.
pub fn dispatch(vcpu: &mut VCpu, eid: usize, fid: usize);

// xvisor/src/hal/arch/riscv/csr.rs (additions)
pub unsafe fn write_hcounteren(v: usize);
pub unsafe fn write_htimedelta(v: usize);
pub unsafe fn write_vsatp(v: usize);     // and read_*
pub unsafe fn write_vsstatus(v: usize);
pub unsafe fn write_vstvec(v: usize);
pub unsafe fn write_vsscratch(v: usize);
pub unsafe fn write_vsepc(v: usize);
pub unsafe fn write_vscause(v: usize);
pub unsafe fn write_vstval(v: usize);
pub unsafe fn write_hvip(v: usize);

// xvisor/src/hal/arch/riscv/mm/mod.rs (extends mm SPEC's API)
/// 4 KiB-leaf identity-map of `[gpa, gpa + size)` with `flags`. Caller must
/// hold the table lock (single-writer-by-construction this iteration).
pub fn map_range_4k(gpa_base: usize, hpa_base: usize, size: usize, flags: LeafFlags);
```

[**Constraints**]

- C-1: `xam/xhal/src/platform/xvisor_guest/` mirrors the seven sibling files of `xemu/` (`boot.rs`, `console.rs`, `misc.rs`, `timer.rs`, `trap.rs`, `trap.S`, `mod.rs`).
- C-2: `xvisor-guest::_putch` issues `sbi_rt::legacy::console_putchar(c)`; no MMIO.
- C-3: `xvisor-guest::halt` issues `sbi_rt::system_reset(SHUTDOWN, NO_REASON)`; never returns.
- C-4: `xvisor-guest::set_mtimecmp` issues `sbi_rt::set_timer(val)`; `mtime` reads via the `time` CSR (CSR `0xC01`); no ACLINT MMIO.
- C-5: `xvisor-guest::init_trap` writes `stvec` (not `mtvec`); trap.S saves x1..x31 + `sepc`+`scause` (not `mepc`+`mcause`); dispatcher invoked with `sret` (not `mret`).
- C-6: `xam/xconfig/configs/platforms/xvisor-guest.toml` declares `kernel-base = 0x80200000`, `mem-size = 0x800000` (8 MiB), and no devices block.
- C-7: `xam/scripts/platforms/xvisor-guest.mk` fails fast if `XVISOR_HOME` is unset; on success delegates to `make -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)`.
- C-8: `xvisor/Makefile` exports `X_GUEST` to the cargo build env; default value is `xvisor/guests/hello.bin` (a committed fallback so `make run` works standalone).
- C-9: `xvisor/build.rs` writes `cargo:rustc-env=XVISOR_GUEST_BIN=$(abspath $(X_GUEST))` and `cargo:rerun-if-env-changed=X_GUEST` + `cargo:rerun-if-changed=$(X_GUEST)`.
- C-10: `xvisor/src/vm/loader.rs::GUEST_BLOB = include_bytes!(env!("XVISOR_GUEST_BIN"))`; the const is the only `include_bytes!` site in xvisor.
- C-11: `loader::load_default` asserts `GUEST_BLOB[0] != 0x7F || GUEST_BLOB[1..4] != b"ELF"`; rejects ELF blobs with a clear panic message.
- C-12: Guest RAM is identity-mapped: GPA `[0x80200000, 0x80200000 + ALIGN_UP(GUEST_BLOB.len(), 4 KiB))` → same HPA range; flags `R|W|X` (U/A/D forced true per mm C-5/C-6).
- C-13: Guest UART MMIO is identity-mapped: GPA `[0x10000000, 0x10001000)` → same HPA range; flags `R|W` (passthrough).
- C-14: The guest's HPA range is *not* the arena-allocated page-table arena — it's a fresh `static [u8; 0x800000]` aligned to 4 KiB in `vm/loader.rs`.
- C-15: `mm::map_range_4k` populates the *same* `GStageTable` published by `mm::install`; the hyp-identity mapping installed in `mm::init` remains intact.
- C-16: `sbi::dispatch` recognizes exactly 5 EIDs: BASE (0x10) FIDs {0, 3, 4, 5, 6}, TIME (0x54494D45) FID 0, LEGACY_CONSOLE_PUTCHAR (0x01), LEGACY_SET_TIMER (0x00), SRST (0x53525354) FID 0.
- C-17: `base.get_spec_version` returns `0x02000000` (v2.0); `base.probe_extension` returns 1 for the 5 EIDs above, 0 otherwise; `base.{mvendorid,marchid,mimpid}` return 0.
- C-18: `time::set_timer` forwards to `sbi_rt::set_timer`; legacy `set_timer` (EID 0) does the same; both clear `hvip.VSTIP` via `csrc hvip, t0`.
- C-19: `srst::system_reset` forwards to `sbi_rt::system_reset`; xvisor never returns from this call (host SBI halts the machine).
- C-20: Unhandled SBI EIDs return `SbiRet { error: SBI_ERR_NOT_SUPPORTED (-2), value: 0 }`; no panic.
- C-21: VS-mode entry sets `hstatus.SPV=1` and `hstatus.SPVP=1`; `sstatus.SPP=1`; `hcounteren=0x2` (TM); `htimedelta=0`; `hvip=0`; `vsatp=0`; `vsstatus=0`; `vstvec=0`; `vsscratch=0`; `vsepc=0`; `vscause=0`; `vstval=0`.
- C-22: VS-mode entry sets `vcpu.guest.x[10] = 0` (a0 = hartid) and `vcpu.guest.x[11] = 0` (a1 = dtb-ptr; nil this iteration).
- C-23: `vcpu.guest.sepc` is initialised to `Zone.entry_gpa` (= `0x80200000`).
- C-24: VM-entry and VM-exit asm live in `xvisor/src/hal/arch/riscv/trap/trap.S` as `VM_ENTRY` / `VM_EXIT` macros; no new `.S` file.
- C-25: `trap.rs::trap_handler` routes `Cause::Exception(10)` (VS-mode ecall) to `sbi::dispatch`; existing `Cause::Exception(3)` (Breakpoint) path remains for `trap-canary`-equivalent guest tests.
- C-26: `sbi::dispatch` advances `vcpu.guest.sepc` by 4 after every handled call; never advances on unhandled.
- C-27: `xvisor/Cargo.toml` adds `sbi_rt = "0.0.3"` as a runtime dependency; the `trap-canary` cargo feature is removed.
- C-28: `xvisor/Makefile` is collapsed to targets {`build`, `run`, `fmt`, `clippy`, `test`, `clean`}; `trap-test`, `hext-check`, `mm-check` are deleted.
- C-29: `make run` invokes QEMU with the same flags as the prior version (no DTB injection added this iteration).
- C-30: `xkernels/tests/guest-tests/` ships four C guest programs: `banner`, `trap-canary`, `hext-dump`, `mm-dump`. Each prints `GOOD TRAP\n` on success (am-tests convention).
- C-31: `xkernels/tests/guest-tests/Makefile` reuses the `am-tests` aggregator pattern: `make all` runs every test through `PLATFORM=xvisor-guest`; per-test pass/fail aggregated into `.result`.
- C-32: New unsafe blocks live only under `xvisor/src/{vcpu/, vm/, sbi/, hal/arch/riscv/{csr.rs, trap/, mm/mod.rs}}` and `xam/xhal/src/platform/xvisor_guest/`; framework C-16 + trap C-15 + hext C-13 + mm C-14 are extended.
- C-33: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time.
- C-34: The framework SPEC's banner emission (`xvisor: hello from HS-mode (...)`) is removed from `rust_main`; xvisor's only stdout is the guest's now (post-handoff). Banner becomes the first guest-test (`banner.c`).
- C-35: Existing `trap-canary` cargo feature is deleted; `main.rs`'s `cfg(feature = "trap-canary")` branch is removed.
- C-36: `make test` runs `cargo test --target=` (host) — placeholder for future host-runnable unit tests; ships with zero tests this iteration.
- C-37: Of the 4 existing xkernels test suites, only `am-tests` is required to pass on this task; `alu-tests` / `cpu-tests` / `cpu-tests-rs` ship a *build-only* gate (compile under `PLATFORM=xvisor-guest`; runtime pass deferred to P3.5+).

---

## Runtime

[**Main Flow**]

1. OpenSBI fw_jump → xvisor's `_start` in HS-mode at `0x80200000`.
2. `_start` zeros BSS, sets `tp`, installs `stvec`, runs `hext::init`, runs `mm::init` (identity-maps xvisor's image), tail-calls `rust_main`.
3. `rust_main` calls `vm::zone::Zone::create_default()`:
   a. Reserves the 8 MiB guest RAM region as a `static [u8; 0x800000]` aligned to 4 KiB.
   b. Calls `mm::map_range_4k` twice — once for the guest RAM (R|W|X), once for the UART MMIO (R|W) — extending the live G-stage table.
   c. `core::ptr::copy_nonoverlapping`s `GUEST_BLOB` into the RAM region's HPA at offset 0.
   d. Initialises `vcpu` CSR shadows per C-21..C-23.
4. `rust_main` calls `vcpu::run_once(&mut zone.vcpu)` in a loop.
5. `run_once` executes `VM_ENTRY` (loads guest GPRs, writes hstatus/sstatus/sepc, `sret`).
6. Guest runs in VS-mode at `0x80200000`. Eventually issues `ecall` from VS-mode → `scause = 10` → trap lands in the existing `trap_entry`.
7. `trap_handler` reads `scause`, classifies as `Exception(10)`, calls `sbi::dispatch(vcpu, eid=a7, fid=a6)`.
8. `dispatch` matches EID; forwards to host SBI via `sbi_rt`; writes return into `vcpu.guest.x[10..=11]`; advances `vcpu.guest.sepc += 4`.
9. `trap_entry` restores CSRs from `vcpu.guest` and `sret`s back into the guest at the advanced sepc.
10. Loop continues until the guest issues SRST → `sbi_rt::system_reset` halts the machine cleanly.

[**Failure Flow**]

1. Unhandled `scause` (anything other than `Exception(10)` after entry) → `vmexit_handler` calls `terminate(HaltCode::Failure)` with the cause logged.
2. `mm::map_range_4k` arena exhaustion → panic with the failing GPA in the message.
3. ELF magic detected in `GUEST_BLOB` → panic in `loader::load_default` with `"xvisor: guest blob is ELF, expected raw binary; rebuild with objcopy -O binary"`.
4. SBI EID not in the dispatch table → `dispatch` writes `SbiRet { error: -2, value: 0 }` and advances `sepc`; guest sees standard "extension not supported" and decides for itself.

[**State Transitions**]

- xvisor boot → HS-mode init done when `Zone::create_default` returns.
- HS-mode → VS-mode on `sret` from `run_once` (per `hstatus.SPV=1` + `sstatus.SPP=1`).
- VS-mode → HS-mode on any trap (delegated bits land in HS; non-delegated already do per hext SPEC).
- HS-mode terminates when SBI SRST forwarded to host SBI executes.

---

## Implementation

[**Phase 1 — xam `xvisor-guest` platform**]

1. Create `xam/xhal/src/platform/xvisor_guest/{mod.rs, boot.rs, console.rs, misc.rs, timer.rs, trap.rs, trap.S}` by copying `xemu/` and adapting per C-2/C-3/C-4/C-5.
2. Create `xam/xconfig/configs/platforms/xvisor-guest.toml` per C-6.
3. Create `xam/scripts/platforms/xvisor-guest.mk` per C-7.
4. Register the platform in `xam/xhal/src/platform/mod.rs` (cfg-arm).
5. Add `sbi_rt` to xam's `xhal` Cargo.toml (xvisor-guest cfg-arm only).
6. Smoke-test under xemu: `make -C xam K=xkernels/tests/am-tests PLATFORM=xvisor-guest TEST=hello run` should build and *attempt* to run. Don't expect it to *pass* end-to-end yet — xemu doesn't have H-ext so VS-mode entry is not possible; we use it to validate the platform compiles cleanly and the SBI ecalls don't panic *in xam itself*.

[**Phase 2 — xvisor build-system cleanup**]

1. Delete `xvisor/Makefile`'s `trap-test`, `hext-check`, `mm-check` targets; keep `build`, `run`, `fmt`, `clippy`, `test`, `clean`.
2. Delete the `trap-canary` cargo feature from `xvisor/Cargo.toml`; delete the `cfg(feature = "trap-canary")` branch from `main.rs`.
3. Delete the framework banner from `rust_main` (will be re-shipped as `banner.c` guest-test in Phase 5).
4. Add `sbi_rt = "0.0.3"` to xvisor `Cargo.toml`.
5. Add `xvisor/build.rs` that reads `X_GUEST` env, emits `cargo:rustc-env=XVISOR_GUEST_BIN=...` + `rerun-if-*`.
6. Update `xvisor/Makefile` to accept `X_GUEST ?= guests/hello.bin` and export it.
7. Commit a tiny `xvisor/guests/hello.bin` placeholder (or have build.rs emit one if X_GUEST is unset) so `make build` standalone works.

[**Phase 3 — xvisor SBI shim + CSR wrappers**]

1. Extend `xvisor/src/hal/arch/riscv/csr.rs` with the ten new VS-CSR + hcounteren/htimedelta/hvip wrappers (C-21 enumerates them).
2. Implement `xvisor/src/sbi/mod.rs::dispatch` per C-16..C-20. Use `sbi_rt::*` for forwarding.
3. Wire `Cause::Exception(10)` in `xvisor/src/hal/arch/riscv/trap/mod.rs::trap_handler` to call `sbi::dispatch(vcpu, eid, fid)`.

[**Phase 4 — xvisor vCPU + VM_ENTRY/VM_EXIT**]

1. Implement `vcpu/context.rs` per the Data Structure section.
2. Append `VM_ENTRY` and `VM_EXIT` macros + entry symbol to `trap/trap.S`. `VM_ENTRY` loads guest GPRs + writes hstatus/sstatus/sepc + `sret`; `VM_EXIT` saves guest GPRs into the VCpu struct on the next trap.
3. Implement `vcpu/run.rs::run_once` that:
   a. Saves the host's callee-saved registers + ra/sp into `vcpu.host_*`.
   b. Sets `stvec` to a *VM-exit* trampoline that jumps into `VM_EXIT`. (Existing `trap_entry` becomes the post-exit Rust dispatch.)
   c. Calls `VM_ENTRY`.
   d. After return, classifies `scause` into `VmExit::SbiCall` or `VmExit::Unhandled`.

[**Phase 5 — xvisor VM loader + zone**]

1. Implement `vm/loader.rs::GUEST_BLOB = include_bytes!(env!("XVISOR_GUEST_BIN"))` per C-10/C-11.
2. Implement `vm/zone.rs::Zone::create_default` per the Runtime section step 3.
3. Implement `mm::map_range_4k` per C-15.
4. Update `rust_main` to drop the banner + dump calls and instead build the Zone and loop on `run_once` per Runtime section steps 4-10.

[**Phase 6 — `xkernels/tests/guest-tests/`**]

1. Create `xkernels/tests/guest-tests/{Makefile, include/guest_test.h, src/{banner,trap-canary,hext-dump,mm-dump}.c}`.
2. Each test:
   a. Prints a unique sentinel via `printf` (which routes through `xvisor-guest::_putch` → SBI putchar → xvisor's dispatch → host SBI → host UART).
   b. Optionally exercises one xvisor feature (trap-canary: `ebreak` and recover; hext-dump: read VS-CSRs back; mm-dump: walk its own page table once xvisor sets vsatp non-zero — for now it just prints the current vsatp which xvisor sets to 0).
   c. Returns 0 from `main`; xam's `_trm_init` calls `halt` → SBI SRST → xvisor terminates.
3. Wire `xkernels/tests/guest-tests/Makefile` into the am-tests aggregator pattern: `make all` → per-test build → `make -C xam K=... PLATFORM=xvisor-guest TEST=<name> run` → grep for `GOOD TRAP` → tally.

[**Phase 7 — xkernels integration validation**]

1. Build every existing `xkernels/tests/<X>/` under `PLATFORM=xvisor-guest`. Fix compile errors only (do not fix runtime errors for `alu-tests` / `cpu-tests` / `cpu-tests-rs` — those are out of scope per C-37; we require build-only there).
2. Run `xkernels/tests/am-tests/` under `PLATFORM=xvisor-guest`. The tests that exercise raw MMIO (uart-putc, plic-access) and M-mode CSRs (csr-warl) will fail or trap — those are out of scope. Mark them `KNOWN_FAIL` in the result aggregator. `hello`-style and `printf`-emitting tests must pass.

[**Phase 8 — VERIFY harness**]

1. Ensure `make fmt && make clippy && make run && make test` all pass in `xvisor/`.
2. Ensure `make` succeeds in every `xkernels/tests/<X>/`.
3. Ensure `xkernels/tests/guest-tests/` aggregator reports 4/4 PASS.
4. Ensure `xkernels/tests/am-tests/` aggregator reports the in-scope subset PASS.

---

## Trade-offs

- T-1: **`include_bytes!` vs. QEMU `-device loader`**. Chose `include_bytes!` (mirrors xemu's `FILE=` convention; auto-rebuild on guest change via `cargo:rerun-if-changed`; matches riscv-hypervisor). QEMU `-device loader` is the documented post-P3 upgrade for multi-guest. Per research file D §B.
- T-2: **Raw `.bin` vs. ELF**. Chose raw `.bin` (no parser; `objcopy -O binary` is one Makefile line; matches hvisor/riscv-hypervisor; the user's instinct was correct). Per research file B §B.1.
- T-3: **4 KiB-only G-stage leaves**. The mm SPEC's NG-3 still holds. 2 MiB / 1 GiB superpages would shrink the guest's intermediate-table count significantly (8 MiB / 4 KiB = 2048 leaves; that fills ~4 vpn0 tables), but the existing `mm::map_range_4k` doesn't support superpages and adding it doubles the scope of this task. Acceptable: 8 MiB needs only 4 vpn0 tables + 1 vpn1 table = 5 pages of arena (well under ARENA_PAGES=64).
- T-4: **Identity-mapping GPA == HPA**. Chose identity. Indirection mode (hvisor's offset mapper) is needed only for multi-guest. Per research file B §B.3.
- T-5: **One file `sbi/mod.rs` vs. per-EID files**. Chose one file. With 5 EIDs and ~10 lines each (~80 lines total), per-EID files are over-engineered. Matches riscv-hypervisor (62-line single file). Per research file D pattern observation.
- T-6: **`Cargo.toml` `sbi_rt` dep vs. inline raw ecall asm**. Chose `sbi_rt`. The framework's preference for raw CSR/ecall ops applies when the *semantics* are non-obvious; SBI ecalls have a stable upstream Rust API, so reinventing them is needless code+risk. Per user direction.
- T-7: **vCPU register file as `[usize; 32]` vs. named fields (`a0`, `sp`, ...)**. Chose array. Trap.S indexes by offset; a struct of 32 named fields just renames the same memory layout. Matches every reference (hvisor `x[32]`, riscv-hypervisor `gprs[32]`).
- T-8: **Single guest vs. zone/VM abstraction**. Ship the abstraction (`Zone`) but only ever instantiate one — gives us the vocabulary the rest of the roadmap needs without committing to scheduler / migration / multi-tenancy.
- T-9: **Build-only gate for alu-tests / cpu-tests / cpu-tests-rs vs. runtime pass**. Chose build-only. Many of these will trap on raw MMIO or M-mode CSR access that the `xvisor-guest` xam platform routes-around (for the few it can — UART), or which require xvisor work that doesn't land until P4+ (mtimer, IPI). Build-only ensures the platform compiles unilaterally; runtime correctness is P3.5 work per the roadmap.
- T-10: **Deleting `trap-canary` cargo feature vs. keeping for regression**. Deleted. The trap-canary guest in `guest-tests/` is its replacement — exercises the same code path through a real guest. Avoids two parallel mechanisms.

---

## Validation

[**Unit Tests**]

- V-UT-1: `sbi::dispatch` returns `SBI_ERR_NOT_SUPPORTED (-2)` for an unknown EID and advances `sepc += 4`. Asserted via a mocked `VCpu` in a `#[cfg(test)]` block in `sbi/mod.rs`.
- V-UT-2: `base.probe_extension` returns 1 for each of {BASE, TIME, 0x01, 0x00, SRST} and 0 for `0xDEAD`. Same mock fixture.
- V-UT-3: `base.get_spec_version` returns exactly `0x02000000`. Same fixture.
- V-UT-4: `Zone::create_default` extends the G-stage table such that `mm::table().walk(0x80200000).is_valid()` returns true and `walk(0x10000000).is_valid()` returns true. Asserted as a host-runnable test once `mm::table` is host-portable; if not portable, defer to V-IT-1.

[**Integration Tests**]

- V-IT-1: `make -C xvisor run X_GUEST=xkernels/tests/guest-tests/build/banner.bin` boots xvisor, enters VS-mode, the guest prints `GOOD TRAP\n` over the UART, the guest issues SBI SRST, xvisor terminates cleanly with exit code 0.
- V-IT-2: `make -C xkernels/tests/guest-tests` (top-level aggregator) reports 4 PASS / 0 FAIL.
- V-IT-3: `make -C xkernels/tests/am-tests` under `PLATFORM=xvisor-guest` reports — at minimum — `uart-putc PASS` (UART MMIO via SBI), `trap-ecall PASS`, `csr-warl KNOWN_FAIL` (M-mode CSRs), `plic-access KNOWN_FAIL` (PLIC virtualization), `timer-irq KNOWN_FAIL` (interrupt injection), `timer-read PASS` (time CSR).
- V-IT-4: `make -C xkernels/tests/<X>` succeeds at *building* for `X` ∈ {alu-tests, cpu-tests, cpu-tests-rs}; runtime pass/fail not asserted.

[**Failure / Robustness**]

- V-F-1: `make -C xvisor run X_GUEST=<an-actual-ELF>` panics in `loader::load_default` with the documented "guest blob is ELF" message; exit code non-zero.
- V-F-2: `make -C xvisor run X_GUEST=/nonexistent.bin` fails at `cargo build` (`include_bytes!` cannot resolve the path); the build error names the missing file.
- V-F-3: A guest that issues an unsupported SBI EID (e.g., 0xABCD) does not crash xvisor; xvisor advances `sepc` and the guest decides for itself (typically: the guest's `sbi_rt` returns "extension not supported" to its own caller).

[**Edge Cases**]

- V-E-1: Guest binary that is exactly a multiple of 4 KiB long — the loader's `ALIGN_UP` correctly does not over-map by an extra page.
- V-E-2: Guest binary that exceeds the 8 MiB RAM cap — `loader::load_default` panics with the size in the message.
- V-E-3: Guest issues `ebreak` from VS-mode → `scause = 3` (Breakpoint, taken in HS via existing trap pipe; not VS-mode-ecall) → currently triggers `terminate(Failure)`. The `guest-tests/trap-canary` test verifies the failure mode; the test is `KNOWN_FAIL` until P3.5+ adds VS-side `ebreak` semantics. Documented as out of scope.

[**Acceptance Mapping**]

| Goal / Constraint | Validation |
|-------------------|------------|
| G-1 | V-IT-3 (am-tests compile + uart-putc passes under PLATFORM=xvisor-guest) |
| G-2 | V-IT-1 (banner.bin enters VS-mode and runs to SRST) |
| G-3 | V-UT-1, V-UT-2, V-UT-3, V-F-3, V-IT-1 |
| G-4 | V-IT-3, V-IT-4 |
| G-5 | V-IT-2 (guest-tests aggregator reports 4 PASS) |
| C-1 | V-IT-3 (am-tests compiles under PLATFORM=xvisor-guest) |
| C-2 | V-IT-3 (uart-putc passes — proves SBI putchar route) |
| C-3 | V-IT-1 (xvisor terminates cleanly via SRST) |
| C-4 | V-IT-3 (timer-read passes — proves `time` CSR access) |
| C-5 | V-IT-3 (trap-ecall passes — proves stvec wired) |
| C-6 | inspection (file exists, contents match) |
| C-7 | inspection + V-IT-1 (delegation works end-to-end) |
| C-8 | inspection + V-F-2 (X_GUEST default is honored) |
| C-9 | V-F-2 (rerun-if-changed works; missing file is a build error) |
| C-10 | inspection (one site) |
| C-11 | V-F-1 (ELF rejected with documented panic) |
| C-12 | V-UT-4 (G-stage extended for RAM range) |
| C-13 | V-UT-4 (G-stage extended for UART) |
| C-14 | inspection (static array distinct from arena) |
| C-15 | V-UT-4 (mm table preserves hyp identity AND adds guest) |
| C-16 | V-UT-2 (5 EIDs probed) |
| C-17 | V-UT-2, V-UT-3 |
| C-18 | V-IT-3 (timer-read passes; hvip clears across set_timer) |
| C-19 | V-IT-1 (xvisor terminates via SRST) |
| C-20 | V-F-3, V-UT-1 |
| C-21..C-23 | V-IT-1 (guest entered correctly; first instruction executes) |
| C-24..C-26 | V-IT-1 (round-trip works) |
| C-27 | inspection (Cargo.toml diff) |
| C-28 | inspection (Makefile diff) |
| C-29 | V-IT-1 (QEMU launches as before) |
| C-30..C-31 | V-IT-2 |
| C-32..C-33 | clippy clean + inspection |
| C-34 | V-IT-2 (banner.c PASS is the new banner test) |
| C-35 | inspection (feature removed) |
| C-36 | `make test` exit 0 (placeholder) |
| C-37 | V-IT-3, V-IT-4 |
