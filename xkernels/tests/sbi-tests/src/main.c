#include "sbitest.h"
#include <stdio.h>

/* Test selector: -DMAINARGS=x picks test by key. Mirrors am-tests/src/main.c.
 * `r` is the SRST test (LAST per PLAN C-33; never returns).
 */
#ifndef MAINARGS
#define MAINARGS ""
#endif
const char mainargs[] = MAINARGS;

static const char *descriptions[256] = {
    ['b'] = "base:   Base extension (spec_version, impl_id, probe)",
    ['t'] = "time:   Timer (Sstc-backed vstimecmp)",
    ['d'] = "dbcn:   Debug Console (write/read/write_byte)",
    ['i'] = "ipi:    IPI (single-hart no-op)",
    ['f'] = "rfence: RFENCE (local fences FID 0..6)",
    ['h'] = "hsm:    HSM (hart_get_status/start/stop/suspend)",
    ['r'] = "srst:   System reset (LAST — never returns)",
    ['a'] = "Run all tests in order",
    ['?'] = "Show this help",
};

#define CASE(ch, func) \
    case ch:           \
        func();        \
        break

int main(const char *args) {
    switch (args[0]) {
        CASE('b', test_base);
        CASE('t', test_time);
        CASE('d', test_dbcn);
        CASE('i', test_ipi);
        CASE('f', test_rfence);
        CASE('h', test_hsm);
        CASE('r', test_srst);
    case 'a':
        printf("=== sbi-tests ===\n");
        test_base();
        test_time();
        test_dbcn();
        test_ipi();
        test_rfence();
        test_hsm();
        printf("=== ALL PASSED ===\n");
        test_srst(); /* never returns */
        break;
    case '?':
    default:
        printf("Usage: make run TEST=<key>\n");
        for (int ch = 0; ch < 256; ch++)
            if (descriptions[ch])
                printf("  %c: %s\n", ch, descriptions[ch]);
        break;
    }
    return 0;
}
