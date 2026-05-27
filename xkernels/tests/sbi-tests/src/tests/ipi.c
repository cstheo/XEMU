#include "sbi.h"

void test_ipi(void) {
    /* Single-hart NG-3: send_ipi(0, 0) collapses to a no-op and returns
     * SUCCESS per PLAN C-19. */
    sbiret_t r = sbi_ecall(EID_IPI, 0, 0, 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0);

    printf("ipi: OK\n");
}
