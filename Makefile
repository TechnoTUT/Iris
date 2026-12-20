CARGO ?= cargo
DUO_TARGET := riscv64gc-unknown-linux-musl

iris:
	$(CARGO) build --release
	cp target/release/iris $@

test: iris
	$(CARGO) test
	python3 tests/test_iris.py

# Static riscv64 binary for the Duo. Once: rustup target add $(DUO_TARGET)
riscv64:
	$(CARGO) build --release --target $(DUO_TARGET)
	cp target/$(DUO_TARGET)/release/iris iris-riscv64

clean:
	$(CARGO) clean
	rm -f iris iris-riscv64

# Cargo tracks the sources itself.
.PHONY: iris test riscv64 clean
