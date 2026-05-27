#include "sbi.h"

void test_dbcn(void) {
    sbiret_t r;

    /* console_write_byte 'X' returns SUCCESS+0 per PLAN C-15. */
    r = sbi_ecall(EID_DBCN, DBCN_CONSOLE_WRITE_BYTE, 'X', 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0);

    /* console_write with num_bytes=0 returns SUCCESS+0 without touching addr
     * per PLAN C-17 / V-E-1. */
    r = sbi_ecall(EID_DBCN, DBCN_CONSOLE_WRITE, 0, 0xDEAD, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0);

    /* console_write with a2 (base_addr_hi) != 0 returns SBI_ERR_FAILED on
     * RV64 per PLAN C-16. */
    r = sbi_ecall(EID_DBCN, DBCN_CONSOLE_WRITE, 1, 0x80200000UL, 1, 0, 0, 0);
    check(r.error == SBI_ERR_FAILED);

    /* console_write a real buffer through G-stage walk. The buffer lives
     * in our identity-mapped guest RAM (GPA == HPA). */
    static const char msg[] = "dbcn-buffer-OK\n";
    r = sbi_ecall(EID_DBCN, DBCN_CONSOLE_WRITE, sizeof(msg) - 1,
                  (unsigned long)msg, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == (long)(sizeof(msg) - 1));

    /* console_write with an unmapped GPA returns INVALID_PARAM per PLAN C-17
     * / V-F-1. 0x9000_0000 is outside the 8 MiB guest RAM window. */
    r = sbi_ecall(EID_DBCN, DBCN_CONSOLE_WRITE, 1, 0x90000000UL, 0, 0, 0, 0);
    check(r.error == SBI_ERR_INVALID_PARAM);
    check(r.value == 0);

    /* console_read always returns SUCCESS+0 (input not wired, NG-2). */
    r = sbi_ecall(EID_DBCN, DBCN_CONSOLE_READ, 1, (unsigned long)msg, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0);

    printf("dbcn: OK\n");
}
