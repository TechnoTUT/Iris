FROM docker.io/library/ubuntu:26.04
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates cmake ninja-build make python3 \
    gcc-riscv64-unknown-elf picolibc-riscv64-unknown-elf \
    qemu-system-riscv \
 && rm -rf /var/lib/apt/lists/*
