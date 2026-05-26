//! `Zone` — one guest's extent: vCPU + RAM range + entry GPA.
//!
//! Single-guest this iteration. `create_default` is the load-and-launch
//! pipeline: it extends the G-stage table with the guest's RAM mapping,
//! copies `GUEST_BLOB` into the static `GUEST_RAM`, programs the vCPU's
//! entry CSR shadows, then publishes the G-stage table via `mm::install`.

use core::fmt::Write;

use crate::{
    hal::{
        arch::{mm, mm::sv39x4::LeafFlags},
        platform::uart::writer,
    },
    vcpu::context::VCpu,
    vm::loader::{GUEST_BLOB, GUEST_RAM_SIZE, copy_blob_into_guest_ram, guest_ram_hpa},
};

/// Guest entry GPA. Pinned by the xvisor-guest xam platform's
/// `kernel-base = 0x80200000`.
pub const GUEST_ENTRY_GPA: usize = 0x8020_0000;

/// `hstatus.SPV` — sret enters V=1.
const HSTATUS_SPV: usize = 1 << 7;
/// `hstatus.SPVP` — HS-mode `hlv`/`hsv` access as guest.
const HSTATUS_SPVP: usize = 1 << 8;
/// `sstatus.SPP` — sret returns to S-mode (VS-mode in V=1).
const SSTATUS_SPP: usize = 1 << 8;
/// `sstatus.FS` initial — give the guest an FP unit it can dirty.
const SSTATUS_FS_INITIAL: usize = 1 << 13;

/// Configured guest extent. One per system.
///
/// The `ram_*` / `entry_gpa` / `dtb_gpa` fields are vocabulary for future
/// multi-zone code (P4+); the current single-guest demo only uses `vcpu`.
#[allow(dead_code)]
pub struct Zone {
    /// vCPU 0 — its `guest` field carries the initial-entry state.
    pub vcpu: VCpu,
    /// Guest RAM base in GPA space (== entry).
    pub ram_base_gpa: usize,
    /// Guest RAM size in bytes.
    pub ram_size: usize,
    /// Initial guest PC (== `ram_base_gpa`).
    pub entry_gpa: usize,
    /// DTB pointer the guest sees in `a1`. 0 this iteration (no DTB).
    pub dtb_gpa: usize,
}

impl Zone {
    /// Build the default zone: extends the G-stage table built by
    /// `mm::init` with an identity-map of the guest's RAM range; copies
    /// `GUEST_BLOB` into the static `GUEST_RAM`; initialises the vCPU
    /// CSR shadows; calls `mm::install` (which writes `hgatp`, fences,
    /// publishes the AtomicPtr); walks the published table for the
    /// entry GPA and emits `xvisor: guest-mm ok`; returns.
    pub fn create_default() -> Self {
        // 1. Identity-map guest RAM on the pre-publish table. GUEST_RAM lives in
        //    xvisor's BSS, so HPA == address-of-GUEST_RAM; we identity-map *GPA → that
        //    HPA*, not GPA → GPA, so the guest's GPA `0x80200000` translates to the
        //    static array's HPA.
        let hpa_base = guest_ram_hpa();
        let flags = LeafFlags {
            r: true,
            w: true,
            x: true,
        };
        mm::map_range_4k(GUEST_ENTRY_GPA, hpa_base, GUEST_RAM_SIZE, flags);

        // 2. Copy the blob into the backing RAM (rejects ELF, checks size).
        copy_blob_into_guest_ram();

        // 3. Initialise vCPU CSR shadows for the first sret into VS-mode.
        let mut vcpu = VCpu::new();
        vcpu.guest.sepc = GUEST_ENTRY_GPA;
        vcpu.guest.sstatus = SSTATUS_SPP | SSTATUS_FS_INITIAL;
        vcpu.guest.hstatus = HSTATUS_SPV | HSTATUS_SPVP;
        vcpu.guest.x[10] = 0; // a0 = hartid
        vcpu.guest.x[11] = 0; // a1 = dtb (nil this iteration)

        // 4. Publish the G-stage table (hgatp + hfence.gvma + AtomicPtr CAS).
        mm::install();

        // 5. Self-check: walk the published table for the entry GPA. The PTE must be
        //    valid; on success emit a single sentinel line so test harnesses can grep
        //    for it.
        let pte = mm::table()
            .expect("xvisor: mm::table() returned None after install")
            .walk(GUEST_ENTRY_GPA);
        if !pte.is_valid() {
            panic!(
                "xvisor: guest-mm self-check failed: walk(0x{:x}) returned invalid PTE",
                GUEST_ENTRY_GPA
            );
        }
        let _ = writeln!(writer(), "xvisor: guest-mm ok");

        Zone {
            vcpu,
            ram_base_gpa: GUEST_ENTRY_GPA,
            ram_size: GUEST_RAM_SIZE,
            entry_gpa: GUEST_ENTRY_GPA,
            dtb_gpa: 0,
        }
    }
}

/// Compile-time pin: `GUEST_BLOB`'s embedded path is honored. Used as an
/// anti-dead-code anchor so the loader's `pub const` does not get pruned
/// by LTO before `create_default` references it.
const _: usize = GUEST_BLOB.len();
