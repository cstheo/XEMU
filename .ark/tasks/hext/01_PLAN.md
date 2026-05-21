# `hext` PLAN `01`

> Status: Draft
> Feature: `hext`
> Iteration: `01`
> Owner: Executor
> Depends on:
> - Previous Plan: `00_PLAN.md`
> - Review: `00_REVIEW.md`

---

## Summary

Program the four H-extension CSRs (`hedeleg`, `hideleg`, `hgatp`, `hstatus.SPV`) once at boot so the CPU is in hypervisor posture from the first Rust statement onward. Expose typed wrappers in `hal::arch::csr` alongside the existing `write_stvec`. Add a `make hext-check` target that boots normally, prints one assertion line per CSR via the existing UART writer, and `tee`-greps the stdout to enforce the expected values. No guest entry, no G-stage walker, no new trap-handler match arms — P1's classifier already covers illegal-instruction (the failure mode for missing H-ext).

## Log

[**Added**]

- Explicit `## Log` Removed/Changed block declaring the supersede of framework SPEC NG-2 and trap SPEC NG-1 (per R-001).
- C-6 now pins the implementation of `set_hstatus_spv` to a `csrrs` op with immediate `1<<7`, making the "other fields untouched" invariant grep-checkable (per R-004).
- C-16 (new) restates the doc-comment obligation: every new `pub` item carries a `///` comment (per R-006).

[**Changed**]

- G-4 deleted; the unconditional-boot-path rule lives only in C-10 now (per R-002).
- Long constraints split for the 120-char ceiling: C-13 split into C-13a (file set) + C-13b (framework C-16 extension); C-14 split into C-14a (trap cause) + C-14b (dispatcher routes to terminate) (per R-003).
- Implementation Phase 3 step 1: the `unsafe { hext::init() }` wrap dropped; `init` stays `pub fn` and the unsafe lives inside its body (per R-005).
- Acceptance Mapping G-4 row removed; V-IT-2 stays in the matrix attached to C-10 (per R-007).

[**Removed**]

- Framework SPEC NG-2 — "No H-extension CSR writes (`hgatp`, `hstatus`, `hedeleg`, `hideleg`); H-extension presence is taken on trust from the OpenSBI handoff" — superseded by this iteration's Goals/Constraints. The trust model itself is preserved (NG-3 below: no `misa.H` probe).
- Trap SPEC NG-1 — "No H-extension CSR writes (`hedeleg`, `hideleg`, `hstatus`, `hgatp`) — P2" — closed; that deferral marker pointed at this task.

[**Unresolved**]

- None.

[**Response Matrix**]

| Source | ID | Decision | Resolution |
|--------|----|----------|------------|
| Review | R-001 | Accepted | Added `## Log` Removed/Changed entries above naming both superseded NGs and preserving the trust model via NG-3. |
| Review | R-002 | Accepted | G-4 deleted; only C-10 carries the rule now. |
| Review | R-003 | Accepted | C-7 trimmed; C-9 trimmed; C-11 trimmed; C-13 split into C-13a/C-13b; C-14 split into C-14a/C-14b. All ≤120 chars. |
| Review | R-004 | Accepted (relax) | Took the relaxation path: C-6 now requires `set_hstatus_spv` to be a `csrrs` with immediate `1<<7`. V-E-1 enforces by grep over the asm body. |
| Review | R-005 | Accepted | Implementation Phase 3 step 1 dropped the `unsafe { }` wrap; the call reads `hext::init();`. |
| Review | R-006 | Accepted | Added C-16: every new `pub` item carries a `///` doc comment; build-enforced via framework C-18. |
| Review | R-007 | Accepted | Acceptance Mapping G-4 row removed; V-IT-2 row moved to attach to C-10. |
| Review | TR-1 | Adopted | Wrapper asm bodies include `// 0x602 = hedeleg` style comments naming the CSR. |
| Review | TR-2 | Adopted | Conservative `hedeleg` mask retained. |
| Review | TR-3 | Adopted | Standalone `make hext-check` target retained. |
| Review | TR-4 | Adopted | `hstatus.SPV` set in P2 retained. |
| Review | TR-5 | Adopted | `hext/` subdirectory retained. |

---

## Spec

[**Goals**]

- G-1: Program `hedeleg`, `hideleg`, `hgatp=0`, `hstatus.SPV=1` once during boot.
- G-2: Expose typed H-ext CSR wrappers in `hal::arch::csr` matching `write_stvec` style.
- G-3: `make hext-check` asserts each CSR reads back the expected value post-boot.
- G-4: Missing `-cpu rv64,h=true` surfaces as a visible illegal-instruction trap.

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
    ├── main.rs                               rust_main calls hal::arch::hext::dump after the banner
    └── hal/arch/riscv/
        ├── boot.rs                           calls hext::init() before rust_main
        ├── csr.rs                            adds H-ext CSR wrappers (read/write by numeric address)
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
- C-6: `set_hstatus_spv` is implemented as a single `csrrs 0x600, x0, t<reg>` op whose set-mask is exactly `1 << 7`.
- C-7: H-ext CSR wrappers in `csr.rs` use numeric CSR addresses (0x600/0x602/0x603/0x680), not assembler mnemonics.
- C-8: `dump` emits exactly four lines, one per CSR, format `^xvisor: hext (hedeleg|hideleg|hgatp|hstatus)=0x[0-9a-f]+$`.
- C-9: `rust_main` calls `hext::dump` after the existing banner line; the banner regex is unchanged from framework C-19.
- C-10: H-ext setup runs unconditionally on every boot; no cargo feature gate (no parallel to `trap-canary`).
- C-11: `make hext-check` builds with default features, runs QEMU through `tee /tmp/xvisor-hext.log`, then greps the five expected lines.
- C-12: `make hext-check` exits non-zero if any of the five expected lines is missing or carries the wrong value.
- C-13a: Unsafe blocks added by this feature live only in `hal/arch/riscv/{boot.rs, csr.rs, hext/mod.rs}`.
- C-13b: Framework SPEC C-16's unsafe-block allowlist is extended by C-13a; this constraint is the durable record of that extension.
- C-14a: Missing `-cpu rv64,h=true` causes the first H-ext CSR write to take an illegal-instruction exception (`scause = 0x2`).
- C-14b: The P1 trap dispatcher's default match arm routes that exception to `terminate(HaltCode::Failure)` after one log line.
- C-15: `hext::init` and `hext::dump` are arch-local; no cross-arch `hal::hext` re-export — the H-extension is intrinsically RISC-V-only.
- C-16: Every new `pub` item added by this feature carries a `///` doc comment; framework C-18 enforces this at build time.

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

1. Append to `xvisor/src/hal/arch/riscv/csr.rs`: six `unsafe fn` pairs plus `read_hstatus` and `set_hstatus_spv`.
2. Use `core::arch::asm!("csrw {csr}, {val}", csr = const 0x602, val = in(reg) value, options(nomem, nostack, preserves_flags))` style and matching `csrr` / `csrrs` forms.
3. Each asm body carries a `// 0x602 = hedeleg` style comment naming the CSR (per TR-1's annotation guidance).

[**Phase 2 — hext module**]

1. Create `xvisor/src/hal/arch/riscv/hext/mod.rs` with `expected` consts, `init()`, and `dump()`.
2. `init()` writes the three masks then sets `hstatus.SPV`.
3. `dump()` reads each back and writes one line via `writer()` to the existing UART writer.
4. Wire `pub mod hext;` into `xvisor/src/hal/arch/riscv/mod.rs` and re-export.

[**Phase 3 — boot + main integration**]

1. `boot.rs`: after `install_trap_vector`, add a plain `hext::init();` call before invoking `rust_main`. (The `unsafe` lives inside `init`'s body; the wrapper itself is safe.)
2. `main.rs`: after the existing banner `writeln!`, call `hal::arch::hext::dump()`.

[**Phase 4 — Makefile + verification**]

1. `xvisor/Makefile`: add `hext-check` target mirroring `trap-test` shape — build with default features, `qemu | tee /tmp/xvisor-hext.log`, then five `grep -E` calls for `hedeleg=0xf00400`, `hideleg=0x444`, `hgatp=0x0`, `hstatus=0x…`, and the banner.
2. Run `make fmt && make clippy && make run && make hext-check && make test` from `xvisor/`.

---

## Trade-offs

- T-1: **Numeric CSR addresses vs assembler mnemonics.** Picked numeric: portable across LLVM toolchain versions; matches the style RISC-V Privileged Spec uses to identify CSRs; no risk of assembler-rejecting an unknown mnemonic on older toolchains. Per TR-1: asm bodies carry a one-line comment naming the CSR so the address isn't bare. Cost: less self-documenting in the asm body — but the wrapper function name (`write_hedeleg`) plus that comment carry the documentation.

- T-2: **Conservative `hedeleg` vs maximalist.** Picked conservative — exactly the H-ext-specific causes. Anything else stays in HS-mode where P1's classifier already has it covered. Maximalist would route every cause the spec allows; that's what KVM does, but only because KVM has a full guest fault handler. We don't yet. Conservative lets P3 expand the mask one cause at a time as need surfaces. Cost: P3 will likely widen the mask; that's fine — it's one bit per cause.

- T-3: **Standalone `make hext-check` vs cfg feature.** Picked standalone target. There is no "xvisor without H-ext" build — being a hypervisor means programming these CSRs. The assertion lines are cheap (4 UART writes) and informational in production. A `cfg(feature = "hext-check")` would gate the *dump*, not the *init*, which adds asymmetry between `make run` and `make hext-check` for no clear gain.

- T-4: **`hstatus.SPV` set in P2 vs deferred to P3.** Picked set-in-P2. The roadmap text says P2 configures `hstatus` for future VS-mode entry; setting SPV now lets `make hext-check` assert the complete pre-guest posture. Risk: an accidental `sret` between P2 and P3 lands in VS-mode with no mapping — but that traps as instruction-page-fault under bare `hgatp=0`, routes through P1's dispatcher, and calls `terminate(Failure)`. Visible failure, not silent corruption.

- T-5: **`hext` module placement (`hal/arch/riscv/hext/`) vs flatten into `csr.rs`.** Picked subdirectory. `csr.rs` stays the low-level wrapper file (read/write a CSR by address); `hext/` carries the *policy* (which masks, in what order, when to dump). Mirrors `trap/` from P1, which split the same way: `csr.rs` for `write_stvec`, `trap/` for the dispatcher.

- T-6: **Validating C-6 by csrrs literal vs full readback.** Picked the relaxation path from R-004: C-6 now pins the implementation (csrrs with `1 << 7`) rather than the post-state invariant. A full pre/post readback would require capturing `hstatus` before `init` runs — possible but adds one more dump line and one more grep to the Makefile for marginal additional confidence over what `csrrs` already provides by construction.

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

- V-E-1: `set_hstatus_spv` is implemented as `csrrs 0x600, x0, t<reg>` with the immediate `1 << 7` loaded into `t<reg>`. Enforced by grep over the file body of `csr.rs` for the literal `csrrs` op + `1 << 7` constant; mechanical because both are string-scannable.

[**Acceptance Mapping**]

| Goal / Constraint | Validation |
|-------------------|------------|
| G-1 | V-IT-1 (dumped values prove the writes happened) |
| G-2 | V-IT-1 (the dump line is itself produced via the wrappers) + `make clippy` |
| G-3 | V-IT-1 (grep enforces each value) |
| G-4 | V-F-1 (illegal-instruction trap visible under missing `-cpu` flag) |
| C-1 | code review: `boot.rs` shows `hext::init()` call site |
| C-2 | V-IT-1 |
| C-3 | V-IT-1 (literal `0xf00400` in grep) |
| C-4 | V-IT-1 (literal `0x444` in grep) |
| C-5 | V-IT-1 (literal `0x0` in grep) |
| C-6 | V-E-1 (csrrs literal + 1<<7 mask grep-checked) |
| C-7 | code review: no `hedeleg` / `hideleg` mnemonics in asm bodies |
| C-8 | V-IT-1 + V-IT-2 (regex shape enforced) |
| C-9 | V-IT-1 (banner regex unchanged) |
| C-10 | V-IT-2 (`make run` includes H-ext dump) |
| C-11 | V-IT-1 |
| C-12 | V-IT-1 (grep failure → make failure) + V-F-1 |
| C-13a | code review of unsafe-block file set |
| C-13b | code review against framework SPEC C-16 |
| C-14a | V-F-1 (cause=0x2 in the trap line) |
| C-14b | V-F-1 (SiFive-test failure exit code) |
| C-15 | code review: no `hal/hext` cross-arch re-export |
| C-16 | `make clippy` (framework C-18 enforces `#![deny(missing_docs)]`) |
