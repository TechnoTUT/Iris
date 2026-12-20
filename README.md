# Iris

Named after the Greek goddess of the rainbow, the bridge between heaven and
earth: this gateway bridges the network and the lights, which mix their colours
from RGB.

An Art-Net to DMX512 gateway for the [Milk-V Duo](https://milkv.io/duo) (64MB,
CV1800B). It receives Art-Net over the network and drives a DMX512 line
through an RS-485 transmitter on a UART. It is meant for
[The Utopia Tone](https://network.technotut.net/) lighting rig, next to
[dmxctl](https://github.com/TechnoTUT/dmxctl) (which sends Art-Net) and
[dmxsim](https://github.com/TechnoTUT/dmxsim) (which receives it in a simulator).

```
dmxctl / any Art-Net software ──UDP 6454──▶ Duo: iris       ──UART──▶ RS-485 ──▶ XLR ──▶ fixtures
```

## Thanks to TOPPERS

The [small core part](smallcore/README.md) runs on **TOPPERS/ASP3**, the
real-time kernel of the [TOPPERS Project](https://www.toppers.jp/). Thank you to
the TOPPERS Project and to everyone who has worked on ASP3.

## Status

| Part | State |
|---|---|
| `iris` (Art-Net in, DMX frames out) | Written in Rust. 9 unit tests and 8 tests against the binary (pseudo terminal, shared memory) pass on x86_64. With `-S`, run on a Duo and checked on the UART pin (2026-12-20). Driving a UART from Linux (`-d`) has not been tried on a Duo with the Rust version. |
| Wiring, bill of materials | Designed around the LTC485CN8 and checked against its datasheet and the Duo datasheet. Built; **the output after the transceiver is not measured and no fixture is tried**. |
| UART2 and pin mux on the Duo | Enabled in the milkv-duo-debian image. On a board, `/dev/ttyS2` exists and the pad mux reads function 2; the signal on the TX pin is measured, with Linux sending (the C version, [docs/design.md](docs/design.md#baud-rate)) and with the small core sending ([smallcore/](smallcore/README.md)). |
| DMX timing on real hardware | Measured on the UART pin: **250000 baud**, with the UART clock change of milkv-duo-debian; see [docs/design.md](docs/design.md#baud-rate). No fixture tried yet. |

So this is a design plus working software, not a finished product. The first
real test (logic analyzer on the UART) decides how much more is needed.

## Documents

| | |
|---|---|
| [docs/design.md](docs/design.md) | Architecture, DMX timing, the baud-rate problem, pin mux, test plan |
| [docs/wiring.md](docs/wiring.md) | Wiring table, checks, safety. Diagram: [hardware/wiring.svg](hardware/wiring.svg) |
| [docs/bom.md](docs/bom.md) | Parts list, isolated option, test equipment |
| [docs/pcb.md](docs/pcb.md) | Carrier board rev A (draft): schematic, netlist, BOM, placement |

## Build and test

On a Linux computer with [Rust](https://rustup.rs/):

```sh
make          # builds ./iris
make test     # cargo test, then tests against the binary (needs python3)
```

For the Duo (riscv64, static), no cross toolchain is needed:

```sh
rustup target add riscv64gc-unknown-linux-musl   # once
make riscv64                                     # builds ./iris-riscv64
```

Put the binary on the Duo (the image from
[milkv-duo-debian](https://github.com/dodolia907/milkv-duo-debian) runs Dropbear,
which has no `scp`; use `ssh root@192.168.42.1 'cat > /usr/local/bin/iris' < iris-riscv64`).

## Use

```sh
iris -d /dev/ttyS2 -u 0 -R 50 -t 5
```

| Option | Meaning | Default |
|---|---|---|
| `-d DEV` | UART that drives the transmitter | `/dev/ttyS2` |
| `-u N` | Art-Net Port-Address (0 to 32767) | 0 |
| `-r HZ` | frame rate, 1 to 44 | 40 |
| `-c N` | channels per frame, 24 to 512 | 512 |
| `-B US`, `-M US` | break and mark-after-break, in us (at least 88 and 8) | 120, 16 |
| `-b` | make the break with a slow `0x00` byte | off |
| `-t SEC` | send zeros after SEC seconds without Art-Net | hold the last frame |
| `-R PRIO` | SCHED_FIFO priority | normal scheduling |
| `-p PORT` | UDP port | 6454 |
| `-n NAME` | name in ArtPollReply | `dmx-gateway` |
| `-v` | log packets | off |
| `-S PATH` | hand the frames to the Duo's small core through shared memory (`/dev/mem`) instead of driving a UART (see [smallcore/](smallcore/README.md)) | off |

On exit (SIGINT or SIGTERM) it sends three frames of zeros. A systemd unit is
in [systemd/iris.service](systemd/iris.service).

## Not implemented

sACN, RDM, more than one universe, `ArtSync` and `ArtAddress`.

## Small core

[smallcore/](smallcore/README.md) sends the DMX frames from the Duo's small
core (C906L) with [TOPPERS/ASP3](https://www.toppers.jp/) and Rust; `iris -S`
feeds it.

## License

MIT, see [LICENSE](LICENSE).

`smallcore/duo/target/` is derived from TOPPERS/ASP3 and is under the
[TOPPERS license](smallcore/duo/target/LICENSE), not MIT; the same holds for
the `smallcore/asp3_core` submodule.
