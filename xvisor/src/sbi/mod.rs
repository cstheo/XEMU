//! SBI v2.0 dispatch from VS-mode guest into HS-mode hypervisor.
//!
//! The guest issues `ecall` from VS-mode; the trap pipe routes
//! `scause = Exception(VS_ECALL)` here. We read the ABI registers
//! (`a7 = eid`, `a6 = fid`, `a0..a5 = args`), service the call via the
//! per-EID modules listed below, write the `SbiRet { error, value }`
//! pair into `regs[10]`/`regs[11]`, and advance `sepc += 4`.
//!
//! Surface (9 EIDs):
//!   * BASE   (0x10)        — base.rs        spec/impl/probe metadata
//!   * TIME   (0x54494D45)  — time.rs        Sstc-backed vstimecmp
//!   * IPI    (0x735049)    — ipi.rs         single-hart no-op
//!   * RFENCE (0x52464E43)  — rfence.rs      single-hart local fence
//!   * HSM    (0x48534D)    — hsm.rs         single-hart STARTED only
//!   * SRST   (0x53525354)  — srst.rs        forward to host SBI shutdown
//!   * DBCN   (0x4442434E)  — dbcn.rs        v2.0 console with G-stage walk
//!   * LEGACY set_timer (0x00) — legacy_set_timer.rs   → time::set_timer
//!   * LEGACY console_putchar (0x01) — legacy_console_putchar.rs → host putchar
//!
//! Unknown EIDs and unknown FIDs within a known EID return
//! `SbiRet { error: -2 (NOT_SUPPORTED), value: 0 }` per SBI v2.0
//! §"Binary Encoding", with a deduped diagnostic line emitted on first
//! occurrence so P5 Linux bring-up surfaces missing calls visibly.

pub mod base;
pub mod dbcn;
pub mod hsm;
pub mod ipi;
pub mod legacy_console_putchar;
pub mod legacy_set_timer;
pub mod rfence;
pub mod srst;
pub mod time;

use core::{cell::UnsafeCell, fmt::Write};

use crate::hal::{arch::trap::TrapFrame, platform::uart};

// Standard SBI error codes (signed long, two's-complement cast to usize).
// Source: `riscv-non-isa/riscv-sbi-doc` `src/binary-encoding.adoc`
// §"Standard SBI Errors".

/// `SBI_SUCCESS = 0`.
pub const SBI_SUCCESS: usize = 0;
/// `SBI_ERR_FAILED = -1`.
pub const SBI_ERR_FAILED: usize = (-1isize) as usize;
/// `SBI_ERR_NOT_SUPPORTED = -2` — unknown EID or unsupported FID.
pub const SBI_ERR_NOT_SUPPORTED: usize = (-2isize) as usize;
/// `SBI_ERR_INVALID_PARAM = -3`.
pub const SBI_ERR_INVALID_PARAM: usize = (-3isize) as usize;
/// `SBI_ERR_ALREADY_AVAILABLE = -6` — used by HSM `hart_start` when target
/// is already STARTED.
pub const SBI_ERR_ALREADY_AVAILABLE: usize = (-6isize) as usize;

// ---------------------------------------------------------------------------
// Miss tracker — emits each unhandled (EID, FID) pair exactly once via
// the UART so P5 Linux bring-up's missing-call surface is loud-not-silent.
// Capacity 16; on overflow, emit one "tracker full" line and go silent
// per PLAN C-3.
// ---------------------------------------------------------------------------

/// Maximum number of distinct `(EID, FID)` miss pairs tracked before the
/// printer goes silent. Bounded so the .bss footprint stays predictable.
const MISS_CAPACITY: usize = 16;

/// One-shot diagnostic gate so each `(EID, FID)` miss prints exactly once.
/// Single-threaded by virtue of framework C-17 `MAX_HARTS = 1`.
struct MissTracker {
    /// Distinct `(EID, FID)` pairs seen so far (slots `0..len` are valid).
    seen: [(usize, usize); MISS_CAPACITY],
    /// Number of valid entries in `seen`.
    len: usize,
    /// `true` once the "miss tracker full" overflow line has been emitted.
    overflow_announced: bool,
}

/// Newtype wrapping `UnsafeCell<MissTracker>`. The `unsafe impl Sync` is
/// sound because mutation happens only from the single boot hart's trap
/// dispatch (framework C-17). Mirrors `mm::SlotWrapper` and
/// `vm::loader::GuestRamWrapper`.
struct MissesWrapper(UnsafeCell<MissTracker>);

// SAFETY: see MissesWrapper doc.
unsafe impl Sync for MissesWrapper {}

/// Global miss-tracker storage; mutation gated by the single-hart invariant.
static MISSES: MissesWrapper = MissesWrapper(UnsafeCell::new(MissTracker {
    seen: [(0, 0); MISS_CAPACITY],
    len: 0,
    overflow_announced: false,
}));

/// Record `(eid, fid)` and emit a one-shot diagnostic if it's the first
/// time we see this pair. Always returns `(SBI_ERR_NOT_SUPPORTED, 0)`.
fn miss(eid: usize, fid: usize) -> (usize, usize) {
    // SAFETY: single-hart per framework C-17; the trap dispatcher is the
    // only writer. Borrowing `&mut` from the UnsafeCell here is sound.
    let tracker = unsafe { &mut *MISSES.0.get() };
    let already_seen = tracker.seen[..tracker.len]
        .iter()
        .any(|&(e, f)| e == eid && f == fid);
    if !already_seen && tracker.len < MISS_CAPACITY {
        tracker.seen[tracker.len] = (eid, fid);
        tracker.len += 1;
        let _ = writeln!(
            uart::writer(),
            "xvisor: sbi miss eid=0x{:x} fid=0x{:x}",
            eid,
            fid
        );
        if tracker.len == MISS_CAPACITY && !tracker.overflow_announced {
            tracker.overflow_announced = true;
            let _ = writeln!(
                uart::writer(),
                "xvisor: sbi miss tracker full ({} pairs)",
                MISS_CAPACITY
            );
        }
    }
    // else: already_seen, or tracker full; the (MISS_CAPACITY + N)-th distinct
    // pair is dropped silently per PLAN T-5.
    (SBI_ERR_NOT_SUPPORTED, 0)
}

/// Service one SBI exit operating on the in-memory [`TrapFrame`]. The
/// trap entry restored the guest's GPRs into the frame; we read SBI
/// args, dispatch by EID, write the `SbiRet { error, value }` pair into
/// `regs[10]`/`regs[11]`, and advance `sepc` past the `ecall` (4 bytes).
pub fn dispatch_frame(frame: &mut TrapFrame, eid: usize, fid: usize) {
    let args = [
        frame.regs[10],
        frame.regs[11],
        frame.regs[12],
        frame.regs[13],
        frame.regs[14],
        frame.regs[15],
    ];
    let (error, value) = dispatch_inner(eid, fid, args);
    frame.regs[10] = error;
    frame.regs[11] = value;
    frame.sepc = frame.sepc.wrapping_add(4);
}

/// Pure dispatch: route to the per-EID module by outer match on `eid`;
/// each module decides whether the FID is in-range. Out-of-range FIDs
/// and unknown EIDs alike fall to the miss path.
fn dispatch_inner(eid: usize, fid: usize, args: [usize; 6]) -> (usize, usize) {
    let routed: Option<(usize, usize)> = match eid {
        base::EID => base::dispatch(fid, args),
        time::EID => time::dispatch(fid, args),
        ipi::EID => ipi::dispatch(fid, args),
        rfence::EID => rfence::dispatch(fid, args),
        hsm::EID => hsm::dispatch(fid, args),
        srst::EID => srst::dispatch(fid, args),
        dbcn::EID => dbcn::dispatch(fid, args),
        legacy_set_timer::EID => legacy_set_timer::dispatch(fid, args),
        legacy_console_putchar::EID => legacy_console_putchar::dispatch(fid, args),
        _ => None,
    };
    routed.unwrap_or_else(|| miss(eid, fid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_eid_returns_not_supported() {
        // Direct test of the inner dispatcher; the outer trap path is
        // exercised by the integration suite.
        let (err, val) = dispatch_inner(0xDEAD, 0, [0; 6]);
        assert_eq!(err, SBI_ERR_NOT_SUPPORTED);
        assert_eq!(val, 0);
    }

    #[test]
    fn base_get_spec_version_v2_0() {
        let (err, val) = dispatch_inner(base::EID, 0, [0; 6]);
        assert_eq!(err, SBI_SUCCESS);
        assert_eq!(val, 0x0200_0000);
    }

    #[test]
    fn base_get_impl_id_is_xvisor() {
        let (err, val) = dispatch_inner(base::EID, 1, [0; 6]);
        assert_eq!(err, SBI_SUCCESS);
        assert_eq!(val, base::SBI_IMPL_ID_XVISOR);
    }

    #[test]
    fn probe_extension_recognises_every_supported_eid() {
        for probed in [
            base::EID,
            time::EID,
            ipi::EID,
            rfence::EID,
            hsm::EID,
            srst::EID,
            dbcn::EID,
            legacy_set_timer::EID,
            legacy_console_putchar::EID,
        ] {
            let mut args = [0usize; 6];
            args[0] = probed;
            let (err, val) = dispatch_inner(base::EID, 3, args);
            assert_eq!(err, SBI_SUCCESS, "eid 0x{:x}", probed);
            assert_eq!(val, 1, "eid 0x{:x}", probed);
        }
    }

    #[test]
    fn probe_extension_rejects_unknown() {
        let mut args = [0usize; 6];
        args[0] = 0xDEAD;
        let (err, val) = dispatch_inner(base::EID, 3, args);
        assert_eq!(err, SBI_SUCCESS);
        assert_eq!(val, 0);
    }

    #[test]
    fn hsm_get_status_hart0_started() {
        let (err, val) = dispatch_inner(hsm::EID, 2, [0; 6]);
        assert_eq!(err, SBI_SUCCESS);
        assert_eq!(val, hsm::STATE_STARTED);
    }

    #[test]
    fn hsm_hart_start_hart0_already_available() {
        let (err, _val) = dispatch_inner(hsm::EID, 0, [0; 6]);
        assert_eq!(err, SBI_ERR_ALREADY_AVAILABLE);
    }

    #[test]
    fn hsm_hart_start_nonzero_invalid_param() {
        let mut args = [0usize; 6];
        args[0] = 1;
        let (err, _val) = dispatch_inner(hsm::EID, 0, args);
        assert_eq!(err, SBI_ERR_INVALID_PARAM);
    }

    #[test]
    fn dbcn_console_write_zero_bytes_succeeds() {
        // num_bytes=0, addr_lo=arbitrary, addr_hi=0; should not touch addr.
        let (err, val) = dispatch_inner(dbcn::EID, 0, [0, 0xDEAD, 0, 0, 0, 0]);
        assert_eq!(err, SBI_SUCCESS);
        assert_eq!(val, 0);
    }

    #[test]
    fn dbcn_console_write_rejects_a2_nonzero_on_rv64() {
        let (err, val) = dispatch_inner(dbcn::EID, 0, [1, 0x8020_0000, 1, 0, 0, 0]);
        assert_eq!(err, SBI_ERR_FAILED);
        assert_eq!(val, 0);
    }

    #[test]
    fn srst_reset_type_shutdown_is_zero() {
        assert_eq!(srst::ResetType::Shutdown as u32, 0);
        assert_eq!(srst::ResetReason::NoReason as u32, 0);
    }
}
