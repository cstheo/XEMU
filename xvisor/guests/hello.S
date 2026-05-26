# Minimal VS-mode guest blob built by `xvisor/Makefile`.
#
# Loaded at GPA 0x80200000 (mapped identity-to-HPA in xvisor's G-stage
# table). xvisor's run loop sret's into here with hartid=0, dtb=0. The
# guest immediately issues SBI SRST (EID 0x53525354, FID 0) with
# reset_type = SHUTDOWN (0), reset_reason = NO_REASON (0).
#
# Encoded as raw RV64GC — no ELF, no .text section directive needed
# because `objcopy -O binary` strips section metadata and emits a flat
# stream starting at offset 0. The first instruction at offset 0 is
# what runs first at GPA 0x80200000.

    li      a7, 0x53525354    # EID_SRST
    li      a6, 0             # FID_SYSTEM_RESET
    li      a0, 0             # reset_type = SHUTDOWN
    li      a1, 0             # reset_reason = NO_REASON
    ecall
1:  j       1b                # defensive park if SBI returns
