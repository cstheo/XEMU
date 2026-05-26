# Research: SBI Implementation Surface + VS-Mode Entry Sequence

- Query: What's the minimum SBI dispatch table for a hello-world VS-mode guest, and what's the canonical first-entry register/CSR setup?
- Scope: external
- Date: 2026-05-24

## TL;DR

- **Minimum SBI surface for an xkernels-style hello-world guest:** 5 EIDs.
  1. `EID_BASE=0x10` (FID 0 `get_spec_version`, FID 3 `probe_extension`, FID 4-6 mvendorid/marchid/mimpid).
  2. `EID_TIME=0x54494D45` FID 0 `set_timer` (the only FID).
  3. `LEGACY_CONSOLE_PUTCHAR=0x01` (single-byte stdout — *all* references implement this for compat even when DBCN is preferred).
  4. `EID_SRST=0x53525354` FID 0 `system_reset` (lets the guest cleanly exit; we forward to host SBI).
  5. `LEGACY_SET_TIMER=0x00` (optional; required only if guest uses legacy timer; xkernels does not).
- **DBCN v2.0 (`EID=0x4442434E`) is *not* required** — every reference still ships `LEGACY_CONSOLE_PUTCHAR` and even hvisor (the most modern) defaults to legacy. We can ship DBCN later as a feature flag.
- **First VS-mode entry sequence — canonical recipe:**
  1. Program HS-mode delegation CSRs (`hedeleg`/`hideleg`) — done by `xvisor/hext`.
  2. Program `hgatp` with the G-stage root PPN + Sv39x4 + VMID — done by `xvisor/mm`.
  3. Per-vCPU: set `hstatus.SPV=1` (return to VS-mode on `sret`), `hstatus.SPVP=1` (memory access privilege).
  4. `sstatus.SPP=1` (`sret` returns to "previous supervisor" which in V=1 means VS).
  5. `sepc = guest_entry_gpa`; `a0 = hartid`; `a1 = guest_dtb_gpa` (or 0 for now).
  6. Zero `vsatp`, `vsstatus`, `vstvec`, `vsscratch`, `vsepc`, `vscause`, `vstval`, `hvip`.
  7. Set `hcounteren` to expose at least `TM` (bit 1) so the guest can read `time`.
  8. `sret` from the trap-restore path.

## Comparison: SBI dispatch surfaces

| Project | Total EIDs | Console | Timer | HSM | IPI | RFENCE | SRST | Custom |
| ------- | ---------- | ------- | ----- | --- | --- | ------ | ---- | ------ |
| hvisor | 6 | legacy putchar + getchar | EID_TIME (passthru, sstc-aware) | yes (HART_START etc.) | yes (SEND_IPI) | yes (FENCE_I, SFENCE_VMA*) | no | `EID_HVISOR=0x114514` for tooling |
| riscv-hypervisor | 5 | legacy putchar + getchar | EID_TIME | no | no | no | yes | no |
| salus | rich (TSM extensions) | DBCN + legacy | EID_TIME | yes | yes | yes | yes | TSM extensions (CoVE) |
| Xvisor (C) | rich, per-guest configurable | full ns16550 emulation | full | full | yes | yes | yes | none |

**For xvisor P3: copy riscv-hypervisor's 5-EID surface verbatim.** It is the smallest set that runs the rCore-Tutorial chapters (most similar workload to xkernels' `am-tests/hello` and the `cpu-tests-rs` Rust apps).

## Detailed: hvisor SBI table

`src/arch/riscv64/sbi.rs:36-46`:

```rust
pub const NUM_EXT: usize = 6;
pub const EXT_TABLE: [usize; NUM_EXT] = [
    base::EID_BASE,
    time::EID_TIME,
    hsm::EID_HSM,
    spi::EID_SPI,
    rfnc::EID_RFNC,
    EID_HVISOR,  // 0x114514, custom hypercalls
];
```

The dispatch (`sbi_vs_handler` at `src/arch/riscv64/sbi.rs:63-134`) reads `a7=eid`, `a6=fid`, then matches. Legacy `console_putchar` is handled inline:

```rust
legacy::LEGACY_CONSOLE_PUTCHAR => {
    sbi_ret = SbiRet {
        error: sbi_rt::legacy::console_putchar(current_cpu.x[10] as _),
        value: 0,
    };
}
```

The trampolined `sbi_rt::legacy::console_putchar` is the upstream Rust crate that ecalls into M-mode OpenSBI — i.e., **hvisor forwards the guest's S-mode SBI call straight to host M-mode SBI**. We can do the same: our HS-mode xvisor is itself an SBI client of OpenSBI; just relay.

Base extension handler (`sbi_base_handler` lines 137-184):
- `GET_SBI_SPEC_VERSION → 0x0200_0000` (v2.0, hard-coded).
- `PROBE_EXTENSION` returns the EID if it's in `EXT_TABLE`, else 0.

## Detailed: riscv-hypervisor SBI table (recommended baseline)

`src/sbi/mod.rs:1-62` — the entire file:

```rust
pub fn handle_sbi_call(vcpu: &mut VCpu) {
    let a7 = vcpu.guest_cpu_state.gprs[17];
    match a7 {
        sbi_spec::legacy::LEGACY_CONSOLE_PUTCHAR => handle_console_putchar(vcpu),
        sbi_spec::legacy::LEGACY_CONSOLE_GETCHAR => handle_console_getchar(vcpu),
        sbi_spec::legacy::LEGACY_SHUTDOWN => handle_shutdown(vcpu),
        sbi_spec::srst::EID_SRST => handle_reset(vcpu),
        sbi_spec::time::EID_TIME => handle_time(vcpu),
        _ => panic!("[Hypervisor] Unsupported SBI call!"),
    }
}
```

Note: **no base extension** — riscv-hypervisor never exposes `probe_extension`. The rCore guests apparently don't probe; they just use the legacy ABIs. For an xkernels Rust guest that does `sbi_rt::probe_extension(...)`, we need to add `EID_BASE` — see the hvisor pattern.

## Detailed: VS-mode entry — register/CSR setup

### hvisor (`src/arch/riscv64/cpu.rs:66-104`, `reset_regs`):

```rust
pub fn reset_regs(&mut self, entry: usize, cpu_id: usize, dtb: usize) {
    write_csr!(CSR_SSCRATCH, self as *const _ as usize);
    self.sepc = entry;
    self.hstatus = 1 << 7 | 2 << 32;  // HSTATUS_SPV | HSTATUS_VSXL_64
    self.sstatus = 1 << 8 | 1 << 63 | 3 << 13 | 3 << 15;  // SPP | SD | FS=Dirty | XS=Dirty
    self.x[10] = cpu_id;     // a0 = hartid
    self.x[11] = dtb;        // a1 = dtb GPA

    set_csr!(CSR_HCOUNTEREN, 1 << 1);  // expose `time` counter
    write_csr!(CSR_HTIMEDELTA, 0);
    write_csr!(CSR_HIE, 0);
    write_csr!(CSR_VSTVEC, 0);
    write_csr!(CSR_VSSCRATCH, 0);
    write_csr!(CSR_VSEPC, 0);
    write_csr!(CSR_VSCAUSE, 0);
    write_csr!(CSR_VSTVAL, 0);
    write_csr!(CSR_HVIP, 0);
    write_csr!(CSR_VSATP, 0);
}
```

Then `init_interrupt` (lines 106-113) sets `hideleg` / `hedeleg` / `sie`.

### riscv-hypervisor (`src/csr/mod.rs:25-64`, `init_csrs`):

```rust
let mut hstatus = Hstatus::read();
hstatus.set_spv(true);
hstatus.set_spvp(true);
hstatus.write();

let mut hedeleg = Hedeleg::read();
hedeleg.set_env_call_from_u_or_vu(true);
hedeleg.set_load_page_fault(true);
hedeleg.set_store_page_fault(true);
hedeleg.set_illegal_inst(true);
hedeleg.set_inst_access_fault(true);
hedeleg.write();

let mut hideleg = Hideleg::read();
hideleg.set_vs_timer_interrupt(true);
hideleg.set_vs_external_interrupt(true);
hideleg.write();

let hcounteren = Hcounteren::from_bits(0xffff_ffff);
hcounteren.write();
```

Note: `set_spvp(true)` is **only set by riscv-hypervisor, not hvisor**. SPVP=1 means HS-mode loads/stores access G-stage as the guest does; useful for hypervisor-side reads of guest memory via `hlv`/`hsv`. Recommend **on** (matches riscv-hypervisor; our `xvisor/hext` SPEC is silent on it — verify before P3 commit).

### Per-vCPU entry & exit assembly

`riscv-hypervisor/src/vm/vm_entry.rs:1-165` — `_vm_entry(vcpu: &mut VCpu)`:
1. Save the hypervisor's `x1`, `x2/sp`, `x3/gp`, `x4/tp`, `x8/s0`, `x9/s1`, `x18..x27` (s2..s11 — *callee-saved only*; no need to save scratches because the caller will).
2. Swap in guest `sstatus`, `hstatus`, `scounteren`, `sepc`.
3. Set `stvec = _vm_exit` so the next trap lands in our exit path.
4. `csrrw sscratch, a0` so trap handler can recover `&mut VCpu`.
5. Restore guest `x1..x31` (a0/`x10` last).
6. `sret` → VS-mode at `sepc`.

This is the **minimum viable** vCPU entry. Local xvisor already has the boot trap pipe (`xvisor/src/hal/arch/riscv/trap/trap.S`). We extend it with a parallel `vm_entry`/`vm_exit` macro pair.

### hvisor's entry asm

`src/arch/riscv64/trap.S:121-138`:

```asm
    sret
    j   .
.endm

.balign 0x4
.global _hyp_trap_vector
_hyp_trap_vector:
    VM_EXIT
    csrr    t0, scause
    bltz    t0, 1f
    call    {sync_exception_handler}
    j       2f
1:
    call    {interrupts_arch_handle}
2:
.global vcpu_arch_entry
vcpu_arch_entry:
    VM_ENTRY
```

The macro `VM_ENTRY` loads x1..x31 from the ArchCpu struct, then `sret`. `VM_EXIT` is the inverse, saving guest regs into the same struct. **Pattern: same trap-vector handles both HS↔HS and VS↔HS** by checking `hstatus.SPV` at exit (or using two stvecs, as riscv-hypervisor does).

## Critical CSR detail: `hstatus.SPV` and `sstatus.SPP`

When `sret` executes in HS-mode:
- If `sstatus.SPP=1` (Supervisor previous priv) → returns to S-mode.
- If `hstatus.SPV=1` → that S-mode is actually **VS-mode** (because V will be set to 1 on `sret`).

Both must be set. Setting only one yields HS-mode loop / U-mode crash.

`hvisor: 1 << 8 in sstatus` = SPP bit; `1 << 7 in hstatus` = SPV bit. We need both.

## Caveats / Not found

- I did not see any reference set `sstatus.SUM` or `MXR` for the first VS-mode entry — these are guest concerns and default-zero is fine.
- For our HS-mode environment running under OpenSBI, the guest's `time` reads must work — `hcounteren.TM=1` (bit 1) is mandatory. Both hvisor and riscv-hypervisor set this.
- `htimedelta` should be 0 for now; nonzero only matters if we virtualize time skew (post-P3).
- `henvcfg` (sstc enable) is only needed if we want guest-direct `vstimecmp`. hvisor conditionally sets it (`feature = "sstc"`). Skip for P3.
- I did not find any project that *intentionally fails* `PROBE_EXTENSION` for unknown EIDs by returning a SBI error; all return `value=0`, which the SBI spec defines as "extension not available". Match this — never error out on probe.
