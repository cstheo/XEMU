#include "sbi.h"

void test_hsm(void) {
    sbiret_t r;

    /* hart_get_status(0) == STARTED per PLAN C-21. */
    r = sbi_ecall(EID_HSM, HSM_HART_GET_STATUS, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == HSM_STATE_STARTED);

    /* hart_get_status(1) == INVALID_PARAM (only hart 0 exists). */
    r = sbi_ecall(EID_HSM, HSM_HART_GET_STATUS, 1, 0, 0, 0, 0, 0);
    check(r.error == SBI_ERR_INVALID_PARAM);

    /* hart_start(0, _, _) == ALREADY_AVAILABLE per PLAN C-22. */
    r = sbi_ecall(EID_HSM, HSM_HART_START, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_ERR_ALREADY_AVAILABLE);

    /* hart_start(1, _, _) == INVALID_PARAM. */
    r = sbi_ecall(EID_HSM, HSM_HART_START, 1, 0, 0, 0, 0, 0);
    check(r.error == SBI_ERR_INVALID_PARAM);

    /* hart_stop / hart_suspend == NOT_SUPPORTED per PLAN C-23. */
    r = sbi_ecall(EID_HSM, HSM_HART_STOP, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_ERR_NOT_SUPPORTED);

    r = sbi_ecall(EID_HSM, HSM_HART_SUSPEND, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_ERR_NOT_SUPPORTED);

    printf("hsm: OK\n");
}
