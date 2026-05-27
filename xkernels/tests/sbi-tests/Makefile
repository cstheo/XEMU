.PHONY: all run clean latest $(ALL)

# This suite exercises the SBI v2.0 shim served by xvisor; tests run
# inside a VS-mode guest and require the xvisor-guest xam platform.
# Refuse any other platform to make C-28 mechanical.
ifneq ($(PLATFORM),xvisor-guest)
$(error sbi-tests requires PLATFORM=xvisor-guest (got "$(PLATFORM)"))
endif

export DEBUG  ?= n
export LOG    ?= off

RESULT = .result
$(shell > $(RESULT))

COLOR_RED   = \033[1;31m
COLOR_GREEN = \033[1;32m
COLOR_NONE  = \033[0m

TIMEOUT ?= 60
TEST    ?=
SRCS     = $(shell find src/ -name "*.[cS]")

# Test keys. `r` (srst) MUST be last per PLAN C-33; the aggregator boots
# each test in its own QEMU lifecycle, so srst's no-return is contained.
ALL      = b t d i f h r

name = $(patsubst b,base,$(patsubst t,time,$(patsubst d,dbcn,\
       $(patsubst i,ipi,$(patsubst f,rfence,$(patsubst h,hsm,\
       $(patsubst r,srst,$(1))))))))

all: $(addprefix .run., $(if $(TEST),$(TEST),$(ALL)))

$(ALL): %: .run.%

.run.%: latest
	@echo 'K = sbitest'                         >  .mk.$*
	@echo 'SRCS = $(SRCS)'                      >> .mk.$*
	@echo 'CFLAGS += -DMAINARGS="\"$*\"" -I$(shell pwd)/include' >> .mk.$*
	@echo 'include $$(AM_HOME)/Makefile'        >> .mk.$*
	@rm -rf build/
ifeq ($(DEBUG),y)
	@make -f .mk.$* run
else
	@timeout $(TIMEOUT) make -s -f .mk.$* run > .output.$* 2>&1 || true
	@if grep -q "GOOD TRAP" .output.$*; then \
		printf "[%14s] $(COLOR_GREEN)PASS$(COLOR_NONE)\n" $(call name,$*) >> $(RESULT); \
	else \
		printf "[%14s] $(COLOR_RED)***FAIL***$(COLOR_NONE)\n" $(call name,$*) >> $(RESULT); \
	fi
	@rm -f .output.$*
endif
	-@rm -f .mk.$*

run: all
	@cat $(RESULT)
	@grep -q "FAIL" $(RESULT); F=$$?; rm -f $(RESULT); test $$F -ne 0

clean:
	rm -rf .mk.* .run.* build/ $(RESULT) .output*

latest:
