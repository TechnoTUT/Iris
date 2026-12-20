# duo-asp3

TOPPERS/ASP3 on the small core (C906L) of the Milk-V Duo (64MB, CV1800B), with
the application in Rust. The goal is to send DMX512 from the small core while
Linux keeps the network.

## State

Only step 1 is done: the upstream `sample1` runs on QEMU. Nothing runs on the
Duo yet.

```sh
git submodule update --init
./run-qemu.sh      # needs podman
```

The kernel is [toppers/asp3_core](https://github.com/toppers/asp3_core), a
submodule, unmodified. It is under the TOPPERS license, not MIT.

The container is Ubuntu 26.04, as upstream's: with the QEMU 10.0 of Debian
trixie the `microchip-icicle-kit` machine printed nothing.

## Plan

1. ASP3 on QEMU (PolarFire SoC, RV64GC). Done.
2. A Rust task on QEMU (`riscv64gc-unknown-none-elf`, matching the vendor
   FreeRTOS build's `rv64imafdc`/`lp64d`).
3. A target for the C906L, outside the submodule (`ASP3_TARGET_DIR`): PLIC,
   timer, UART, linking at 0x83f40000 (768 KiB), cache handling. Blink a GPIO.
4. DMX on UART2.
5. Shared memory with Linux.
