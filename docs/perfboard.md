# Perfboard layout

A layout of the whole gateway on one perfboard: the Duo on sockets, the RS-485
stage, the Ethernet jack kit, and the three LEDs. The USB-C connector of the
Duo and the RJ45 opening both face the bottom edge.

![Perfboard layout](../hardware/perfboard/perfboard.svg)

**Status: drawn, not built.** The circuit is the one in [wiring.md](wiring.md)
and [the Ethernet notes](https://github.com/TechnoTUT/milkv-duo-debian/blob/main/docs/ethernet.md),
which was built on a breadboard and drove a fixture (2026-12-22). This
placement and these wires have not been soldered or tested.

## Board and assumptions

- Akizuki B type perfboard ([100518](https://akizukidenshi.com/catalog/g/g100518/)),
  95 x 72 mm, single sided, 2.54 mm, mounting holes 89 x 66 mm apart. The
  drawing has 36 x 26 holes; the number of holes on the real board was not
  checked. If it differs, keep the Duo and the jack on the bottom edge.
- Holes are named by row letter (A at the top) and column number (1 at the
  left), seen from the component side. On the solder side the columns run the
  other way: the right half of the drawing is mirrored for that.
- The jack kit's CN1 and CN2 rows are 8 holes apart, and the opening is on the
  side of pin 1 of CN1 and CN2 (both measured on the kit in use, not in a
  datasheet). The Duo is drawn from Milk-V's mechanical drawing (see
  [pcb.md](pcb.md#how-the-duo-connects)).
- The end of the Duo with the USB-C connector is about 3 mm inside the board
  edge, with the Duo raised on its sockets. Check that the plug fits before
  soldering the sockets.
- Reference designators are those of this layout; D1 to D3 here are not the
  D1 to D3 of the [carrier board draft](pcb.md).

## What is not on the grid

- **The Duo's Ethernet holes** sit half a hole off the grid. Solder five wires
  into them and run them to J2: twist RX+ with RX-, and TX+ with TX-, and keep
  the pairs the same length. Seen from the component side with USB-C down,
  the holes are, left to right: RX-, RX+, GND, TX-, TX+ (the Duo's silkscreen
  names them; check it).
- **Two insulated wires on the component side** (dashed in the drawing):
  GP7 from Q11 to M28 (next to R6, green LED) and GP6 from R11 to M31 (next to
  R7, yellow LED). They cross the bare wires, so use insulated wire.

## Parts

| Ref | Part | Holes |
|---|---|---|
| J1 | Milk-V Duo, on two 1x20 female headers. USB-C toward the bottom edge. | 1 Z10, 3 X10, 6 U10, 9 R10, 10 Q10, 14 M10, 40 Z3 |
| J3 | Ethernet jack kit (AE-pulse-DIP with RJLD-260YC1), opening toward the bottom edge. | CN1-1 GREEN-C Z26, CN2-1 YELLOW-C Z34, CN1-2 GREEN-A Y26, CN2-2 YELLOW-A Y34, CN1-3 TD- X26, CN2-3 GND X34, CN1-4 TD+ W26, CN2-4 GND W34, CN1-5 RD- V26, CN1-6 RD+ U26 |
| J2 | 1x5 pin header for the wires from the Duo's Ethernet holes. | RX+ U20, RX- V20, TX+ W20, TX- X20, GND Y20 |
| R3 | 4.7 ohm, RX+ | 1 U21, 2 U25 |
| R4 | 4.7 ohm, RX- | 1 V21, 2 V25 |
| R1 | 4.7 ohm, TX+ | 1 W21, 2 W25 |
| R2 | 4.7 ohm, TX- | 1 X21, 2 X25 |
| U1 | LTC485CN8, notch toward row A (top). | 1 RO R13, 2 /RE S13, 3 DE T13, 4 DI U13, 8 VCC R16, 7 B S16, 6 A T16, 5 GND U16 |
| C1 | 0.1 uF ceramic. Leads 3 holes apart: bend them. | + R17, - U17 |
| JP1 | 1x3 header and jumper. 1-2: always transmit; 2-3: GP10. | 1 VCC N12, 2 O12, 3 GP10 P12 |
| J4 | 3-pole screw terminal, 5.08 mm, wired to the panel XLR (1 GND, 2 D-, 3 D+). | 1 GND K24, 2 D- M24, 3 D+ O24 |
| D1 | TVS P4KE6.8CA, A to GND (no polarity). | A O20, G K20 |
| D2 | TVS P4KE6.8CA, B to GND (no polarity). | B M22, G I22 |
| R5 | 120 ohm termination, in the line when JP2 is closed. | 1 H19, 2 H23 |
| JP2 | 1x2 header and jumper: termination on. | 1 H25, 2 H26 |
| R8 | 240 ohm, status LED on GP0. | 1 Z11, 2 Z15 |
| D3 | Status LED: anode (long lead) in the hole named A, cathode in K. | A Z16, K Y16 |
| R6 | 240 ohm, green LED of the jack (GP7). | 1 M28, 2 Q28 |
| R7 | 240 ohm, yellow LED of the jack (GP6). | 1 M31, 2 Q31 |

C2 (10 uF, optional in the [bill of materials](../hardware/pcb/bom.csv)) is
left out; C1 sits next to U1.

## Wires on the solder side

Each line is one wire, from hole to hole, through the corners listed. Bare
tinned wire is fine: no two wires cross.

| Net | Wire (holes, corners in order) |
|---|---|
| GP4 (UART2 TX) to DI | U10 - U13 |
| GP10 to JP1 | M10 - M11 - P11 - P12 |
| DE and /RE | S13 - T13 |
| DE and /RE | S13 - S14 - O14 - O12 |
| A (D+) | T16 - T24 - O24 |
| A (D+) | O24 - O20 |
| A (D+) | O20 - O19 - H19 |
| B (D-) | S16 - S18 - G18 - G21 - M21 - M24 |
| B (D-) | G21 - G26 - H26 |
| termination | H23 - H25 |
| VBUS (5 V) | Z3 - Z9 - F9 - F16 - R16 |
| VBUS (5 V) | R16 - R17 |
| VBUS (5 V) | N16 - N12 |
| GP7 (green LED) | Q10 - Q11 |
| GP6 (yellow LED) | R10 - R11 |
| GP7 (green LED) | M28 - L28 |
| GP6 (yellow LED) | M31 - L31 |
| GP0 (status LED) | Z10 - Z11 |
| status LED | Z15 - Z16 |
| RX+ | U20 - U21 |
| RX- | V20 - V21 |
| TX+ | W20 - W21 |
| TX- | X20 - X21 |
| RD+ | U26 - U25 |
| RD- | V26 - V25 |
| TD+ | W26 - W25 |
| TD- | X26 - X25 |
| green LED | Y26 - Y28 - Q28 |
| yellow LED | Y34 - Y31 - Q31 |
| GND | X10 - X19 - Z19 - Z26 |
| GND | Z26 - Z34 |
| GND | Z30 - P30 - P33 - X33 - X34 |
| GND | W33 - W34 |
| GND | Y19 - Y20 |
| GND | X16 - U16 |
| GND | U16 - U17 |
| GND | P30 - K30 - K24 |
| GND | N30 - N20 - K20 |
| GND | K24 - I24 - I22 |
| GND | X16 - Y16 |

## Wires on the component side

| Net | From | To |
|---|---|---|
| GP7 (green LED) | Q11 | M28 (next to R6) |
| GP6 (yellow LED) | R11 | M31 (next to R7) |
| Ethernet RX+, RX-, GND, TX+, TX- | the Duo's Ethernet holes | J2: U20, V20, Y20, W20, X20 |

## Before you power it

- No short between VBUS, GND and the A and B lines (XLR pins 1, 2, 3).
- U1 the right way round: notch toward row A. D3: long lead in Z16.
- Then the [checks before a fixture](wiring.md#checks-before-you-connect-a-fixture).

## Changing the layout

[hardware/perfboard/layout.py](../hardware/perfboard/layout.py) holds the
placement and routes the wires on the grid (no two nets share a hole, so no
wires cross). Edit the placement and run it to redraw the SVG; it also writes
the parts and wire lists used in the tables above.

```sh
python3 hardware/perfboard/layout.py
```
