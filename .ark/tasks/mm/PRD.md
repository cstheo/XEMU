# `xvisor-mm` PRD

---

[**What**]

Stand up xvisor's G-stage page-table infrastructure: a Sv39x4 PTE builder, a
static-arena page allocator, and an in-boot canary that programs `hgatp`,
walks the table back from HS-mode, and asserts the result over UART.

[**Why**]

P3 (Hello guest) cannot enter VS-mode without a populated G-stage table
mapping the guest's GPA range to HPA. P3 also conflates three independent
sub-deliverables — table builder, guest loader, sret run loop — each of which
has its own failure modes. Slicing the table builder out into its own SPEC
keeps the surface narrow, lets us validate Sv39x4 format correctness against
QEMU without a guest in flight, and stops the next task from rediscovering
basic format bugs in a context where the signal would be muddied by guest
behaviour. P2.5 (`xvisor-guest` xam platform) is deliberately deferred to a
separate task — the G-stage canary needs neither a guest binary nor a VS-mode
sret to prove the table format.

[**Outcome**]

`make mm-check` boots xvisor under QEMU, programs `hgatp` with a Sv39x4 root
that identity-maps a small HPA window (covers `_hyp_start.._hyp_end`), and
emits five greppable lines on the UART:

- the existing framework banner (unchanged)
- `xvisor: mm root_ppn=0x<hex>` — `hgatp.PPN` post-write
- `xvisor: mm pte[gpa=0x80200000]=0x<hex> flags=0x<hex>` — the leaf PTE
  walked back from the table, with the V/R/W/X/U bits set
- `xvisor: mm sample_load=0x<hex>` — a one-word read through the mapping
- the existing H-ext dump lines (unchanged from `hext`)

The target's Make recipe exits non-zero if any line is missing or carries a
malformed value. Default `make run` is unchanged. No `sret`, no guest, no
SBI surface.

[**Related Specs**]

- `specs/features/xvisor/framework/SPEC.md` — extends the unsafe-block allow-
  list (C-16) for the new `mm/` arena and CSR wrapper, and re-uses the boot
  trampoline contract (C-1/C-5/C-6/C-10) without changing it.
- `specs/features/xvisor/trap/SPEC.md` — relies on the installed `trap_entry`
  to surface any guest-page-fault during the canary's `sample_load`.
- `specs/features/xvisor/hext/SPEC.md` — supersedes `expected::HGATP = 0`; the
  new G-stage posture programs `hgatp` to `(MODE=8 << 60) | (root_ppn)` and
  `hext::dump`'s `hgatp` line will reflect that. SPEC drift handled here.
- `specs/features/xemu/mm/SPEC.md` — reference for VS-stage / G-stage layering
  (xemu is the project's existing emulator MMU; we don't reuse code, but we
  borrow the orthogonality discipline: builder knows table format only, no
  trap codes).

[**SPEC Path**]

xvisor/mm
