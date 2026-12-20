# Carrier board (rev A draft)

A carrier PCB that puts everything in one place: the Duo on sockets, the
LTC485CN8 DMX output stage, and an RJ45 jack on the Duo's Ethernet pads.

**Status: a design draft.** There is a schematic, a netlist, a bill of
materials and a placement drawing. None of it has been captured in an EDA tool,
so there has been no ERC or DRC, and no footprint files exist. Nothing has been
built. The Ethernet half relies on [the Ethernet bring-up](https://github.com/TechnoTUT/milkv-duo-debian/blob/main/docs/ethernet.md),
which was tested on a Duo with a jack wired to the pads (not with this carrier board).

| File | Content |
|---|---|
| [hardware/pcb/schematic.svg](../hardware/pcb/schematic.svg) | Schematic of both halves |
| [hardware/pcb/netlist.csv](../hardware/pcb/netlist.csv) | Every connection, by net |
| [hardware/pcb/bom.csv](../hardware/pcb/bom.csv) | Parts with reference designators |
| [hardware/pcb/placement.svg](../hardware/pcb/placement.svg) | To-scale placement, 84 x 68 mm, 10 px per mm |

![Schematic](../hardware/pcb/schematic.svg)

![Placement](../hardware/pcb/placement.svg)

## How the Duo connects

The Duo has the Raspberry Pi Pico form factor: 21 x 51 mm, two rows of 20
holes 17.78 mm apart. It plugs into two 1x20 female headers (J1).

The five Ethernet holes sit on the centre line, 1.6 mm inside the end edge
opposite the USB-C connector, at 2.54 mm pitch. A 1x5 male header soldered into
them plugs into a 1x5 female header (J2) at the same x and y on the carrier. So
the Duo stands on the carrier on 45 pins, with no loose wires.

Numbers taken from Milk-V's mechanical drawing (`DUO-MB-BOTTOM.dxf` in
`duo-mechanical-drawings-v1.1.zip`, bottom view):

| Item | Value |
|---|---|
| Board | 21.00 x 51.00 mm |
| Pin rows | about 17.8 mm apart (17.78 mm, as on the Pico), 1.6 mm from each long edge. The drawing outlines the pads but has no circles for these holes; the hole position is taken as the inner end of each 1.6 mm pad, the same pattern as the Ethernet holes, whose circles are in the drawing. |
| Pin pitch | 2.54 mm, 20 per row; first and last hole 1.36 to 1.38 mm from the end edges |
| Ethernet holes | 5, 2.54 mm pitch, centred on the board, 1.6 mm from the end edge, 1.0 mm drawn diameter |
| Order, bottom view, left to right | RXN, RXP, GND, TXN, TXP (silkscreen) |
| Order, top view, left to right | TXP, TXN, GND, RXP, RXN |

The drawing's pin names match the schematic (J8: 1 RXN, 2 RXP, 3 GND, 4 TXN,
5 TXP). Pin 1 of the 2x20 rows is GP0 at the USB-C end, left row, top view.

## Circuit

- **DMX:** the circuit of [wiring.md](wiring.md): VBUS to U1 VCC, GP4 (UART2 TX)
  to DI, JP1 chooses always-on or GP10 for DE and /RE, A and B to a 3-pole
  screw terminal (GND, D-, D+) that is wired to a panel XLR-3. SM712 and a
  switchable 120 ohm termination.
- **Ethernet:** J2 to four 5.1 ohm resistors to the RJLD-260YC1 jack. The jack
  already carries the transformer, the common-mode termination and the
  capacitor to chassis ground. TD-TCT, RD-TCT and pin 7 stay open. Footprints for
  two low-capacitance TVS (D1, D2) are optional; the Duo datasheet's reference
  design marks them NC. Do not put an SM712 on these lines.
- **LEDs of the jack:** header pins 10 (GP7, link) and 9 (GP6, traffic) through
  R6 and R7 (240 ohm) to the green and yellow LEDs, as in
  [milkv-duo-debian: docs/ethernet.md](https://github.com/TechnoTUT/milkv-duo-debian/blob/main/docs/ethernet.md).
- The jack goes on the PCB directly. The Akizuki DIP board is for breadboards
  and is not used here.

## Layout notes

- Two layers, 1.6 mm, a ground pour on the bottom layer.
- R1 to R4 close to J2; TX and RX each a short, equal-length pair.
- Keep the Ethernet pairs away from the RS-485 stage and from VBUS.
- Wider traces for VBUS and GND. C1 at U1 pins 8 and 5.
- The RJLD-260YC1 footprint is on page 2 of its datasheet: 8 pins of 0.90 mm
  at 1.27 mm pitch in two rows 2.54 mm apart (span 7 x 1.27 = 8.89 mm), four
  LED pins of 1.02 mm, two shield posts of 1.60 mm and two locating posts of
  3.25 mm, body about 21.35 x 15.9 mm. Take it from the datasheet; no footprint
  file has been made. The datasheet states no keep-out under the jack, so the
  keep-out drawn in the placement is a precaution.
- The placement is a concept: sizes of C2, D3, JP1, JP2 and the screw terminal
  depend on the parts bought.

## Open items

1. Capture the design in KiCad (symbols, footprints, ERC), then route it and
   run DRC. No EDA tool was available when this draft was made.
2. Choose D1 and D2, or leave them off.
3. Decide between the screw terminal and a PCB-mount XLR-3.
4. Make the USB-C end of the Duo clear the board edge for the plug.
5. Decide whether to add an isolated RS-485 stage for live events.
6. Ethernet works with a hand-wired jack (see milkv-duo-debian); check the
   carrier's pair routing against that wiring.
7. Add the optional status LED on GP0 ([wiring.md](wiring.md)).
