# xvisor Makefile — Type-1 RISC-V hypervisor.
#
# Targets:
#   make            -> alias of `make build` (release)
#   make build      -> build guests/hello.bin (if needed) + cargo build
#   make run        -> build + launch QEMU on -machine virt with H-extension
#   make fmt        -> cargo fmt --all
#   make clippy     -> cargo clippy with -D warnings
#   make test       -> no-op (xvisor is bin-only; host test harness lands later)
#   make clean      -> cargo clean + remove built guest blob
#
# The guest binary is selected by X_GUEST=<path-to-.bin>; defaults to the
# committed `xvisor/guests/hello.S`-derived `hello.bin`. The xam runner
# `xam/scripts/platforms/xvisor-guest.mk` invokes us with
# `make -C $(XVISOR_HOME) run X_GUEST=<path>`, mirroring xemu's `FILE=`
# convention.

SHELL          := /bin/bash
.SHELLFLAGS    := -e -o pipefail -c

CARGO          ?= cargo
TARGET         ?= riscv64gc-unknown-none-elf
MODE           ?= release
OUT_BIN        := target/$(TARGET)/$(MODE)/xvisor

# Default guest blob: built from guests/hello.S as a stand-alone fallback
# so `make run` works without xam-side wiring.
X_GUEST        ?= guests/hello.bin
export X_GUEST

# Cross toolchain for building the guest blob from .S sources.
RV_AS          ?= riscv64-unknown-elf-as
RV_OBJCOPY     ?= riscv64-unknown-elf-objcopy

QEMU_SYSTEM    ?= qemu-system-riscv64
QEMU_MACHINE   ?= virt
QEMU_CPU       ?= rv64,h=true
QEMU_HARTS     ?= 1
QEMU_MEM       ?= 256M
QEMU_BIOS      ?= default

# `X_QEMU_EXTRA` is appended to QEMU_FLAGS so callers can pass extra `-cpu`
# (or any other) flags from the command line. When both `-cpu` flags are
# present, QEMU honours the **last** one — drive Sstc-absent regression
# tests as: `make run X_QEMU_EXTRA='-cpu rv64,h=true,sstc=false'`.
X_QEMU_EXTRA   ?=

QEMU_FLAGS = \
  -nographic \
  -machine $(QEMU_MACHINE) \
  -cpu $(QEMU_CPU) \
  -smp $(QEMU_HARTS) \
  -m $(QEMU_MEM) \
  -bios $(QEMU_BIOS) \
  -kernel $(OUT_BIN) \
  $(X_QEMU_EXTRA)

# Rule: guests/<name>.bin built from guests/<name>.S via as + objcopy.
guests/%.bin: guests/%.S
	$(RV_AS) -march=rv64gc -o guests/$*.o $<
	$(RV_OBJCOPY) -O binary guests/$*.o guests/$*.bin
	@rm -f guests/$*.o

build: $(X_GUEST)
	$(CARGO) build --$(MODE) --target $(TARGET)

run: build
	$(QEMU_SYSTEM) $(QEMU_FLAGS)

fmt:
	$(CARGO) fmt --all

clippy:
	$(CARGO) clippy --target $(TARGET) --bins -- -D warnings

test:
	@echo "xvisor: no host-runnable tests yet"

clean:
	$(CARGO) clean
	@rm -f guests/*.bin guests/*.o

.DEFAULT_GOAL := build
.PHONY: build run fmt clippy test clean
