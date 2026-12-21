# Bill of materials

Parts with an Akizuki code are the ones bought for the first build. That build
is wired; its DMX output has not been measured after the transceiver or tried
with a fixture. Check each datasheet (supply
range, logic levels, pinout) before you buy or solder. No prices are given
because they change; the quantities are for one gateway.

## Phase 1: Art-Net to DMX over USB (minimum build)

| # | Qty | Part | Why / notes |
|---|---|---|---|
| 1 | 1 | Milk-V Duo, **64MB** (CV1800B) | The board. 3.3 V I/O. The 256MB Duo and Duo S also work. |
| 2 | 2 | 1x40 pin header, 2.54 mm, [Akizuki 100167](https://akizukidenshi.com/catalog/g/g100167/) | Cut for the Duo's 2x20 rows (only if it came without headers), JP1 and JP2. |
| 3 | 1 | microSD card, 8GB or more | The image is 1.2GB and grows to fill the card. |
| 4 | 1 | USB-C cable **with data lines** | Power and the USB network to the computer that runs the lighting software. |
| 5 | 1 | RS-485 transceiver **LTC485CN8#PBF** (DIP8), [Akizuki 102792](https://akizukidenshi.com/catalog/g/g102792/) | Chosen part. Its datasheet: VCC 4.75 to 5.25 V (so it runs from the Duo's VBUS pin, not 3V3), logic inputs DE, DI and /RE need only 2 V for high, so the Duo's 3.3 V outputs drive them directly. Data rate up to 2.5 Mbit/s, commercial temperature range (0 to 70 C). Transmit only, so RO is left open. |
| 5a | 1 | 0.1 uF ceramic capacitor, [Akizuki 112670](https://akizukidenshi.com/catalog/g/g112670/) | Between VCC (pin 8) and GND (pin 5), close to the IC. |
| 5b | 1 | 8-pin IC socket, [Akizuki 100035](https://akizukidenshi.com/catalog/g/g100035/) (optional) | |
| 6 | 1 | XLR-3 **female** chassis connector **MPJ-8004-3P**, [Akizuki 115761](https://akizukidenshi.com/catalog/g/g115761/) | DMX outputs are female, inputs male; 3-pin DMX: pin 1 GND, pin 2 Data-, pin 3 Data+. It is a right-angle panel connector with PCB pins: it needs a panel hole of 22 mm and two 3.2 mm screw holes 19.8 mm apart, and its solder pins are not on the 2.54 mm grid (wire it with short leads on perfboard). Pin numbers 1, 2, 3 and G (chassis) are marked on the part; see the datasheet linked from the Akizuki page. |
| 7 | 1 | Perfboard [Akizuki 100518](https://akizukidenshi.com/catalog/g/g100518/) and tinned wire [Akizuki 102220](https://akizukidenshi.com/catalog/g/g102220/) | Short wires; the signal is 250 kbit/s. |
| 7a | 2 | 1x20 female header, [Akizuki 103077](https://akizukidenshi.com/catalog/g/g103077/) | The Duo plugs into them. |
| 8 | 1 | Enclosure | Optional but recommended for events. |

The optional status LED on GP0 takes one LED and a 240 ohm resistor
([wiring](wiring.md#connections)).

## Recommended additions

| # | Qty | Part | Why / notes |
|---|---|---|---|
| 9 | 2 | TVS diode **P4KE6.8CA**, bidirectional, axial, [Akizuki 129631](https://akizukidenshi.com/catalog/g/g129631/) | Akizuki sells them in packs of 10. One from OUT+ to GND and one from OUT- to GND, leads short, close to the XLR. Checked against the datasheets of the LTC485 and the P4KE series: clamp voltage 10.5 V at 40 A, below the LTC485's +-14 V limit on pins A and B. Do not use the 15 V part (P4KE15CA): it clamps above 20 V. The stand-off voltage is 5.8 V and it starts to conduct at 6.45 V, so it also clips a common-mode offset above about 6.5 V, which the SM712 (-7 V to +12 V) would pass. Leakage is up to 2 mA at 5.8 V (below that at the 5 V output level). Junction capacitance is only a graph (a few nF for the unidirectional part; the bidirectional one is lower, an assumption, not read from the datasheet): check the 250 kbit/s waveform with the TVS fitted. With them fitted, one fixture worked (2026-12-22); the waveform is not measured. |
| 9a | 1 | TVS diode array **SM712** (SOT-23), instead of part 9 | Not used in the first build: Akizuki does not sell it (RS Components Japan does). It clamps to the RS-485 common-mode range (-7 V to +12 V). The carrier board draft ([pcb.md](pcb.md)) uses it. Pin 1 to OUT+, pin 2 to OUT-, pin 3 to GND. |
| 10 | 1 | 120 ohm, 1/4 W resistor [Akizuki 125121](https://akizukidenshi.com/catalog/g/g125121/), and a 2-pin header with a jumper ([Akizuki 103687](https://akizukidenshi.com/catalog/g/g103687/)) as JP2 | Line termination when the gateway is the last device. Otherwise use an XLR terminator plug on the last fixture. |
| 11 | 1 | 3-pin header and a jumper as JP1 | Selects DE and /RE: VCC (always transmit) or GP10 (software control, needed later for RDM). |

## Better for live events: isolated output (instead of part 5)

DJ and lighting rigs often have ground loops between the lighting computer, the
mixer and the fixtures. An isolated RS-485 stage keeps the Duo from being the
ground path.

| # | Qty | Part | Why / notes |
|---|---|---|---|
| 5c | 1 | Isolated RS-485 module or IC with an integrated DC-DC converter | Candidates: ADM2483, ADM2587E, ISOW1412. It replaces part 5. Follow its datasheet for the external parts, and check the logic-side supply and that 250 kbit/s is within its data rate. |

## Test equipment (strongly recommended)

| Qty | Item | Why |
|---|---|---|
| 1 | Logic analyzer (8 channels, 8 MHz or faster) or oscilloscope | The baud rate, break and mark-after-break timing have to be measured once. See [design.md](design.md#baud-rate). |
| 1 | A DMX fixture, or a DMX receiver such as a USB-DMX interface in input mode | End-to-end check. |

## Ethernet (optional)

The Duo's Ethernet PHY is on solder pads 41 to 45. The parts for a jack, from
the Akizuki catalog, are listed with the wiring in
[milkv-duo-debian: docs/ethernet.md](https://github.com/TechnoTUT/milkv-duo-debian/blob/main/docs/ethernet.md):
the pulse-transformer jack DIP kit [109374](https://akizukidenshi.com/catalog/g/g109374/),
the jack RJLD-260YC1 [129472](https://akizukidenshi.com/catalog/g/g129472/) (bought separately), 1x40 pin
header [100167](https://akizukidenshi.com/catalog/g/g100167/) for the board, and four 4.7 ohm 1/4 W resistors
[125047](https://akizukidenshi.com/catalog/g/g125047/) in place of the reference 5.1 ohm. Ethernet was tested
on a Duo with a jack; details are in the linked document.
For the two LEDs of the jack add two 240 ohm resistors.

## Phase 2 option

| Option | Parts | Status |
|---|---|---|
| Timing-critical output on the small core | None (software only) | See [dmx-core/](../dmx-core/README.md). |

## Power

The Duo runs from the USB-C connector. The LTC485 takes its 5 V from the
Duo's VBUS pin (pin 40, the USB 5 V) and draws well under a milliampere
unloaded plus the line current (about 30 mA into a 54 ohm load). The Milk-V Duo
datasheet gives the 3V3(OUT) pin (36) a maximum of 2 A; the design above does not
use it.

Note: the LTC485's RO output swings to 5 V. It is left open here. If a receiver
for RDM is added later, RO must be level-shifted (a divider or a level-shifter
IC) before it reaches the Duo's 3.3 V RX pin.
