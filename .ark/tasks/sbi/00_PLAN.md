# `sbi` PLAN 00

> Status: Draft
> Feature: `sbi`
> Iteration: `00`
> Owner: Executor
> Depends on:
> - Previous Plan: none
> - Review: none

---

## Summary

Formalise xvisor's SBI v2.0 shim by splitting `sbi/mod.rs` into one
file per extension (`base`, `time`, `dbcn`, `ipi`, `rfence`, `hsm`,
`srst`, `legacy`) and expanding the surface from 5 EIDs to the full
v2.0 set Linux's early boot expects. Switch the Time extension to
Sstc-backed `vstimecmp` (panic at boot if `henvcfg.STCE` cannot be
set). Add a `print_line`-backed unhandled-`(EID, FID)` diagnostic so
P5's missing-call story has a single, finite signal. Ship a new
`xkernels/tests/sbi-tests/` C suite that exercises every extension and
runs only under `PLATFORM=xvisor-guest`.

## Log `None in 00_PLAN`

---

## Spec

[**Goals**]

- G-1: xvisor services SBI v2.0 BASE / TIME / IPI / RFENCE / HSM / SRST / DBCN.
- G-2: `time::set_timer` writes `vstimecmp` directly via Sstc.
- G-3: Unhandled `(EID, FID)` pairs print exactly once via `print_line`.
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
│   └── mm/mod.rs                 + gpa_to_hpa(gpa, need_write) -> Option<usize>
└── sbi/
    ├── mod.rs                    outer EID match; sepc advance; unhandled-(EID,FID) print_line
    ├── base.rs                   EID 0x10  — spec_version, impl_id=2, probe_extension, m{vendor,arch,imp}id
    ├── time.rs                   EID 0x54494D45 FID 0 — set_timer via vstimecmp (Sstc)
    ├── dbcn.rs                   EID 0x4442434E — console_write / console_read / console_write_byte
    ├── ipi.rs                    EID 0x735049 FID 0 — send_ipi (single-hart no-op)
    ├── rfence.rs                 EID 0x52464E43 FID 0..6 — single-hart local fence
    ├── hsm.rs                    EID 0x48534D — hart_start/stop/get_status/suspend
    ├── srst.rs                   EID 0x53525354 FID 0 — typed reset_type/reset_reason
    └── legacy.rs                 EID 0x00 set_timer + EID 0x01 console_putchar

xkernels/tests/sbi-tests/         NEW C suite, mirrors am-tests layout
├── Makefile                      ALL = base time dbcn ipi rfence hsm srst
├── include/sbi.h                 inline sbi_ecall<N>() helpers + EID/FID constants
├── src/base.c                    probe_extension every supported EID; assert spec_version=v2.0
├── src/time.c                    set_timer(time + 1ms); spin until timer fires
├── src/dbcn.c                    console_write a buffer; console_write_byte single char
├── src/ipi.c                     send_ipi(0,0); assert SUCCESS
├── src/rfence.c                  remote_sfence_vma(0,0,0,0); assert SUCCESS for each FID
├── src/hsm.c                     hart_get_status(0) == STARTED; hart_start(0,_,_) == ALREADY_AVAILABLE
└── src/srst.c                    LAST test — issues SBI_SRST shutdown; never returns
```

[**Data Structure**]

```rust
// xvisor/src/sbi/mod.rs

/// One-shot diagnostic gate so each (EID, FID) miss prints exactly once.
/// Fixed-capacity array in .bss; lookup is linear (the unhandled set is
/// finite and small in practice — under 16 distinct pairs).
struct MissTracker { seen: [(usize, usize); 16], len: usize }
static mut MISSES: MissTracker = MissTracker { seen: [(0, 0); 16], len: 0 };

// xvisor/src/sbi/srst.rs

#[repr(u32)]
pub enum ResetType   { Shutdown = 0, ColdReboot = 1, WarmReboot = 2 }

#[repr(u32)]
pub enum ResetReason { NoReason = 0, SystemFailure = 1 }
```

[**API Surface**]

```rust
// xvisor/src/sbi/mod.rs  (existing)
pub fn dispatch_frame(frame: &mut TrapFrame, eid: usize, fid: usize);

// xvisor/src/sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy}.rs
// Every per-EID module exposes one function:
pub fn dispatch(fid: usize, args: [usize; 6]) -> (usize, usize);
//                                                 ^^^^^  ^^^^^
//                                                 error  value

// xvisor/src/hal/arch/riscv/csr.rs  (additions)
pub unsafe fn write_henvcfg(v: usize);
pub unsafe fn read_henvcfg() -> usize;
pub unsafe fn write_vstimecmp(v: usize);

// xvisor/src/hal/arch/riscv/mm/mod.rs  (addition)
/// Translate a guest physical address to its host physical address by
/// walking the currently-published G-stage table. Returns `None` if the
/// GPA does not map, or if `need_write` is true and the leaf lacks W.
/// Pure read; safe to call from any HS-mode context after `mm::install`.
pub fn gpa_to_hpa(gpa: usize, need_write: bool) -> Option<usize>;
```

[**Constraints**]

- C-1: `sbi/mod.rs` performs an outer match on EID only; each arm delegates to a per-EID `dispatch(fid, args)` in its module.
- C-2: `sbi/mod.rs::dispatch_frame` advances `frame.sepc` by 4 after every dispatch, including misses.
- C-3: Every unhandled `(EID, FID)` pair prints `xvisor: sbi miss eid=0x{:x} fid=0x{:x}` via `print_line` at most once per pair per boot; subsequent occurrences are silent.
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
- C-17: `dbcn.console_write` translates `a1 + offset` via `mm::gpa_to_hpa(.., false)` for each byte in `[0, a0)`; first unmapped GPA returns `SbiRet { error: SBI_ERR_INVALID_PARAM, value: bytes_written_so_far }`.
- C-18: `dbcn.console_read` (FID 1) accepts the same arg shape as `console_write` but always returns `SbiRet { error: 0, value: 0 }` (input not wired; NG-2).
- C-19: `sbi::ipi::dispatch` services FID 0 of EID `0x735049`; ignores `a0`/`a1` and returns `SbiRet { error: 0, value: 0 }` (single-hart NG-3).
- C-20: `sbi::rfence::dispatch` services FIDs 0..6 of EID `0x52464E43`; ignores `a0`/`a1` (hart_mask/base) per NG-3; FID 0 issues local `fence.i`; FIDs 1/2 issue local `sfence.vma`; FIDs 3/4 issue local `hfence.gvma` (`.4byte 0x6200_0073`); FIDs 5/6 issue local `hfence.vvma` (`.4byte 0x2200_0073`).
- C-21: `sbi::hsm::dispatch` services FIDs 0..3 of EID `0x48534D`; `hart_get_status` returns `SbiRet { error: 0, value: 0 (STARTED) }` for `a0 == 0`, `SBI_ERR_INVALID_PARAM` otherwise.
- C-22: `hsm.hart_start` (FID 0) returns `SBI_ERR_ALREADY_AVAILABLE (-6)` for `a0 == 0` and `SBI_ERR_INVALID_PARAM (-3)` otherwise.
- C-23: `hsm.hart_stop` and `hsm.hart_suspend` (FIDs 1, 3) return `SBI_ERR_NOT_SUPPORTED (-2)`.
- C-24: `sbi::srst::dispatch` services FID 0 of EID `0x53525354`; calls `sbi_rt::system_reset(Shutdown, NoReason)` regardless of `a0`/`a1` (controlled environment); never returns.
- C-25: `sbi::srst::dispatch` emits `print_line("HIT GOOD TRAP")` for `(a0, a1) == (0, 0)` else `"HIT BAD TRAP"` before forwarding (preserves am-tests aggregator contract from guest SPEC C-19 lineage).
- C-26: `mm::gpa_to_hpa(gpa, need_write)` walks the published Sv39x4 table rooted at `hgatp`; returns `None` if any walk step is invalid, the leaf is unmapped, or `need_write && !leaf.flags.W`; returns `Some(hpa)` otherwise.
- C-27: New unsafe blocks live under `xvisor/src/sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy}.rs` and `xvisor/src/hal/arch/riscv/mm/mod.rs::gpa_to_hpa`; framework SPEC C-16, hext SPEC CSR allowlist, and mm SPEC C-14 are extended (see CHANGELOG).
- C-28: `xkernels/tests/sbi-tests/` builds only under `PLATFORM=xvisor-guest`; the suite's `Makefile` errors if `PLATFORM != xvisor-guest`.
- C-29: Every test in `xkernels/tests/sbi-tests/src/*.c` prints `HIT GOOD TRAP` on success and `HIT BAD TRAP` on failure (matches the am-tests aggregator's grep contract).
- C-30: Every new `pub` item carries a `///` doc comment (framework SPEC C-18 enforces at build time).

[**CHANGELOG**]

- `2026-05-26` `sbi`: guest SPEC C-16, C-17, C-18, C-23, C-24 are superseded. The 5-EID surface defined by guest C-16 expands to the 9-EID set in this PLAN's C-9 (BASE + TIME + DBCN + IPI + RFENCE + HSM + SRST + legacy x2). `time::set_timer` writes `vstimecmp` directly (Sstc) instead of forwarding to `sbi_rt::set_timer` (guest C-18). The unhandled-EID path prints the miss in addition to returning NOT_SUPPORTED (guest C-24).
- `2026-05-26` `sbi`: hext SPEC CSR allowlist extends with `henvcfg` (CSR 0x60A) and `vstimecmp` (CSR 0x24D). `hext::init` gains a Sstc precondition check that panics if `henvcfg.STCE` is not writable.
- `2026-05-26` `sbi`: mm SPEC C-14's unsafe-block scope extends with `mm::gpa_to_hpa`. The new helper walks the published Sv39x4 table; it is the first non-build-time consumer of the G-stage walk machinery.
- `2026-05-26` `sbi`: framework SPEC C-16's unsafe-block allowlist extends with `xvisor/src/sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy}.rs` (CSR writes for time path; raw GPA reads for DBCN).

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

1. Unknown EID OR unknown FID within a known EID → `sbi::mod::miss(eid, fid)`.
2. `miss` checks `MISSES.seen[..len]`; if absent, appends and prints `xvisor: sbi miss eid=0x{:x} fid=0x{:x}`; returns `(SBI_ERR_NOT_SUPPORTED, 0)`.
3. If `MISSES.len == 16`, the printer drops the print (silent) but still returns NOT_SUPPORTED.
4. `dbcn.console_write` with unmapped GPA: returns `(SBI_ERR_INVALID_PARAM, bytes_written_so_far)` — caller may retry from offset.
5. Sstc unavailable at boot: `hext::init` panics with the diagnostic string; xvisor never enters VS-mode.

[**State Transitions**]

- `MissTracker.len` is monotonically non-decreasing; bounded at 16.
- `henvcfg.STCE` is set once at boot and never cleared.
- `vstimecmp` is written by guest `set_timer` calls; xvisor never reads it (write-only from xvisor's perspective).

---

## Implementation

[**Phase 1 — CSR & mm primitives**]

- `xvisor/src/hal/arch/riscv/csr.rs`: add `write_henvcfg` (CSR 0x60A), `read_henvcfg` (0x60A), `write_vstimecmp` (0x24D). All `unsafe`. Doc-comments cite Sstc PDF for `vstimecmp` and priv-spec hypervisor chapter for `henvcfg`.
- `xvisor/src/hal/arch/riscv/hext/mod.rs::init`: after existing CSR sequence, OR-in `1 << 63` into `henvcfg`, read back, panic on miss (C-13).
- `xvisor/src/hal/arch/riscv/mm/mod.rs`: implement `pub fn gpa_to_hpa(gpa, need_write) -> Option<usize>`. Walks the published table via the existing `mm::table()` accessor; three levels for Sv39x4.
- Gate: `make fmt && make clippy && make test` in `xvisor/`.

[**Phase 2 — sbi/ module split**]

- Create `xvisor/src/sbi/{base,time,dbcn,ipi,rfence,hsm,srst,legacy}.rs`. Each file exposes exactly one `pub fn dispatch(fid: usize, args: [usize; 6]) -> (usize, usize)`.
- Rewrite `xvisor/src/sbi/mod.rs`:
  - Outer match on `eid` only.
  - Each known-EID arm calls `<module>::dispatch(fid, args)`.
  - Fall-through to `miss(eid, fid)`.
  - `miss` updates `MISSES` and prints once per unique pair.
- Move EID values, error codes, FID constants, and HSM state values into per-EID modules; `mod.rs` only references EID constants for the outer match.
- Gate: `make fmt && make clippy && make test` in `xvisor/`.

[**Phase 3 — Per-EID logic**]

Order: base → srst (preserves shipped behaviour) → time → ipi → rfence → hsm → dbcn → legacy.

- `base.rs`: spec_version 0x0200_0000, impl_id=2 (Xvisor), probe_extension over the 9 EIDs in C-9.
- `srst.rs`: typed enums for ResetType/ResetReason; forwards to `sbi_rt::system_reset`; print HIT GOOD/BAD TRAP per C-25.
- `time.rs`: `set_timer(a0)` writes `vstimecmp`; single-line dispatch.
- `ipi.rs`, `rfence.rs`, `hsm.rs`: per spec, single-hart; rfence executes local fences via inline asm with explicit `.4byte` encodings for `hfence.{gvma,vvma}`.
- `dbcn.rs`: console_write loops byte-by-byte through `mm::gpa_to_hpa` + `sbi_rt::legacy::console_putchar`; console_write_byte forwards a0; console_read returns (0, 0).
- `legacy.rs`: EID 0x00 set_timer → `sbi::time::set_timer(args[0])`; EID 0x01 console_putchar → `sbi_rt::legacy::console_putchar(args[0] & 0xff)`.
- Gate after each module: `make clippy && make test`.

[**Phase 4 — sbi-tests suite**]

- Mirror `xkernels/tests/am-tests/` structure under `xkernels/tests/sbi-tests/`.
- `Makefile`: `ALL = base time dbcn ipi rfence hsm srst`; aggregator greps for "HIT GOOD TRAP". Build refuses unless `PLATFORM=xvisor-guest` (C-28).
- `include/sbi.h`: inline `sbi_ecall(eid, fid, a0..a5) -> SbiRet` via `__asm__ volatile`.
- Per-test `src/<eid>.c`: invokes representative calls, asserts SbiRet via if-print, prints HIT GOOD/BAD TRAP.
- Gate: `make PLATFORM=xvisor-guest -C xkernels/tests/sbi-tests run` exits 0 (V-IT-1).

[**Phase 5 — Cross-suite regression**]

- Build xvisor: `make fmt && make clippy && make build`.
- Run xkernels suites under `PLATFORM=xvisor-guest`: `am-tests, alu-tests, cpu-tests, cpu-tests-rs, sbi-tests`.
- Verify the miss printer fires for any new (EID, FID) seen during runs (eyeball the captured stdout).
- Gate: V-IT-2, V-IT-3 pass.

---

## Trade-offs

- T-1: **Per-EID file split vs flat match** — chose split because each EID has its own spec-citation doc block, and the shape scales to P5+ extensions (PMU, NACL) without `mod.rs` exceeding framework C-18's effective length budget. Cost: 8 small files vs 1 medium. Benefit: per-EID files keep constants and dispatchers co-located; review diff is a single file per extension.
- T-2: **Sstc required vs probe-and-fallback** — chose required because the legacy fallback path is ~3x the code surface (host `set_timer` + `hvip.VSTIP` injection plumbing + state machine tracking guest pending timer). Cost: panic at boot if `henvcfg.STCE` is RO-0 (e.g., `-cpu rv64,sstc=false`). Benefit: zero VM-exits per guest timer tick; matches QEMU virt 8.1+ default.
- T-3: **DBCN G-stage walk vs identity-map shortcut** — chose explicit walk because GPA=HPA holds only over the 8 MiB guest RAM window; an out-of-window GPA must return INVALID_PARAM rather than read host memory. Walk cost is per-byte (acceptable for printf-rate workloads); per-page batching is a future optimization.
- T-4: **DBCN `console_read` always 0 vs implement input** — chose 0 because Linux's hvc gracefully polls; wiring QEMU UART input requires a `console_getchar` host SBI call plus a poll-vs-block decision that's out of scope here.
- T-5: **Miss printer: fixed-cap dedup vs unbounded log** — chose 16-pair cap because steady-state guests emit a finite, small set of distinct misses (Linux probes maybe 5-10 unknown EIDs); unbounded would risk slow growth in long-running tests. Cap can be raised if observed misses exceed it.
- T-6: **RFENCE single-hart local-fence vs no-op** — chose local-fence because correctness matters: a guest that requested `sfence.vma` after a `satp` write must observe the fence locally. Cost: every RFENCE call issues a real fence. Benefit: defensible correctness for single-hart guests today, generalisable to multi-hart later.
- T-7: **HSM `hart_start(0,_,_)` → ALREADY_AVAILABLE vs INVALID_PARAM** — spec text "Hart was previously in stopped state" implies SUCCESS means transition-from-STOPPED. Hart 0 is STARTED at boot, so ALREADY_AVAILABLE is the spec-correct return.
- T-8: **`base.impl_id = 2` (Xvisor) vs 0 (BBL)** — spec's SBI Implementation IDs table reserves ID 2 for Xvisor. Returning 2 lets Linux's quirk tables (if any future quirks land) identify us specifically, vs returning 0 (BBL) which would shadow boot-loader behaviour.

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

[**Integration Tests**]

- V-IT-1: `make -C xkernels/tests/sbi-tests PLATFORM=xvisor-guest run` exits 0; aggregator greps "HIT GOOD TRAP" in every test's output.
- V-IT-2: `make -C xkernels/tests/am-tests PLATFORM=xvisor-guest run` still passes the in-scope subset (regression of guest SPEC G-4).
- V-IT-3: `make -C xkernels/tests/{alu-tests,cpu-tests,cpu-tests-rs} PLATFORM=xvisor-guest run` still passes (regression).
- V-IT-4: Boot with `-cpu rv64,sstc=false`: xvisor panics with `"xvisor requires Sstc (henvcfg.STCE writable)"`. Drive via `make run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'` (Makefile gains optional `X_QEMU_EXTRA` passthrough).
- V-IT-5: `time` test in sbi-tests reads `time` CSR, calls `set_timer(time + interval)`, spins until `time >= deadline`. Without Sstc this would loop forever; with Sstc the deadline is hit and the test passes within timeout.

[**Failure / Robustness**]

- V-F-1: DBCN console_write with `a1` pointing at an unmapped GPA (e.g., `0x9000_0000`) returns `(SBI_ERR_INVALID_PARAM, 0)`; no host-memory read occurs.
- V-F-2: 17th distinct miss (overflowing the 16-slot tracker) returns NOT_SUPPORTED silently (no panic, no crash).
- V-F-3: SBI call with `a7 = 0xFFFF_FFFF` (impossible EID) reaches the miss path and returns NOT_SUPPORTED.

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
| G-2               | V-IT-4, V-IT-5                              |
| G-3               | V-UT-1, V-UT-2, V-F-2, V-F-3                |
| G-4               | V-IT-1                                      |
| G-5               | V-IT-2, V-IT-3                              |
| C-1               | code review (mod.rs structure)              |
| C-2               | V-UT-1 (sepc advance follows miss path)     |
| C-3               | V-UT-1, V-F-2                               |
| C-4               | V-UT-2, V-F-3                               |
| C-5–C-9           | V-UT-3, V-UT-4, V-UT-5; V-E-4 (miss for 7)  |
| C-10, C-11        | V-IT-5                                      |
| C-12              | V-IT-2 (existing guests use putchar)        |
| C-13              | V-IT-4                                      |
| C-14              | V-E-3 (analogue: dbcn FID >= 3 also misses) |
| C-15              | V-E-2                                       |
| C-16              | V-UT-10                                     |
| C-17              | V-F-1                                       |
| C-18              | V-IT-1 (dbcn test exercises read)           |
| C-19              | V-IT-1 (ipi test)                           |
| C-20              | V-IT-1 (rfence test)                        |
| C-21–C-23         | V-UT-6, V-UT-7, V-UT-8                      |
| C-24, C-25        | V-IT-1 (srst test, last)                    |
| C-26              | V-F-1 (drives the walk's None branch)       |
| C-27              | code review (file list, SPEC CHANGELOG)     |
| C-28              | V-IT-1 (suite refuses to build under xemu)  |
| C-29              | V-IT-1 (aggregator grep)                    |
| C-30              | `make clippy` (-D missing-docs)             |
