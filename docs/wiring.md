# Wiring

![Wiring diagram](../hardware/wiring.svg)

The same diagram as a picture: [hardware/wiring.png](../hardware/wiring.png).
The parts are listed in [bom.md](bom.md).

## Connections

| From | To | Note |
|---|---|---|
| Duo pin 40 (VBUS, 5 V) | LTC485 pin 8 (VCC) | 4.75 to 5.25 V. Add 0.1 uF from pin 8 to pin 5. |
| Duo pin 3 (GND) | LTC485 pin 5 (GND), XLR pin 1 | One common ground. |
| Duo pin 6 (GP4, UART2 TX) | LTC485 pin 4 (DI) | 250 kbit/s. The 3.3 V output is above the part's 2 V input-high threshold. |
| LTC485 pins 3 (DE) and 2 (/RE), tied together | VCC, or Duo pin 14 (GP10) through JP1 | VCC = transmitter always on. |
| LTC485 pin 1 (RO) | nothing | Transmit only. RO is a 5 V output; keep it away from the Duo. |
| LTC485 pin 6 (A): high when DI is high | XLR pin 3 (Data+) | |
| LTC485 pin 7 (B): inverting | XLR pin 2 (Data-) | |
| TVS SM712 pin 1, 2, 3 | OUT+, OUT-, GND | Optional protection. |
| 2 x TVS P4KE6.8CA (instead of the SM712) | OUT+ to GND, and OUT- to GND | Optional protection. Akizuki does not sell the SM712. Part 9a in [bom.md](bom.md); it clips a common-mode offset above about 6.5 V. |
| 120 ohm resistor (JP2) | across OUT+ and OUT- | Only when this is the last device on the line. |

Duo pin 7 (GP5, UART2 RX) is free for a later RDM receiver. The output is a
3-pin XLR (pin 1 GND, pin 2 Data-, pin 3 Data+); a 5-pin connector would leave
pins 4 and 5 unconnected.

## Checks before you connect a fixture

- With the Duo unpowered: no short between XLR pins 1, 2 and 3.
- Powered: 5 V between LTC485 pin 8 and pin 5.
- With the transmitter idle (DI high), OUT+ should be at least about 1.5 V above
  OUT-. If the fixtures stay dark, swap the wires on XLR pins 2 and 3: reversed
  polarity does no harm.

## Safety

- DMX cables can be long and run across a venue: use the TVS diode, and prefer an
  isolated transceiver (see [bom.md](bom.md#better-for-live-events-isolated-output)).
- Lasers and moving heads must not be driven by a build that has not been
  tested. See the safety design in `dmxctl` for what a safe controller does at
  start and exit.
