#!/bin/sh
# Builds ASP3 with the DMX task, and a fip.bin, into build/dmx.
# With "pattern", into build/dmx-pattern: a fixed test pattern instead of the
# frames from Linux, for measuring with tools/dmxprobe.
set -eu
cd "$(dirname "$0")/../.."
case "${1:-}" in
  "") out=dmx features= ;;
  pattern) out=dmx-pattern features="--features pattern" ;;
  *) echo "usage: $0 [pattern]" >&2; exit 1 ;;
esac
cargo build --release --quiet --manifest-path duo/dmx/Cargo.toml \
  --target riscv64gc-unknown-none-elf --target-dir duo/dmx/target/$out $features
podman build -q -t iris-smallcore docker >/dev/null
podman run --rm -v "$PWD:/work:Z" -w /work/asp3_core -e OUT=$out iris-smallcore sh -c '
  set -e
  B=/work/build/$OUT
  mkdir -p $B
  # One relocatable object, so that it precedes libasp3; given as a
  # library it comes after the kernel and its service calls do not resolve.
  # Every Rust symbol that app.cfg names needs its own -u here.
  riscv64-unknown-elf-ld -r -u dmx_task -o $B/rust.o \
    /work/duo/dmx/target/$OUT/riscv64gc-unknown-none-elf/release/libdmx.a
  cmake -S /work/asp3_core -B $B -G Ninja \
    -DCMAKE_TOOLCHAIN_FILE=/work/asp3_core/cmake/toolchain-riscv64.cmake \
    -DASP3_TARGET=cv1800b_duo_gcc \
    -DASP3_TARGET_DIR=/work/duo/target/cv1800b_duo_gcc \
    -DASP3_APPLDIR=/work/duo/dmx -DASP3_APPLNAME=app \
    -DASP3_OMIT_DEFAULT_SYSSVC=ON \
    "-DASP3_EXTRA_APP_C_FILES=$B/rust.o;/work/asp3_core/syssvc/syslog.c;/work/asp3_core/library/log_output.c" >/dev/null
  cmake --build $B >$B/build.log || { grep -v "^\[" $B/build.log; exit 1; }
  riscv64-unknown-elf-objcopy -O binary $B/asp.elf $B/asp.bin'
duo/make-fip.sh build/$out/asp.bin build/$out/fip.bin
