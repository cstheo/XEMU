# Journal 1

## Session 1: Port ProjectX workflow to Ark

**Date**: 2026-05-11
**Slug**: port-to-ark
**Branch**: `feat/port-to-ark`
**Base Branch**: `main`
**Start Head**: `ae44a01`
**Closing Commit**: <PENDING:port-to-ark>

### Summary

Retire docs/-based workflow; consolidate task / archive / feature-spec under .ark/.

### Main Changes

| Area | Description |
|------|-------------|
| Specs | 12 feature SPECs rebuilt from current code in Ark template shape (kebab-case). |
| Archive | ~270 legacy iteration files relocated to .ark/tasks/archive/legacy/ via git mv. |
| Docs | docs/{tasks,spec,archived,template,README.md} removed; PROGRESS + book retargeted. |
| Workflow | AGENTS.md slimmed to standards + Ark pointer; .rs doc-cites + CI script updated. |

### Git Commits

| Hash | Message |
|------|---------|
| _(none)_ |   |

## Session 2: Add xvisor basic framework

**Date**: 2026-05-19
**Slug**: framework
**Branch**: `feat/xvisor-framework`
**Base Branch**: `main`
**Start Head**: `2c5c22c`
**Closing Commit**: <PENDING:framework>

### Summary

Boot a HS-mode Rust hypervisor under QEMU virt + OpenSBI fw_jump; print banner, halt via SiFive-test finisher.

### Main Changes

| Area | Description |
|------|-------------|
| xvisor crate | New no_std bin: naked _start, PerCpu via tp, DTB capture, stvec wfi trampoline. |
| HAL | hal::{arch::riscv, platform::qemu} with cfg_attr-selected backends + loongarch/xemu stubs. |
| Build | xvisor/Makefile, build.rs, linker.ld; root rust-toolchain.toml adds riscv64gc target. |
| Tooling | .vscode/settings.json links xvisor; xemu/feature SPECs untouched. |

### Git Commits

| Hash | Message |
|------|---------|
| _(none)_ |   |

## Session 3: Add xvisor trap framework

**Date**: 2026-05-20
**Slug**: trap
**Branch**: `feat/xvisor-trap`
**Base Branch**: `feat/xvisor`
**Start Head**: `13515a6`
**Closing Commit**: <PENDING:trap>

### Summary

HS-mode trap entry + Rust dispatcher; ebreak round-trip via `trap-canary` cargo feature; wfi parking-pad retired.

### Main Changes

| Area | Description |
|------|-------------|
| trap | trap.S save/restore (global_asm!) + Rust dispatcher; sepc advance via instruction_width. |
| boot | `install_trap_vector` writes real `trap_entry` into stvec; wfi trampoline deleted. |
| build | `trap-canary` cargo feature gates ebreak demo; build.rs reruns on trap.S edits. |
| harness | `make trap-test` (tee + grep) under bash pipefail; `cause` arch-local, host tests deferred. |

### Git Commits

| Hash | Message |
|------|---------|
| _(none)_ |   |

## Session 4: Add xvisor hext framework

**Date**: 2026-05-21
**Slug**: hext
**Branch**: `feat/xvisor-hext`
**Base Branch**: `feat/xvisor`
**Start Head**: `638b92d`
**Closing Commit**: <PENDING:hext>

### Summary

H-ext CSRs programmed at boot (hedeleg=0, hideleg, hgatp=0, hstatus.SPV); `make hext-check` asserts each via tee+grep.

### Main Changes

| Area | Description |
|------|-------------|
| hext | New `hal/arch/riscv/hext` module: expected consts + `init` + `dump`. |
| csr | Eight H-ext CSR wrappers in `csr.rs` addressed by numeric encoding. |
| boot | `_start` calls `init_hext` trampoline after `install_trap_vector`. |
| harness | `make hext-check` tees stdout + greps 5 lines; banner + 4 dump lines. |

### Git Commits

| Hash | Message |
|------|---------|
| _(none)_ |   |

## Session 5: Add xvisor mm framework

**Date**: 2026-05-23
**Slug**: mm
**Branch**: `feat/xvisor-mm`
**Base Branch**: `feat/xvisor`
**Start Head**: `848bf58`
**Closing Commit**: <PENDING:mm>

### Summary

Sv39x4 G-stage table identity-maps the hyp image at boot; `make mm-check` greps a back-reference to assert hgatp.PPN == root_ppn.

### Main Changes

| Area | Description |
|------|-------------|
| mm | New `hal/arch/riscv/mm/{arena,sv39x4,gstage,mod}` G-stage substrate. |
| boot | `_start` calls `init_mm` trampoline after `init_hext`. |
| harness | `make mm-check` tees stdout + greps 8 lines + back-reference cross-check. |
| hext | `expected::HGATP` removed; SPEC CHANGELOG entry naming `xvisor-mm`. |

### Git Commits

| Hash | Message |
|------|---------|
| _(none)_ |   |

## Session 6: Add xvisor-guest platform + first VS-mode entry

**Date**: 2026-05-26
**Slug**: guest
**Branch**: `feat/xvisor-guest`
**Base Branch**: `feat/xvisor`
**Start Head**: `6e487bb`
**Closing Commit**: <PENDING:guest>

### Summary

xvisor becomes a hypervisor: VS-mode guests enter via `sret`, ecall round-trips through HS-mode SBI dispatch, xkernels tests run under PLATFORM=xvisor-guest.

### Main Changes

| Area | Description |
|------|-------------|
| xam/xvisor-guest | New HAL platform; S-mode trap + SBI putchar/timer/SRST routes. |
| vcpu/vm | One-shot `run(&mut VCpu) -> !` bootstrap into VS-mode; static `GUEST_RAM`. |
| mm | Publish split: `init` builds, `install` writes hgatp + hfence + CAS publish. |
| build | xemu-style Makefile + `X_GUEST=` env entry; legacy check/test targets removed. |

### Git Commits

| Hash | Message |
|------|---------|
| _(none)_ |   |

## Session 7: Add formal SBI shim

**Date**: 2026-05-28
**Slug**: sbi
**Branch**: `feat/xvisor-sbi`
**Base Branch**: `feat/xvisor`
**Start Head**: `068acb0`
**Closing Commit**: <PENDING:sbi>

### Summary

Full SBI v2.0 surface (9 EIDs) served from per-EID modules; Sstc-backed vstimecmp; new sbi-tests suite.

### Main Changes

| Area | Description |
|------|-------------|
| sbi/ split | Per-EID modules: base, time, dbcn, ipi, rfence, hsm, srst, legacy_{set_timer,console_putchar} |
| Sstc | hext::init enables henvcfg.STCE=1, panics if unsupported; time::set_timer writes vstimecmp directly |
| Diagnostics | MissTracker prints unhandled (EID, FID) once per pair; overflow line at slot 16 |
| Test suite | xkernels/tests/sbi-tests/ — 7 tests, per-test QEMU lifecycle, all PASS |

### Git Commits

| Hash | Message |
|------|---------|
| _(none)_ |   |
