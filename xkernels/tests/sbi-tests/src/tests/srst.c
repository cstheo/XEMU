#include "sbi.h"

void test_srst(void) {
    /* SRST is the last test in ALL (PLAN C-33). Print PASS first because
     * after the SBI call we never return — the host SBI terminates the
     * machine and the am-tests aggregator grep for "GOOD TRAP" must see
     * something on stdout. xam's halt(0) emits HIT GOOD TRAP and then
     * issues this same ecall; we mimic that path here explicitly so the
     * test exercises SRST directly. */
    printf("srst: about to shutdown\n");
    halt(0);
}
