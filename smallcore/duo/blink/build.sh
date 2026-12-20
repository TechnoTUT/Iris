#!/bin/sh
# Builds blink.bin and fip.bin into ../../build/blink.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p build/blink
podman run --rm -v "$PWD:/work:Z" -w /work duo-asp3 sh -c '
  riscv64-unknown-elf-gcc -march=rv64gc -mabi=lp64d -nostdlib -Wl,--build-id=none \
    -Wl,-Ttext=0x83f40000 -o build/blink/blink.elf duo/blink/blink.S &&
  riscv64-unknown-elf-objcopy -O binary build/blink/blink.elf build/blink/blink.bin'
duo/make-fip.sh build/blink/blink.bin build/blink/fip.bin
