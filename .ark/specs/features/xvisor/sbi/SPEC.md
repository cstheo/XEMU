
[**Goals**]

- G-1: xvisor services SBI v2.0 BASE / TIME / IPI / RFENCE / HSM / SRST / DBCN.
- G-2: `time::set_timer` writes `vstimecmp` directly via Sstc.
- G-3: Unhandled `(EID, FID)` pairs print exactly once via xvisor's UART writer.
- G-4: `xkernels/tests/sbi-tests/` builds and passes under `PLATFORM=xvisor-guest`.
- G-5: All existing xkernels suites still pass under the new shim.

[**Non-goals**]

- NG-1: No legacy `set_timer` host-side `hvip.VSTIP` injection — Sstc replaces it.
- NG-2: No DBCN input path (`console_read` always returns 0 bytes available).
- NG-3: No multi-hart fan-out: IPI/RFENCE collapse to single-hart local ops.

[**Architecture**]

```
xvisor/src/
├── hal/arch/riscv/
│   ├── csr.rs                    + write_henvcfg / read_henvcfg / write_vstimecmp
│   ├── hext/mod.rs               + Sstc probe: write henvcfg.STCE=1, panic if readback==0
│   └── mm/mod.rs                 + gpa_to_hpa(gpa, need_write) -> Result<usize, GpaWalkError>
└── sbi/
    ├── mod.rs                    outer EID match; sepc advance; miss tracker (SyncUnsafeCell)
    ├── base.rs                   EID 0x10  — spec_version, impl_id=2, probe_extension, m{vendor,arch,imp}id
    ├── time.rs                   EID 0x54494D45 FID 0 — set_timer via vstimecmp (Sstc)
    ├── dbcn.rs                   EID 0x4442434E — console_write / console_read / console_write_byte
    ├── ipi.rs                    EID 0x735049 FID 0 — send_ipi (single-hart no-op)
    ├── rfence.rs                 EID 0x52464E43 FID 0..6 — single-hart local fence
    ├── hsm.rs                    EID 0x48534D — hart_start/stop/get_status/suspend
    ├── srst.rs                   EID 0x53525354 FID 0 — typed reset_type/reset_reason
    ├── legacy_set_timer.rs       EID 0x00 — delegates to time::set_timer (Sstc path)
    └── legacy_console_putchar.rs EID 0x01 — forwards a0 & 0xff to host SBI putchar

xvisor/Makefile                   + X_QEMU_EXTRA passthrough appended to QEMU_FLAGS

xkernels/tests/sbi-tests/         NEW C suite, mirrors am-tests layout (per-test isolated QEMU)
├── Makefile                      ALL = base time dbcn ipi rfence hsm srst (srst LAST)
├── include/sbi.h                 inline sbi_ecall<N>() helpers + EID/FID constants
├── src/base.c                    probe_extension every supported EID; assert spec_version=v2.0
├── src/time.c                    set_timer(time + interval); spin bounded by SPIN_MAX iterations
├── src/dbcn.c                    console_write a buffer; console_write_byte single char
├── src/ipi.c                     send_ipi(0,0); assert SUCCESS
├── src/rfence.c                  one ecall per FID 0..6 in FID order; assert SUCCESS for each
├── src/hsm.c                     hart_get_status(0) == STARTED; hart_start(0,_,_) == ALREADY_AVAILABLE
└── src/srst.c                    LAST test — issues SBI_SRST shutdown; never returns
```

[**Data Structure**]

```rust
// xvisor/src/sbi/mod.rs

/// One-shot diagnostic gate so each (EID, FID) miss prints exactly once.
/// Fixed-capacity array of 16 pairs; on overflow, emits one "tracker full"
/// line then goes silent. Single-hart per framework C-17 — no atomic.
struct MissTracker {
    seen: [(usize, usize); 16],
    len: usize,
    overflow_announced: bool,
}

/// Storage uses an UnsafeCell newtype with `unsafe impl Sync`, mirroring the
/// existing `mm::SlotWrapper` / `mm::arena::ArenaWrapper` / `vm::loader::GuestRamWrapper`
/// pattern. No nightly feature gate; mutation is single-threaded by
/// framework C-17 (`MAX_HARTS = 1`).
struct MissesWrapper(core::cell::UnsafeCell<MissTracker>);
unsafe impl Sync for MissesWrapper {}
static MISSES: MissesWrapper = MissesWrapper(core::cell::UnsafeCell::new(
    MissTracker { seen: [(0, 0); 16], len: 0, overflow_announced: false }
));

// xvisor/src/sbi/srst.rs

#[repr(u32)]
pub enum ResetType   { Shutdown = 0, ColdReboot = 1, WarmReboot = 2 }

#[repr(u32)]
pub enum ResetReason { NoReason = 0, SystemFailure = 1 }

// xvisor/src/hal/arch/riscv/mm/mod.rs

/// Reason a G-stage walk did not yield a usable HPA.
pub enum GpaWalkError {
    /// No valid mapping for the GPA.
    Unmapped,
    /// Leaf is mapped but lacks Read permission.
    ReadDenied,
    /// Leaf is mapped but lacks Write permission and the caller needed it.
    WriteDenied,
}
```

[**API Surface**]

```rust
// xvisor/src/sbi/mod.rs  (existing entry point)
pub fn dispatch_frame(frame: &mut TrapFrame, eid: usize, fid: usize);

// xvisor/src/sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy_set_timer,legacy_console_putchar}.rs
// Every per-EID module exposes one function returning Option:
// Some((error, value)) carries the SbiRet; None signals FID-out-of-range
// and is routed to the miss path by the outer dispatcher.
pub fn dispatch(fid: usize, args: [usize; 6]) -> Option<(usize, usize)>;

// xvisor/src/hal/arch/riscv/csr.rs  (additions)
pub unsafe fn write_henvcfg(v: usize);
pub unsafe fn read_henvcfg() -> usize;
pub unsafe fn write_vstimecmp(v: usize);

// xvisor/src/hal/arch/riscv/mm/mod.rs  (addition)
/// Translate a guest physical address to its host physical address by
/// walking the currently-published G-stage table. Pure read; safe to call
/// from any HS-mode context after `mm::install`.
pub fn gpa_to_hpa(gpa: usize, need_write: bool) -> Result<usize, GpaWalkError>;
```

[**Constraints**]

- C-1: `sbi/mod.rs` performs an outer match on EID only; each arm delegates to a per-EID `dispatch(fid, args) -> Option<(usize, usize)>` in its module (`Some` carries the SbiRet; `None` signals "FID out of range" and routes to the miss path).
- C-2: `sbi/mod.rs::dispatch_frame` advances `frame.sepc` by 4 after every dispatch, including misses.
- C-3: `sbi::miss(eid, fid)` records new pairs in `MISSES.seen` and emits `xvisor: sbi miss eid=0x{:x} fid=0x{:x}` once per pair via `writeln!(uart::writer(), ...)`; on the transition `len: 15 → 16` it also emits `xvisor: sbi miss tracker full (16 pairs)` exactly once (gated by `overflow_announced`); subsequent overflowed misses are silent.
- C-4: Unhandled `(EID, FID)` pairs return `SbiRet { error: -2 (NOT_SUPPORTED), value: 0 }` per SBI v2.0 §"Binary Encoding".
- C-5: `sbi::base::dispatch` services FIDs 0..6 of EID `0x10`; FIDs outside that range route to the C-3/C-4 miss path.
- C-6: `base.get_spec_version` returns `0x0200_0000` (major=2, minor=0); spec §"Base Extension".
- C-7: `base.get_impl_id` returns `2` (SBI Implementation ID for Xvisor per spec table "SBI Implementation IDs").
- C-8: `base.get_impl_version` returns `0`; `base.get_{mvendorid, marchid, mimpid}` return `0` (legal per spec).
- C-9: `base.probe_extension(eid)` returns 1 iff `eid` ∈ `{0x10, 0x54494D45, 0x4442434E, 0x735049, 0x52464E43, 0x48534D, 0x53525354, 0x00, 0x01}`; 0 otherwise.
- C-10: `sbi::time::dispatch` services FID 0 of EID `0x54494D45`; writes `vstimecmp = a0` via `csr::write_vstimecmp` and returns `SbiRet { error: 0, value: 0 }`.
- C-11: `sbi::legacy::dispatch` for EID `0x00` (legacy `set_timer`) delegates to `sbi::time::set_timer(a0)`; same Sstc path, same return.
- C-12: `sbi::legacy::dispatch` for EID `0x01` (legacy `console_putchar`) forwards `a0 & 0xff` to `sbi_rt::legacy::console_putchar` and returns `SbiRet { error: 0, value: 0 }`.
- C-13: `hext::init` writes `henvcfg.STCE = 1` (bit 63) after the existing CSR programming; reads `henvcfg` back and panics with `"xvisor requires Sstc (henvcfg.STCE writable)"` if bit 63 is 0.
- C-14: `sbi::dbcn::dispatch` services FIDs 0/1/2 of EID `0x4442434E`; FID ≥ 3 routes to the miss path.
- C-15: `dbcn.console_write_byte` (FID 2) forwards `a0 & 0xff` to host SBI putchar and returns `SbiRet { error: 0, value: 0 }`.
- C-16: `dbcn.console_write` (FID 0) rejects `a2 != 0` with `SBI_ERR_FAILED` (mirrors OpenSBI's `lib/sbi/sbi_ecall_dbcn.c` RV64 contract).
- C-17: `dbcn.console_write` translates `a1 + offset` via `mm::gpa_to_hpa(.., false)` for each byte in `[0, a0)`; first `Err(_)` returns `SbiRet { error: SBI_ERR_INVALID_PARAM, value: bytes_written_so_far }`.
- C-18: `dbcn.console_read` (FID 1) accepts the same arg shape as `console_write` but always returns `SbiRet { error: 0, value: 0 }` (input not wired; NG-2).
- C-19: `sbi::ipi::dispatch` services FID 0 of EID `0x735049`; ignores `a0`/`a1` and returns `SbiRet { error: 0, value: 0 }` (single-hart NG-3).
- C-20: `sbi::rfence::dispatch` services FIDs 0..6 of EID `0x52464E43`; ignores `a0`/`a1` (hart_mask/base) per NG-3; FID 0 issues local `fence.i`; FIDs 1/2 issue local `sfence.vma`; FIDs 3/4 issue local `hfence.gvma` (`.4byte 0x6200_0073`); FIDs 5/6 issue local `hfence.vvma` (`.4byte 0x2200_0073`).
- C-21: `sbi::hsm::dispatch` services FIDs 0..3 of EID `0x48534D`; `hart_get_status` returns `SbiRet { error: 0, value: 0 (STARTED) }` for `a0 == 0`, `SBI_ERR_INVALID_PARAM` otherwise.
- C-22: `hsm.hart_start` (FID 0) returns `SBI_ERR_ALREADY_AVAILABLE (-6)` for `a0 == 0` and `SBI_ERR_INVALID_PARAM (-3)` otherwise.
- C-23: `hsm.hart_stop` and `hsm.hart_suspend` (FIDs 1, 3) return `SBI_ERR_NOT_SUPPORTED (-2)`.
- C-24: `sbi::srst::dispatch` services FID 0 of EID `0x53525354`; calls `sbi_rt::system_reset(Shutdown, NoReason)` regardless of `a0`/`a1` (controlled environment); never returns.
- C-25: `sbi::srst::dispatch` forwards to `sbi_rt::system_reset(Shutdown, NoReason)` unconditionally and never returns; the `HIT GOOD TRAP` / `HIT BAD TRAP` aggregator sentinels are printed by the **guest** (via `xam/xhal/src/platform/xvisor_guest/misc.rs::terminate`) before it issues the SBI SRST ecall — xvisor does not emit them itself.
- C-26: `mm::gpa_to_hpa(gpa, need_write)` walks the published Sv39x4 table rooted at `hgatp`; returns `Err(Unmapped)` on any invalid walk step or missing leaf; `Err(ReadDenied)` if the leaf is mapped but lacks R; `Err(WriteDenied)` if `need_write && !leaf.W`; `Ok(hpa)` otherwise.
- C-27: New unsafe blocks live under `xvisor/src/sbi/{mod,time,dbcn,rfence}.rs` (the four per-EID modules that actually contain unsafe), `xvisor/src/hal/arch/riscv/hext/mod.rs::init` (the existing block extended with the Sstc enable), and `xvisor/src/hal/arch/riscv/mm/mod.rs::gpa_to_hpa`; framework SPEC C-16, hext SPEC CSR allowlist, and mm SPEC C-14 are extended (see CHANGELOG).
- C-28: `xkernels/tests/sbi-tests/` builds only under `PLATFORM=xvisor-guest`; the suite's `Makefile` errors if `PLATFORM != xvisor-guest`.
- C-29: Every test in `xkernels/tests/sbi-tests/src/*.c` prints `HIT GOOD TRAP` on success and `HIT BAD TRAP` on failure (matches the am-tests aggregator's grep contract).
- C-30: Every new `pub` item carries a `///` doc comment (framework SPEC C-18 enforces at build time).
- C-31: `xvisor/Makefile` declares `QEMU_CPU ?= rv64,h=true` and appends `$(X_QEMU_EXTRA)` to `QEMU_FLAGS`; V-IT-4 drives it as `make run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'` (the explicit `-cpu` overrides the default).
- C-32: `sbi::MISSES` is `static MISSES: MissesWrapper(UnsafeCell<MissTracker>)` with `unsafe impl Sync for MissesWrapper`, mirroring `mm::SlotWrapper` / `mm::arena::ArenaWrapper` / `vm::loader::GuestRamWrapper`; access is single-threaded by framework C-17 (`MAX_HARTS = 1`); the unsafe block lives in `sbi/mod.rs` and is added to framework C-16's allowlist via the CHANGELOG.
- C-33: `xkernels/tests/sbi-tests/Makefile` orders `srst` LAST in `ALL` and the aggregator runs each test in its own QEMU lifecycle (one QEMU per test); aggregator success criterion is "every test in `ALL` printed `HIT GOOD TRAP` in its own run-log".
- C-34: `xkernels/tests/sbi-tests/src/rfence.c` invokes one ecall per FID in `{0..6}` of EID `0x52464E43` in FID order, and asserts `SbiRet { error: SUCCESS }` for each.

[**CHANGELOG**]

- `2026-05-27` `sbi`: guest SPEC C-16, C-17, C-18, C-23, C-24 are superseded. The 5-EID surface defined by guest C-16 expands to the 9-EID set in this PLAN's C-9 (BASE + TIME + DBCN + IPI + RFENCE + HSM + SRST + legacy x2). `time::set_timer` writes `vstimecmp` directly (Sstc) instead of forwarding to `sbi_rt::set_timer` (guest C-18). The unhandled-EID path prints the miss in addition to returning NOT_SUPPORTED (guest C-24).
- `2026-05-27` `sbi`: hext SPEC CSR allowlist extends with `henvcfg` (CSR 0x60A) and `vstimecmp` (CSR 0x24D). `hext::init` gains a Sstc precondition check that panics if `henvcfg.STCE` is not writable.
- `2026-05-27` `sbi`: mm SPEC C-14's unsafe-block scope extends with `mm::gpa_to_hpa`; new public enum `GpaWalkError` is added to `mm`'s public API.
- `2026-05-27` `sbi`: framework SPEC C-16's unsafe-block allowlist extends with `xvisor/src/sbi/{mod,time,dbcn,rfence}.rs` (UnsafeCell-newtype access in mod.rs; CSR write in time.rs; raw GPA read in dbcn.rs; inline fences in rfence.rs). The other per-EID modules (base, ipi, hsm, srst, legacy_set_timer, legacy_console_putchar) introduce no new unsafe blocks.
- `2026-05-27` `sbi`: PRD-internal RFENCE FID ordering (PRD bullet listing `FID 0=remote_sfence_vma, FID 1=remote_sfence_vma_asid, ...`) is corrected by this PLAN's C-20 to match SBI v2.0 §"RFENCE Extension" (`FID 0=remote_fence_i, FID 1=remote_sfence_vma, FID 2=remote_sfence_vma_asid, FID 3=remote_hfence_gvma_vmid, FID 4=remote_hfence_gvma, FID 5=remote_hfence_vvma_asid, FID 6=remote_hfence_vvma`).

---
