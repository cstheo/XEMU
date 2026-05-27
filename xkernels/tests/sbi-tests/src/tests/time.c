#include "sbi.h"

/* Bound the spin so V-IT-5/V-F-4 cannot hang CI. With a ~10 ms guest-time
 * interval and a typical RV64 simulation rate, 10 million iterations is
 * roughly 100 ms of wall time, two orders of magnitude beyond the deadline.
 */
#define SPIN_MAX 10000000UL

void test_time(void) {
    sbiret_t r;
    unsigned long now = rdtime();
    /* Pick ~10 ms ahead (QEMU virt's time runs at 10 MHz). */
    unsigned long deadline = now + 100000UL;

    r = sbi_ecall(EID_TIME, 0, deadline, 0, 0, 0, 0, 0);
    check(r.error == SBI_SUCCESS);
    check(r.value == 0);

    for (unsigned long i = 0; i < SPIN_MAX; i++) {
        if (rdtime() >= deadline) {
            printf("time: OK\n");
            return;
        }
    }
    /* If we exit the loop without reaching the deadline, Sstc is not
     * delivering. Print BAD TRAP and halt with failure code. */
    printf("HIT BAD TRAP: Sstc deadline not reached after SPIN_MAX iterations\n");
    halt(1);
}
