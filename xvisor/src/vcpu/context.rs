//! VS-mode guest register state.
//!
//! The HS-mode trap pipe (`hal::arch::riscv::trap`) already saves and
//! restores `x1..x31`, `sepc`, `sstatus`, `stval`, `scause` into a
//! `TrapFrame` on the hypervisor stack on every guest trap. So a vCPU's
//! *live* state lives in that frame whenever the guest is running. This
//! module owns the *initial-entry* state used to seed the guest's first
//! `sret`: GPR fill, sepc, sstatus, hstatus.
//!
//! Field shape kept aligned with the API surface declared in the guest
//! task SPEC §[**API Surface**] / §[**Data Structure**]; the unused
//! `host_sp` / `host_ra` slots reserve space for a future explicit
//! VM_EXIT trampoline that needs to spill HS-mode state.

/// VS-mode guest register state used to seed the first `sret`.
#[repr(C)]
pub struct GuestRegs {
    /// `x0..x31`. Index 0 is the hardwired-zero slot.
    pub x: [usize; 32],
    /// Initial guest PC (entry GPA).
    pub sepc: usize,
    /// `sstatus` shadow. `SPP=1` so `sret` returns to S-mode (VS-mode in V=1).
    pub sstatus: usize,
    /// `hstatus` shadow. `SPV=1` so `sret` enters V=1; `SPVP=1` so HS-mode
    /// `hlv`/`hsv` reads of guest memory behave as the guest itself.
    pub hstatus: usize,
}

/// One vCPU per system this iteration. Holds [`GuestRegs`] for the
/// initial-entry state and a pair of host-side spill slots reserved for
/// future use.
#[repr(C)]
pub struct VCpu {
    /// Initial-entry state seeded into hardware before the first `sret`.
    pub guest: GuestRegs,
    /// Reserved for a future VM_EXIT trampoline.
    pub host_sp: usize,
    /// Reserved for a future VM_EXIT trampoline.
    pub host_ra: usize,
}

impl VCpu {
    /// Zeroed vCPU; fill `guest.sepc`, `guest.sstatus`, `guest.hstatus`,
    /// and any non-zero GPRs (a0, a1) before passing to [`super::run::run`].
    pub const fn new() -> Self {
        VCpu {
            guest: GuestRegs {
                x: [0; 32],
                sepc: 0,
                sstatus: 0,
                hstatus: 0,
            },
            host_sp: 0,
            host_ra: 0,
        }
    }
}

impl Default for VCpu {
    fn default() -> Self {
        Self::new()
    }
}
