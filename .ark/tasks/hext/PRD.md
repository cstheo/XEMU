# `hext` PRD

---

[**What**]

Program the H-extension CSRs at boot so xvisor is configured as a hypervisor — `hedeleg`, `hideleg`, `hgatp = 0`, `hstatus.SPV = 1` — and ship a `make hext-check` demo that asserts each field landed.

[**Why**]

xvisor up through P1 runs as a vanilla HS-mode kernel; nothing in the trap-vector, the boot sequence, or the CSR file yet says "I am a hypervisor". P2 is the smallest commit that flips that switch: the four CSRs above are the *minimum* pre-condition for any future `sret`-into-VS-mode (P3). Doing them now, in isolation, means P3 starts from a CPU that is already in the correct hypervisor posture and only has to worry about G-stage translation and the guest run loop — not delegation bring-up at the same time.

[**Outcome**]

- `make hext-check` builds the binary with default features, boots it under QEMU `-cpu rv64,h=true`, and produces (in addition to the existing banner) four `xvisor: hext <csr>=0x<hex>` lines whose values match the expected hypervisor posture: `hedeleg = 0x0` (every VS-mode exception exits to HS-mode; see `03_PLAN.md` `## Log` for the EXECUTE-time correction of an earlier inverted-semantics draft), `hideleg = 0x444` (VSEI 10, VSTI 6, VSSI 2), `hgatp = 0`, `hstatus` with bit 7 (`SPV`) set.
- `make hext-check` greps the QEMU stdout via `tee` and exits non-zero if any of the four lines is missing or carries the wrong value.
- `make run` continues to print the existing banner; the H-ext setup runs unconditionally on every boot but the assertion lines stay informational.
- `hal::arch::csr` gains typed wrappers (`write_hedeleg`, `write_hideleg`, `write_hgatp`, `read_hstatus`, `set_hstatus_spv`) using numeric CSR addresses, consistent with the existing `write_stvec` style.
- The framework SPEC's C-4 trust model for H-ext presence stands unchanged; misconfigured `-cpu` traps the first H-ext CSR write through P1's dispatcher as `terminate(HaltCode::Failure)`.

[**Related Specs**]

- `.ark/specs/features/xvisor/framework/SPEC.md` — extends C-4 (H-ext presence trust now exercised), adds H-ext CSR wrappers under the unsafe allowlist (C-16), tightens NG-2 by closing the P2 deferral.
- `.ark/specs/features/xvisor/trap/SPEC.md` — no functional change; relies on P1's `Cause::Exception(2)` default arm (illegal-instruction) as the failure mode for missing H-ext, no new match arms added.

[**SPEC Path**]

xvisor/hext
