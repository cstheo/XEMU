#include "sbi.h"

void test_base(void) {
    sbiret_t r;

    /* spec_version returns 0x02000000 (major=2, minor=0) per PLAN C-6. */
    r = sbi_ecall(EID_BASE, BASE_GET_SPEC_VERSION, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0x02000000);

    /* impl_id returns 2 (Xvisor) per PLAN C-7. */
    r = sbi_ecall(EID_BASE, BASE_GET_IMPL_ID, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 2);

    /* probe_extension returns 1 for every serviced EID per PLAN C-9. */
    const unsigned long supported[] = {
        EID_BASE, EID_TIME, EID_IPI, EID_RFENCE, EID_HSM,
        EID_SRST, EID_DBCN, EID_LEGACY_SET_TIMER, EID_LEGACY_CONSOLE_PUTCHAR,
    };
    for (unsigned i = 0; i < sizeof(supported) / sizeof(supported[0]); i++) {
        r = sbi_ecall(EID_BASE, BASE_PROBE_EXTENSION, supported[i], 0, 0, 0, 0, 0);
        check(r.error == SBI_SUCCESS);
        check(r.value == 1);
    }

    /* probe_extension(0xDEAD) returns 0. */
    r = sbi_ecall(EID_BASE, BASE_PROBE_EXTENSION, 0xDEAD, 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0);

    /* mvendorid / marchid / mimpid all return 0 (legal). */
    r = sbi_ecall(EID_BASE, BASE_GET_MVENDORID, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0);

    printf("base: OK\n");
}
