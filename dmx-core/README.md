# dmx-core: DMX512 from the small core (C906L)

TOPPERS/ASP3 on the small core of the Milk-V Duo (64MB, CV1800B), with the DMX
task in Rust. Linux keeps the network: `iris -S /dev/mem` writes the channel
values to shared memory at 0x83ffe000 (the layout is defined twice, in
`../src/shm.rs` and `duo/dmx/src/lib.rs`: change both), and the small core
sends them on UART2 (header pin 6).

Measured on a board (2026-12-20, pin 6, `tools/dmxprobe`): 40 frames/s, 4.000
us per bit, 513 slots, break 122 to 124 us, mark after break 27 us (16 us
asked), no framing errors; values sent as ArtDmx over USB appear on the pin and
are zero after `iris` stops. The Rust `iris` was checked the same way: channel
values, short packets, another universe, `-c`, `-t`, and zeros after it stops.
On 2026-12-22 one fixture, driven through the LTC485 on a breadboard, stayed
steady on the colour sent; the line after the transceiver is not measured. If `iris` is killed, the last frame keeps being sent.

## Status LED

An LED on header pin 1 (GP0), with a series resistor (240 ohm) to GND.

| LED | Meaning |
|---|---|
| Off | No DMX is being sent. |
| Lit | DMX is being sent, but no Art-Net has arrived for 4.5 s. |
| Blinking (20 Hz: on for one frame, off for the next) | DMX is being sent and `iris -S` is receiving ArtDmx for its universe. At 20 Hz the eye sees a flickering light rather than separate blinks. |

If the small core itself stops, the LED stays as it was. `iris` notices: it reads
the status page (frame counter at 0x83fff000, state at 0x83fff00c: 1 clock not
ready, 2 sending, 3 UART stuck) and reports a fault on `/health`. `iris -d` (Linux
driving the UART) does not use the LED.

## Build and run

Needs podman, `rustup target add riscv64gc-unknown-none-elf`, and a
[milkv-duo-debian](https://github.com/TechnoTUT/milkv-duo-debian) tree built
with `DMX_CORE=small`. It is the `milkv-duo-debian` submodule; its SDK build
tree is used to make `fip.bin`, so set `SDK` to it. Use a spare SD card.

```sh
git submodule update --init
(cd ../milkv-duo-debian && DMX_CORE=small ./build.sh)   # the image, once
export SDK=$PWD/../milkv-duo-debian/work/duo-buildroot-sdk
duo/dmx/build.sh          # build/dmx/fip.bin
duo/dmx/build.sh pattern  # build/dmx-pattern/fip.bin: a fixed test pattern
duo/run-on-board.sh build/dmx/fip.bin
```

## The port

`duo/target/` (given with `ASP3_TARGET_DIR`; the submodule is not modified) is
upstream's PolarFire SoC port changed for the C906L: hart 0, CLINT at
0x74000000 with `rdtime` for mtime and 32-bit mtimecmp writes, PLIC context 0
at 0x70000000, linked at 0x83f40000, caches left off, no serial port (the
low-level log goes to memory, see `cv1800b_duo.h`). `duo/test-porting.sh` runs
upstream's porting test: 6/6 passed on a board. Interrupts other than the timer
have not been tried.

Notes from the bring-up:

- U-Boot sets pads again after the small core has started, so the DMX task sets
  the pad function for every frame.
- The `itron` crate is not used: its 0.1.9 declares `HRTCNT` as 64 bits, which
  is 32 bits in this kernel.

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

The other files are under the MIT license of this repository
([../LICENSE](../LICENSE)). It does not cover `duo/target/` or the `asp3_core`
submodule.
