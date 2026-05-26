# Research: Guest Binary Handoff — How Hypervisors Receive the Guest Image

- Query: How does xvisor accept the guest binary at build/run time, and what does prior art do?
- Scope: external (mixed with one internal grounding ref)
- Date: 2026-05-24

## TL;DR

- **Two dominant patterns in the Rust + RISC-V H-ext space:**
  1. **QEMU `-device loader,file=...,addr=...`** (or `-device guest-loader`) — used by hvisor (`linux2`/`zone0`), salus, riscv-hypervisor (for the hypervisor itself; guest is `include_bytes!`d). QEMU writes the file blob into emulated RAM at the requested HPA *before* CPU reset.
  2. **`include_bytes!` macro** — used by riscv-hypervisor (`vm/vconfig.rs`) for guests, the simplest pattern: the guest binary becomes a `&'static [u8]` and is `core::ptr::copy_nonoverlapping`'d into G-stage memory at boot.
- **Classic Xvisor (C)** uses runtime XSCRIPT (`vfs guest_load_list`) reading from a VFS-mounted disk; flexibility at the cost of an entire VFS+disk stack — not appropriate for our P3 bar.
- **Salus** rides on QEMU's `guest-loader` device, which writes a `multiboot,kernel` node into the FDT. Salus then reads `fdt.host_kernel_region()` to find the HPA + size.
- **For our P3 bar (run a single xkernels app as VS-mode guest, simplest-but-extensible):** `include_bytes!` keyed by a Cargo env-var path (`X_GUEST` or `XVISOR_GUEST_BIN`) is the cleanest mirror of `xemu`'s existing `FILE=` convention. QEMU `-device loader` is the natural second-stage upgrade if/when we want hot-swap or multi-guest.

## Comparison table

| Project | Mechanism | Format | Build-time vs run-time | Multi-guest? | Code reference |
| ------- | --------- | ------ | ----------------------- | ------------ | -------------- |
| hvisor | `-device loader,file=...,addr=...` (×2: kernel + DTB) | raw `.bin` (`force-raw=on`) | run-time (QEMU pre-loads RAM before CPU reset) | Yes (loop or per-zone CLI) | `platform/riscv64/qemu-plic/platform.mk:21-24` |
| salus | `-device guest-loader,kernel=<path>,addr=...`, FDT-mediated handoff | raw `Image` | run-time | Yes (FDT carries N modules) | `scripts/run_linux.sh:11`; `src/main.rs:198`; `device-tree/src/fdt.rs:55` |
| riscv-hypervisor | `include_bytes!("../../guests/.../*.bin")` selected by `vm_configs.json` name | raw `.bin` | **build-time** (constant array baked into the hypervisor ELF) | Yes via `vm_configs.json` list | `src/vm/vconfig.rs:62-120`; `vm_configs.json` |
| Xvisor (C) | XSCRIPT `vfs guest_load_list <guest> <nor_flash.list>` from a mounted disk | DTS-described layers (NOR flash, raw RAM, ELF) | run-time | Yes (per-`guest create`) | `tests/riscv/virt64/xscript/one_guest_virt64.xscript:11`; `tests/riscv/virt64/linux/cmdlist:1-4` |
| rvvisor | `virtio-blk` disk + ELF parsing | ELF (PT_LOAD-by-section) | run-time | One-shot only | `hypervisor/src/guest.rs:32-100` |

## Detailed notes per project

### 1. hvisor (most relevant precedent)

**File:** `platform/riscv64/qemu-plic/platform.mk:13-25`

```
QEMU_ARGS := -machine virt,aclint=on
QEMU_ARGS += -bios default
QEMU_ARGS += -cpu rv64
QEMU_ARGS += -smp 4
QEMU_ARGS += -m 4G
QEMU_ARGS += -nographic
QEMU_ARGS += -kernel $(hvisor_bin)
QEMU_ARGS += -device loader,file="$(zone0_kernel)",addr=0x90000000,force-raw=on
QEMU_ARGS += -device loader,file="$(zone0_dtb)",addr=0x8f000000,force-raw=on
```

Then `platform/riscv64/qemu-plic/board.rs:42-44` declares the matching constants the Rust hypervisor reads back:

```
pub const ROOT_ZONE_DTB_ADDR: u64 = 0x8f000000;
pub const ROOT_ZONE_KERNEL_ADDR: u64 = 0x90000000;
pub const ROOT_ZONE_ENTRY: u64 = 0x90000000;
```

The hypervisor never re-copies the kernel. It identity-maps `0x90000000` into G-stage and the VS-mode pc starts at `0x90000000` directly (see `src/arch/riscv64/cpu.rs:66-83`, `reset_regs`).

**Why this works for hvisor:** Multi-zone, multi-platform; the platform.mk decides what kernels go where; the build of the hvisor binary itself is independent of the guest. **Cost:** the guest's HPA must be hard-coded into both the platform.mk and `board.rs` — they must agree.

### 2. salus (FDT-mediated)

**File:** `scripts/run_linux.sh:11`

```
-device guest-loader,kernel=${LINUX_BIN},addr=${KERNEL_ADDR}
```

QEMU's `guest-loader` device differs from plain `-device loader` in that it also **patches the FDT** to add `multiboot,module` nodes pointing at the loaded image. Salus then reads those nodes:

`device-tree/src/fdt.rs:54-62`:

```rust
pub fn host_kernel_region(&self) -> Option<FdtMemoryRegion> {
    self.get_module_node_region("multiboot,kernel")
}
pub fn host_initramfs_region(&self) -> Option<FdtMemoryRegion> {
    self.get_module_node_region("multiboot,ramdisk")
}
```

`src/main.rs:198-205` reserves the region and `src/host_vm.rs:154-313` (`HostVmLoader::build_address_space`) maps it into the host VM as **measured pages** (no copy — the QEMU-loaded HPA is mapped directly into G-stage).

**Implication for us:** salus's pattern requires (a) a guest device tree, (b) FDT parsing of `multiboot,*` nodes, (c) trusting QEMU's `guest-loader`. Too much machinery for a P3 hello-world demo.

### 3. riscv-hypervisor (closest analog to our needs)

**File:** `src/vm/vconfig.rs:62-92`

```rust
static GUEST_HELLO_WORLD_BIN: [u8; include_bytes!("../../guests/hello-world/hello-world.bin")
    .len()] = *include_bytes!("../../guests/hello-world/hello-world.bin");
// ... one per guest ...

pub fn kernel_image(kernel: &str) -> &'static [u8] {
    if kernel.eq_ignore_ascii_case("hello-world") {
        return GUEST_HELLO_WORLD_BIN.as_ref();
    }
    // ...
}
```

`vm_configs.json` (root of repo) names the guest by string key:

```json
{ "name": "rcore-guest6", "kernel": "rCore-Tutorial-v3-ch6", "entry": "0xc0200000", ... }
```

The runtime then `core::ptr::copy_nonoverlapping`s the `&'static [u8]` into G-stage-mapped RAM:

`src/vm/vm.rs:109-119`:

```rust
let kernel_entry_paddr = guest_page_table.translate(kernel_entry)?;
let kernel_image = kernel_image(vm_config.kernel);
unsafe {
    core::ptr::copy_nonoverlapping(
        kernel_image.as_ptr(),
        kernel_entry_paddr.as_usize() as *mut u8,
        kernel_image.len(),
    );
}
```

**Pros:** zero QEMU coupling, atomic `make run` (no separate prebuild step). **Cons:** the guest is in the hypervisor's `.rodata`, so changing the guest requires rebuilding xvisor (acceptable cost for P3).

### 4. Xvisor classic (C)

**File:** `tests/riscv/virt64/xscript/one_guest_virt64.xscript`

```
shmem create default 0x1000000 21
vfs guest_fdt_load guest0 /images/riscv/virt64-guest.dtb 2 mem0,physical_size,physsize,0x10000000 ...
guest create guest0
vfs guest_load_list guest0 /images/riscv/virt64/nor_flash.list
```

`tests/riscv/virt64/linux/cmdlist`:

```
copy 0x80200000 0x00100000 0x1E00000
copy 0x83000000 0x01F00000 0x020000
copy 0x83100000 0x02000000 0x1000000
start_linux_fdt 0x80200000 0x83000000 0x83100000 0x1000000
```

The DTS describes the guest's address space (`tests/riscv/virt64/virt64-guest.dts:24-175`), and `nor_flash.list` maps file blobs to NOR-flash GPAs. `guest_load_list` is the runtime equivalent of `objcopy -O binary` + `memcpy`.

**Verdict:** powerful but requires a VFS layer and a CLI; off-axis for a Rust P3 demo.

### 5. rvvisor (sanity check; not adopted)

`hypervisor/src/guest.rs:32-100` — reads the guest from virtio-blk, parses ELF with `elf_rs`, copies sections by GPA. Demonstrates the **ELF route**; rejected for us because xkernels apps are already linked with a known LMA and `objcopy -O binary` gives us a flat blob we can place verbatim.

## Caveats / Not found

- Salus's `guest-loader` device is QEMU-specific (not a real-hardware boot protocol). Salus does have an alternative path on real Rivos hardware but we don't need it.
- hvisor's `-device loader` is identical to QEMU's generic loader; we already use this device in `xemu` tests, so re-using it incurs no new tooling.
- I did not find any of the four projects passing a *path string* into the hypervisor via cmdline (no `-append` parsing); they all either embed the guest at build time or rely on a pre-arranged HPA in emulated RAM.
- No prior art uses `cargo metadata` indirection to find the guest — all paths are either `include_bytes!` literal or QEMU CLI flags.
