# Research: Project Layout Conventions, Build-System Patterns, and Recommendation

- Query: Where do loader/SBI/vCPU live in prior art; how do Makefiles accept the guest path; what should we do?
- Scope: external + internal grounding
- Date: 2026-05-24

## TL;DR

- **Project layout consensus (the closest fit to our `xvisor/src/{vcpu, vm, sbi, hal/...}` skeleton):**
  - `vm/` owns Zone/VM data and the **loader** (riscv-hypervisor `src/vm/vm.rs`, hvisor `src/zone.rs`).
  - `vm/vcpu.rs` or `arch/riscv/vcpu.rs` owns vCPU register file + entry/exit asm.
  - `sbi/mod.rs` (single file) or `arch/riscv/sbi.rs` (arch-folded) — **one file**, not per-EID. All four references co-locate the dispatch.
  - VS-mode entry/exit asm: a **separate `vm_entry.rs` / `vm_exit.rs` pair** under `vm/` (riscv-hypervisor), or appended to `arch/riscv/trap.S` (hvisor). Our existing `xvisor/src/hal/arch/riscv/trap/trap.S` argues for the hvisor pattern.
- **Build-system consensus:** the guest path enters via a **Makefile variable** that propagates to (a) a QEMU `-device loader` flag, or (b) an env var that the hypervisor's `build.rs` writes into `OUT_DIR` for `include_bytes!`. **hvisor uses the former; riscv-hypervisor uses the latter (via JSON)**; classic xvisor uses neither (runtime).
- **Recommendation for xvisor P3** (sized for "simplest-but-extensible"):
  1. New platform `xvisor-guest` in xam mirrors `xemu`/`qemu_virt`, contributing only the *contract* (kernel-base, entry GPA, console MMIO base) — no actual code beyond UART stubs.
  2. xvisor's Makefile gains a `X_GUEST=<path-to-.bin>` variable; `xvisor/build.rs` writes the path to `$OUT_DIR/guest_bin.rs` as a `const GUEST_BIN_PATH: &str`, then `vm/loader.rs` does `include_bytes!(env!("X_GUEST_BIN"))` to embed the blob. This mirrors `xemu`'s `FILE=` convention and avoids QEMU CLI gymnastics.
  3. The new loader/SBI/vCPU code lives at `xvisor/src/vm/loader.rs`, `xvisor/src/sbi/legacy.rs` + `sbi/base.rs` (per-EID files inside `sbi/`, dispatched from `sbi/mod.rs`), `xvisor/src/vcpu/{mod.rs, context.rs, entry.rs, run.rs}`.
  4. The vCPU entry/exit asm stays in `xvisor/src/hal/arch/riscv/trap/trap.S` (extended) for symmetry with the existing trap pipe.

## Project layout comparison

| Project | Loader path | SBI path | vCPU context path | Entry asm path |
| ------- | ----------- | -------- | ----------------- | -------------- |
| hvisor | `src/zone.rs` + `src/arch/riscv64/zone.rs` (`pt_init`) | `src/arch/riscv64/sbi.rs` (single 369-line file) | `src/arch/riscv64/cpu.rs` (`ArchCpu`) | `src/arch/riscv64/trap.S` (appended `vcpu_arch_entry`) |
| riscv-hypervisor | `src/vm/vm.rs` (`init_guest_page_table`) | `src/sbi/mod.rs` (single 62-line file) | `src/vm/vcpu.rs` (`VCpu`, `GuestCpuState`, `HypervisorCpuState`) | `src/vm/vm_entry.rs` (`_vm_entry` as `#[naked]` Rust) |
| salus | `src/host_vm.rs` (`HostVmLoader::build_address_space`) | `src/vm.rs` + `sbi-rs/` submodule | `src/vm_cpu.rs` (`VmCpu`) | `src/asm.rs` + inline naked fns |
| Xvisor (C) | `core/vmm_guest.c` + `core/vmm_loader.c` | per-emu (`emulators/sys/...`) | `arch/riscv/cpu/64bit/cpu_vcpu_helper.c` | `arch/riscv/cpu/64bit/cpu_entry.S` |
| rtshyper (ARM) | `src/vmm/init.rs` | n/a (psci instead) | `src/kernel/vcpu.rs` + `arch/aarch64/regs.rs` | `src/arch/aarch64/exception.S` |

**Pattern observation:** the SBI dispatch is invariably a **single file** (5 EIDs × ~10 lines each = ~80 lines — flat match is clearer than per-EID file split for this size). Per-EID files only pay off when each EID has 5+ FIDs (e.g. EID_HSM with start/stop/get_status/suspend). For our P3 surface, keep it flat in `sbi/mod.rs`.

## Build-system patterns

### hvisor: Makefile-driven QEMU args, no rebuild on guest change

`Makefile` is fully Makefile-driven; the platform `.mk` chooses kernel files. Cargo `build.rs` (`build.rs:69-151`) only symlinks `platform/__ARCH__/__BOARD__/board.rs` to `src/platform/__board.rs`. **The guest binary is *not* an input to the hypervisor build.** Change guest → re-run `make run` → same hvisor.bin.

### riscv-hypervisor: JSON + `include_bytes!`, guest is part of the build

`vm_configs.json` lists guests by string key; `src/vm/vconfig.rs:62-119` enumerates `include_bytes!(...)` literals indexed by that key. **Changing the guest binary triggers a hypervisor recompile.** Acceptable for monorepo builds; painful otherwise.

### Salus: bazel + cmdline kernel passthrough

Hypervisor knows nothing about the guest at build time. `scripts/common_variables` defines `KERNEL_ADDR=0xc0200000` and `${LINUX_BIN}`; QEMU `guest-loader` does the work. Closest to "Unix philosophy".

### xvisor classic: runtime VFS — out of scope

### Local xemu: `FILE=` Makefile variable

From `xam/scripts/platforms/xemu.mk:11-13`:

```make
run-platform: kernel
	@$(MAKE) -C $(XEMU_HOME) run FILE=$(OUT_BIN)
```

xemu's own Makefile (in the xemu repo) reads `FILE=` and feeds it to its emulator. The convention is **already established** in this monorepo: a single Makefile variable points at the guest binary; the platform `.mk` chooses how to consume it.

## Concrete recommendation: build-system shape for `xvisor-guest`

### Option A — mirror xemu's `FILE=` (recommended for P3)

1. **xam side** (`xam/scripts/platforms/xvisor-guest.mk`):
   ```make
   ifndef XVISOR_HOME
     $(error XVISOR_HOME is not set; cannot run PLATFORM=xvisor-guest)
   endif
   run-platform: kernel
       @$(MAKE) -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)
   ```
2. **xvisor side** (`xvisor/Makefile`):
   ```make
   X_GUEST ?=
   ifeq ($(X_GUEST),)
     # default to a hello-world stub baked at xvisor/guests/hello.bin
   endif
   export X_GUEST_BIN := $(abspath $(X_GUEST))
   run: build
       $(QEMU_SYSTEM) $(QEMU_FLAGS)
   ```
3. **xvisor `build.rs`**:
   ```rust
   fn main() {
       let path = std::env::var("X_GUEST_BIN")
           .unwrap_or_else(|_| "guests/hello.bin".into());
       println!("cargo:rustc-env=XVISOR_GUEST_BIN={}", path);
       println!("cargo:rerun-if-env-changed=X_GUEST_BIN");
       println!("cargo:rerun-if-changed={}", path);
   }
   ```
4. **xvisor `src/vm/loader.rs`**:
   ```rust
   pub const GUEST_BLOB: &[u8] = include_bytes!(env!("XVISOR_GUEST_BIN"));
   ```

   The `env!` macro is evaluated at compile time using the value that `build.rs` set. `include_bytes!` then embeds the blob.

**Why this beats Option B for P3:**
- Symmetric with `xemu` — operator types `make PLATFORM=xvisor-guest run` from xam, gets the same UX as `make PLATFORM=xemu run`.
- No QEMU CLI hack; xvisor's Makefile stays simple.
- A single `cargo:rerun-if-changed` line auto-triggers re-link when the guest changes (no manual `cargo clean`).
- One file (`vm/loader.rs`) owns the embedding; trivial to swap to QEMU `-device loader` later by replacing `GUEST_BLOB` with a runtime fetch from a known HPA.

### Option B — QEMU `-device loader` (recommended for post-P3, when multi-guest matters)

Identical to hvisor's `platform/riscv64/qemu-plic/platform.mk:21-22`:

```make
QEMU_FLAGS += -device loader,file=$(X_GUEST),addr=$(GUEST_ENTRY_GPA),force-raw=on
```

Pair with constants in `xvisor/src/vm/loader.rs`:

```rust
pub const GUEST_ENTRY_HPA: usize = 0x9000_0000;
pub const GUEST_ENTRY_GPA: usize = 0x9000_0000; // identity-mapped
```

…and the loader just G-stage-maps `GUEST_ENTRY_HPA` into `GUEST_ENTRY_GPA`; QEMU put the blob there already.

**Cons for P3:** introduces an extra QEMU dependency, harder to verify in `make hext-check`-style log greps, doesn't auto-trigger hypervisor rebuild when guest changes.

## Recommendation: directory layout for the new code

Mirror the existing `xvisor/src/` skeleton, expanding the stub modules already present:

```
xvisor/
  build.rs                              # extend: read X_GUEST_BIN
  Makefile                              # extend: X_GUEST=, run target
  guests/
    hello.bin                           # default stub (am-tests/hello pre-built)
  src/
    main.rs                             # extend: call vm::create_root_zone()
    vm/
      mod.rs                            # re-exports
      loader.rs                         # NEW: include_bytes! + memcpy into G-stage
      zone.rs                           # NEW: Zone struct, pt_init analog of hvisor
    vcpu/
      mod.rs
      context.rs                        # NEW: VCpu, GuestCpuState, HypervisorCpuState
      run.rs                            # NEW: run(); calls vm_entry asm; loops on exit
    sbi/
      mod.rs                            # extend: dispatch table; 5 EIDs flat
    hal/
      arch/riscv/
        trap/trap.S                     # extend: VM_ENTRY/VM_EXIT macros + _vm_entry
        vcpu.rs                         # NEW: arch hooks (hstatus/sstatus init)
```

xam side:

```
xam/
  xconfig/configs/platforms/
    xvisor-guest.toml                   # NEW: kernel-base=0x80200000, ...
  scripts/platforms/
    xvisor-guest.mk                     # NEW: delegate to $(XVISOR_HOME) make run X_GUEST=...
  xhal/src/platform/
    xvisor_guest/
      mod.rs                            # NEW: re-exports HAL impls
      uart.rs                           # NEW: MMIO ns16550-compat (writes to 0x10000000)
      halt.rs                           # NEW: SBI ecall to LEGACY_SHUTDOWN / SRST
```

## Final recommendation summary (for the PRD-writer)

Given the constraints (HS-mode bring-up, P3 demo bar = existing xkernels apps run as VS-mode guests, simplest-possible-but-extensible):

1. **Format:** raw `.bin` via `rust-objcopy -O binary`. Reject ELF — `include_bytes!` checks first byte ≠ `0x7F`.
2. **Handoff:** `include_bytes!` via `build.rs`-injected `X_GUEST_BIN` env var (Option A). Mirrors xemu's `FILE=`. QEMU `-device loader` is the documented upgrade path; don't ship it in P3.
3. **G-stage:** identity-map (GPA == HPA). One RAM region (`0x8020_0000`+, R/W/X, U=1, prefer 2 MiB pages where aligned), one MMIO region (`0x1000_0000`, R/W, 4 KiB, U=1).
4. **SBI dispatch:** flat `sbi/mod.rs` with 5 EIDs: `BASE` (FID 0+3+4-6), `TIME` (FID 0), `LEGACY_CONSOLE_PUTCHAR=0x01`, `LEGACY_SET_TIMER=0x00`, `SRST` (FID 0). Forward putchar/timer/srst straight to host SBI via `sbi_rt::legacy::*` and `sbi_rt::set_timer()` / `sbi_rt::system_reset()`. Return spec version `0x02000000` (v2.0).
5. **VS-mode entry:** copy riscv-hypervisor's `_vm_entry` / `_vm_exit` shape into `xvisor/src/hal/arch/riscv/trap/trap.S` as macros; vCPU struct in `xvisor/src/vcpu/context.rs`; per-vCPU CSR init in `vcpu/run.rs` matching the recipe in research file C section "Detailed: VS-mode entry — register/CSR setup".
6. **Project layout:** see diagram above. **Single SBI file** (do not split per-EID for P3). vCPU split into `context.rs` + `run.rs`. Loader at `vm/loader.rs`.
7. **Test target:** `make guest-check` greps for the guest's stdout banner ("Hello from xvisor guest") in `/tmp/xvisor-guest.log`, matching the existing `make hext-check` / `make mm-check` rhythm in `xvisor/Makefile`.

## Caveats / Not found

- I did not verify that `include_bytes!(env!(...))` works with relative paths from `build.rs`-generated env vars in our exact Cargo version — needs an actual `cargo build` smoke-test. The workaround (write a `.rs` file into `$OUT_DIR` containing the absolute path literal and `include!` it) is well-known.
- I did not enumerate which xkernels apps call `sbi_rt::probe_extension`. If none do, we can defer `EID_BASE` to a post-P3 refinement; if any do, we ship `EID_BASE` in P3.
- I did not check whether the `xvisor-guest` platform name collides with any existing string in xam — recommend grepping `xam/` for `xvisor-guest` before committing.
