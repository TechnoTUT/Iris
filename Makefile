CC ?= gcc
CFLAGS ?= -O2 -Wall -Wextra

artnet2dmx: src/artnet2dmx.c
	$(CC) $(CFLAGS) -o $@ $<

test: artnet2dmx
	python3 tests/test_artnet2dmx.py

clean:
	rm -f artnet2dmx

.PHONY: test clean

# Static riscv64 binary for the Duo, built with a cross compiler
# (for example the riscv64-linux-gnu-gcc from the kernel build container).
riscv64: src/artnet2dmx.c
	riscv64-linux-gnu-gcc -O2 -Wall -Wextra -static -o artnet2dmx-riscv64 $<
