#!/bin/sh
# Builds the ASP3 sample1 for QEMU (PolarFire, RV64GC) and checks its output.
#   ./run-qemu.sh
set -eu
cd "$(dirname "$0")"
podman build -q -t duo-asp3 docker >/dev/null
podman run --rm -v "$PWD:/work:Z" -w /work/asp3_core duo-asp3 sh -c '
  cmake --preset polarfire_soc_kit-qemu -B /work/build/sample1 >/dev/null &&
  cmake --build /work/build/sample1 &&
  bash scripts/ci/smoke_sample1.sh 8 qemu-system-riscv64 \
    -machine microchip-icicle-kit -nographic \
    -semihosting-config enable=on,target=native \
    -bios none -kernel /work/build/sample1/asp.elf'
