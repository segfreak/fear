DOT  ?= dot

CFLAGS ?= -O2

SOURCES := $(wildcard *.ftm)
BMODULES := $(SOURCES:.ftm=.fbm)
OBJECTS := $(SOURCES:.ftm=.o)
TARGETS := $(SOURCES:.ftm=.x)
OPT_CFG_GRAPHS := $(BMODULES:.fbm=.opt.cfg.png)
OPT_DFG_GRAPHS := $(BMODULES:.fbm=.opt.dfg.png)
CFG_GRAPHS := $(SOURCES:.ftm=.cfg.png)
DFG_GRAPHS := $(SOURCES:.ftm=.dfg.png)
GRAPHS := $(CFG_GRAPHS) $(DFG_GRAPHS)
OPT_GRAPHS := $(OPT_CFG_GRAPHS) $(OPT_DFG_GRAPHS)

.PHONY: all clean

all: $(BMODULES) $(GRAPHS) $(OPT_GRAPHS) $(TARGETS)

%.fbm: %.ftm
	RUST_LOG=debug RUST_BACKTRACE=1 cargo run --bin fear-opt -- --opt default --enable-exprtree --exprtree-max-passes 128 $< -o $@

%.o: %.fbm
	fearc $< -o $@

%.x: %.o
	cc $< -o $@ support.c

%.cfg.dot: %.ftm
	fear-dump --dump cfg $< -o $@

%.dfg.dot: %.ftm
	fear-dump --dump dfg $< -o $@

%.opt.cfg.dot: %.fbm
	fear-dump --dump cfg $< -o $@

%.opt.dfg.dot: %.fbm
	fear-dump --dump dfg $< -o $@

%.cfg.png: %.cfg.dot
	$(DOT) -Tpng $< -o $@

%.dfg.png: %.dfg.dot
	$(DOT) -Tpng $< -o $@

clean:
	rm -f *.o *.png *.dot *.fbm *.x
