# `sbi` PLAN 01

> Status: Revised
> Feature: `sbi`
> Iteration: `01`
> Owner: Executor
> Depends on:
> - Previous Plan: `00_PLAN.md`
> - Review: `00_REVIEW.md`

---

## Summary

Iteration 01 absorbs every finding from `00_REVIEW.md` (0 CRITICAL,
3 HIGH, 5 MEDIUM, 2 LOW; all accepted). Net deltas vs PLAN 00:
`xvisor/Makefile` gains an `X_QEMU_EXTRA` passthrough so V-IT-4 is
mechanically driveable; `MissTracker` is wrapped in `SyncUnsafeCell`
to be edition-2024-clean and emits a one-shot "miss tracker full"
diagnostic on overflow; `mm::gpa_to_hpa` returns `Result<usize,
GpaWalkError>` so future ext-callers can map `WriteDenied`→DENIED
and `Unmapped`→INVALID_PARAM independently; the sbi-tests aggregator
boots each test in its own QEMU lifecycle with `srst` ordered last;
`V-IT-5` gains a `SPIN_MAX` bound; trade-offs T-1..T-10 cover Sstc
placement, per-byte vs page-batched DBCN walk, and the new typed-Result
choice. The Spec section restates the whole contract — no references
to iteration 0.

## Log

[**Added**]

- `C-31` declaring `X_QEMU_EXTRA` Makefile passthrough.
- `C-32` pinning `MissTracker` storage shape + single-hart invariant.
- `C-33` pinning sbi-tests aggregator's per-test isolated-QEMU lifecycle and `srst` LAST ordering.
- `C-34` pinning rfence test stub to one ecall per FID 0..6, in FID order.
- `MissTracker` overflow-line emission (folded into C-3).
- `mm::gpa_to_hpa` signature changes to `Result<usize, GpaWalkError>`.
- `T-9` Sstc placement rationale (hext::init vs sbi::time::init).
- `T-10` per-byte DBCN walk vs page-batched (split from old T-3).
- `V-UT-12` asserts the overflow line fires exactly once.
- `V-IT-6` negative test: re-ordering `ALL` so srst is first must fail the aggregator.
- `V-F-4` covers `SPIN_MAX` exhaustion in the Sstc timer test.

[**Changed**]

- `C-3` (miss printer) now records the overflow-line behaviour.
- `T-3` split into `T-3a` (G-stage walk vs identity-map) and `T-3b` (per-byte vs page-batched walk).
- `V-IT-5` gains `SPIN_MAX` bound + HIT BAD TRAP on exhaustion.
- `CHANGELOG` adds framework SPEC C-16 allowlist extension to include `sbi/mod.rs` (was only the per-EID files).
- `[**Architecture**]` rfence test stub line updated to reference one call per FID 0..6.

[**Removed**]

- None.

[**Unresolved**]

- None — all 10 findings accepted.

[**Response Matrix**]

| Source | ID    | Decision | Resolution                                                                                              |
|--------|-------|----------|---------------------------------------------------------------------------------------------------------|
| Review | R-001 | Accepted | Added `C-31` declaring `X_QEMU_EXTRA` Makefile passthrough; Phase 1 implementation edits xvisor/Makefile. |
| Review | R-002 | Accepted | Added `C-32`: `static MISSES: SyncUnsafeCell<MissTracker>`; single-hart per framework C-17; sbi/mod.rs joins framework C-16 allowlist. |
| Review | R-003 | Accepted | Added `T-9` documenting hext::init choice over sbi::time::init, citing research/A_sstc.md §11.            |
| Review | R-004 | Accepted | `C-3` now requires one-shot "miss tracker full" line on overflow; cap kept at 16; new `V-UT-12`.        |
| Review | R-005 | Accepted | Added `C-33`: per-test isolated QEMU lifecycle, `srst` LAST; new `V-IT-6` negative test for ordering.   |
| Review | R-006 | Accepted | `mm::gpa_to_hpa` returns `Result<usize, GpaWalkError>` (`Unmapped`/`ReadDenied`/`WriteDenied`); DBCN maps `Unmapped`→INVALID_PARAM, future exts may map `WriteDenied`→DENIED. |
| Review | R-007 | Accepted | Architecture's rfence test stub updated; added `C-34` pinning one ecall per FID 0..6 in FID order; CHANGELOG notes PRD's RFENCE ordering is superseded by spec-correct C-20. |
| Review | R-008 | Accepted | Per-module `EID_*` const re-exported to `sbi/mod.rs`; `base.rs` imports them; documented in T-1 as the chosen pattern over a shared table. |
| Review | R-009 | Accepted | V-IT-5 gains `SPIN_MAX` bound + HIT BAD TRAP on exhaustion; new `V-F-4` covers the exhaustion path.    |
| Review | R-010 | Accepted | T-3 split into `T-3a` (walk vs identity) and `T-3b` (per-byte vs page-batched).                       |

---

## Spec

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

## Runtime

[**Main Flow**]

1. Boot: `hext::init` writes `henvcfg.STCE=1`; panics if readback==0 (C-13).
2. Boot: `Zone::create_default` builds G-stage as in guest SPEC; `mm::install` publishes.
3. Boot: `vcpu::run::run` sret's into VS-mode at `0x80200000`.
4. Guest issues `ecall` from VS-mode → HS-mode `trap_handler` with `scause=10`.
5. `trap_handler` calls `sbi::dispatch_frame(frame, frame.regs[17], frame.regs[16])` (a7=EID, a6=FID).
6. `dispatch_frame` outer-matches EID → per-EID module's `dispatch(fid, args)`.
7. Module returns `(error, value)`; `dispatch_frame` writes a0/a1, advances sepc.
8. HS-mode trap restore returns to guest at `sepc + 4`; guest sees `SbiRet` in a0/a1.

[**Failure Flow**]

1. Unknown EID OR unknown FID within a known EID → `sbi::miss(eid, fid)`.
2. `miss` linearly searches `MISSES.seen[..len]`; if absent and `len < 16`, appends, emits `xvisor: sbi miss eid=0x{:x} fid=0x{:x}` via `writeln!(uart::writer(), ...)`, returns `(SBI_ERR_NOT_SUPPORTED, 0)`.
3. On the transition `len: 15 → 16` (i.e. the 16th distinct pair), `miss` also emits `xvisor: sbi miss tracker full (16 pairs)` exactly once (gated by `overflow_announced`); subsequent overflowed misses are silent. Return value is always `(SBI_ERR_NOT_SUPPORTED, 0)`.
4. `dbcn.console_write` with `Err(Unmapped)` or `Err(WriteDenied)` from `gpa_to_hpa`: returns `(SBI_ERR_INVALID_PARAM, bytes_written_so_far)` — caller may retry from offset.
5. Sstc unavailable at boot: `hext::init` panics with the diagnostic string; xvisor never enters VS-mode.

[**State Transitions**]

- `MissTracker.len`: monotonically non-decreasing; bounded at 16.
- `MissTracker.overflow_announced`: false → true exactly once on `len: 15 → 16` transition.
- `henvcfg.STCE`: set once at boot, never cleared.
- `vstimecmp`: written by guest `set_timer` calls; xvisor never reads it (write-only from xvisor's perspective).

---

## Implementation

[**Phase 1 — CSR & mm primitives & Makefile knob**]

- `xvisor/src/hal/arch/riscv/csr.rs`: add `write_henvcfg` (CSR 0x60A), `read_henvcfg` (0x60A), `write_vstimecmp` (0x24D). All `unsafe`. Doc-comments cite Sstc PDF (`vstimecmp`) and priv-spec hypervisor chapter (`henvcfg`).
- `xvisor/src/hal/arch/riscv/hext/mod.rs::init`: after existing CSR sequence, OR-in `1 << 63` into `henvcfg`, read back, panic on miss (C-13).
- `xvisor/src/hal/arch/riscv/mm/mod.rs`: add `pub enum GpaWalkError`; implement `pub fn gpa_to_hpa(gpa, need_write) -> Result<usize, GpaWalkError>`. Walks the published table via the existing `mm::table()` accessor; three levels for Sv39x4.
- `xvisor/Makefile`: declare `QEMU_CPU ?= rv64,h=true`; append `$(X_QEMU_EXTRA)` after the existing flags so V-IT-4's `-cpu rv64,h=true,sstc=false` override takes precedence (C-31).
- Gate: `make fmt && make clippy && make test` in `xvisor/`.

[**Phase 2 — sbi/ module split with SyncUnsafeCell tracker**]

- Create `xvisor/src/sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy}.rs`. Each file exposes exactly one `pub fn dispatch(fid: usize, args: [usize; 6]) -> (usize, usize)` plus a `pub const EID: usize = …` that `mod.rs` re-exports for `base::probe_extension`.
- Rewrite `xvisor/src/sbi/mod.rs`:
  - Outer match on `eid` only, using each module's `EID` constant.
  - Each known-EID arm calls `<module>::dispatch(fid, args)`.
  - Fall-through to `miss(eid, fid)`.
  - `MISSES: MissesWrapper(UnsafeCell<MissTracker>)` declared at module scope; `miss` accesses via `unsafe { &mut *MISSES.0.get() }` (single-threaded by framework C-17).
  - `miss` emits the overflow-announce line as per C-3.
- Gate: `make fmt && make clippy && make test` in `xvisor/`.

[**Phase 3 — Per-EID logic**]

Order: base → srst (preserves shipped behaviour) → time → ipi → rfence → hsm → dbcn → legacy.

- `base.rs`: spec_version 0x0200_0000, impl_id=2 (Xvisor), probe_extension over the 9 EIDs in C-9 (imports each module's `EID` const).
- `srst.rs`: typed enums for ResetType/ResetReason; forwards to `sbi_rt::system_reset(Shutdown, NoReason)` unconditionally (C-25 — no print; the guest emits the aggregator sentinel itself before calling SRST).
- `time.rs`: `set_timer(a0)` writes `vstimecmp`; single-line dispatch.
- `ipi.rs`, `rfence.rs`, `hsm.rs`: per spec, single-hart; rfence executes local fences via inline asm with explicit `.4byte` encodings for `hfence.{gvma,vvma}` and `fence.i` for FID 0.
- `dbcn.rs`: console_write loops byte-by-byte through `mm::gpa_to_hpa` + `sbi_rt::legacy::console_putchar`; on `Err(_)` returns `INVALID_PARAM` with bytes-written-so-far in `value`. console_write_byte forwards a0; console_read returns (0, 0).
- `legacy_set_timer.rs`: EID 0x00 → `sbi::time::set_timer(args[0])`.
- `legacy_console_putchar.rs`: EID 0x01 → `sbi_rt::legacy::console_putchar(args[0] & 0xff)`.
- Gate after each module: `make clippy && make test`.

[**Phase 4 — sbi-tests suite with isolated-QEMU aggregator**]

- Mirror `xkernels/tests/am-tests/` structure under `xkernels/tests/sbi-tests/`.
- `Makefile`: `ALL = base time dbcn ipi rfence hsm srst` (srst LAST per C-33); aggregator's per-test rule boots its own QEMU lifecycle. Build refuses unless `PLATFORM=xvisor-guest` (C-28).
- `include/sbi.h`: inline `sbi_ecall(eid, fid, a0..a5) -> SbiRet` via `__asm__ volatile`.
- Per-test `src/<eid>.c`: invokes representative calls, asserts SbiRet via if-print, prints HIT GOOD/BAD TRAP.
- `src/rfence.c`: one ecall per FID 0..6 in FID order per C-34.
- `src/time.c`: read `time`, `set_timer(time + interval)`, bounded spin (`SPIN_MAX` iterations); HIT BAD TRAP if deadline not reached, HIT GOOD TRAP otherwise.
- Gate: `make PLATFORM=xvisor-guest -C xkernels/tests/sbi-tests run` exits 0 (V-IT-1).

[**Phase 5 — Cross-suite regression**]

- Build xvisor: `make fmt && make clippy && make build`.
- Run xkernels suites under `PLATFORM=xvisor-guest`: `am-tests, alu-tests, cpu-tests, cpu-tests-rs, sbi-tests`.
- Drive V-IT-4 manually: `make run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'` should panic with the Sstc-required message.
- Verify the miss printer fires for any new (EID, FID) seen during runs (eyeball the captured stdout).
- Gate: V-IT-2, V-IT-3 pass.

---

## Trade-offs

- T-1: **Per-EID file split vs flat match** — chose split because each EID has its own spec-citation doc block, and the shape scales to P5+ extensions (PMU, NACL) without `mod.rs` exceeding framework C-18's effective length budget. Each per-EID file owns its `EID` constant as the single source of truth, re-exported by `mod.rs` for outer-match and `base::probe_extension` callers; no shared table needed.
- T-2: **Sstc required vs probe-and-fallback** — chose required because the legacy fallback path is ~3x the code surface (host `set_timer` + `hvip.VSTIP` injection plumbing + state machine tracking guest pending timer). Cost: panic at boot if `henvcfg.STCE` is RO-0 (e.g., `-cpu rv64,sstc=false`). Benefit: zero VM-exits per guest timer tick; matches QEMU virt 8.1+ default.
- T-3a: **DBCN G-stage walk vs identity-map shortcut** — chose explicit walk because GPA=HPA holds only over the 8 MiB guest RAM window; an out-of-window GPA must return INVALID_PARAM rather than read host memory.
- T-3b: **Per-byte walk vs page-batched walk** — chose per-byte for simplicity now; per-page batching (one walk per 4 KiB page boundary, then sequential reads within the page) is a future optimization. Linux dmesg traffic will surface this cost in P5; documenting it explicitly so the next iteration knows where to look.
- T-4: **DBCN `console_read` always 0 vs implement input** — chose 0 because Linux's hvc gracefully polls; wiring QEMU UART input requires a `console_getchar` host SBI call plus a poll-vs-block decision out of scope here.
- T-5: **Miss printer: fixed-cap dedup + overflow line vs unbounded log** — chose 16-pair cap with one-shot overflow line so a 17th distinct pair surfaces visibly without unbounded `.bss` growth. The PRD frames this whole feature around "missing diagnostic costs a half-hour"; the overflow line preserves the loud-failure property while keeping memory bounded.
- T-6: **RFENCE single-hart local-fence vs no-op** — chose local-fence because correctness matters: a guest that requested `sfence.vma` after a `satp` write must observe the fence locally. Cost: every RFENCE call issues a real fence. Benefit: defensible correctness for single-hart guests today, generalisable to multi-hart later.
- T-7: **HSM `hart_start(0,_,_)` → ALREADY_AVAILABLE vs INVALID_PARAM** — spec text "Hart was previously in stopped state" implies SUCCESS means transition-from-STOPPED. Hart 0 is STARTED at boot, so ALREADY_AVAILABLE is the spec-correct return.
- T-8: **`base.impl_id = 2` (Xvisor) vs 0 (BBL)** — spec's SBI Implementation IDs table reserves ID 2 for Xvisor. Returning 2 lets Linux's quirk tables (if any future quirks land) identify us specifically vs shadowing boot-loader behaviour.
- T-9: **Sstc precondition in `hext::init` vs `sbi::time::init`** — chose `hext::init` so the panic fires unconditionally at boot (hext SPEC C-1: "runs before `rust_main`"). A lazy probe in `sbi::time::init` would tolerate Sstc-absent hosts that never call `set_timer`, but obscures the failure for the common case. Research/A_sstc.md §11 documents the fail-at-boot pattern; we follow it.
- T-10: **`gpa_to_hpa` returns `Result` vs `Option`** — chose typed `Result<usize, GpaWalkError>` so future extensions (e.g. PMU, NACL) can map `WriteDenied`→`SBI_ERR_DENIED` distinct from `Unmapped`→`SBI_ERR_INVALID_PARAM`. DBCN's caller collapses both `Err` arms to `INVALID_PARAM`, so externally observable behaviour is unchanged; one enum + four lines of code now beats an API break later.

---

## Validation

[**Unit Tests**]

- V-UT-1: `sbi::miss` invoked twice with same `(eid, fid)` prints exactly once; `MISSES.len` increments to 1 then stays.
- V-UT-2: `sbi::miss` returns `(SBI_ERR_NOT_SUPPORTED, 0)` regardless of dedup state.
- V-UT-3: `sbi::base::probe_extension(0x10)` returns `(0, 1)`; `probe_extension(0xDEAD)` returns `(0, 0)`.
- V-UT-4: `sbi::base::get_impl_id` returns `(0, 2)`.
- V-UT-5: `sbi::base::get_spec_version` returns `(0, 0x0200_0000)`.
- V-UT-6: `sbi::hsm::dispatch(2, [0, ..])` (hart_get_status, hart 0) returns `(0, 0)` (STARTED).
- V-UT-7: `sbi::hsm::dispatch(0, [0, ..])` (hart_start, hart 0) returns `(-6, _)` (ALREADY_AVAILABLE).
- V-UT-8: `sbi::hsm::dispatch(0, [1, ..])` returns `(-3, _)` (INVALID_PARAM).
- V-UT-9: `sbi::dbcn::dispatch(0, [0, addr, 0, ..])` (num_bytes=0) returns `(0, 0)` without touching addr.
- V-UT-10: `sbi::dbcn::dispatch(0, [1, addr, 1, ..])` (a2 != 0) returns `(-1, 0)` (SBI_ERR_FAILED).
- V-UT-11: `sbi::srst::ResetType::Shutdown as u32 == 0`; `ResetReason::NoReason as u32 == 0`.
- V-UT-12: Push 16 distinct misses then a 17th; assert the "miss tracker full" overflow line fires exactly once on the 16-th distinct miss and the 17th is silent. All return `(SBI_ERR_NOT_SUPPORTED, 0)`.

[**Integration Tests**]

- V-IT-1: `make -C xkernels/tests/sbi-tests PLATFORM=xvisor-guest run` exits 0; aggregator greps "HIT GOOD TRAP" in every per-test run-log; each test boots its own QEMU lifecycle per C-33.
- V-IT-2: `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest run` still passes the in-scope subset (regression of guest SPEC G-4).
- V-IT-3: `make -C xkernels/tests/{alu-tests,cpu-tests,cpu-tests-rs} PLATFORM=xvisor-guest run` still passes (regression).
- V-IT-4: `make run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'` — xvisor panics with `"xvisor requires Sstc (henvcfg.STCE writable)"`. C-31 declares the knob; C-13 declares the panic.
- V-IT-5: `time` test in sbi-tests reads `time` CSR, calls `set_timer(time + interval)`, spins bounded by `SPIN_MAX` iterations; prints `HIT GOOD TRAP` if deadline reached, `HIT BAD TRAP: Sstc deadline not reached after SPIN_MAX iterations` otherwise (no infinite hang).
- V-IT-6: Negative test for C-33: a Makefile variant that orders `srst` first (e.g. `ALL = srst base ...`) must cause the aggregator to fail (every subsequent test missing its run-log). Validated by inspecting the rule structure, not by routinely running the broken variant.

[**Failure / Robustness**]

- V-F-1: DBCN console_write with `a1` pointing at an unmapped GPA (e.g., `0x9000_0000`) returns `(SBI_ERR_INVALID_PARAM, 0)`; `mm::gpa_to_hpa` returns `Err(Unmapped)`; no host-memory read occurs.
- V-F-2: 17th distinct miss (overflowing the 16-slot tracker) returns NOT_SUPPORTED silently; the overflow-announce line fired exactly once on the 16th miss (covered by V-UT-12).
- V-F-3: SBI call with `a7 = 0xFFFF_FFFF` (impossible EID) reaches the miss path and returns NOT_SUPPORTED.
- V-F-4: `time` test's bounded spin exhausts `SPIN_MAX` iterations without `time >= deadline`; prints `HIT BAD TRAP: Sstc deadline not reached after SPIN_MAX iterations` and exits cleanly (test fails; no hang).

[**Edge Cases**]

- V-E-1: `dbcn.console_write` with `num_bytes == 0` returns `(0, 0)` without validating `a1` (early return; matches OpenSBI).
- V-E-2: `dbcn.console_write_byte` with `a0 = 0x1FF` masks to `0xFF` and forwards.
- V-E-3: `rfence` FID == 7 (out of spec range) hits the miss path.
- V-E-4: `base` FID == 7 (just past 0..6) hits the miss path.
- V-E-5: `time::set_timer(u64::MAX)` (spec-supported sentinel for "infinitely far future") writes `vstimecmp = u64::MAX`; VSTIP never fires.

[**Acceptance Mapping**]

| Goal / Constraint | Validation                                  |
|-------------------|---------------------------------------------|
| G-1               | V-IT-1, V-UT-3 .. V-UT-10                   |
| G-2               | V-IT-4, V-IT-5, V-F-4                       |
| G-3               | V-UT-1, V-UT-2, V-UT-12, V-F-2, V-F-3       |
| G-4               | V-IT-1, V-IT-6                              |
| G-5               | V-IT-2, V-IT-3                              |
| C-1               | code review (mod.rs structure)              |
| C-2               | V-UT-1 (sepc advance follows miss path)     |
| C-3               | V-UT-1, V-UT-12, V-F-2                      |
| C-4               | V-UT-2, V-F-3                               |
| C-5–C-9           | V-UT-3, V-UT-4, V-UT-5; V-E-4 (miss for 7)  |
| C-10, C-11        | V-IT-5                                       |
| C-12              | V-IT-2 (existing guests use putchar)        |
| C-13              | V-IT-4                                      |
| C-14              | V-E-3 (analogue: dbcn FID >= 3 also misses) |
| C-15              | V-E-2                                       |
| C-16              | V-UT-10                                     |
| C-17              | V-F-1                                       |
| C-18              | V-IT-1 (dbcn test exercises read)           |
| C-19              | V-IT-1 (ipi test)                           |
| C-20              | V-IT-1 (rfence test) + C-34 enforcement    |
| C-21–C-23         | V-UT-6, V-UT-7, V-UT-8                      |
| C-24, C-25        | V-IT-1 (srst test, last)                    |
| C-26              | V-F-1 (drives the walk's Err branch)        |
| C-27              | code review (file list, SPEC CHANGELOG)     |
| C-28              | V-IT-1 (suite refuses to build under xemu)  |
| C-29              | V-IT-1 (aggregator grep)                    |
| C-30              | `make clippy` (-D missing-docs)             |
| C-31              | V-IT-4                                      |
| C-32              | `make clippy` passes (static_mut_refs clean) + code review |
| C-33              | V-IT-1 + V-IT-6                            |
| C-34              | V-IT-1 (rfence.c exercises each FID)        |
