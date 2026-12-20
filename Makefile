CC ?= gcc
CFLAGS ?= -O2 -Wall -Wextra

iris: src/iris.c
	$(CC) $(CFLAGS) -o $@ $<

test: iris
	python3 tests/test_iris.py

clean:
	rm -f iris

.PHONY: test clean

# Static riscv64 binary for the Duo, built with a cross compiler
# (for example the riscv64-linux-gnu-gcc from the kernel build container).
riscv64: src/iris.c
	riscv64-linux-gnu-gcc -O2 -Wall -Wextra -static -o iris-riscv64 $<
