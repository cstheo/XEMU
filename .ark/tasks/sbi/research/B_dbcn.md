# Research B — SBI v2.0 Debug Console (DBCN) Extension

**Audience.** Primary-source-of-truth for PLAN-level Constraints
touching DBCN. All numeric values and signatures are spec-verbatim;
implementation guidance follows OpenSBI's canonical pattern.

**Sources.**
- *RISC-V Supervisor Binary Interface Specification* (v2.0,
  ratified 2023-10-06). Working source: `riscv-non-isa/riscv-sbi-doc`
  at `src/ext-debug-console.adoc` and `src/binary-encoding.adoc`.
- OpenSBI `lib/sbi/sbi_ecall_dbcn.c` — canonical reference
  implementation (RISC-V Software Working Group).
- Linux `drivers/tty/hvc/hvc_riscv_sbi.c` — consumer reference for
  Linux's DBCN usage pattern.

---

## 1. Function IDs and signatures (verbatim)

EID = `0x4442434E` (ASCII "DBCN").

### FID 0 — `sbi_debug_console_write`

```c
struct sbiret sbi_debug_console_write(unsigned long num_bytes,
                                      unsigned long base_addr_lo,
                                      unsigned long base_addr_hi)
```

- `a0` = `num_bytes`
- `a1` = `base_addr_lo`
- `a2` = `base_addr_hi`
- Returns `SbiRet { error, value }` in `a0`/`a1`.
- **`value` semantics:** "*The number of bytes written is returned in
  `sbiret.uvalue`.*" Partial writes allowed.

### FID 1 — `sbi_debug_console_read`

```c
struct sbiret sbi_debug_console_read(unsigned long num_bytes,
                                     unsigned long base_addr_lo,
                                     unsigned long base_addr_hi)
```

- `a0` = `num_bytes`
- `a1` = `base_addr_lo`
- `a2` = `base_addr_hi`
- **`value` semantics:** "*The number of bytes read is returned in
  `sbiret.uvalue`.*" Non-blocking — returns 0 if no input pending.

### FID 2 — `sbi_debug_console_write_byte`

```c
struct sbiret sbi_debug_console_write_byte(uint8_t byte)
```

- `a0` = `byte` (only low 8 bits significant)
- `a1..a5` unused.
- **`value` semantics:** "*The `sbiret.uvalue` is set to zero.*"
- **Blocking:** "*This is a blocking SBI call and it will only return
  after writing the specified byte to the debug console.*"
  Unlike `write` (FID 0) which is non-blocking.

## 2. Address assembly on RV64 — `(hi, lo)` form

Verbatim from the spec:

> The physical base address of the input memory is represented by two
> XLEN bits wide parameters. The `base_addr_lo` parameter specifies
> the lower XLEN bits and the `base_addr_hi` parameter specifies the
> upper XLEN bits of the input memory physical base address.

And from binary-encoding §:

> Parameters that are 2×XLEN bits wide are passed in a pair of
> argument registers, with the low-order XLEN bits in the
> lower-numbered register and the high-order XLEN bits in the
> higher-numbered register.

**RV64 reading.** The address is conceptually 128 bits wide: `a2:a1`
holds `(hi << 64) | lo`. On real RV64 hardware no 128-bit physical
address space exists; the high half (`a2`) must be 0.

**OpenSBI's interpretation** (`lib/sbi/sbi_ecall_dbcn.c` line ~30):

```c
/*
 * Analogously, we fail if the upper 64bit of the
 * physical address (i.e. a2 register) is non-zero on
 * RV64.
 */
if (regs->a2)
    return SBI_ERR_FAILED;
```

OpenSBI **rejects any non-zero `a2`** on RV64 with `SBI_ERR_FAILED`.
This is the canonical pattern: the spec allows 2×XLEN parameters for
future-proofing, but actual hardware uses only `a1`.

**xvisor implementation.** Mirror OpenSBI: reject `a2 != 0` with
`SBI_ERR_FAILED`. The address-of-interest is then just `a1`,
interpreted as a 64-bit guest physical address (GPA).

## 3. Address is a *physical* address, but whose?

The spec consistently says "physical base address." The contextual
question: physical address in *whose* address space?

For the case of running natively (no hypervisor), it's the supervisor's
view of physical memory — i.e., S-mode physical addresses.

For the case of running under a hypervisor (xvisor), VS-mode's "physical
address" is a guest physical address (GPA). The SBI implementation
(xvisor, in this case) must translate GPA → HPA via the G-stage page
table before reading/writing the buffer.

The binary-encoding section's shared-memory-physical-address-range
rules apply (§ "Shared memory physical address range parameter"):

> * The SBI implementation MUST check that the specified physical
>   memory range is composed of accessible physical addresses and
>   return `SBI_ERR_INVALID_ADDRESS` when any address in the range
>   is not accessible.
> * The SBI implementation MUST check that the supervisor-mode
>   software is allowed to access the specified physical memory range
>   with the access type requested (read and/or write).
> * The SBI implementation MUST access the specified physical memory
>   range using the PMA attributes.
> * The data in the shared memory MUST follow little-endian byte
>   ordering.

For xvisor:
- "Accessible" = the GPA lands in a G-stage-mapped page.
- "Access type" = read for FID 1 (`read`), write for FID 0 (`write`).
- PMA attributes — irrelevant in xvisor (we run on QEMU virt; no
  custom PMA).
- Little-endian — RV64 default; no transformation needed.

## 4. Error codes — full per-FID table

### FID 0 (`console_write`)

| Error code              | Numeric value | When                                            |
|-------------------------|--------------:|-------------------------------------------------|
| `SBI_SUCCESS`           |            0  | All bytes written.                              |
| `SBI_ERR_INVALID_PARAM` |           -3  | Range fails shared-memory-physical-address rules |
| `SBI_ERR_DENIED`        |           -4  | Writes to the console not allowed.              |
| `SBI_ERR_FAILED`        |           -1  | I/O error / upper address bits non-zero (OpenSBI convention) |

### FID 1 (`console_read`)

| Error code              | Numeric value | When                                            |
|-------------------------|--------------:|-------------------------------------------------|
| `SBI_SUCCESS`           |            0  | Bytes read (possibly 0).                        |
| `SBI_ERR_INVALID_PARAM` |           -3  | Range fails shared-memory-physical-address rules |
| `SBI_ERR_DENIED`        |           -4  | Reads from the console not allowed.             |
| `SBI_ERR_FAILED`        |           -1  | I/O error / upper address bits non-zero         |

### FID 2 (`console_write_byte`)

| Error code              | Numeric value | When                                            |
|-------------------------|--------------:|-------------------------------------------------|
| `SBI_SUCCESS`           |            0  | Byte written.                                   |
| `SBI_ERR_DENIED`        |           -4  | Writes to the console not allowed.              |
| `SBI_ERR_FAILED`        |           -1  | I/O error.                                      |

Note `console_write_byte` has *no* `SBI_ERR_INVALID_PARAM` —
there's no buffer-range to validate.

## 5. Partial-completion semantics

Verbatim from spec (write):

> This is a non-blocking SBI call and it may do partial/no writes if
> the debug console is not able to accept more bytes.

So a write of N bytes can return `SbiRet { error: SUCCESS, value: K }`
with `K <= N`. The caller (Linux) is expected to retry with the
remaining `N - K` bytes.

**xvisor implementation.** We forward each byte through the host SBI's
`sbi_rt::legacy::console_putchar`, which is itself blocking (or
effectively-blocking on QEMU virt). So our write will either succeed
fully or fail with `SBI_ERR_FAILED`. We can return `value = N` on
full success and never return a partial.

For read: the QEMU virt UART input path is **not wired** in xvisor
(we don't hook `console_getchar`); we always return `value = 0`,
`error = SUCCESS`. Linux's hvc driver gracefully falls back.

## 6. `num_bytes == 0` case

The spec doesn't explicitly cover this, but the natural reading:
- `num_bytes == 0` → no bytes to write → return `SbiRet { error: SUCCESS, value: 0 }`.
- Don't validate the address (no range to check).

OpenSBI's `sbi_nputs` accepts a 0-byte write — it's a no-op. Mirror
that semantics.

## 7. Linux usage pattern

Linux's hvc-riscv-sbi driver (drivers/tty/hvc/hvc_riscv_sbi.c) uses:

1. **Early-printk path** — pre-driver, uses `sbi_debug_console_write_byte`
   in a loop (blocking, one byte at a time). Slow but safe.
2. **Runtime path** — once hvc is up, uses `sbi_debug_console_write`
   with a buffered shared-memory region (typically a per-CPU printk
   buffer). Non-blocking.

For input, the runtime path uses `sbi_debug_console_read` polled from
hvc's worker thread. Our `read` returning 0 just means no input
available, which is benign.

## 8. Probe ordering — DBCN vs legacy putchar

Linux probes:
1. `sbi_probe_extension(EID_DBCN)` → if non-zero, use DBCN.
2. Else `sbi_probe_extension(EID_CONSOLE_PUTCHAR=0x01)` → if non-zero,
   use legacy.
3. Else, no console.

**Implication for xvisor.** We must respond to `probe_extension`
correctly: `1` for both DBCN (`0x4442434E`) and legacy putchar
(`0x01`). Linux will prefer DBCN, but xkernels guests using xlib's
existing legacy putchar continue to work.

## 9. Implementation cookbook for xvisor

### G-stage walk primitive (need from `mm`)

We need a way to translate a 64-bit GPA into:
- The HPA where the byte at that GPA lives.
- Whether the page is mapped (return `SBI_ERR_INVALID_PARAM` if not).
- Whether the access type is permitted (R for read, W for write).

The existing `mm/mod.rs` has `map_range_4k` (build-side) but no
`translate_gpa` (read-side). We must add a `gpa_to_hpa(gpa: usize,
need_write: bool) -> Option<usize>` helper.

For the current xvisor identity map (GPA == HPA over the 8 MiB guest
RAM window), the helper can be:

```rust
pub fn gpa_to_hpa(gpa: usize, _need_write: bool) -> Option<usize> {
    // Walk hgatp-rooted page table for current VMID.
    // For now (identity map, single guest), check the GPA is in
    // [GUEST_RAM_BASE, GUEST_RAM_BASE + GUEST_RAM_SIZE).
    // Returns Some(hpa == gpa) on hit, None on miss.
    // TODO once we move off identity map: actual three-level walk.
    let base = crate::vm::loader::GUEST_RAM_BASE;
    let size = crate::vm::loader::GUEST_RAM_SIZE;
    if (base..base + size).contains(&gpa) {
        Some(gpa)
    } else {
        None
    }
}
```

This is a deliberately limited implementation matching the current
identity map. When we move off identity map (P5+), it becomes a real
walk.

### DBCN handler

```rust
// EID 0x4442434E, FID 0
pub fn console_write(num_bytes: usize, base_addr_lo: usize,
                     base_addr_hi: usize) -> (usize, usize) {
    // 1. RV64 rejects high half non-zero.
    if base_addr_hi != 0 {
        return (SBI_ERR_FAILED, 0);
    }
    // 2. num_bytes == 0 is a no-op.
    if num_bytes == 0 {
        return (SBI_SUCCESS, 0);
    }
    // 3. Validate every byte's GPA falls in a mapped, writable page.
    //    (We don't require write on a write — we read from the buffer.)
    let mut written = 0;
    for off in 0..num_bytes {
        let gpa = base_addr_lo + off;
        match crate::hal::arch::mm::gpa_to_hpa(gpa, false) {
            Some(hpa) => {
                // SAFETY: hpa is verified mapped by the G-stage walk
                // primitive. Read one byte and forward to host SBI.
                let byte = unsafe { core::ptr::read(hpa as *const u8) };
                sbi_rt::legacy::console_putchar(byte as usize);
                written += 1;
            }
            None => {
                return (SBI_ERR_INVALID_PARAM, written);
            }
        }
    }
    (SBI_SUCCESS, written)
}

// EID 0x4442434E, FID 2
pub fn console_write_byte(byte: usize) -> (usize, usize) {
    sbi_rt::legacy::console_putchar(byte & 0xff);
    (SBI_SUCCESS, 0)
}

// EID 0x4442434E, FID 1
pub fn console_read(_num_bytes: usize, _base_addr_lo: usize,
                    _base_addr_hi: usize) -> (usize, usize) {
    // We don't wire console input; return 0 bytes available.
    (SBI_SUCCESS, 0)
}
```

## 10. Things we explicitly do NOT do

1. **Optimize the write loop.** A per-byte G-stage walk is wasteful;
   a real impl would walk once per page and amortize. Acceptable now
   given xkernels's printf bursts are small.
2. **Implement console_read with QEMU UART input.** Out of scope for
   P4; Linux falls back gracefully.
3. **Honor `SBI_ERR_DENIED`.** All console access in xvisor is
   permitted — no policy gate.
4. **Implement shared-memory mode** (DBCN doesn't have one, but
   adjacent extensions do; not a concern here).

## 11. References

1. SBI v2.0 spec, `src/ext-debug-console.adoc` (riscv-non-isa repo).
2. SBI v2.0 spec, `src/binary-encoding.adoc` (error codes + shared-
   memory address rules).
3. OpenSBI `lib/sbi/sbi_ecall_dbcn.c` (canonical reference impl).
4. Linux `drivers/tty/hvc/hvc_riscv_sbi.c` (consumer pattern).
