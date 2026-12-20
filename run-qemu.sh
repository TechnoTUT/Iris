#!/bin/sh
# Builds the Rust application with ASP3 for QEMU (PolarFire, RV64GC), runs it
# and checks that the Rust task runs repeatedly.
#   ./run-qemu.sh      # needs podman, and rustup target riscv64gc-unknown-none-elf
set -eu
cd "$(dirname "$0")"
cargo build --release --quiet --manifest-path app/Cargo.toml \
  --target riscv64gc-unknown-none-elf
podman build -q -t duo-asp3 docker >/dev/null
podman run --rm -v "$PWD:/work:Z" -w /work/asp3_core duo-asp3 sh -c '
  set -e
  # One relocatable object with rust_task and everything it needs from Rust, so
  # that it precedes libasp3 and its service calls resolve. Every Rust symbol
  # that app.cfg names (task, handler, ISR) needs its own -u here.
  mkdir -p /work/build/app
  riscv64-unknown-elf-ld -r -u rust_task -o /work/build/app/rust.o \
    /work/app/target/riscv64gc-unknown-none-elf/release/libapp.a
  cmake --preset polarfire_soc_kit-qemu -B /work/build/app \
    -DASP3_APPLDIR=/work/app -DASP3_APPLNAME=app \
    -DASP3_EXTRA_APP_C_FILES=/work/build/app/rust.o >/dev/null
  cmake --build /work/build/app >/work/build/app/build.log ||
    { cat /work/build/app/build.log; exit 1; }
  timeout 8 qemu-system-riscv64 -machine microchip-icicle-kit -nographic \
    -semihosting-config enable=on,target=native \
    -bios none -kernel /work/build/app/asp.elf </dev/null >/work/build/app/qemu.log 2>&1 || true
  cat /work/build/app/qemu.log
  grep -q "rust_task 3: " /work/build/app/qemu.log && echo "ok: the Rust task runs" ||
    { echo "not ok: no output from the Rust task"; exit 1; }'
