//! Enter VS-mode for the first time.
//!
//! On entry: the G-stage table is published and `hgatp` is programmed
//! (Phase 5 / `mm::install`). The H-extension delegations are set
//! (`hext::init`). The HS-mode trap vector is installed (`stvec` →
//! `trap_entry`). All that remains is to load the guest's initial register
//! state into hardware and `sret`.
//!
//! Once in VS-mode, every guest trap routes back through HS-mode
//! `trap_entry` → `trap_handler`, which services VS-mode `ecall`s in
//! place (via `sbi::dispatch_frame`) and `sret`s the trap pipe directly
//! back to the guest. So `run` does not "loop" — it's a one-shot
//! bootstrap; the steady-state guest↔hypervisor round-trip runs entirely
//! inside the trap pipe until the guest issues SBI SRST.

use crate::{hal::arch::csr, vcpu::context::VCpu};

/// VM-exit reason as observed by the (future) explicit run-loop.
#[derive(Debug)]
#[allow(dead_code)] // vocabulary for explicit run-loop; trap pipe handles inline today
pub enum VmExit {
    /// Guest issued `ecall` from VS-mode. Currently handled inline by the
    /// trap pipe — this variant remains as vocabulary for a future run-loop
    /// that wants to observe VM exits from Rust.
    SbiCall {
        /// EID.
        eid: usize,
        /// FID.
        fid: usize,
        /// a0..a5.
        args: [usize; 6],
    },
    /// Anything else.
    Unhandled {
        /// Trap cause.
        scause: usize,
        /// Trap PC.
        sepc: usize,
        /// Trap value.
        stval: usize,
    },
}

/// Bootstrap into VS-mode. Programs the H-extension entry-state CSRs from
/// `vcpu.guest`, loads `x1..x31` from the same source, then `sret`s into
/// the guest. Diverges into the guest; will not return on the normal SRST
/// exit path.
pub fn run(vcpu: &mut VCpu) -> ! {
    // SAFETY: H-extension presence guaranteed by the OpenSBI handoff
    // (see hext SPEC C-4); these CSRs are reachable from HS-mode.
    unsafe {
        csr::write_hstatus(vcpu.guest.hstatus);
        csr::write_hcounteren(0x2);
        csr::write_htimedelta(0);
        csr::write_hvip(0);
        csr::write_vsatp(0);
        csr::write_vsstatus(0);
        csr::write_vstvec(0);
        csr::write_vsscratch(0);
        csr::write_vsepc(0);
        csr::write_vscause(0);
        csr::write_vstval(0);

        // The frame pointer must be a register the compiler can't pick from
        // the GPRs we're about to overwrite. `inout` with `lateout` does not
        // suffice — we need to do the loads in an order where the frame
        // register survives until the last GPR is loaded. Pin it to `t0`
        // (x5) via a register-class-constrained operand; t0 will be among
        // the registers loaded, so we load t0 LAST. We also load the SBI-
        // arg registers (a0, a7) carefully — a0 is loaded last (it carries
        // hartid into the guest); a7 (the SBI EID register on entry, but
        // here loaded fresh from vcpu.guest.x[17]) before that.
        //
        // Strategy: pre-save the frame to a stack slot we control, then
        // load every GPR including a0/t0 last. Use `core::arch::asm!` in
        // a *single* string so the compiler doesn't reorder.
        let frame_ptr = &vcpu.guest.x as *const usize as usize;
        let sstatus_val = vcpu.guest.sstatus;
        let sepc_val = vcpu.guest.sepc;
        core::arch::asm!(
            // Program sstatus + sepc up front.
            "csrw sstatus, {sstatus}",
            "csrw sepc,    {sepc}",
            // Move frame_ptr into t6 (x31) — we'll load x31 LAST, so t6
            // survives until then.
            "mv   t6, {frame}",
            // Load x1, x3..x30 in order. Skip x2/sp (we don't touch the
            // guest's stack pointer here — the guest's _start sets it up).
            "ld   x1,    1*8(t6)",
            "ld   x3,    3*8(t6)",
            "ld   x4,    4*8(t6)",
            "ld   x5,    5*8(t6)",
            "ld   x6,    6*8(t6)",
            "ld   x7,    7*8(t6)",
            "ld   x8,    8*8(t6)",
            "ld   x9,    9*8(t6)",
            "ld   x10,  10*8(t6)",
            "ld   x11,  11*8(t6)",
            "ld   x12,  12*8(t6)",
            "ld   x13,  13*8(t6)",
            "ld   x14,  14*8(t6)",
            "ld   x15,  15*8(t6)",
            "ld   x16,  16*8(t6)",
            "ld   x17,  17*8(t6)",
            "ld   x18,  18*8(t6)",
            "ld   x19,  19*8(t6)",
            "ld   x20,  20*8(t6)",
            "ld   x21,  21*8(t6)",
            "ld   x22,  22*8(t6)",
            "ld   x23,  23*8(t6)",
            "ld   x24,  24*8(t6)",
            "ld   x25,  25*8(t6)",
            "ld   x26,  26*8(t6)",
            "ld   x27,  27*8(t6)",
            "ld   x28,  28*8(t6)",
            "ld   x29,  29*8(t6)",
            "ld   x30,  30*8(t6)",
            // Load x31/t6 LAST — frame pointer is no longer needed after.
            "ld   x31,  31*8(t6)",
            "sret",
            sstatus = in(reg) sstatus_val,
            sepc    = in(reg) sepc_val,
            frame   = in(reg) frame_ptr,
            options(noreturn),
        );
    }
}
