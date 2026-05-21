# `hext` PLAN `00`

> Status: Draft
> Feature: `hext`
> Iteration: `00`
> Owner: Executor
> Depends on:
> - Previous Plan: `none`
> - Review: `none`

---

## Summary

Program the four H-extension CSRs (`hedeleg`, `hideleg`, `hgatp`, `hstatus.SPV`) once at boot so the CPU is in hypervisor posture from the first Rust statement onward. Expose typed wrappers in `hal::arch::csr` alongside the existing `write_stvec`. Add a `make hext-check` target that boots normally, prints one assertion line per CSR via the existing UART writer, and `tee`-greps the stdout to enforce the expected values. No guest entry, no G-stage walker, no new trap-handler match arms — P1's classifier already covers illegal-instruction (the failure mode for missing H-ext).

## Log `None in 00_PLAN`

---

## Spec

[**Goals**]

- G-1: Program `hedeleg`, `hideleg`, `hgatp=0`, `hstatus.SPV=1` once during boot.
- G-2: Expose typed H-ext CSR wrappers in `hal::arch::csr` matching `write_stvec` style.
- G-3: `make hext-check` asserts each CSR reads back the expected value post-boot.
- G-4: H-ext setup runs unconditionally in every boot; no cargo feature gate.
- G-5: Missing `-cpu rv64,h=true` surfaces as a visible illegal-instruction trap.

[**Non-goals**]

- NG-1: No guest entry, no `sret` into VS-mode (P3).
- NG-2: No G-stage (Sv39x4) page-table walker; `hgatp = 0` means bare GPA passthrough.
- NG-3: No `misa.H` probe — `misa` is M-mode-only; framework SPEC C-4 stands.

[**Architecture**]

```
xvisor/
├── Cargo.toml                                no new features
├── Makefile                                  `hext-check` target: build + run + tee + grep
└── src/
    ├── main.rs                               rust_main prints H-ext dump lines after banner
    └── hal/arch/riscv/
        ├── boot.rs                           calls hext::init() before rust_main
        ├── csr.rs                            adds H-ext CSR wrappers (write/read by numeric address)
        └── hext/
            └── mod.rs                        init() programs CSRs; dump() prints assertion lines
```

[**Data Structure**]

```rust
/// Compile-time expected values for the H-ext CSR posture.
/// `make hext-check` greps for these in the QEMU stdout.
pub mod expected {
    /// Bit 10 (ecall-from-VS) | bits 20..=23 (guest page faults + virtual-inst).
    pub const HEDELEG: usize = (1 << 10) | (1 << 20) | (1 << 21) | (1 << 22) | (1 << 23);
    /// Bit 2 (VSSI) | bit 6 (VSTI) | bit 10 (VSEI).
    pub const HIDELEG: usize = (1 << 2) | (1 << 6) | (1 << 10);
    /// No G-stage translation this iteration.
    pub const HGATP: usize = 0;
    /// Bit 7 (SPV) — future sret targets VS-mode.
    pub const HSTATUS_SPV: usize = 1 << 7;
}
```

[**API Surface**]

```rust
// xvisor/src/hal/arch/riscv/csr.rs
pub unsafe fn write_hedeleg(value: usize);    // csrw 0x602
pub unsafe fn read_hedeleg() -> usize;        // csrr 0x602
pub unsafe fn write_hideleg(value: usize);    // csrw 0x603
pub unsafe fn read_hideleg() -> usize;        // csrr 0x603
pub unsafe fn write_hgatp(value: usize);      // csrw 0x680
pub unsafe fn read_hgatp() -> usize;          // csrr 0x680
pub unsafe fn read_hstatus() -> usize;        // csrr 0x600
pub unsafe fn set_hstatus_spv();              // csrrs 0x600, x0, (1<<7)

// xvisor/src/hal/arch/riscv/hext/mod.rs (re-exported as hal::arch::hext::*)
/// Programs the H-ext CSRs into hypervisor posture.
/// Called once during boot, before rust_main.
pub fn init();

/// Reads each programmed CSR back and prints one line per field on the UART.
/// Format: `xvisor: hext <csr>=0x<hex>`. Called by rust_main.
pub fn dump();
```

[**Constraints**]

- C-1: `hext::init` runs before `rust_main`, invoked from `boot.rs` after `install_trap_vector`.
- C-2: `init` writes `hedeleg = HEDELEG`, `hideleg = HIDELEG`, `hgatp = HGATP`, then sets `hstatus.SPV`.
- C-3: `hedeleg` mask is exactly bits {10, 20, 21, 22, 23}; value `0xf00400`.
- C-4: `hideleg` mask is exactly bits {2, 6, 10}; value `0x444`.
- C-5: `hgatp` is written as zero; no G-stage translation this iteration.
- C-6: `hstatus.SPV` (bit 7) is set via `csrrs`; other `hstatus` fields are not touched by `init`.
- C-7: H-ext CSR wrappers in `csr.rs` use numeric CSR addresses (0x600 / 0x602 / 0x603 / 0x680) to avoid relying on assembler mnemonic recognition.
- C-8: `dump` emits exactly four lines, one per CSR, format `^xvisor: hext (hedeleg|hideleg|hgatp|hstatus)=0x[0-9a-f]+$`.
- C-9: `rust_main` calls `hext::dump` after the existing banner line; banner remains the original `^xvisor: hello from HS-mode \(hartid=[0-9]+, dtb=0x[0-9a-f]+\)$`.
- C-10: H-ext setup runs unconditionally on every boot; there is no cargo feature gate (no parallel to `trap-canary`).
- C-11: `make hext-check` builds with default features, runs QEMU through `tee /tmp/xvisor-hext.log`, then greps the four assertion lines plus the banner.
- C-12: `make hext-check` exits non-zero if any of the five expected lines is missing.
- C-13: Unsafe blocks added by this feature live only in `hal/arch/riscv/{boot.rs,csr.rs,hext/mod.rs}`; framework SPEC C-16's allowlist is extended accordingly and this constraint is the durable record.
- C-14: Missing `-cpu rv64,h=true` causes the first H-ext CSR write (`csrw 0x602, …`) to take an illegal-instruction exception (`scause=0x2`), routed by the P1 trap dispatcher to `terminate(HaltCode::Failure)` after one log line.
- C-15: `hext::init` and `hext::dump` are arch-local; no cross-arch `hal::hext` re-export — the H-extension is intrinsically RISC-V-only.

---

## Runtime

[**Main Flow**]

1. OpenSBI hands control to `_start` with `a0=hartid`, `a1=DTB`.
2. `boot.rs` zeroes BSS, sets `tp = &PerCpu`, stashes DTB, calls `install_trap_vector`.
3. `boot.rs` calls `hext::init` — programs the four CSRs into hypervisor posture.
4. `boot.rs` calls `rust_main`.
5. `rust_main` reads `hartid`, prints the banner, calls `hext::dump`.
6. `hext::dump` reads each of the four CSRs back, prints `xvisor: hext <name>=0x<hex>` per field.
7. `rust_main` calls `terminate(HaltCode::Success)`.

[**Failure Flow**]

1. QEMU launched without `-cpu rv64,h=true` (or H-ext disabled).
2. First H-ext CSR write in `init` (e.g. `csrw 0x602, …`) raises illegal-instruction.
3. P1 trap dispatcher logs `xvisor: trap cause=0x2 sepc=0x… stval=0x…`.
4. Default match arm calls `terminate(HaltCode::Failure)`.
5. QEMU exits with SiFive-test failure code; `make hext-check`'s grep also fails since no assertion lines were printed.

[**State Transitions**]

- HS-mode generic kernel → HS-mode hypervisor when `hext::init` returns.
- `hstatus.SPV = 0` (P1) → `hstatus.SPV = 1` (P2 post-init).

---

## Implementation

[**Phase 1 — CSR wrappers**]

1. Append to `xvisor/src/hal/arch/riscv/csr.rs`: six `unsafe fn` pairs for hedeleg/hideleg/hgatp + read_hstatus + set_hstatus_spv.
2. Use `core::arch::asm!("csrw {csr}, {val}", csr = const 0x602, val = in(reg) value, options(nomem, nostack, preserves_flags))` and matching read forms.
3. Keep doc comments terse; reference RISC-V Privileged Spec H-extension chapter implicitly via CSR address.

[**Phase 2 — hext module**]

1. Create `xvisor/src/hal/arch/riscv/hext/mod.rs` with `expected` consts, `init()`, and `dump()`.
2. `init()` writes the three masks then sets `hstatus.SPV`.
3. `dump()` reads each back and writes one line via `writer()` to the existing UART writer.
4. Wire `pub mod hext;` into `xvisor/src/hal/arch/riscv/mod.rs` and re-export.

[**Phase 3 — boot + main integration**]

1. `boot.rs`: after `install_trap_vector`, add `unsafe { hext::init(); }` before the call to `rust_main`. (init contains the unsafe CSR writes; the wrapper function itself can be safe but the body uses unsafe.)
2. `main.rs`: after the existing banner `writeln!`, call `hal::arch::hext::dump()`.

[**Phase 4 — Makefile + verification**]

1. `xvisor/Makefile`: add `hext-check` target mirroring `trap-test` shape — build with default features, `qemu | tee /tmp/xvisor-hext.log`, then five `grep -E` calls for `hedeleg=0xf00400`, `hideleg=0x444`, `hgatp=0x0`, `hstatus=0x…`, and the banner.
2. Run `make fmt && make clippy && make run && make hext-check && make test` from `xvisor/`.

---

## Trade-offs

- T-1: **Numeric CSR addresses vs assembler mnemonics.** Using `0x602` literal vs `csrw hedeleg, ...`. Picked numeric: portable across LLVM toolchain versions; matches the style RISC-V Privileged Spec uses to identify CSRs; no risk of assembler-rejecting an unknown mnemonic on older toolchains. Cost: less self-documenting in the asm body — but the wrapper function name (`write_hedeleg`) carries the documentation.

- T-2: **Conservative `hedeleg` vs maximalist.** Picked conservative — exactly the H-ext-specific causes. Anything else stays in HS-mode where P1's classifier already has it covered. Maximalist would route every cause the spec allows; that's what KVM does, but only because KVM has a full guest fault handler. We don't yet. Conservative lets P3 expand the mask one cause at a time as need surfaces. Cost: P3 will likely widen the mask; that's fine — it's one bit per cause.

- T-3: **Standalone `make hext-check` vs cfg feature.** Picked standalone target. There is no "xvisor without H-ext" build — being a hypervisor means programming these CSRs. The assertion lines are cheap (4 UART writes) and informational in production. A `cfg(feature = "hext-check")` would gate the *dump*, not the *init*, which adds asymmetry between `make run` and `make hext-check` for no clear gain.

- T-4: **`hstatus.SPV` set in P2 vs deferred to P3.** Picked set-in-P2. The roadmap text says P2 configures `hstatus` for future VS-mode entry; setting SPV now lets `make hext-check` assert the complete pre-guest posture. Risk: an accidental `sret` between P2 and P3 lands in VS-mode with no mapping — but that traps as instruction-page-fault under bare `hgatp=0`, routes through P1's dispatcher, and calls `terminate(Failure)`. Visible failure, not silent corruption.

- T-5: **`hext` module placement (`hal/arch/riscv/hext/`) vs flatten into `csr.rs`.** Picked subdirectory. `csr.rs` stays the low-level wrapper file (read/write a CSR by address); `hext/` carries the *policy* (which masks, in what order, when to dump). Mirrors `trap/` from P1, which split the same way: `csr.rs` for `write_stvec`, `trap/` for the dispatcher.

---

## Validation

[**Unit Tests**]

- V-UT-1: N/A — xvisor remains `[bin]`-only with no host-runnable test surface (consistent with P1's deferral). `make test` continues to print the no-op message.

[**Integration Tests**]

- V-IT-1: `make hext-check` boots xvisor under QEMU and produces five matching lines on stdout: the existing banner plus four `xvisor: hext <csr>=0x<hex>` lines with values `hedeleg=0xf00400`, `hideleg=0x444`, `hgatp=0x0`, `hstatus=0x<x>` where bit 7 of `<x>` is set.
- V-IT-2: `make run` also produces the four H-ext dump lines (the dump is unconditional; `make run` and `make hext-check` share the same build). `make run` is not required to grep, but its stdout must contain the same five lines V-IT-1 enforces.

[**Failure / Robustness**]

- V-F-1: Boot under QEMU *without* `-cpu rv64,h=true` (e.g., temporary `QEMU_FLAGS` override). Expected: one trap log line with `cause=0x2`, then SiFive-test failure exit. `make hext-check`'s grep also fails because no `hext:` lines were emitted.

[**Edge Cases**]

- V-E-1: `read_hstatus` after `set_hstatus_spv` must show bit 7 set and all other bits unchanged from their pre-write values. `dump` prints the full `hstatus` so the regex `hstatus=0x[0-9a-f]+` matches any value; the grep does not pin the exact `hstatus` value because other bits depend on OpenSBI's handoff state.

[**Acceptance Mapping**]

| Goal / Constraint | Validation |
|-------------------|------------|
| G-1 | V-IT-1 (dumped values prove the writes happened) |
| G-2 | V-IT-1 (the dump line is itself produced via the wrappers) + `make clippy` |
| G-3 | V-IT-1 (grep enforces each value) |
| G-4 | V-IT-2 (`make run` also exercises the unconditional init+dump) |
| G-5 | V-F-1 (illegal-instruction trap visible under missing `-cpu` flag) |
| C-1 | code review: `boot.rs` shows `hext::init()` call site |
| C-2 | V-IT-1 |
| C-3 | V-IT-1 (literal `0xf00400` in grep) |
| C-4 | V-IT-1 (literal `0x444` in grep) |
| C-5 | V-IT-1 (literal `0x0` in grep) |
| C-6 | V-E-1 |
| C-7 | code review: no `hedeleg` / `hideleg` mnemonics in asm bodies |
| C-8 | V-IT-1 + V-IT-2 (regex shape enforced) |
| C-9 | V-IT-1 (banner regex unchanged) |
| C-10 | V-IT-2 (`make run` includes H-ext dump) |
| C-11 | V-IT-1 |
| C-12 | V-IT-1 (grep failure → make failure) + V-F-1 |
| C-13 | code review of unsafe-block file set |
| C-14 | V-F-1 |
| C-15 | code review: no `hal/hext` cross-arch re-export |
