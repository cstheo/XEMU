#include "sbi.h"

void test_rfence(void) {
    sbiret_t r;
    /* One ecall per FID in {0..6} of EID 0x52464E43, in FID order, per
     * PLAN C-34. Each returns SUCCESS+0 (single-hart NG-3). args[0]/args[1]
     * = hart_mask/base are ignored. args[2]/args[3] = start_addr/size are
     * also ignored by our single-hart implementation. */
    for (unsigned long fid = 0; fid <= 6; fid++) {
        r = sbi_ecall(EID_RFENCE, fid, 0, 0, 0, 0, 0, 0);
        check(r.error == SBI_SUCCESS);
        check(r.value == 0);
    }
    printf("rfence: OK\n");
}
