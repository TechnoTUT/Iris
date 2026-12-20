# duo-asp3

TOPPERS/ASP3 on the small core (C906L) of the Milk-V Duo (64MB, CV1800B), with
the application in Rust. The goal is to send DMX512 from the small core while
Linux keeps the network.

## State

Steps 1 and 2 are done: a Rust task under ASP3 runs on QEMU, woken each second
by `dly_tsk`. On the Duo the steps 3a to 3d run.

```sh
git submodule update --init
rustup target add riscv64gc-unknown-none-elf
./run-qemu.sh      # needs podman
```

- `app/`: the Rust application (`src/lib.rs`), its task table (`app.cfg`) and
  the service calls it uses (`src/asp3.rs`). The `itron` crate is not used: its
  0.1.9 declares `HRTCNT` as 64 bits, which is 32 bits in this kernel.
- `run-qemu.sh` links the Rust library into one relocatable object first; given
  as a library it comes after the kernel and its service calls do not resolve.

The kernel is [toppers/asp3_core](https://github.com/toppers/asp3_core), a
submodule, unmodified. It is under the TOPPERS license, not MIT.

The container is Ubuntu 26.04, as upstream's: with the QEMU 10.0 of Debian
trixie the `microchip-icicle-kit` machine printed nothing.

## Plan

1. ASP3 on QEMU (PolarFire SoC, RV64GC). Done.
2. A Rust task on QEMU (`riscv64gc-unknown-none-elf`, matching the vendor
   FreeRTOS build's `rv64imafdc`/`lp64d`). Done.
3. On the board, in stages (`duo/make-fip.sh` needs the SDK build tree of
   milkv-duo-debian; use a spare SD card):
   - 3a. `duo/blink/build.sh`: a bare blinker on GP0, no ASP3. Runs on a
     board: the LED blinks. U-Boot puts
     the pad back to IIC0_SCL after the small core has started, so the pad
     function has to be set again later.
   - 3b. `duo/blink-asp3/build.sh`: ASP3 with a task that toggles the LED
     without the timer. Runs on a board: the kernel initializes and the task's
     counter advances. The timer interrupt is exercised by 3c.

     The target is `duo/target/` (given with `ASP3_TARGET_DIR`), copied from
     upstream's PolarFire SoC port and changed: hart 0, CLINT at 0x74000000 with
     `rdtime` for mtime and 32-bit mtimecmp writes, PLIC context 0 at
     0x70000000, linked at 0x83f40000, caches left off, no serial port (the
     low-level log goes to memory, see `cv1800b_duo.h`).
   - 3c. `duo/blink-rust/build.sh`: a Rust task with `dly_tsk`. Runs on a
     board: 20 toggles in 10.006 s of kernel time, so the timer interrupt
     works.
   - 3d. Upstream's porting test: `duo/test-porting.sh`, then
     `duo/run-on-board.sh build/test-porting/fip.bin`. On a board: 6/6 passed.
     The output goes to memory; there is still no serial console.

   The target, outside the submodule (`ASP3_TARGET_DIR`): PLIC,
   timer, UART, linking at 0x83f40000 (768 KiB), cache handling. Blink a GPIO.
4. DMX on UART2: `duo/dmx/build.sh` (`pattern` for a fixed test pattern).
   Needs milkv-duo-debian built with `DMX_CORE=small`. Measured on a board
   (2026-12-20, header pin 6, `tools/dmxprobe`): 40 frames/s, 4.000 us per bit,
   513 slots, break 122 to 124 us, mark after break 27 us (16 us asked), no
   framing errors. Not tried with the RS-485 transceiver or a fixture.
5. Shared memory with Linux: `iris -S /dev/mem` writes the channels at
   0x83ffe000. Runs on the board: values sent as ArtDmx over USB appear on the
   pin, and are zero after `iris` stops.

## Thanks to TOPPERS

This project runs on **TOPPERS/ASP3**, the real-time kernel of the
[TOPPERS Project](https://www.toppers.jp/), with its ITRON-style API. Thank you
to the TOPPERS Project and to everyone who has worked on ASP3, in particular
the Embedded and Real-Time Systems Laboratory of Nagoya University.

The kernel is used through
[toppers/asp3_core](https://github.com/toppers/asp3_core). Its RISC-V core
part, its PolarFire SoC port, its porting test and its CI made the port to the
C906L possible: the files in `duo/target/` are copied from that port and
changed.

## License

ASP3, and the files in `duo/target/` derived from it, are under the
[TOPPERS license](https://www.toppers.jp/license.html); the full text with the
copyright notices is in [duo/target/LICENSE](duo/target/LICENSE), and each
file's header governs that file.

```
Copyright (C) 2000-2003 by Embedded and Real-Time Systems Laboratory
                            Toyohashi Univ. of Technology, JAPAN
Copyright (C) 2003-2026 by Embedded and Real-Time Systems Laboratory
            Graduate School of Information Science, Nagoya Univ., JAPAN
Copyright (C) 2022-2024 by Embedded and Real-Time Systems Laboratory
                Graduate School of Informatics, Nagoya Univ., JAPAN
Copyright (C) 2015 by FUJI SOFT INCORPORATED, JAPAN
```

The other files of this repository are under the MIT license
([LICENSE](LICENSE)). It does not cover `duo/target/` or the `asp3_core`
submodule.
