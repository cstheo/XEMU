
[**Goals**]

- G-1: Program `hedeleg`, `hideleg`, `hgatp=0`, `hstatus.SPV=1` once during boot.
- G-2: Expose typed H-ext CSR wrappers in `hal::arch::csr` like `write_stvec`.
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
    /// `hedeleg`: zero — every VS-originating exception exits to HS-mode so
    /// xvisor handles guest page faults, ecalls, and virtual-instructions.
    /// (Setting a bit *here* would delegate that cause further down to
    /// VS-mode; that's the opposite of what a Type-1 hypervisor wants.)
    pub const HEDELEG: usize = 0;
    /// `hideleg`: bit 2 (VSSI) | bit 6 (VSTI) | bit 10 (VSEI) — VS-mode
    /// interrupts are handled inside the guest via VS CSRs, not by xvisor.
    pub const HIDELEG: usize = (1 << 2) | (1 << 6) | (1 << 10);
    /// `hgatp`: no G-stage translation this iteration.
    pub const HGATP: usize = 0;
    /// `hstatus`: bit 7 (SPV) — future `sret` targets VS-mode.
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
- C-3: `hedeleg` is zero: every VS-mode exception exits to HS-mode so xvisor sees it.
- C-4: `hideleg` mask is exactly bits {2, 6, 10}; value `0x444`.
- C-5: `hgatp` is written as zero; no G-stage translation this iteration.
- C-6: `set_hstatus_spv` is implemented as a single `csrrs 0x600, x0, t<reg>` op whose set-mask is exactly `1 << 7`.
- C-7: H-ext CSR wrappers in `csr.rs` use numeric CSR addresses (0x600/0x602/0x603/0x680), not assembler mnemonics.
- C-8: `dump` emits exactly four lines, one per CSR, format `^xvisor: hext (hedeleg|hideleg|hgatp|hstatus)=0x[0-9a-f]+$`.
- C-9: `rust_main` calls `hext::dump` after the existing banner line; the banner regex is unchanged from framework C-19.
- C-10: H-ext setup runs unconditionally on every boot; no cargo feature gate (no parallel to `trap-canary`).
- C-11: `make hext-check` boots xvisor in QEMU, tees stdout to `/tmp/xvisor-hext.log`, and greps the five expected lines.
- C-12: `make hext-check` exits non-zero if any of the five expected lines is missing or carries the wrong value.
- C-13a: Unsafe blocks added by this feature live only in `hal/arch/riscv/{boot.rs, csr.rs, hext/mod.rs}`.
- C-13b: Framework SPEC C-16's unsafe-block allowlist is extended by C-13a.
- C-14a: Missing `-cpu rv64,h=true` causes the first H-ext CSR write to raise illegal-instruction with `scause=0x2`.
- C-14b: P1's trap dispatcher routes `scause=0x2` to `terminate(HaltCode::Failure)` after one log line.
- C-15: `hext::init` / `hext::dump` are arch-local; no cross-arch `hal::hext` re-export.
- C-16: Every new `pub` item carries a `///` doc comment; framework C-18 enforces this at build time.

[**CHANGELOG**]

- `2026-05-23` `xvisor-mm`: `expected::HGATP = 0` and C-5 ("`hgatp` is written
  as zero; no G-stage translation this iteration") are superseded. `hgatp` is
  now programmed by `xvisor-mm`'s `init` to `HGATP_MODE_SV39X4 | root_ppn`.
  `hext-check`'s hgatp grep is widened accordingly; the strict equality
  with `root_ppn` is asserted by `mm-check`. See
  `specs/features/xvisor/mm/SPEC.md`.

---
