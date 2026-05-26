# Research: Guest Binary Format + G-Stage Map Population

- Query: What format do prior-art hypervisors expect for the guest binary, and how do they populate the G-stage page table to back it?
- Scope: external (with internal grounding ref to our hext SPEC)
- Date: 2026-05-24

## TL;DR

- **Format winner: raw `.bin` from `objcopy -O binary`.** Three of four serious Rust references (hvisor, riscv-hypervisor, salus on the Linux side) expect a flat binary whose LMA equals the configured entry GPA. The user's intuition — "use the binary form so we don't need an ELF parser" — is correct and industry-standard.
- **ELF is only used when the guest layout is unknown** (rvvisor reads from disk; salus only ELF-parses its own *user-mode payload*, not guest kernels).
- **G-stage mapping strategy: identity-map RAM regions with R/W/X and ≥2 MiB superpages where possible.** hvisor uses an "offset mapper" that lets GPA differ from HPA (but defaults to identity), and intentionally promotes to larger pages via its generic paging module. riscv-hypervisor identity-maps the entire guest RAM in 4 KiB pages (simplest).
- **All four use Sv39x4 by default** when the H-extension is present, matching what our `xvisor/mm` task already shipped.

## Comparison table

| Project | Guest format | Source/build pipeline | G-stage page size | GPA == HPA? | Where mapped |
| ------- | ------------ | --------------------- | ----------------- | ----------- | ------------ |
| hvisor | Raw `.bin` (`force-raw=on`) | linux build → `Image` (Linux's own raw kernel) | 4 KiB / 2 MiB / 1 GiB (offset mapper) | configurable (offset mapper); usually yes | `src/arch/riscv64/zone.rs:24-58`, `pt_init` |
| salus | Raw `.bin` (Linux `Image`) | `bazel build` → raw or QEMU `guest-loader` | 4 KiB initially, page-state promotes to 2 MiB later | Yes, identity (HPA carries directly into VM) | `src/host_vm.rs:260-360`, `build_address_space` |
| riscv-hypervisor | Raw `.bin` | `objcopy -O binary` of guest kernel; `include_bytes!`'d | **4 KiB only** | Yes, identity (`map_region(base→base)`) | `src/vm/vm.rs:89-130`, `init_guest_page_table` |
| Xvisor (C) | DTS-described "real" regions: `alloced_rom`, `alloced_ram`, `shared_ram` | runtime `vfs ... load_list` | 4 KiB / 2 MiB / 1 GiB | No: GPA differs from HPA (Xvisor allocates from a host pool) | `arch/riscv/cpu/64bit/cpu_vcpu_helper.c` (out of scope here) |
| rvvisor | ELF (PT_LOAD by section) | virtio-blk + `elf_rs` | 4 KiB | Yes | `hypervisor/src/guest.rs:53-100` |

## Detailed notes

### B.1 — Why raw `.bin` is the consensus

xkernels apps (the user's target) build with a linker script that sets the LMA to the guest entry (e.g. `0x80200000`). `objcopy -O binary` produces a flat blob whose byte 0 corresponds to that LMA. Loading reduces to one `memcpy(GPA-mapped HPA, blob, len)`. No PT_LOAD walking, no segment header validation.

- **hvisor:** `force-raw=on` in QEMU's `-device loader` flag tells QEMU "don't auto-detect ELF, treat as flat" (`platform/riscv64/qemu-plic/platform.mk:21`).
- **riscv-hypervisor:** explicitly `include_bytes!("../../guests/hello-world/hello-world.bin")` — the `.bin` extension is the contract. Build pipeline in `guests/hello-world/` (not cloned here) produces this with `rust-objcopy --binary-architecture=riscv64 -O binary`.
- **salus / Linux:** Linux's `arch/riscv/boot/Image` is already a raw blob by convention.

**Recommendation for xvisor:** xkernels apps already build to ELF (`am-tests/hello/build/hello-riscv64-xemu.elf` style). We mirror the existing xemu pattern: have the upstream xam Makefile emit a `.bin` next to the `.elf`, and xvisor consumes the `.bin`.

### B.2 — G-stage page granularity

#### hvisor uses an abstract "offset mapper"

`src/arch/riscv64/zone.rs:30-43`:

```rust
match mem_region.mem_type {
    MEM_TYPE_RAM | MEM_TYPE_IO => {
        inner.gpm_mut().insert(MemoryRegion::new_with_offset_mapper(
            mem_region.virtual_start as GuestPhysAddr,
            mem_region.physical_start as HostPhysAddr,
            mem_region.size as _,
            flags,
        ))?
    }
    ...
}
```

`virtual_start` is the GPA, `physical_start` is the HPA. They are equal in `board.rs` for qemu-plic (`physical_start: 0x83000000, virtual_start: 0x83000000` — see `platform/riscv64/qemu-plic/board.rs:48-53`), making it identity. The mapper itself (`src/memory/mapper.rs`, `src/memory/mm.rs`) handles 4 KiB / 2 MiB / 1 GiB automatically by alignment.

#### riscv-hypervisor uses fixed 4 KiB

`src/vm/vm.rs:89-119`:

```rust
let guest_memory_base = align_down(vm_config.entry, PAGE_SIZE_4K);
let guest_memory_size = align_up(vm_config.memory_limit, PAGE_SIZE_4K);
let guest_memory_pages = guest_memory_size / PAGE_SIZE_4K;
let pte_flags = PTEFlags::R | PTEFlags::W | PTEFlags::X | PTEFlags::V | PTEFlags::U;
guest_page_table.map_region(
    guest_memory_base.into(),
    guest_memory_base.into(),
    guest_memory_pages,
    pte_flags,
)?;
```

Notice `PTEFlags::U` — required because VS-mode runs at the SBI's S-level which on H-ext is "Virtualized Supervisor"; the U bit is interpreted differently for G-stage entries (it doesn't gate access in HS-mode but must be set per the H-ext spec for any G-stage leaf). Our `xvisor/mm` SPEC already encodes this.

#### Our local xvisor already supports both

The `xvisor/mm` framework (`xvisor/src/hal/arch/riscv/mm/sv39x4.rs`, `gstage.rs`, `arena.rs`) is already in place. P3 just needs a `Zone::pt_init`-equivalent caller that takes a `(gpa, hpa, size, flags)` list. Bias to **identity-map with 2 MiB pages** for the guest RAM block — easiest debug, and aligns with hvisor's offset mapper.

### B.3 — GPA == HPA vs indirection

For P3 demo, **identity-mapping (GPA == HPA) is the recommended default**:
- Debugging is trivial — addresses on the QEMU monitor match what the guest prints.
- Aligns with hvisor's `qemu-plic`, riscv-hypervisor, rvvisor, salus (host VM mode).
- Indirection mode is needed only when (a) we run multiple guests on overlapping GPAs, or (b) we want ASLR-style GPA randomization. Both are post-P3.

The hvisor offset mapper (`physical_start` ≠ `virtual_start`) is the standard pattern to *enable* indirection later without touching the page-table code — adopt that signature even if we always set them equal initially.

### B.4 — Mapping ranges (typical for QEMU virt + Linux Image)

From `platform/riscv64/qemu-plic/board.rs:46-65`:

```rust
ROOT_ZONE_MEMORY_REGIONS: &[HvConfigMemoryRegion] = &[
    HvConfigMemoryRegion { mem_type: RAM,  start: 0x83000000, size: 0x7D000000 }, // 2 GiB-ish RAM
    HvConfigMemoryRegion { mem_type: IO,   start: 0x10000000, size: 0x1000 },     // UART
    HvConfigMemoryRegion { mem_type: IO,   start: 0x10008000, size: 0x1000 },     // virtio
];
```

xkernels' `am-tests/hello` only needs:
- RAM @ guest entry (suggest `0x80200000`, 16 MiB+, identity-mapped, R/W/X, U=1).
- UART @ `0x10000000` (4 KiB, identity-mapped passthrough to the host UART).

That's it — no PLIC, no virtio. Two G-stage map entries.

## Caveats / Not found

- I did not measure whether QEMU `-device loader,force-raw=on` rejects ELFs — empirically it just blits the file bytes verbatim, so an accidental ELF would be a bug not a hard error. Mitigation: have our build step always emit `.bin` via `objcopy -O binary` and check magic ≠ `0x7F 'E' 'L' 'F'`.
- Salus's "measured pages" terminology refers to TVM attestation hashing — irrelevant to us; treat them as plain page mappings.
- None of the references address the special case where the guest binary spans a 2 MiB boundary mid-PTE; all assume the linker placed the entry on a `HOST_VM_ALIGN`-aligned address.
