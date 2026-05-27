# Research A — Sstc Extension for VS-mode Timer Virtualization

**Audience.** This memo is the primary-source-of-truth for PLAN-level
Constraints touching Sstc in the `sbi` task. Quote-cited; numeric values
and bit positions are spec-verbatim.

**Sources.**
- *"Sstc" Extension for Supervisor-mode Timer Interrupts, Version 1.0*,
  RISC-V Ratified Specification (frozen 2021-10-13, doc version
  `0.5.4-3f9ed34`). PDF — official RISC-V site.
- *RISC-V Privileged ISA Specification* (current ratified release),
  Chapter 12 (S-mode), Chapter 15 (Hypervisor extension), Chapter 3
  (M-mode env config CSRs).
- LWN article *Add Sstc extension support* (2022-05-19) — Linux/KVM
  perspective; useful for Linux's probe pattern.
- QEMU `target/riscv/cpu.c` — `sstc=true` CPU feature.

---

## 1. CSR encoding numbers (RV64)

| CSR              | Number  | Width            | Notes                                              |
|------------------|---------|------------------|----------------------------------------------------|
| `stimecmp`       | 0x14D   | 64-bit on RV64   | Supervisor Trap Setup block, mirrors `mtimecmp`    |
| `stimecmph`      | 0x15D   | (RV32 only)      | high 32 bits on RV32; **not used on RV64**         |
| `vstimecmp`      | 0x24D   | 64-bit on RV64   | Virtual Supervisor Registers block                 |
| `vstimecmph`     | 0x25D   | (RV32 only)      | high 32 bits on RV32; **not used on RV64**         |

On RV64 a single `csrrw` instruction transfers a full 64-bit
`stime_value`. No high-half CSR needed.

## 2. `menvcfg.STCE` — bit 63, WARL

```
menvcfg layout (RV64):
[63] STCE   — STimecmp Enable for S-mode
[62] PBMTE  — page-based memory type
[61] ADUE   — A/D updates
... lower bits unrelated to Sstc
```

Verbatim from Sstc spec:

> The proposed STCE bits of `menvcfg` and `henvcfg` are WARL and are
> hard-wired to 0 when this extension is not implemented.

> Bit 63 of `menvcfg` (or bit 31 of `menvcfgh`) — named STCE
> (STimecmp Enable) — enables `stimecmp` for S-mode when set to one,
> and the same bit of `henvcfg` enables `vstimecmp` for VS-mode.

**Behaviour when M-mode toggles STCE:**

- M-mode writes `1` → if Sstc implemented, the bit reads back as 1 and
  S-mode access to `stimecmp` becomes legal.
- M-mode writes `0` → S-mode access to `stimecmp` traps illegal-instruction.
- If Sstc is *not* implemented, the bit is hard-wired to 0 (a "1"
  write is silently discarded by WARL).

## 3. `henvcfg.STCE` — bit 63

> When this bit is set, access to the `vstimecmp` register (if
> implemented) is permitted in VS-mode.

Same bit position as `menvcfg.STCE`. WARL with the same hard-wired-0
rule.

## 4. Full behaviour table — (menvcfg.STCE, henvcfg.STCE) interactions

This is the canonical interaction table — refer back to it before
writing Sstc code.

| menvcfg.STCE | henvcfg.STCE | S-mode → `stimecmp`           | VS-mode → `stimecmp`          | VS-mode → `vstimecmp`         |
|:------------:|:------------:|-------------------------------|-------------------------------|-------------------------------|
| 0            | (RO 0)       | **Illegal-instruction**       | **Illegal-instruction**       | **Illegal-instruction**       |
| 1            | 0            | Permitted                     | **Virtual-instruction**       | **Virtual-instruction**       |
| 1            | 1            | Permitted                     | **Redirects → `vstimecmp`**   | Permitted                     |

Verbatim from Sstc:

> When STCE in `menvcfg` is zero, an attempt to access `stimecmp` or
> `vstimecmp` in a mode other than M-mode raises an illegal-instruction
> exception, STCE in `henvcfg` is read-only zero, and STIP in `mip` and
> `sip` reverts to its defined behavior as if this extension is not
> implemented.
>
> When STCE in `menvcfg` is one and STCE in `henvcfg` is zero, an
> attempt to access `stimecmp` (really `vstimecmp`) when V = 1 raises
> a virtual-instruction exception, and VSTIP in `hip` reverts to its
> defined behavior as if this extension is not implemented.

**Operational implication for xvisor.** We're in HS-mode (V=0). We
boot, M-mode/OpenSBI has presumably set `menvcfg.STCE=1`. We must
write `henvcfg.STCE=1` ourselves so the guest's VS-mode `stimecmp`
accesses redirect to `vstimecmp` and the guest's view of "supervisor
timer compare" is hardware-virtualized.

The HS-mode `stimecmp` (CSR 0x14D, accessed at V=0) controls *xvisor's
own* timer interrupts — we do not use these for guest timer.

## 5. Automatic VSTIP delivery — `time + htimedelta ≥ vstimecmp`

Verbatim from Sstc spec:

> A virtual supervisor timer interrupt becomes pending — i.e., VSTIP
> in `hip` is set to 1 — whenever `time + htimedelta` (truncated to 64
> bits) contains a value greater than or equal to `vstimecmp`, where
> the comparison is unsigned.

**Critical implication.** This is *automatic*. The hardware (or
emulator) compares `(time + htimedelta) >= vstimecmp` continuously.
When the inequality holds, VSTIP becomes pending. The guest receives
the timer interrupt with **no HS-mode VM-exit**. xvisor only sees a
trap when the guest *changes* `vstimecmp` (via its own `stimecmp`
write, which redirects).

Further from Sstc:

> Writes to `vstimecmp` and `htimedelta` are guaranteed to be reflected
> in VSTIP eventually, but not necessarily immediately.

Synchronization caveat — we cannot rely on an immediate VSTIP update
after the write. In practice on QEMU virt the update is immediate; on
real hardware it could be a few cycles.

## 6. `hcounteren.TM` interaction with Sstc

From the priv spec (Hypervisor chapter, `hcounteren`):

> Reading the `time` counter from VS-mode requires bit TM (bit 1) of
> `hcounteren` to be 1. If TM=0 in `hcounteren`, accesses to `time`
> from VS-mode trap with a virtual-instruction exception.

**Existing xvisor state.** The guest task already sets `hcounteren=0x2`
(TM=1) — see `xvisor-guest`'s vCPU bootstrap. We must preserve this.

For Sstc's `stimecmp` write from VS-mode (which redirects to
`vstimecmp` when STCE=1):

> The Sstc spec does not explicitly mandate `hcounteren.TM` for the
> `stimecmp` (redirect) access itself; it is governed only by
> `henvcfg.STCE`.

So `hcounteren.TM=1` is required for the guest to *read* `time`
(used to compute the deadline) but the `stimecmp` write itself only
needs `henvcfg.STCE=1`. In practice the guest will do both: read
`time`, add an interval, write `stimecmp`. Both need our enablement.

## 7. Probe procedure — how does HS-mode detect Sstc?

The Sstc spec does **not** define a probe sequence. Two patterns are
used in the wild:

**Pattern A — WARL probe (preferred).** Write `menvcfg.STCE=1` (or
read its current value), read it back. If the bit reads as 1, Sstc is
implemented and currently enabled. If the bit reads as 0, either Sstc
is not implemented (hard-wired-0) or M-mode chose to disable it.

This requires M-mode access to `menvcfg`. From HS-mode we cannot write
`menvcfg` directly — it's M-mode-only. We can only *read* it from HS,
and only if M-mode has delegated. Actually, the priv spec says
`menvcfg` is **M-mode read/write** (CSR number 0x30A); HS-mode access
traps illegal-instruction.

**Pattern B — try-and-trap.** HS-mode writes `henvcfg.STCE=1`,
reads it back. If `henvcfg.STCE` reads as 1, both `menvcfg.STCE` was
already set by M-mode (a necessary precondition) AND Sstc is implemented.
If it reads as 0, either M-mode left `menvcfg.STCE=0` (cannot enable
from HS) or Sstc is not implemented.

> **Conclusion.** From HS-mode, the practical probe is to write
> `henvcfg.STCE=1`, read it back, and panic if the read-back is 0.

Linux's KVM uses essentially this approach (with `cpufeature.h`
plumbing to advertise the feature).

## 8. Interaction with `htimedelta`

`htimedelta` is the offset between guest time and host time:

```
guest_view_of_time = time + htimedelta
```

The Sstc spec uses `time + htimedelta` in the VSTIP delivery
condition (Section 5 above). We currently set `htimedelta=0` in
xvisor (the guest's `time` equals the host's `time` — guest task
`SPEC.md` C-12). With Sstc the guest's view of "when does my deadline
fire" is `vstimecmp - (time + htimedelta)`. With `htimedelta=0`, the
guest sees `vstimecmp` as an absolute host-time value, which matches
the SBI v2.0 Timer ABI semantics (`stime_value` is "in absolute time").

## 9. Required vs optional — profile membership

Sstc is required by RVA22S64 (the 2022 server profile, supervisor
view). LWN article cites: *"Sstc is part of the RVA22 profile."* For
xvisor's target (modern QEMU virt + H-ext), Sstc availability is
effectively guaranteed when running QEMU 8.1+ with default features.

## 10. QEMU virt support

- **QEMU virt machine, default CPU `rv64`:** Sstc enabled by default
  since QEMU 8.1 (2023-08).
- **CPU feature flag:** `sstc=true` (default on). Override:
  `-cpu rv64,sstc=false` to disable.
- **OpenSBI:** as of OpenSBI v1.3+, sets `menvcfg.STCE=1` during
  M-mode init when Sstc is detected; subsequent HS-mode boots see
  `henvcfg.STCE` writable.

**Conclusion for xvisor.** Our shipped target (`make run` →
QEMU virt with `-cpu rv64 -bios opensbi`) provides Sstc unconditionally.
The "panic at boot if STCE=0" precondition is safe and forms a
fast-failure signal if someone runs us on an old QEMU or with
`sstc=false`.

## 11. Implementation cookbook for xvisor

### `hext::init` additions

```rust
// After hgatp/hedeleg/hideleg/hcounteren setup, add Sstc probe:

unsafe {
    // 1. Try to enable henvcfg.STCE; if hardware doesn't support
    //    Sstc, the WARL bit silently stays 0.
    let prev_henvcfg: usize = csr::read_henvcfg();
    let new_henvcfg = prev_henvcfg | (1 << 63);
    csr::write_henvcfg(new_henvcfg);
    let readback = csr::read_henvcfg();

    if (readback >> 63) & 1 == 0 {
        panic!("xvisor requires Sstc (henvcfg.STCE writable); \
                M-mode menvcfg.STCE may be 0, or hardware lacks Sstc");
    }
}
```

### `sbi::time::set_timer` (Sstc path)

```rust
// EID 0x54494D45, FID 0
// EID 0x00 (legacy) delegates here too.
pub fn set_timer(stime_value: u64) -> (usize, usize) {
    unsafe {
        csr::write_vstimecmp(stime_value as usize);
    }
    // Spec: "This function must clear the pending timer interrupt bit
    // when stime_value is set to some time in the future." With Sstc,
    // VSTIP is automatically derived from `time + htimedelta >=
    // vstimecmp`. Writing a future vstimecmp clears VSTIP on the next
    // hardware re-evaluation.
    //
    // Spec: "This function always returns SBI_SUCCESS."
    (SBI_SUCCESS, 0)
}
```

### CSR module additions

New helpers in `xvisor/src/hal/arch/riscv/csr.rs`:

| Helper             | CSR number | Direction         |
|--------------------|------------|-------------------|
| `read_henvcfg`     | 0x60A      | HS-mode read      |
| `write_henvcfg`    | 0x60A      | HS-mode write     |
| `write_vstimecmp`  | 0x24D      | HS-mode write     |
| `read_vstimecmp`   | 0x24D      | HS-mode read (debug) |
| `write_stimecmp`   | 0x14D      | xvisor's own timer (currently unused) |

We do **not** add `menvcfg` accessors — it's M-mode-only and we
cannot touch it from HS.

## 12. Things we explicitly do NOT do

1. **Probe `menvcfg.STCE` directly.** We can't from HS-mode — it traps.
   We probe via `henvcfg.STCE` writability instead.
2. **Inject `hvip.VSTIP` manually.** With Sstc, the hardware sets
   VSTIP automatically from the `time + htimedelta >= vstimecmp`
   comparison. We do **not** write `hvip.VSTIP` in the timer path.
3. **Snapshot/restore `vstimecmp` on context switch.** Single-hart,
   single-VM today — only one `vstimecmp` value matters at a time.
   Multi-VM scheduling is a later task.

## 13. Open question for PLAN

**Q.** Does the legacy `set_timer` (EID 0x00) need different semantics
than the v2.0 Time `set_timer` (EID 0x54494D45 FID 0)?

**A.** No, they have the same observable behaviour ("program the
next timer at `stime_value`"). The only difference is the calling
convention (legacy uses a1:a0 pair on RV32 to carry a 64-bit value;
v2.0 single-FID v0.2 convention uses a0 alone on RV64). On RV64 both
collapse to the same path. PLAN should have a single `time::set_timer`
implementation called from both `time::dispatch` and `legacy::dispatch`.

## 14. References

1. Sstc Extension PDF, RISC-V International,
   <https://docs.riscv.org/reference/isa/extensions/sstc/_attachments/Sstc.pdf>
2. RISC-V Priv ISA, Hypervisor chapter (`henvcfg`, `hcounteren`,
   `htimedelta`, `hvip.VSTIP`).
3. LWN, *Add Sstc extension support*,
   <https://lwn.net/Articles/896469/>
4. QEMU `hw/riscv/virt.c` and `target/riscv/cpu.c` for `sstc` feature
   gating.
5. OpenSBI `lib/sbi/sbi_timer.c` for M-mode side timer service.
