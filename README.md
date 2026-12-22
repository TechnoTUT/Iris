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

```mermaid
flowchart LR
    ctl["dmxctl / any Art-Net software"]
    subgraph duo["Milk-V Duo"]
        iris["iris"]
        core["dmx-core (small core)"]
    end
    ctl -->|"Art-Net, UDP 6454"| iris
    iris -->|UART| rs485["RS-485"]
    iris -.->|"-S: shared memory"| core
    core -.->|UART| rs485
    rs485 --> xlr["XLR"] --> fixtures["fixtures"]
```

`src/` is `iris`, which receives Art-Net on Linux. [`dmx-core/`](dmx-core/README.md)
is the core of the DMX output: the firmware that sends the frames from the Duo's
small core.

## Thanks to TOPPERS

[dmx-core](dmx-core/README.md) runs on **TOPPERS/ASP3**, the
real-time kernel of the [TOPPERS Project](https://www.toppers.jp/) (TOPPERS:
Toyohashi OPen Platform for Embedded Real-time Systems). Thank you to
the TOPPERS Project and to everyone who has worked on ASP3.

## Status

As of 2026-12-23.

| Part | State |
|---|---|
| `iris` (Art-Net in, DMX frames out) | Written in Rust. Unit tests and tests against the binary (pseudo terminal, shared memory) pass on x86_64. |
| Art-Net on a Duo | ArtDmx and the ArtPoll reply checked over USB and over the LAN, with hand-made packets. dmxctl drove a fixture through it over the LAN (2026-12-22): it lit, and changed values took effect at once. Not tried with other Art-Net software. |
| Ethernet jack | On a Duo: 100 Mbps link, address by DHCP, LEDs light. |
| HTTP API | On a Duo over USB, with curl: the settings read and the universe changed. Not reached over the LAN, where the firewall in between does not pass the port. |
| Health check ([`GET /health`](#health-check), NodeReport) | On a Duo over USB, with curl: `fault` (503) while the small core's firmware was not installed, then `idle` without Art-Net and `ok` with it. The NodeReport was read over USB with dmxctl (a draft there). Not tried over the LAN. |
| The Duo's image | Built from the [submodule](#the-duos-image) at its current main, written to an SD card and booted (2026-12-21): `running`, the user LED off, the same MAC address and address after a reboot. The blinking while it boots was not watched. The image has neither `iris` nor the small core's firmware. |
| Start at boot | With [the service](#start-at-boot), checked on a Duo with `-S`: it starts after a reboot. The image does not install it. |
| `ArtAddress` | On a Duo over the LAN, with [tools/artaddress.py](tools/artaddress.py): universe and name changed, kept over a reboot. Not tried with other Art-Net software. |
| Output from the small core (`iris -S`) | Run on a Duo and checked on the UART TX pin (2026-12-20): 250000 baud, channel values, `-c`, `-t`, zeros on exit. With the image of 2026-12-21 and a fresh `fip.bin` only the status page was read (frame counter moving, state `sending`); the pin was not measured again. |
| Long run | On a Duo with `-S` (2026-12-23): ArtDmx with fixed values, 30 packets a second over USB from a script, for 5 h 22 min without a break. `iris` did not restart and its RSS stayed at 0.8 MB. The small core sent 40 frames a second on average (766,866 frames) and stayed `sending`. There were no errors in the kernel log or the journal, and the board still had 31 MB of memory free at a load of 0.08. The fixture was not watched for the whole run. While the script ran, values sent from dmxctl had no effect: Iris does not merge sources, so the script's next packet replaced them. Once it stopped, dmxctl changed the fixture at once. |
| Output from Linux (`iris -d`) | Measured on the pin with the earlier C version ([docs/design.md](docs/design.md#baud-rate)). Not tried on a Duo with the Rust version. |
| Status LED on GP0 ([dmx-core/](dmx-core/README.md#status-led)) | Lit and blinking checked on a Duo by reading the GPIO register (2026-12-20). Blinking seen on the LED itself during an Art-Net run (2026-12-22). The earlier sighting of it lit (2026-12-21) does not count: the LED was in backwards and lit through a ground rail that was not connected to the Duo. Off (no DMX being sent) not checked. |
| RS-485 output stage | Built on a breadboard. One fixture (a Stage Evolution TWINKLE BALL DMX, 8-channel mode) driven through it (2026-12-22): ArtDmx over USB set the dimmer and one of green, red and blue at a time, and the fixture stayed steady on each. Strobe, motor and programs were not tried. Until the ground of the LTC485 was wired straight to a Duo GND pin, the fixture showed that it received DMX but flickered in random colours ([wiring](docs/wiring.md#checks-before-you-connect-a-fixture)). With the two TVS diodes (P4KE6.8CA) fitted the fixture still worked. Not measured on the line, not run for long, no chain of fixtures. |

## Documents

| | |
|---|---|
| [docs/design.md](docs/design.md) | Architecture, DMX timing, the baud-rate problem, pin mux, test plan |
| [docs/wiring.md](docs/wiring.md) | Wiring table, checks, safety. Diagram: [hardware/wiring.svg](hardware/wiring.svg) |
| [docs/bom.md](docs/bom.md) | Parts list, isolated option, test equipment |
| [docs/perfboard.md](docs/perfboard.md) | Perfboard layout (drawn, not built): parts and wires by hole |
| [docs/pcb.md](docs/pcb.md) | Carrier board rev A (draft): schematic, netlist, BOM, placement |

## The Duo's image

[milkv-duo-debian](milkv-duo-debian) (a submodule) builds the Debian SD card
image that this gateway runs on. For the small core output, build it with
`DMX_CORE=small`:

```sh
git submodule update --init milkv-duo-debian
cd milkv-duo-debian && DMX_CORE=small ./build.sh
```

The image holds neither `iris` nor the small core's firmware. Put `iris` on the
Duo as in [Start at boot](#start-at-boot), and the firmware (`fip.bin`) as in
[dmx-core/](dmx-core/README.md#build-and-run). Without the firmware, `iris -S`
fills the shared memory and nothing is sent; `/health` says `fault`.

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
[milkv-duo-debian](https://github.com/TechnoTUT/milkv-duo-debian) runs Dropbear
and has no `scp`; use `ssh root@192.168.42.1 'cat > /usr/local/bin/iris && chmod 755 /usr/local/bin/iris' < iris-riscv64`).

## Use

```sh
iris -d /dev/ttyS2 -u 0 -R 50 -t 5   # Linux drives the UART
iris -S /dev/mem   -u 0 -R 50 -t 5   # the small core drives the UART
```

Which one works depends on how the image was built: with `DMX_CORE=small`, UART2
belongs to the small core and only `-S` works.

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
| `-n NAME` | name in ArtPollReply | `Iris` |
| `-v` | log packets | off |
| `-s FILE` | keep what `ArtAddress` changes (universe, names) across restarts | forgotten on exit |
| `-w PORT` | serve the [HTTP API](#http-api) on this TCP port | off |
| `-S PATH` | hand the frames to the Duo's small core through shared memory (`/dev/mem`) instead of driving a UART (see [dmx-core/](dmx-core/README.md)) | off |

On exit (SIGINT or SIGTERM) it sends three frames of zeros; with `-S` it
hands over one frame of zeros, which the small core then keeps sending. A
systemd unit is in [systemd/iris.service](systemd/iris.service); it uses
`-S /dev/mem`, so change it to `-d /dev/ttyS2` for a `DMX_CORE=linux` image.

## Start at boot

[systemd/iris.service](systemd/iris.service) is for an image built with
`DMX_CORE=small` (with `DMX_CORE=linux`, change `-S /dev/mem` to
`-d /dev/ttyS2`). From this directory, with the board on USB:

```sh
make riscv64
ssh root@192.168.42.1 'cat > /usr/local/bin/iris && chmod 755 /usr/local/bin/iris' < iris-riscv64
ssh root@192.168.42.1 'cat > /etc/systemd/system/iris.service' < systemd/iris.service
ssh root@192.168.42.1 'systemctl daemon-reload && systemctl enable --now iris'
```

## Changing the universe over the network

The universe and the node names can be changed with Art-Net's `ArtAddress`,
from software that sends it, or with the script here:

```sh
tools/artaddress.py 192.168.10.122 --universe 1 --name stage-left
tools/artaddress.py 192.168.10.122 --reset     # back to the -u value
```

The service keeps the setting in `/var/lib/iris/state`. Like the rest of
Art-Net this has no authentication: anyone who reaches UDP 6454 can change it.

## HTTP API

With `-w` (the service uses port 80) the settings can be read and changed with
curl. They are the same ones `ArtAddress` changes, and are kept the same way.

```sh
curl http://192.168.10.122/config
curl -X PUT -d universe=1 -d name=stage-left http://192.168.10.122/config
curl -X PUT -d reset=1 http://192.168.10.122/config   # back to the -u value
```

The keys are `universe`, `name`, `long_name` and `reset`. There is no
authentication: anyone who reaches the port can change the settings.

### Health check

`GET /health` says whether the node is doing its job:

```sh
curl -f http://192.168.10.122/health
{"status":"ok","uptime_s":412,"universe":0,"receiving":true,"artdmx_packets":9120,"last_artdmx_ms":18,"output":"small-core","core":{"state":"sending","moving":true,"frames":18304}}
```

| `status` | HTTP | Meaning |
| --- | --- | --- |
| `ok` | 200 | Art-Net for the universe arrived within `-t` seconds (5 without `-t`), and the small core sends. |
| `idle` | 200 | Nothing arrives for the universe. `reason` says so. With `-t`, the lights get zeros after that many seconds; without it the last frame is held. |
| `fault` | 503 | With `-S`: the small core does not send (state `no_clock` or `uart_stuck`, or its frame counter stood still for 3 s). So `curl -f` and monitoring tools see a failure. |

`core` is only there with `-S`; its `state` is `sending`, `no_clock`,
`uart_stuck` or `unknown` (nothing has written the status page: the firmware is
not running). `last_artdmx_ms` is `null` before the first packet. Only GET is
accepted. Like `/config`, the page has no authentication.

The same verdict is in the NodeReport of every `ArtPollReply`, so Art-Net
software can read it without TCP: `#0001 [n] OK`, `#0001 [n] OK, no ArtDmx`
or `#0002 [n] small core not sending`, where `n` counts the ArtDmx packets
taken. On `fault` the output port's GoodOutputA is also 0.

## Not implemented

sACN, RDM, more than one universe and `ArtSync`. Of `ArtAddress`, only the
universe and the names are obeyed, not the commands (merge, failsafe, LEDs).

## dmx-core

[dmx-core/](dmx-core/README.md) sends the DMX frames from the Duo's small
core (C906L) with [TOPPERS/ASP3](https://www.toppers.jp/) and Rust; `iris -S`
feeds it.

## License

MIT, see [LICENSE](LICENSE).

`dmx-core/duo/target/` is derived from TOPPERS/ASP3 and is under the
[TOPPERS license](dmx-core/duo/target/LICENSE), not MIT; the same holds for
the `dmx-core/asp3_core` submodule.
