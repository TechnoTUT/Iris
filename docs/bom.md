# Bill of materials

Everything here is a candidate, not a tested build. Check each datasheet (supply
range, logic levels, pinout) before you buy or solder. No prices are given
because they change; the quantities are for one gateway.

## Phase 1: Art-Net to DMX over USB (minimum build)

| # | Qty | Part | Why / notes |
|---|---|---|---|
| 1 | 1 | Milk-V Duo, **64MB** (CV1800B) | The board. 3.3 V I/O. The 256MB Duo and Duo S also work (they have Ethernet). |
| 2 | 1 | 2x20 pin header, 2.54 mm | Only if your Duo came without soldered headers. |
| 3 | 1 | microSD card, 8GB or more | The image is 1.2GB and grows to fill the card. |
| 4 | 1 | USB-C cable **with data lines** | Power and the USB network to the computer that runs the lighting software. |
| 5 | 1 | 3.3 V RS-485 transceiver, DIP breakout or SOIC-8 on a board | One of SN65HVD75, THVD1450, MAX3485. Prefer a **3.3 V** part. A 5 V part (a plain MAX485 module) often works from 3.3 V logic because its DI threshold is about 2 V, but it needs a 5 V supply and its RO output is 5 V; that combination has not been checked on this board. Transmit only, so the receive side stays unused. |
| 6 | 1 | XLR-5 **female** panel connector | DMX outputs are female, inputs male. Use XLR-3 female if your fixtures and cables are 3-pin. |
| 7 | 1 | Perfboard or small PCB, and hook-up wire | Short wires; the signal is 250 kbit/s. |
| 8 | 1 | Enclosure | Optional but recommended for events. |

## Recommended additions

| # | Qty | Part | Why / notes |
|---|---|---|---|
| 9 | 1 | TVS diode array **SM712** (SOT-23) | Clamps the RS-485 pair to its common-mode range (-7 V to +12 V) against ESD and surges from long cables. Pin 1 to OUT+, pin 2 to OUT-, pin 3 to GND. |
| 10 | 1 | 120 ohm, 1/4 W resistor, and a 2-pin header or switch as JP2 | Line termination when the gateway is the last device. Otherwise use an XLR terminator plug on the last fixture. |
| 11 | 1 | 3-pin header and a jumper as JP1 | Selects DE and /RE: 3V3 (always transmit) or GP10 (software control, needed later for RDM). |

## Better for live events: isolated output

DJ and lighting rigs often have ground loops between the lighting computer, the
mixer and the fixtures. An isolated RS-485 stage keeps the Duo from being the
ground path.

| # | Qty | Part | Why / notes |
|---|---|---|---|
| 5b | 1 | Isolated RS-485 module or IC with an integrated DC-DC converter, 3.3 V logic | Candidates: ADM2483, ADM2587E, ISOW1412. It replaces part 5. Power its field side from its own converter and follow its datasheet for the external parts. Check that the logic side runs from 3.3 V and that 250 kbit/s is within its data rate. |

## Test equipment (strongly recommended)

| Qty | Item | Why |
|---|---|---|
| 1 | Logic analyzer (8 channels, 8 MHz or faster) or oscilloscope | The baud rate, break and mark-after-break timing have to be measured once. See [design.md](design.md#baud-rate). |
| 1 | A DMX fixture, or a DMX receiver such as a USB-DMX interface in input mode | End-to-end check. |

## Phase 2 options (not built)

| Option | Parts | Status |
|---|---|---|
| Ethernet on the 64MB Duo | W5500 SPI Ethernet module (for example a mini W5500 board) on the SPI pins GP6 to GP9, plus an INT line | Needs kernel SPI and `w5100-spi` driver support and a device tree node; not in the image yet. |
| Ethernet by choosing another board | Milk-V Duo 256M or Duo S | The software is the same; only the pin numbers in the wiring change. |

## Power

The Duo runs from the USB-C connector. A non-isolated 3.3 V transceiver drawing
power from the 3V3(OUT) pin (pin 36) is fine for one short line only if the
board's 3.3 V regulator can supply it: the Milk-V documentation gives no limit
for that pin. If in doubt, measure, or feed the transceiver from a separate
3.3 V regulator (for example an AP2112K-3.3) fed from VBUS (pin 40).
