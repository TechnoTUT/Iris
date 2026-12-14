# Wiring

![Wiring diagram](../hardware/wiring.svg)

The same diagram as a picture: [hardware/wiring.png](../hardware/wiring.png).
The parts are listed in [bom.md](bom.md).

## Connections

| From | To | Note |
|---|---|---|
| Duo pin 36 (3V3 OUT) | transceiver VCC | See the power note in [bom.md](bom.md#power). |
| Duo pin 3 (GND) | transceiver GND, XLR pin 1 | One common ground. |
| Duo pin 6 (GP4, UART2 TX) | transceiver DI | 250 kbit/s. |
| DE and /RE (tied together) | 3V3, or Duo pin 14 (GP10) through JP1 | 3V3 = transmitter always on. |
| transceiver RO | nothing | Transmit only. |
| transceiver output, non-inverting (high when DI is high) | XLR pin 3 (Data+) | |
| transceiver output, inverting | XLR pin 2 (Data-) | |
| TVS SM712 pin 1, 2, 3 | OUT+, OUT-, GND | Optional protection. |
| 120 ohm resistor (JP2) | across OUT+ and OUT- | Only when this is the last device on the line. |

Duo pin 7 (GP5, UART2 RX) is free for a later RDM receiver. XLR pins 4 and 5
stay unconnected (the second data pair is not used).

## Checks before you connect a fixture

- With the Duo unpowered: no short between XLR pins 1, 2 and 3.
- Powered: 3.3 V between the transceiver VCC and GND.
- With the transmitter idle (DI high), OUT+ should be at least about 1.5 V above
  OUT-. If the fixtures stay dark, swap the wires on XLR pins 2 and 3: reversed
  polarity does no harm.

## Safety

- DMX cables can be long and run across a venue: use the TVS diode, and prefer an
  isolated transceiver (see [bom.md](bom.md#better-for-live-events-isolated-output)).
- Lasers and moving heads must not be driven by a build that has not been
  tested. See the safety design in `dmxctl` for what a safe controller does at
  start and exit.
