#ifndef SBI_TESTS_SBI_H
#define SBI_TESTS_SBI_H

#include <stdio.h>

extern void halt(int code);

/* ── Assertion macro mirroring am-tests test.h ── */
#define check(cond)                                      \
    do {                                                 \
        if (!(cond)) {                                   \
            printf("FAIL: %s:%d\n", __FILE__, __LINE__); \
            halt(1);                                     \
        }                                                \
    } while (0)

/* ── SBI v2.0 binary encoding ──
 * a7 = EID, a6 = FID, a0..a5 = args. Returns SbiRet { long error; long value; }
 * in (a0, a1). Source: SBI v2.0 spec §"Binary Encoding".
 */
typedef struct {
    long error;
    long value;
} sbiret_t;

/* Standard SBI error codes (signed long), per binary-encoding.adoc. */
#define SBI_SUCCESS               0L
#define SBI_ERR_FAILED            (-1L)
#define SBI_ERR_NOT_SUPPORTED     (-2L)
#define SBI_ERR_INVALID_PARAM     (-3L)
#define SBI_ERR_ALREADY_AVAILABLE (-6L)

/* EIDs of every extension xvisor's sbi/ services. */
#define EID_BASE                  0x10L
#define EID_TIME                  0x54494D45L
#define EID_IPI                   0x735049L
#define EID_RFENCE                0x52464E43L
#define EID_HSM                   0x48534DL
#define EID_SRST                  0x53525354L
#define EID_DBCN                  0x4442434EL
#define EID_LEGACY_SET_TIMER      0x00L
#define EID_LEGACY_CONSOLE_PUTCHAR 0x01L

/* Base FIDs. */
#define BASE_GET_SPEC_VERSION     0
#define BASE_GET_IMPL_ID          1
#define BASE_GET_IMPL_VERSION     2
#define BASE_PROBE_EXTENSION      3
#define BASE_GET_MVENDORID        4
#define BASE_GET_MARCHID          5
#define BASE_GET_MIMPID           6

/* HSM FIDs and STATE_STARTED. */
#define HSM_HART_START            0
#define HSM_HART_STOP             1
#define HSM_HART_GET_STATUS       2
#define HSM_HART_SUSPEND          3
#define HSM_STATE_STARTED         0

/* DBCN FIDs. */
#define DBCN_CONSOLE_WRITE        0
#define DBCN_CONSOLE_READ         1
#define DBCN_CONSOLE_WRITE_BYTE   2

/* SRST FIDs and types. */
#define SRST_SYSTEM_RESET         0
#define SRST_TYPE_SHUTDOWN        0
#define SRST_REASON_NO_REASON     0

/* Inline ecall wrappers. We pass six args + EID + FID and read back
 * (error, value). Clobbering t0..t6 and a2..a5 keeps the compiler honest
 * about not assuming they survive the call.
 */
static inline sbiret_t sbi_ecall(unsigned long eid, unsigned long fid,
                                 unsigned long a0, unsigned long a1,
                                 unsigned long a2, unsigned long a3,
                                 unsigned long a4, unsigned long a5) {
    register unsigned long ra0 asm("a0") = a0;
    register unsigned long ra1 asm("a1") = a1;
    register unsigned long ra2 asm("a2") = a2;
    register unsigned long ra3 asm("a3") = a3;
    register unsigned long ra4 asm("a4") = a4;
    register unsigned long ra5 asm("a5") = a5;
    register unsigned long ra6 asm("a6") = fid;
    register unsigned long ra7 asm("a7") = eid;
    asm volatile("ecall"
                 : "+r"(ra0), "+r"(ra1)
                 : "r"(ra2), "r"(ra3), "r"(ra4), "r"(ra5), "r"(ra6), "r"(ra7)
                 : "memory");
    sbiret_t ret;
    ret.error = (long)ra0;
    ret.value = (long)ra1;
    return ret;
}

/* `time` CSR read; required for the timer test to compute a deadline. */
static inline unsigned long rdtime(void) {
    unsigned long t;
    asm volatile("csrr %0, time" : "=r"(t));
    return t;
}

#endif
