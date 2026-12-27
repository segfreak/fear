DOT  			?= dot
DOTFLAGS		?= -Grankdir=TB -Granksep=1.2 -Gnodesep=0.3
DOTIMG			?= svg

CC 				?= cc
CFLAGS 			?= -O2 -fPIC -Wall -Wextra -Werror

AR 				?= ar

BACKEND 		?= cranelift

STDERR_REDIRECT	?= # 2>/dev/null

OBJDUMP			?= objdump
CARGO_PROFILE	?=
CARGO_TARGET_DIR ?= target
FEARC 			?= cargo run --quiet --bin fearc --
FEARC_FLAGS 	?= --pic --opt none --backend-opt aggressive --host-cpu -b $(BACKEND)
FEAROPT 		?= cargo run --quiet --bin fear-opt --
FEAROPT_FLAGS 	?= --opt aggressive
FEARDUMP 		?= cargo run --quiet --bin fear-dump --
FEARDIS 		?= cargo run --quiet --bin fear-dis --
FEARJIT 		?= cargo run --quiet --bin fear-jit --
FEARJIT_FLAGS 	?= -l ./$(SUPPORT_SO) --opt none -b $(BACKEND) --

SUPPORT_SO 		:= libsupport.so
SUPPORT_A		:= libsupport.a
SUPPORT_OBJ		:= support.o

SOURCES 		:= $(wildcard *.ftm)
BMODULES 		:= $(SOURCES:.ftm=.fbm)
OBJECTS 		:= $(SOURCES:.ftm=.o)
TARGETS 		:= $(SOURCES:.ftm=.x)
UNOPT_OBJECTS 	:= $(SOURCES:.ftm=.unopt.o)
UNOPT_TARGETS 	:= $(SOURCES:.ftm=.unopt.x)
DISASMS 		:= $(SOURCES:.ftm=.dis)
UNOPT_DISASMS 	:= $(SOURCES:.ftm=.unopt.dis)
OPT_CFG_GRAPHS 	:= $(BMODULES:.fbm=.opt.cfg.$(DOTIMG))
OPT_DFG_GRAPHS 	:= $(BMODULES:.fbm=.opt.dfg.$(DOTIMG))
CFG_GRAPHS 		:= $(SOURCES:.ftm=.cfg.$(DOTIMG))
DFG_GRAPHS 		:= $(SOURCES:.ftm=.dfg.$(DOTIMG))
GRAPHS 			:= $(CFG_GRAPHS) $(DFG_GRAPHS)
OPT_GRAPHS 		:= $(OPT_CFG_GRAPHS) $(OPT_DFG_GRAPHS)

.PHONY: all opt graph optgraph disasm disasm-unopt support run clean test jit-test test-unopt jit-test-unopt $(TEST_TARGETS) $(JIT_TARGETS) $(UNOPT_TEST_TARGETS) $(UNOPT_JIT_TARGETS)

all: $(BMODULES) $(GRAPHS) $(OPT_GRAPHS) $(UNOPT_OBJECTS) $(OBJECTS) $(UNOPT_TARGETS) $(TARGETS) $(DISASMS) $(UNOPT_DISASMS)
support: $(SUPPORT_A) $(SUPPORT_SO)
opt: $(BMODULES)
graph: $(GRAPHS)
optgraph: $(OPT_GRAPHS)
disasm: $(DISASMS)
disasm-unopt: $(UNOPT_DISASMS)

TEST_TARGETS := $(addprefix test-,$(TARGETS))
JIT_TARGETS  := $(addprefix jit-test-,$(BMODULES))
UNOPT_TEST_TARGETS 	:= $(addprefix test-unopt-,$(UNOPT_TARGETS))
UNOPT_JIT_TARGETS  	:= $(addprefix jit-test-unopt-,$(SOURCES))

test: $(TEST_TARGETS)

$(TEST_TARGETS): test-%: %
	@set -e; \
	tmp=$$(mktemp); \
	tracing=$$(mktemp); \
	trap 'rm -f "$$tmp" "$$tracing"' EXIT; \
	base="$*"; \
	expected="expected/$${base%.x}.stdout"; \
	printf '  %-12s %-32s ..' 'TEST' "$$base" > "$$tracing"; \
	if [ ! -f "$$expected" ]; then \
		printf ' MISSING: %s\n' "$$expected" >> "$$tracing"; \
		cat "$$tracing"; \
		exit 0; \
	fi; \
	if ! ./"$$base" > "$$tmp" 2>&1; then \
		status=$$?; \
		printf ' CRASHED: %d\n' "$$status" >> "$$tracing"; \
		cat "$$tracing"; \
		exit $$status; \
	fi; \
	if diff -u "$$expected" "$$tmp" > /dev/null; then \
		printf ' OK\n' >> "$$tracing"; \
		cat "$$tracing"; \
	else \
		printf ' FAILED\n' >> "$$tracing"; \
		cat "$$tracing"; \
		diff -u "$$expected" "$$tmp" || true; \
		exit 1; \
	fi

jit-test: $(JIT_TARGETS)

$(JIT_TARGETS): jit-test-%: % $(SUPPORT_SO)
	@set -e; \
	tmp=$$(mktemp); \
	tracing=$$(mktemp); \
	trap 'rm -f "$$tmp" "$$tracing"' EXIT; \
	base="$*"; \
	expected="expected/$${base%.fbm}.stdout"; \
	printf '  %-12s %-32s ..' 'JIT-TEST' "$$base" > "$$tracing"; \
	if [ ! -f "$$expected" ]; then \
		printf ' MISSING: %s\n' "$$expected" >> "$$tracing"; \
		cat "$$tracing"; \
		exit 0; \
	fi; \
	if ! $(FEARJIT) $(FEARJIT_FLAGS) "$$base" > "$$tmp" $(STDERR_REDIRECT); then \
		status=$$?; \
		printf ' CRASHED: %d\n' "$$status" >> "$$tracing"; \
		cat "$$tracing"; \
		exit $$status; \
	fi; \
	if diff -u "$$expected" "$$tmp" > /dev/null; then \
		printf ' OK\n' >> "$$tracing"; \
		cat "$$tracing"; \
	else \
		printf ' FAILED\n' >> "$$tracing"; \
		cat "$$tracing"; \
		diff -u "$$expected" "$$tmp" || true; \
		exit 1; \
	fi

test-unopt: $(UNOPT_TEST_TARGETS)

$(UNOPT_TEST_TARGETS): test-unopt-%: %
	@set -e; \
	tmp=$$(mktemp); \
	tracing=$$(mktemp); \
	trap 'rm -f "$$tmp" "$$tracing"' EXIT; \
	base="$*"; \
	expected="expected/$${base%.unopt.x}.stdout"; \
	printf '  %-12s %-32s ..' 'TEST-UNOPT' "$$base" > "$$tracing"; \
	if [ ! -f "$$expected" ]; then \
		printf ' MISSING: %s\n' "$$expected" >> "$$tracing"; \
		cat "$$tracing"; \
		exit 0; \
	fi; \
	if ! ./"$$base" > "$$tmp" 2>&1; then \
		status=$$?; \
		printf ' CRASHED: %d\n' "$$status" >> "$$tracing"; \
		cat "$$tracing"; \
		exit $$status; \
	fi; \
	if diff -u "$$expected" "$$tmp" > /dev/null; then \
		printf ' OK\n' >> "$$tracing"; \
		cat "$$tracing"; \
	else \
		printf ' FAILED\n' >> "$$tracing"; \
		cat "$$tracing"; \
		diff -u "$$expected" "$$tmp" || true; \
		exit 1; \
	fi

jit-test-unopt: $(UNOPT_JIT_TARGETS)

$(UNOPT_JIT_TARGETS): jit-test-unopt-%: % $(SUPPORT_SO)
	@set -e; \
	tmp=$$(mktemp); \
	tracing=$$(mktemp); \
	trap 'rm -f "$$tmp" "$$tracing"' EXIT; \
	base="$*"; \
	expected="expected/$${base%.ftm}.stdout"; \
	printf '  %-12s %-32s ..' 'JIT-UNOPT' "$$base" > "$$tracing"; \
	if [ ! -f "$$expected" ]; then \
		printf ' MISSING: %s\n' "$$expected" >> "$$tracing"; \
		cat "$$tracing"; \
		exit 0; \
	fi; \
	if ! $(FEARJIT) $(FEARJIT_FLAGS) "$$base" > "$$tmp" $(STDERR_REDIRECT); then \
		status=$$?; \
		printf ' CRASHED: %d\n' "$$status" >> "$$tracing"; \
		cat "$$tracing"; \
		exit $$status; \
	fi; \
	if diff -u "$$expected" "$$tmp" > /dev/null; then \
		printf ' OK\n' >> "$$tracing"; \
		cat "$$tracing"; \
	else \
		printf ' FAILED\n' >> "$$tracing"; \
		cat "$$tracing"; \
		diff -u "$$expected" "$$tmp" || true; \
		exit 1; \
	fi

$(SUPPORT_OBJ): support.c
	@printf '  %-12s %-32s -> %s\n' 'CC' '$<' '$@'
	@$(CC) $(CFLAGS) -c $< -o $@

$(SUPPORT_SO): $(SUPPORT_OBJ)
	@printf '  %-12s %-32s -> %s\n' 'LD-SO' '$<' '$@'
	@$(CC) -shared $< -o $@

$(SUPPORT_A): $(SUPPORT_OBJ)
	@printf '  %-12s %-32s -> %s\n' 'AR' '$<' '$@'
	@$(AR) rcs $@ $<

%.dis: %.o
	@printf '  %-12s %-32s -> %s\n' 'OBJDUMP' '$<' '$@'
	@$(OBJDUMP) -d --show-raw-insn --line-numbers --demangle $< > $@

%.fbm: %.ftm
	@printf '  %-12s %-32s -> %s\n' 'FTMOPT' '$<' '$@'
	@$(FEAROPT) $(FEAROPT_FLAGS) $< -o $@ $(STDERR_REDIRECT)
	@$(FEARDIS) $@ -o $@ $(STDERR_REDIRECT)

%.o: %.fbm
	@printf '  %-12s %-32s -> %s\n' 'FBMC' '$<' '$@'
	@$(FEARC) $(FEARC_FLAGS) $< -o $@ $(STDERR_REDIRECT)

%.x: %.o $(SUPPORT_OBJ)
	@printf '  %-12s %-32s -> %s\n' 'LD' '$<' '$@'
	@$(CC) $(CFLAGS) $< $(SUPPORT_OBJ) -o $@

%.unopt.o: %.ftm
	@printf '  %-12s %-32s -> %s\n' 'FTMC' '$<' '$@'
	@$(FEARC) $(FEARC_FLAGS) $< -o $@ $(STDERR_REDIRECT)

%.unopt.x: %.unopt.o $(SUPPORT_OBJ)
	@printf '  %-12s %-32s -> %s\n' 'LD-UNOPT' '$<' '$@'
	@$(CC) $(CFLAGS) $< $(SUPPORT_OBJ) -o $@ $(STDERR_REDIRECT)

%.cfg.dot: %.ftm
	@$(FEARDUMP) --dump cfg $< -o $@ $(STDERR_REDIRECT)

%.dfg.dot: %.ftm
	@$(FEARDUMP) --dump dfg $< -o $@ $(STDERR_REDIRECT)

%.opt.cfg.dot: %.fbm
	@$(FEARDUMP) --dump cfg $< -o $@ $(STDERR_REDIRECT)

%.opt.dfg.dot: %.fbm
	@$(FEARDUMP) --dump dfg $< -o $@ $(STDERR_REDIRECT)

%.cfg.$(DOTIMG): %.cfg.dot
	@$(DOT) $(DOTFLAGS) -T$(DOTIMG) $< -o $@

%.dfg.$(DOTIMG): %.dfg.dot
	@$(DOT) -T$(DOTIMG) $< -o $@

run: $(TARGETS)
	@set -e; \
	for target in $(TARGETS); do \
		printf '  %-12s %-32s ..' 'EXEC' "$$target"; \
		if ./$$target > /dev/null; then \
			printf ' OK\n'; \
		else \
			status=$$?; \
			printf ' FAILED: %d\n' "$$status"; \
			exit $$status; \
		fi; \
	done

clean:
	@rm -rf *.o *.png *.svg *.dot *.fbm *.x *.dis *.so $(STATE_DIR)
