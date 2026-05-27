# `sbi` PRD

---

[**What**]

Formalise xvisor's SBI v2.0 shim. Replace the current ad-hoc 5-EID match
in `xvisor/src/sbi/mod.rs` with a per-EID module split serving the full
v2.0 surface Linux's early boot expects: **Base**, **Time (Sstc-backed
`vstimecmp`)**, **IPI**, **RFENCE**, **HSM**, **SRST**, **DBCN**, plus
the legacy `console_putchar` / `set_timer` retained for backward
compatibility with shipped xkernels guests. Add an
`xkernels/tests/sbi-tests/` C suite that exercises each extension and
runs only under `PLATFORM=xvisor-guest`.

[**Why**]

P3 shipped the VS-mode entry pipe and proved xvisor can host a guest.
The 5-EID match that got us there is a wallpapered prototype: a single
~50-line function in `sbi/mod.rs` with no per-EID separation, no
unhandled-call diagnostic, no Sstc, and no DBCN. Every later roadmap
phase consumes this surface:

- **P5 Linux to early-printk** probes Base/Time/HSM/DBCN immediately at
  boot. A single missing FID becomes a silent NOT_SUPPORTED, a kernel
  panic ten instructions later, and a half-hour of bisecting which call
  was the actual offender. The roadmap explicitly calls out the
  remediation: *"add a printer in the SBI dispatch path for every
  unhandled (EID, FID) — the unknowns are exactly what P5 needs to
  handle before Linux gets further."*
- **Sstc** moves the guest timer from trap-and-emulate (current legacy
  path: ecall → host `set_timer` → wait for host timer → inject VSTIP)
  to a direct hardware path (guest writes `stimecmp` → CPU services
  from `vstimecmp` with no HS-mode involvement). Without Sstc, every
  Linux timer tick is a VM-exit.
- **DBCN** is the modern console ABI; Linux's `hvc_riscv_sbi` prefers
  it over legacy putchar. Implementing it now closes the gap that would
  otherwise cap P5's printk surface at one-byte-per-ecall.
- **HSM** is probed by Linux even on single-hart systems; an
  UNSUPPORTED return causes Linux to skip CPU bring-up and never log a
  diagnostic, leaving us debugging *the absence* of error messages.

Bundling **all four families** (BASE+TIME+IPI+RFENCE+HSM+SRST+DBCN +
legacy) into one task because the per-EID file split and the unhandled-
(EID,FID) printer are cross-cutting: split landings would either leave
the printer enabled on a partial surface (noisy false positives) or
gate it behind a feature flag that nobody flips. Bundling the
`xkernels/tests/sbi-tests/` suite because the same printer that
diagnoses unknown EIDs is what the C tests assert against — without the
suite, the surface is exercised only by Linux (P5) and benchmarks
(P4.5), both of which are downstream tasks.

The Sstc choice (require unconditionally; panic at boot if
`menvcfg.STCE = 0`) reflects a controlled environment: we run on
QEMU virt with a known OpenSBI handoff, not on heterogeneous silicon.
Defensive fallback (probe + legacy) would double the timer path's code
surface for a portability story we don't have a customer for.

[**Outcome**]

- `xvisor/src/sbi/` is split into one file per extension:
  `{mod, base, time, dbcn, ipi, rfence, hsm, srst, legacy}.rs`.
  `mod.rs` owns only the outer EID dispatch, `sepc` advance, and
  unhandled-`(EID, FID)` `print_line` diagnostic. Each per-EID file
  owns its own (FID, args) inner match and primary-source-citation
  doc-comments.
- **Base** services FIDs 0..6 of EID `0x10`:
  `get_spec_version → 0x02000000`, `get_impl_id → 0` (per SBI v2.0
  ID 0 reserved for "Berkeley Boot Loader" — we identify as a custom
  impl by returning 0 and letting Linux fall through),
  `get_impl_version → 0`, `probe_extension` returns 1 for every EID
  we serve and 0 otherwise, `get_{mvendorid, marchid, mimpid}` return 0.
- **Time** (EID `0x54494D45`, FID 0) writes `vstimecmp` directly via
  Sstc. `htimedelta = 0` is reaffirmed by `time::set_timer` so the
  guest's view of `time` matches the host. The legacy `set_timer`
  (EID `0x00`) is delegated to the Time extension internally — same
  hardware path, same effect; guests calling either get Sstc behaviour.
- **DBCN** (EID `0x4442434E`) services FID 0/1/2:
  - `console_write(num_bytes, base_addr_lo, base_addr_hi)`: assemble
    GPA from lo/hi, walk G-stage page-by-page, write bytes through the
    host SBI's putchar. Return `SbiRet { error: SUCCESS, value: bytes_written }`.
  - `console_read`: same G-stage walk; returns SUCCESS+0 since the
    QEMU UART input path is not wired up (Linux gracefully falls back).
  - `console_write_byte(byte)`: single-char, no buffer walk. Forwards
    to host SBI putchar.
- **IPI** (EID `0x735049`, FID 0) is a single-hart no-op:
  hart_mask is ignored, `SbiRet { error: SUCCESS, value: 0 }`.
- **RFENCE** (EID `0x52464E43`) services FID 0 (`remote_sfence_vma`),
  FID 1 (`remote_sfence_vma_asid`), FID 2 (`remote_hfence_gvma_vmid`),
  FID 3 (`remote_hfence_gvma`), FID 4 (`remote_hfence_vvma_asid`),
  FID 5 (`remote_hfence_vvma`). Single-hart: hart_mask ignored;
  every call executes the local fence via inline asm (`hfence.vvma`
  encoded `.4byte 0x22000073`; `hfence.gvma` encoded `.4byte
  0x62000073`, already in mm). Return SUCCESS+0.
- **HSM** (EID `0x48534D`) services FID 0 (`hart_start`), FID 1
  (`hart_stop`), FID 2 (`hart_get_status`), FID 3 (`hart_suspend`):
  hart 0 returns STARTED for `hart_get_status`; `hart_start`
  returns ALREADY_AVAILABLE; `hart_stop`/`hart_suspend` return
  NOT_SUPPORTED. Probe returns 1.
- **SRST** (EID `0x53525354`) FID 0 (`system_reset`) keeps the
  existing forward-to-host-SBI semantics but is now a typed module
  with the v2.0 `reset_type`/`reset_reason` enum surface exposed via
  named constants. `HIT GOOD TRAP`/`HIT BAD TRAP` print preserved.
- **Sstc precondition**: `hal/arch/riscv/hext/mod.rs::init` reads
  `menvcfg` and panics with
  `"xvisor requires Sstc (menvcfg.STCE=1); host SBI did not enable it"`
  if `menvcfg.STCE == 0`. `henvcfg.STCE` is set to 1 during the same
  init so VS-mode `stimecmp` redirects to `vstimecmp`.
- **Unhandled-(EID, FID) printer**: every miss prints exactly once
  via xvisor's `print_line` mechanism in the form
  `xvisor: sbi miss eid=0x{:x} fid=0x{:x}` before returning
  `SbiRet { error: NOT_SUPPORTED, value: 0 }`. Steady-state benchmarks
  emit a finite number of misses (each unique pair once); no per-call
  spam.
- `xkernels/tests/sbi-tests/` is a new C suite mirroring `am-tests`
  structure: one file per EID family (`base.c`, `time.c`, `dbcn.c`,
  `ipi.c`, `rfence.c`, `hsm.c`, `srst.c`) plus an aggregator. Each
  test probes the extension via `probe_extension`, issues representative
  calls, asserts `SbiRet { error, value }` via `xlib`-backed assertions,
  and prints `HIT GOOD TRAP` / `HIT BAD TRAP` to the existing am-tests
  harness convention. Suite builds only under `PLATFORM=xvisor-guest`
  (the `xemu` platform has no SBI surface to test).
- All commits pass `make fmt && make clippy && make run && make test`
  in `xvisor/` *and* `make` plus `make run PLATFORM=xvisor-guest` in
  every `xkernels/tests/<X>/` for X ∈ `{am-tests, alu-tests, cpu-tests,
  cpu-tests-rs, sbi-tests}`.

[**Related Specs**]

- `specs/features/xvisor/guest/SPEC.md` — supersedes C-16/C-17/C-18/C-23
  (the 5-EID surface and the legacy-set_timer forwarding). The
  `Cause::Exception(10)` → `sbi::dispatch_frame` arm stays; the inner
  dispatch shape and surface expand. CHANGELOG entry documents the
  delta.
- `specs/features/xvisor/hext/SPEC.md` — CSR allowlist extended:
  `menvcfg` (read for STCE probe), `henvcfg` (write STCE=1), and
  `vstimecmp` (write from `time::set_timer`). The "boot-time panic if
  H-ext absent" pattern is extended to Sstc. CHANGELOG entry on hext
  SPEC.
- `specs/features/xvisor/mm/SPEC.md` — DBCN buffer access requires a
  G-stage walk primitive callable from outside the page-table init
  path. Either reuses an existing `walk_gpa` helper (if present) or
  adds one to mm's API surface; the new helper extends mm's API
  contract.
- `specs/features/xvisor/framework/SPEC.md` — C-16 unsafe-block
  allowlist extends to the new `sbi/{base,time,dbcn,ipi,rfence,hsm,
  srst,legacy}.rs` files and to the hext init STCE write. CHANGELOG
  entry on framework SPEC.
- `specs/features/xemu/csr/SPEC.md` — non-interaction. xemu's CSR
  file does not implement Sstc; the xemu platform's xkernels guests
  bypass SBI entirely (MMIO path). The new sbi-tests suite is gated
  to `PLATFORM=xvisor-guest`, which makes this explicit.
- `specs/features/xlib/SPEC.md` — no changes. The new sbi-tests
  consume xlib's existing printf/assert surface unchanged.

[**SPEC Path**]

xvisor/sbi
