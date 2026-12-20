DOT  			?= dot

CC 				?= cc
CFLAGS 			?= -O2 -fPIC -Wall -Wextra -Werror

BACKEND 		?= cranelift

OBJDUMP			?= objdump
FEARC 			?= cargo run --quiet --bin fearc --
FEARC_FLAGS 	?= --pic --opt none --backend-opt full --host-cpu -b $(BACKEND)
FEAROPT 		?= cargo run --quiet --bin fear-opt --
FEAROPT_FLAGS 	?= --opt default
FEARDUMP 		?= cargo run --quiet --bin fear-dump --
FEARDIS 		?= cargo run --quiet --bin fear-dis --
FEARJIT 		?= cargo run --quiet --bin fear-jit --
FEARJIT_FLAGS 	?= -l ./$(SUPPORT_LIB) --opt none -b $(BACKEND) --

SUPPORT_LIB 	:= libsupport.so
SUPPORT_OBJ		:= support.o

SOURCES 		:= $(wildcard *.ftm)
BMODULES 		:= $(SOURCES:.ftm=.fbm)
OBJECTS 		:= $(SOURCES:.ftm=.o)
TARGETS 		:= $(SOURCES:.ftm=.x)
DISASMS 		:= $(SOURCES:.ftm=.dis)
OPT_CFG_GRAPHS 	:= $(BMODULES:.fbm=.opt.cfg.png)
OPT_DFG_GRAPHS 	:= $(BMODULES:.fbm=.opt.dfg.png)
CFG_GRAPHS 		:= $(SOURCES:.ftm=.cfg.png)
DFG_GRAPHS 		:= $(SOURCES:.ftm=.dfg.png)
GRAPHS 			:= $(CFG_GRAPHS) $(DFG_GRAPHS)
OPT_GRAPHS 		:= $(OPT_CFG_GRAPHS) $(OPT_DFG_GRAPHS)

.PHONY: test pass-test all graph optgraph disasm run test clean

test: $(TARGETS) pass-test
	@set -e; \
	tmp=$$(mktemp); \
	trap 'rm -f "$$tmp"' EXIT; \
	for target in $(TARGETS); do \
		expected="expected/$${target%.x}.stdout"; \
		printf '  %-8s %-24s ..' 'TEST' "$$target"; \
		if [ ! -f "$$expected" ]; then \
			printf ' MISSING: %s\n' "$$expected"; \
			continue; \
		fi; \
		if ! ./"$$target" > "$$tmp"; then \
			status=$$?; \
			printf ' CRASHED: %d\n' "$$status"; \
			exit $$status; \
		fi; \
		if diff -u "$$expected" "$$tmp" > /dev/null; then \
			printf ' OK\n'; \
		else \
			printf ' FAILED\n'; \
			diff -u "$$expected" "$$tmp" || true; \
			exit 1; \
		fi; \
	done

pass-test: simplify.fbm strength_reduction.fbm cfg_merge_parameters.fbm cfg_simplify.ftm if_convert.ftm
	@set -e; \
	tmp=$$(mktemp); \
	optimized=$$(mktemp); \
	trap 'rm -f "$$tmp" "$$optimized"' EXIT; \
	$(FEARDIS) simplify.fbm --stdout > "$$tmp"; \
	if grep -Eq 'mul i32|xor i32|add i32 %[0-9]+, 0' "$$tmp"; then \
		printf '  %-8s %-24s .. FAILED: simplify identities remain\n' 'PASS-TEST' 'simplify.fbm'; \
		exit 1; \
	fi; \
	grep -Fq 'add i32' "$$tmp"; \
	grep -Fq 'cmp eq' "$$tmp"; \
	$(FEARDIS) strength_reduction.fbm --stdout > "$$tmp"; \
	if grep -Fq 'mul i32' "$$tmp"; then \
		printf '  %-8s %-24s .. FAILED: constant multiply remains\n' 'PASS-TEST' 'strength_reduction.fbm'; \
		exit 1; \
	fi; \
	grep -Fq 'lshr i32' "$$tmp"; \
	grep -Fq 'and i32' "$$tmp"; \
	grep -Fq 'sdiv i32' "$$tmp"; \
	grep -Fq 'srem i32' "$$tmp"; \
	$(FEARDIS) cfg_merge_parameters.fbm --stdout > "$$tmp"; \
	if [ "$$(awk '/define @single_pred_merge[(]/,/^}/' "$$tmp" | grep -c '^bb[0-9]')" -ne 1 ]; then \
		printf '  %-8s %-24s .. FAILED: parameterized successor was not merged\n' 'PASS-TEST' 'cfg_merge_parameters.fbm'; \
		exit 1; \
	fi; \
	$(FEAROPT) $(FEAROPT_FLAGS) cfg_simplify.ftm -o "$$optimized"; \
	$(FEARDIS) "$$optimized" --stdout > "$$tmp"; \
	if awk '/define @forwarding_arguments[(]/,/^}/' "$$tmp" | grep -Eq 'condbr|^bb[1-9]'; then \
		printf '  %-8s %-24s .. FAILED: simple diamond remains\n' 'PASS-TEST' 'cfg_simplify.ftm'; \
		exit 1; \
	fi; \
	awk '/define @forwarding_arguments[(]/,/^}/' "$$tmp" | grep -Fq 'select i32'; \
	$(FEAROPT) $(FEAROPT_FLAGS) if_convert.ftm -o "$$optimized"; \
	$(FEARDIS) "$$optimized" --stdout > "$$tmp"; \
	if awk '/define @choose[(]/,/^}/' "$$tmp" | grep -Eq 'condbr|^bb[1-9]'; then \
		printf '  %-8s %-24s .. FAILED: if-conversion diamond remains\n' 'PASS-TEST' 'if_convert.ftm'; \
		exit 1; \
	fi; \
	awk '/define @choose[(]/,/^}/' "$$tmp" | grep -Fq 'select i32'; \
	if [ "$$(awk '/define @choose_pair[(]/,/^}/' "$$tmp" | grep -c 'select i32')" -ne 1 ]; then \
		printf '  %-8s %-24s .. FAILED: duplicate PHI selections were not reused\n' 'PASS-TEST' 'if_convert.ftm'; \
		exit 1; \
	fi; \
	if awk '/define @choose_same[(]/,/^}/' "$$tmp" | grep -Fq 'select i32'; then \
		printf '  %-8s %-24s .. FAILED: identical incoming values got a select\n' 'PASS-TEST' 'if_convert.ftm'; \
		exit 1; \
	fi; \
	nested_branches=$$(awk '/define @choose_nested[(]/,/^}/' "$$tmp" | grep -c 'condbr' || true); \
	if [ "$$nested_branches" -ne 1 ]; then \
		printf '  %-8s %-24s .. FAILED: nested conversion/profitability shape changed\n' 'PASS-TEST' 'if_convert.ftm'; \
		exit 1; \
	fi; \
	awk '/define @choose_nested[(]/,/^}/' "$$tmp" | grep -Fq 'select i32'; \
	printf '  %-8s %-24s .. OK\n' 'PASS-TEST' 'simplify + strength reduction'

jit-test: $(BMODULES) $(SUPPORT_LIB)
	@set -e; \
	tmp=$$(mktemp); \
	trap 'rm -f "$$tmp"' EXIT; \
	for mod in $(BMODULES); do \
		expected="expected/$${mod%.fbm}.stdout"; \
		printf '  %-8s %-24s ..' 'JIT-TEST' "$$mod"; \
		if [ ! -f "$$expected" ]; then \
			printf ' MISSING: %s\n' "$$expected"; \
			continue; \
		fi; \
		if ! $(FEARJIT) $(FEARJIT_FLAGS) "$$mod" > "$$tmp"; then \
			status=$$?; \
			printf ' CRASHED: %d\n' "$$status"; \
			exit $$status; \
		fi; \
		if diff -u "$$expected" "$$tmp" > /dev/null; then \
			printf ' OK\n'; \
		else \
			printf ' FAILED\n'; \
			diff -u "$$expected" "$$tmp" || true; \
			exit 1; \
		fi; \
	done

all: $(BMODULES) $(GRAPHS) $(OPT_GRAPHS) $(OBJECTS) $(TARGETS) $(DISASMS)
graph: $(GRAPHS)
optgraph: $(OPT_GRAPHS)
disasm: $(DISASMS)

$(SUPPORT_LIB): support.c
	@printf '  %-8s %-24s -> %s\n' 'CC-SO' '$<' '$@'
	@$(CC) $(CFLAGS) -shared $< -o $@

$(SUPPORT_OBJ): support.c
	@printf '  %-8s %-24s -> %s\n' 'CC' '$<' '$@'
	@$(CC) $(CFLAGS) -c $< -o $@

%.dis: %.o
	@printf '  %-8s %-24s -> %s\n' 'OBJDUMP' '$<' '$@'
	@$(OBJDUMP) -d --show-raw-insn --line-numbers --demangle $< > $@

%.fbm: %.ftm
	@printf '  %-8s %-24s -> %s\n' 'FTMOPT' '$<' '$@'
	@$(FEAROPT) $(FEAROPT_FLAGS) $< -o $@
	@$(FEARDIS) $@ -o $@

%.o: %.fbm
	@printf '  %-8s %-24s -> %s\n' 'FBMC' '$<' '$@'
	@$(FEARC) $(FEARC_FLAGS) $< -o $@

%.x: %.o $(SUPPORT_OBJ)
	@printf '  %-8s %-24s -> %s\n' 'LD' '$<' '$@'
	@$(CC) $(CFLAGS) $< $(SUPPORT_OBJ) -o $@

%.cfg.dot: %.ftm
	@$(FEARDUMP) --dump cfg $< -o $@

%.dfg.dot: %.ftm
	@$(FEARDUMP) --dump dfg $< -o $@

%.opt.cfg.dot: %.fbm
	@$(FEARDUMP) --dump cfg $< -o $@

%.opt.dfg.dot: %.fbm
	@$(FEARDUMP) --dump dfg $< -o $@

%.cfg.png: %.cfg.dot
	@$(DOT) -Tpng $< -o $@

%.dfg.png: %.dfg.dot
	@$(DOT) -Tpng $< -o $@

run: $(TARGETS)
	@set -e; \
	for target in $(TARGETS); do \
		printf '  %-8s %-24s ..' 'EXEC' "$$target"; \
		if ./$$target > /dev/null; then \
			printf ' OK\n'; \
		else \
			status=$$?; \
			printf ' FAILED: %d\n' "$$status"; \
			exit $$status; \
		fi; \
	done

clean:
	@rm -f *.o *.png *.dot *.fbm *.x *.dis *.so
