#!/bin/sh
# Builds ASP3 with the Rust blink task, and a fip.bin, into build/blink-rust.
set -eu
cd "$(dirname "$0")/../.."
cargo build --release --quiet --manifest-path duo/blink-rust/Cargo.toml \
  --target riscv64gc-unknown-none-elf
podman run --rm -v "$PWD:/work:Z" -w /work/asp3_core duo-asp3 sh -c '
  set -e
  B=/work/build/blink-rust
  mkdir -p $B
  # One relocatable object, so that it precedes libasp3 (see run-qemu.sh).
  riscv64-unknown-elf-ld -r -u blink_task -o $B/rust.o \
    /work/duo/blink-rust/target/riscv64gc-unknown-none-elf/release/libblink.a
  cmake -S /work/asp3_core -B $B -G Ninja \
    -DCMAKE_TOOLCHAIN_FILE=/work/asp3_core/cmake/toolchain-riscv64.cmake \
    -DASP3_TARGET=cv1800b_duo_gcc \
    -DASP3_TARGET_DIR=/work/duo/target/cv1800b_duo_gcc \
    -DASP3_APPLDIR=/work/duo/blink-rust -DASP3_APPLNAME=app \
    -DASP3_OMIT_DEFAULT_SYSSVC=ON \
    "-DASP3_EXTRA_APP_C_FILES=$B/rust.o;/work/asp3_core/syssvc/syslog.c;/work/asp3_core/library/log_output.c" >/dev/null
  cmake --build $B >$B/build.log || { grep -v "^\[" $B/build.log; exit 1; }
  riscv64-unknown-elf-objcopy -O binary $B/asp.elf $B/asp.bin'
duo/make-fip.sh build/blink-rust/asp.bin build/blink-rust/fip.bin
