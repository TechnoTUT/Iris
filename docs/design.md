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
default, the rate `dmxctl` uses). It answers ArtPoll so controllers find it.

## Phases

| Phase | What | State |
|---|---|---|
| 1 | Linux user-space program, UART as the DMX transmitter | Program written and tested on a pseudo terminal. **Not yet run against real hardware.** |
| 2 | Hard real-time output on the Duo's small core (C906L) | Idea only. The big core would keep Art-Net and the network; the small core would own the UART timing. |

Phase 1 is enough for a first rig. Phase 2 only matters if the timing of phase 1
turns out to be too loose (see below).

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

This is the first thing to measure on real hardware.

- The Duo's UART clock, read from the running board
  (`/sys/class/tty/ttyS0/uartclk`), is **25 MHz**.
- The 8250 divisor is `25 MHz / (16 x baud)`. For 250000 baud that is 6.25, which
  rounds to 6: **260417 baud, 4.2 % too fast**. A divisor of 7 would be 10.7 % too slow.
- The DMX512-A standard allows only a small deviation, and 4.2 % over an 11-bit
  frame ends the last bit about half a bit early. Some receivers accept it; do
  not rely on it.

Ways out, in the order to try them:

1. Check whether this UART has the DesignWare fractional divider (DLF register).
   If it does, the kernel's `8250_dw` driver may already use it.
2. Move the UART clock to a faster source. The mainline clock tree feeds all
   UARTs from the `clk_cam0_200` bypass mux (25 MHz oscillator by default). With
   a 100 MHz source the divisor for 250000 baud is exactly 25.
3. Do the output on the small core (phase 2), where the UART is programmed
   directly.

Measured on a board (2026-12-20, GP4 before the transceiver, with an ESP32
timing the edges to within 0.02 % in its own self check): the bit time is
**3.840 us, 260395 baud, 4.16 % fast**, as calculated. The break was 307 to
319 us and the mark after break 310 to 312 us (`-B 120 -M 16`, normal
scheduling), both longer than asked for and within the minimums. A frame had
513 slots. No DMX fixture has been tried with this rate.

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

The [milkv-duo-debian](https://github.com/dodolia907/milkv-duo-debian) image
enables UART2 and sets the pad mux in its device tree (kernel patch `0015`).
Checked on a board (2026-12-20): `/dev/ttyS2` exists and both mux registers read
`2`. The signal on the pins has not been measured.

## Network

The Duo has no Ethernet jack, but the CV1800B's Ethernet PHY is brought out on
five solder pads (41 to 45). Options:

| Option | How | State |
|---|---|---|
| Ethernet jack on the pads | An RJ45 jack with a built-in transformer on the Duo's Ethernet pads. Wiring and parts for the Akizuki jack kit are in [milkv-duo-debian: docs/ethernet.md](https://github.com/dodolia907/milkv-duo-debian/blob/main/docs/ethernet.md). | Tested on a Duo with a jack (2026-12-20): 100 Mbit/s full duplex, DHCP, SSH. The MAC address changes at every boot, so a DHCP reservation does not work. Art-Net over this link is not tested. |
| USB network | The Duo's USB-C port is a USB NCM device (`192.168.42.1`). The lighting software runs on the computer the Duo is plugged into and sends Art-Net to the Duo. | Works in the image. The Duo then replaces a USB-DMX interface and appears as an Art-Net node on that one link. |
| Another board | Duo 256M or Duo S (jack on the board) | Same software. |

## Art-Net details

- Receives `ArtDmx` (opcode 0x5000) for the configured 15-bit Port-Address (`-u`)
  and ignores other universes.
- A packet shorter than 512 channels zeroes the channels after it. A short
  packet means a short universe.
- Answers `ArtPoll` (0x2000) with a minimal `ArtPollReply` (239 bytes): one
  output port, DMX512. The reply format was checked only by the tests in this
  repository, not against a second Art-Net implementation.
- When the program stops (SIGINT or SIGTERM) it sends three frames of zeros.
  With `-t SEC`, it also sends zeros when no Art-Net arrives for that long.
  Without `-t` the last frame is held, like HOLD mode on fixtures.
- Not implemented: sACN, RDM, multiple universes or ports, `ArtAddress`,
  `ArtSync`.

## Test plan for real hardware

1. Wire the transceiver (see [wiring.md](wiring.md)), no fixture yet.
2. Logic analyzer on DI (Duo pin 6): measure bit time (4.00 us), break length
   and mark-after-break. Decide between the options under *Baud rate*.
3. Analyzer or scope on the XLR output: check polarity and levels.
4. One fixture, then a chain with termination.
5. Run for hours at 40 Hz and watch for flicker (timing jitter shows up as
   glitches on cheap fixtures).
