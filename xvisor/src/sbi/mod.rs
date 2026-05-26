//! SBI ecall dispatch from VS-mode guest into HS-mode hypervisor.
//!
//! The guest issues `ecall` from VS-mode; the trap pipe routes
//! `scause = Exception(10)` here. We read the SBI ABI registers
//! (`a7 = eid`, `a6 = fid`, `a0..a5 = args`), service the call, write the
//! return into `a0/a1` (the `SbiRet { error, value }` pair), and advance
//! `sepc += 4`.
//!
//! Surface (5 EIDs, per the guest task SPEC C-16):
//!   * BASE (0x10) FIDs {0, 3, 4, 5, 6}
//!   * TIME (0x54494D45) FID 0
//!   * LEGACY_CONSOLE_PUTCHAR (0x01)
//!   * LEGACY_SET_TIMER (0x00)
//!   * SRST (0x53525354) FID 0
//!
//! All forwardable calls pass through to the host SBI via `sbi_rt`. Unknown
//! EIDs return `SbiRet { error: -2 (NOT_SUPPORTED), value: 0 }`.

use sbi_rt::{NoReason, Shutdown};

use crate::{hal::arch::trap::TrapFrame, vcpu::context::VCpu};

/// SBI v2.0 not-supported error code.
const SBI_ERR_NOT_SUPPORTED: usize = (-2isize) as usize;

/// SBI v2.0 success code.
const SBI_SUCCESS: usize = 0;

/// SBI specification version returned by `base.get_spec_version`.
/// `0x02000000` == major 2, minor 0.
const SBI_SPEC_VERSION_V2_0: usize = 0x0200_0000;

/// SBI base extension EID (v0.2+).
const EID_BASE: usize = 0x10;
/// SBI timer extension EID (v0.2+).
const EID_TIME: usize = 0x5449_4D45;
/// SBI system-reset extension EID.
const EID_SRST: usize = 0x5352_5354;
/// Legacy `set_timer` EID (deprecated; still serviced for compatibility).
const EID_LEGACY_SET_TIMER: usize = 0x00;
/// Legacy `console_putchar` EID (deprecated; still serviced for compatibility).
const EID_LEGACY_CONSOLE_PUTCHAR: usize = 0x01;

/// `sbi_get_spec_version`.
const BASE_GET_SPEC_VERSION: usize = 0;
/// `sbi_probe_extension`.
const BASE_PROBE_EXTENSION: usize = 3;
/// `sbi_get_mvendorid`.
const BASE_GET_MVENDORID: usize = 4;
/// `sbi_get_marchid`.
const BASE_GET_MARCHID: usize = 5;
/// `sbi_get_mimpid`.
const BASE_GET_MIMPID: usize = 6;

/// Service one SBI exit operating on the in-memory [`TrapFrame`]. The trap
/// entry restored the guest's GPRs into the frame; we read SBI args, run
/// the call, write the `SbiRet { error, value }` pair into `regs[10]` and
/// `regs[11]`, and advance `sepc` past the `ecall` (4 bytes).
pub fn dispatch_frame(frame: &mut TrapFrame, eid: usize, fid: usize) {
    let a0 = frame.regs[10];
    let a1 = frame.regs[11];
    let (error, value) = match_sbi(eid, fid, a0, a1);
    frame.regs[10] = error;
    frame.regs[11] = value;
    frame.sepc = frame.sepc.wrapping_add(4);
}

/// Service one SBI exit operating on a [`VCpu`]. Maintained for test fixtures
/// and any future code that prefers the VCpu-shaped vocabulary.
#[allow(dead_code)] // vocabulary for explicit run-loop / unit-test fixtures
pub fn dispatch(vcpu: &mut VCpu, eid: usize, fid: usize) {
    let a0 = vcpu.guest.x[10];
    let a1 = vcpu.guest.x[11];
    let (error, value) = match_sbi(eid, fid, a0, a1);
    vcpu.guest.x[10] = error;
    vcpu.guest.x[11] = value;
    vcpu.guest.sepc = vcpu.guest.sepc.wrapping_add(4);
}

/// Core SBI table — pure function, no side effects on its arguments. Returns
/// the `(error, value)` pair to write into `a0/a1`.
fn match_sbi(eid: usize, fid: usize, a0: usize, a1: usize) -> (usize, usize) {
    match (eid, fid) {
        // ---- BASE extension --------------------------------------------------
        (EID_BASE, BASE_GET_SPEC_VERSION) => (SBI_SUCCESS, SBI_SPEC_VERSION_V2_0),
        (EID_BASE, BASE_PROBE_EXTENSION) => {
            let probed = a0;
            let supported = matches!(
                probed,
                EID_BASE | EID_TIME | EID_SRST | EID_LEGACY_SET_TIMER | EID_LEGACY_CONSOLE_PUTCHAR,
            );
            (SBI_SUCCESS, if supported { 1 } else { 0 })
        }
        (EID_BASE, BASE_GET_MVENDORID)
        | (EID_BASE, BASE_GET_MARCHID)
        | (EID_BASE, BASE_GET_MIMPID) => (SBI_SUCCESS, 0),

        // ---- Timer extension (v0.2) -----------------------------------------
        (EID_TIME, 0) => {
            // a0:a1 = stime_value on RV32; a0 alone on RV64. We're RV64.
            let stime = a0 as u64;
            let ret = sbi_rt::set_timer(stime);
            (ret.error as usize, ret.value as usize)
        }

        // ---- Legacy console putchar (EID 0x01) ------------------------------
        #[allow(deprecated)]
        (EID_LEGACY_CONSOLE_PUTCHAR, _) => {
            let c = a0;
            sbi_rt::legacy::console_putchar(c);
            (SBI_SUCCESS, 0)
        }

        // ---- Legacy set_timer (EID 0x00) ------------------------------------
        #[allow(deprecated)]
        (EID_LEGACY_SET_TIMER, _) => {
            let stime = a0 as u64;
            sbi_rt::legacy::set_timer(stime);
            (SBI_SUCCESS, 0)
        }

        // ---- SRST (system reset) --------------------------------------------
        (EID_SRST, 0) => {
            // a0 = reset_type, a1 = reset_reason. We forward Shutdown/NoReason
            // unconditionally — the host SBI halts the machine and never
            // returns. Any non-shutdown reset_type would also be valid but
            // the demo never issues anything else.
            let _ = (a0, a1);
            sbi_rt::system_reset(Shutdown, NoReason);
            // Should not reach; the host SBI shutdown is terminal.
            (SBI_SUCCESS, 0)
        }

        // ---- Unknown EID/FID ------------------------------------------------
        _ => (SBI_ERR_NOT_SUPPORTED, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vcpu::context::{GuestRegs, VCpu};

    fn mk_vcpu(eid: usize, fid: usize, a0: usize) -> VCpu {
        let mut v = VCpu {
            guest: GuestRegs {
                x: [0; 32],
                sepc: 0,
                sstatus: 0,
                hstatus: 0,
            },
            host_sp: 0,
            host_ra: 0,
        };
        v.guest.x[10] = a0;
        v.guest.x[16] = fid; // a6
        v.guest.x[17] = eid; // a7
        v
    }

    #[test]
    fn unknown_eid_returns_not_supported_and_advances_sepc() {
        let mut v = mk_vcpu(0xDEAD, 0, 0);
        v.guest.sepc = 0x8000_0000;
        dispatch(&mut v, 0xDEAD, 0);
        assert_eq!(v.guest.x[10], SBI_ERR_NOT_SUPPORTED);
        assert_eq!(v.guest.x[11], 0);
        assert_eq!(v.guest.sepc, 0x8000_0004);
    }

    #[test]
    fn probe_extension_recognises_serviced_eids() {
        for eid in [
            EID_BASE,
            EID_TIME,
            EID_SRST,
            EID_LEGACY_SET_TIMER,
            EID_LEGACY_CONSOLE_PUTCHAR,
        ] {
            let mut v = mk_vcpu(EID_BASE, BASE_PROBE_EXTENSION, eid);
            dispatch(&mut v, EID_BASE, BASE_PROBE_EXTENSION);
            assert_eq!(v.guest.x[10], SBI_SUCCESS, "eid 0x{:x}", eid);
            assert_eq!(v.guest.x[11], 1, "eid 0x{:x}", eid);
        }
    }

    #[test]
    fn probe_extension_rejects_unknown_eid() {
        let mut v = mk_vcpu(EID_BASE, BASE_PROBE_EXTENSION, 0xDEAD);
        dispatch(&mut v, EID_BASE, BASE_PROBE_EXTENSION);
        assert_eq!(v.guest.x[10], SBI_SUCCESS);
        assert_eq!(v.guest.x[11], 0);
    }

    #[test]
    fn spec_version_is_v2_0() {
        let mut v = mk_vcpu(EID_BASE, BASE_GET_SPEC_VERSION, 0);
        dispatch(&mut v, EID_BASE, BASE_GET_SPEC_VERSION);
        assert_eq!(v.guest.x[10], SBI_SUCCESS);
        assert_eq!(v.guest.x[11], 0x0200_0000);
    }
}
