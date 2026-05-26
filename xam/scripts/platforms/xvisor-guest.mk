# xam/scripts/platforms/xvisor-guest.mk — runner for PLATFORM=xvisor-guest
#
# Delegates to the xvisor Rust workspace's top-level Makefile, passing the
# freshly built guest kernel binary via X_GUEST=. Requires $(XVISOR_HOME)
# to point at the xvisor repo root (the project's xvisor/ subdir).

ifndef XVISOR_HOME
  $(error XVISOR_HOME is not set; cannot run PLATFORM=xvisor-guest)
endif

run-platform: kernel
	@$(MAKE) -C $(XVISOR_HOME) run X_GUEST=$(OUT_BIN)

.PHONY: run-platform
