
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
