# Wiring

![Wiring diagram](../hardware/wiring.svg)

The same diagram as a picture: [hardware/wiring.png](../hardware/wiring.png).
The PNG is older than the SVG: it does not show the GP0 status LED.
The parts are listed in [bom.md](bom.md).

## Connections

| From | To | Note |
|---|---|---|
| Duo pin 1 (GP0) | 240 ohm resistor, LED (anode to the resistor, cathode to GND), GND | Optional status LED, driven by the [small core](../dmx-core/README.md#status-led). |
| Duo pin 40 (VBUS, 5 V) | LTC485 pin 8 (VCC) | 4.75 to 5.25 V. Add 0.1 uF from pin 8 to pin 5. |
| Duo pin 3 (GND) | LTC485 pin 5 (GND), XLR pin 1 | One common ground. |
| Duo pin 6 (GP4, UART2 TX) | LTC485 pin 4 (DI) | 250 kbit/s. The 3.3 V output is above the part's 2 V input-high threshold. |
| LTC485 pins 3 (DE) and 2 (/RE), tied together | VCC, or Duo pin 14 (GP10) through JP1 | VCC = transmitter always on. |
| LTC485 pin 1 (RO) | nothing | Transmit only. RO is a 5 V output; keep it away from the Duo. |
| LTC485 pin 6 (A): high when DI is high | XLR pin 3 (Data+) | |
| LTC485 pin 7 (B): inverting | XLR pin 2 (Data-) | |
| 2 x TVS P4KE6.8CA | OUT+ to GND, and OUT- to GND | Optional protection. Part 9 in [bom.md](bom.md); it clips a common-mode offset above about 6.5 V. |
| 120 ohm resistor (JP2) | across OUT+ and OUT- | Only when this is the last device on the line. |

Duo pin 7 (GP5, UART2 RX) is free for a later RDM receiver. The output is a
3-pin XLR (pin 1 GND, pin 2 Data-, pin 3 Data+); a 5-pin connector would leave
pins 4 and 5 unconnected.

## Checks before you connect a fixture

- Ground: run a wire straight from a Duo GND pin to LTC485 pin 5, and from
  there to XLR pin 1 (and the status LED). On a breadboard, a ground rail that
  is split in the middle or badly seated leaves the LTC485 floating: the
  fixture still shows that it receives DMX, but flickers in random colours,
  changes when the wires are touched, and the Duo may reset.
- Address: read the start address on the fixture's display. A fixture set to
  another address follows other channels, which can look like noise.
- With the Duo unpowered: no short between XLR pins 1, 2 and 3.
- Powered: 5 V between LTC485 pin 8 and pin 5.
- Polarity: OUT+ follows DI, and the line is high when idle. The small core
  never stops sending, so a meter shows an average. Send 255 on all 512
  channels, which keeps the line high about 90 % of the time: OUT+ should then
  read clearly above OUT-.

  ```sh
  python3 -c 'import socket;socket.socket(2,2).sendto(b"Art-Net\0\x00\x50\x00\x0e\x00\x00\x00\x00\x02\x00"+b"\xff"*512,("192.168.42.1",6454))'
  ```

  If the fixtures stay dark, swap the wires on XLR pins 2 and 3: reversed
  polarity does no harm.

## Safety

- DMX cables can be long and run across a venue: use the TVS diode, and prefer an
  isolated transceiver (see [bom.md](bom.md#better-for-live-events-isolated-output)).
- Lasers and moving heads must not be driven by a build that has not been
  tested. See the safety design in `dmxctl` for what a safe controller does at
  start and exit.
