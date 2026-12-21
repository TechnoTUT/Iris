# Design

## Overview

```
 lighting software                  Milk-V Duo                        fixtures
 (dmxctl, QLC+, ...)   Art-Net      ┌───────────────────────┐ UART   ┌────────┐ RS-485
 ───────────────────▶  UDP 6454 ──▶ │ iris (Linux)          │ ─────▶ │ driver │ ──────▶ XLR
        over USB (NCM) or Ethernet  └───────────────────────┘ 250k   └────────┘
```

`iris` receives ArtDmx packets, keeps the latest 512 channels of one
Art-Net Port-Address, and sends them as a DMX512 frame at a fixed rate (40 Hz by
default, the rate `dmxctl` uses). It answers ArtPoll so controllers find it, and its settings can be changed with
`ArtAddress` or over HTTP (see the [README](../README.md#changing-the-universe-over-the-network)).

With `-S`, `iris` does not drive the UART: it writes the channels to shared
memory, and the [small core](../dmx-core/README.md) sends the frames.

## Phases

| Phase | What | State |
|---|---|---|
| 1 | Linux user-space program, UART as the DMX transmitter | Written. The C version was measured on the UART pin of a Duo; the Rust version has not driven a UART on a Duo yet. |
| 2 | Output from the Duo's small core (C906L): the big core keeps Art-Net and the network, the small core owns the UART timing | Runs on a Duo, measured on the pin ([dmx-core/](../dmx-core/README.md)). |

Phase 2 drove one fixture through the RS-485 transceiver (2026-12-22); neither
is measured after the transceiver.
Phase 1 needs no second firmware; phase 2 gives steadier break and
mark-after-break times.

## DMX512 timing

| Item | Requirement | Phase 1 |
|---|---|---|
| Bit rate | 250 kbit/s, 8 data bits, 2 stop bits, no parity | See [baud rate](#baud-rate). |
| Break | at least 88 us low | `-B`, default 120 us. With `TIOCSBRK` the length is set by a Linux timer, so it is *at least* that long and may vary by tens of us under load. A longer break is allowed. |
| Mark after break | at least 8 us high | `-M`, default 16 us, same remark. |
| Frame | start code 0, up to 512 slots | `-c` (default 512). |
| Refresh | frames repeated continuously | `-r`, 1 to 44 Hz. |

The fallback `-b` builds the break out of one `0x00` byte sent at 90909 baud:
that is 99 us low (start bit and 8 zero bits) followed by an 11 us stop bit, so
break and mark-after-break come from the UART hardware instead of a timer. The
cost is two baud-rate changes per frame.

Use `-R 50` (SCHED_FIFO) to keep other processes from delaying the loop.

### Baud rate

The UARTs of the CV1800B run from the 25 MHz crystal by default. The 8250
divisor for 250000 baud is then 6.25, which rounds to 6: measured on a board,
3.840 us per bit, 260395 baud, **4.16 % too fast**.

The milkv-duo-debian image feeds the UARTs from `disppll` / 9 = **132 MHz**
instead (kernel patches `0016`, the clock, and `0017`, a fix to the clock
driver's bypass mux without which the source does not change). The divisor is
then exactly 33. Measured on a board (2026-12-20, GP4 before the transceiver,
with an ESP32 whose self check is within 0.02 %): **4.000 us per bit, 250000
baud**, 513 slots and no framing errors in 20 frames. The break was about 310 us
(once 116 us) and the mark after break about 315 us (`-B 120 -M 16`, normal
scheduling): within the minimums. No DMX fixture has been tried with this output.

## Pins and the pin mux

The wiring uses UART2 on GP4 (pin 6, TX) and GP5 (pin 7, RX).

Facts checked:

- Milk-V's pin table lists GP4 and GP5 with UART2 or UART3 alternates, and says
  the serial level is 3.3 V.
- In the vendor SDK (`freertos/cvitek/hal/cv180x/config/cv180x_pinlist_swconfig.h`)
  the pad `SD1_D2` selects `UART2_TX` with function number 2, and `SD1_D1` selects
  `UART2_RX` with function number 2.
- On a running Duo the registers for these pads (`0x03001090`, `0x03001094`) read
  `7` after boot, accept `2` and read it back. The values were put back to `7`.

The [milkv-duo-debian](https://github.com/TechnoTUT/milkv-duo-debian) image
enables UART2 and sets the pad mux in its device tree (kernel patch `0015`).
Checked on a board (2026-12-20): `/dev/ttyS2` exists and both mux registers read
`2`. The signal on the pins has not been measured.

## Network

The Duo has no Ethernet jack, but the CV1800B's Ethernet PHY is brought out on
five solder pads (41 to 45). Options:

| Option | How | State |
|---|---|---|
| Ethernet jack on the pads | An RJ45 jack with a built-in transformer on the Duo's Ethernet pads. Wiring and parts for the Akizuki jack kit are in [milkv-duo-debian: docs/ethernet.md](https://github.com/TechnoTUT/milkv-duo-debian/blob/main/docs/ethernet.md). | Tested on a Duo with a jack (2026-12-20): 100 Mbit/s full duplex, DHCP, SSH. The image keeps the MAC address across reboots, so a DHCP reservation works. Art-Net (ArtDmx and ArtPoll) over this link was checked on 2026-12-21 with hand-made packets. |
| USB network | The Duo's USB-C port is a USB NCM device (`192.168.42.1`). The lighting software runs on the computer the Duo is plugged into and sends Art-Net to the Duo. | Works in the image. The Duo then replaces a USB-DMX interface and appears as an Art-Net node on that one link. |
| Another board | Duo 256M or Duo S (jack on the board) | Same software. |

## Art-Net details

- Receives `ArtDmx` (opcode 0x5000) for the configured 15-bit Port-Address (`-u`)
  and ignores other universes.
- A packet shorter than 512 channels zeroes the channels after it. A short
  packet means a short universe.
- Answers `ArtPoll` (0x2000) with a minimal `ArtPollReply` (239 bytes): one
  output port, DMX512. Status1 is 0xd0, or 0xe0 once the port-address was set
  over the network. NodeReport follows the [health check](../README.md#health-check).
  The reply format was checked only by the tests in this repository and with
  dmxctl's reader, not against a second Art-Net implementation.
- Answers `ArtAddress` (0x6000): the port-address and the two names are set.
  Bit 7 of a switch byte programs that part of the port-address, `0x00` returns
  it to the `-u` value and `0x7F` leaves it; an empty name is ignored. The reply
  is an `ArtPollReply` to port 6454 of the sender. The commands (merge,
  failsafe, LEDs) are not obeyed.
- When the program stops (SIGINT or SIGTERM) it sends three frames of zeros
  (with `-S`, one frame, which the small core keeps sending).
  With `-t SEC`, it also sends zeros when no Art-Net arrives for that long.
  Without `-t` the last frame is held, like HOLD mode on fixtures.
- Not implemented: sACN, RDM, multiple universes or ports, `ArtSync`.

## Test plan for real hardware

Done: the transceiver is wired, and the bit time, break and mark-after-break
are measured on the UART TX pin (Duo pin 6). One fixture
lit steady through the transceiver, also with the TVS diodes fitted
(2026-12-22). Left:

1. Analyzer or scope on the XLR output: check polarity and levels.
2. A chain of fixtures with termination.
3. Run for hours at 40 Hz and watch for flicker (timing jitter shows up as
   glitches on cheap fixtures).
