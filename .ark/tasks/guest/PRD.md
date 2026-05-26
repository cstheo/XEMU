# `guest` PRD

---

[**What**]

Make xvisor a hypervisor: ship the xam `xvisor-guest` HAL platform (P2.5) that
lets unmodified xkernels apps build as VS-mode-bound binaries, and the xvisor-
side loader + vCPU + `sret` entry + SBI shim (P3) that runs them as VS-mode
guests under HS-mode xvisor on QEMU virt + H-extension. Replace the legacy
`trap-test`/`hext-check`/`mm-check` Makefile targets with a regression suite
that *runs as guests*.

[**Why**]

After framework+trap+hext+mm, xvisor has HS-mode scaffolding, trap dispatch,
H-ext CSRs programmed, and a populated Sv39x4 G-stage table — but has never
executed a single VS-mode instruction. Every later roadmap phase (P3.5
am-tests-as-guests, P4 SBI shim, P5 Linux early-printk, P6 Linux to shell)
is a *generalisation* of one loop: enter VS-mode → take a VM-exit → service
it → re-enter. Until that loop exists end-to-end, nothing further can ship.

Bundling P2.5 with P3 because they're a single contract: P2.5 produces the
binary, P3 runs it. Splitting them would create transient state where the
xam platform has no consumer and the xvisor loader has no input. Bundling
the xkernels integration + the new `guest-tests` suite because once the
loop exists, validating it against the full xkernels test surface (am-tests
+ alu-tests + cpu-tests + cpu-tests-rs + a new feature-regression suite)
is the only credible correctness signal for a hypervisor at this stage —
per-phase grep-based smoke targets (`trap-test`/`hext-check`/`mm-check`)
become unmaintainable scaffolding once we have real guests.

[**Outcome**]

- `xam/xhal/src/platform/xvisor_guest/` exists with the seven sibling files
  of `xemu/` (`boot.rs`, `console.rs`, `misc.rs`, `timer.rs`, `trap.rs`,
  `trap.S`, `mod.rs`). I/O routed via SBI legacy ABI (`console_putchar`
  EID 0x01, `set_timer` EID 0x00); trap init writes `stvec`; halt issues
  SBI SRST.
- `xam/xconfig/configs/platforms/xvisor-guest.toml` and
  `xam/scripts/platforms/xvisor-guest.mk` mirror the `xemu` pair; the
  `.mk` invokes `make -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)` exactly the
  way `xemu.mk` invokes `xemu`'s Makefile with `FILE=`.
- `xvisor/Makefile` collapses to xemu's minimal shape: `run`/`fmt`/`clippy`/
  `test`/`clean` plus a `X_GUEST` env entry point. `trap-test`/`hext-check`/
  `mm-check` are deleted in the same commit; their grep assertions migrate
  into the new `xkernels/tests/guest-tests/` suite as VS-mode guests.
- xvisor's `build.rs` reads `X_GUEST` and `include_bytes!`s a raw `.bin`
  (objcopy `-O binary`) into the binary. The loader maps GPA `0x80200000+`
  via G-stage to an HPA arena, copies the guest, sets VS-CSRs +
  `hstatus.SPV`+`SPVP`, executes `sret`.
- VM-exit handler in `hal/arch/riscv/trap/` recognizes `scause=10`
  (VS-mode ecall) and routes via a `sbi/` dispatcher with five EIDs:
  `BASE` (FID 0/3/4/5/6), `TIME` (FID 0), `LEGACY_CONSOLE_PUTCHAR` (0x01),
  `LEGACY_SET_TIMER` (0x00), `SRST` (0x53525354). All forwarded to the
  host SBI via the `sbi_rt` crate; SRST terminates xvisor with the guest's
  exit code.
- `make -C xkernels/tests/<X> PLATFORM=xvisor-guest run` passes for *every*
  X in `{am-tests, alu-tests, cpu-tests, cpu-tests-rs, guest-tests}` —
  the latter being a new four-test suite that validates the four prior
  xvisor features (framework banner, trap-canary, hext CSR posture,
  mm root_ppn) by running guest programs that exercise each.
- All commits pass `make fmt && make clippy && make run X_GUEST=<one_bin>
  && make test` in `xvisor/`, and `make` plus per-suite `make run` in
  every `xkernels/tests/<X>/`.

[**Related Specs**]

- `specs/features/xvisor/framework/SPEC.md` — extends C-16's unsafe-block
  allowlist (`hal/arch/riscv/{boot,cpu,csr}.rs` + `hal/platform/qemu/
  {uart,halt}.rs`) with the new loader/vCPU/SBI sites; framework's
  module-tree commitment (vcpu/, vm/, sbi/) gets populated for the first
  time.
- `specs/features/xvisor/trap/SPEC.md` — the trap dispatcher gains a new
  `scause=10` arm (VS-mode environment call) routing into the SBI
  dispatcher. C-9's "every other cause calls terminate" rule is amended
  to add `scause=10` as a serviced cause. The `trap-canary` cargo feature
  and the deleted `make trap-test` target are documented as superseded by
  `xkernels/tests/guest-tests/trap-canary`.
- `specs/features/xvisor/hext/SPEC.md` — `hext::dump` and `make hext-check`
  are superseded by `xkernels/tests/guest-tests/hext-dump`, which reads
  back the same CSRs (now from the *host* SBI's perspective — guest sees
  only its VS-CSR shadows) and asserts the same expected values.
- `specs/features/xvisor/mm/SPEC.md` — `mm::dump` and `make mm-check` are
  superseded by `xkernels/tests/guest-tests/mm-dump`; the cross-check that
  `hgatp_ppn == root_ppn` becomes an internal xvisor invariant rather than
  a Makefile assertion. The G-stage builder gains a `map_range_4k` helper
  to populate the guest's GPA range; this extends mm's API surface.
- `specs/features/xlib/SPEC.md` — xlib's `_putch` weak symbol gets a new
  strong override under the xvisor-guest platform that issues SBI
  `console_putchar` instead of MMIO. No changes to xlib itself.

[**SPEC Path**]

xvisor/guest
