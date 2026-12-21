#!/usr/bin/env python3
"""Perfboard layout for Iris: place parts, route the bottom wires on the
2.54 mm grid, check them, and draw top and bottom views as SVG."""
import heapq
import sys

COLS, ROWS = 36, 26          # holes drawn (Akizuki B type, 95 x 72 mm)
BOARD_W, BOARD_H = 95.0, 72.0
P = 2.54
X0 = (BOARD_W - (COLS - 1) * P) / 2
Y0 = (BOARD_H - (ROWS - 1) * P) / 2
ROWNAMES = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"


def hole(c, r):
    return X0 + (c - 1) * P, Y0 + (r - 1) * P


def name(c, r):
    return f"{ROWNAMES[r - 1]}{c}"


# ---------------------------------------------------------------- parts
# Each part: ref, label, list of (col, row, pin name, net), outline (mm box
# in hole units: c0, r0, c1, r1 as hole coordinates, may be fractional).
parts = []


def part(ref, label, pins, box, kind="box"):
    parts.append({"ref": ref, "label": label, "pins": pins, "box": box, "kind": kind})


# Duo, USB-C at the bottom edge. Right column: pins 1..20 (pin n at row
# 27 - n); left column: pins 21..40 (pin m at row m - 14).
DL, DR = 3, 10
duo_net = {1: "GP0", 3: "GND", 6: "DMX_TX", 9: "GP6", 10: "GP7", 14: "GP10",
           40: "VBUS"}
duo_pins = []
for n in range(1, 21):
    duo_pins.append((DR, 27 - n, str(n), duo_net.get(n)))
for m in range(21, 41):
    duo_pins.append((DL, m - 14, str(m), duo_net.get(m)))
# Duo board 21 x 51 mm: 1.6 mm outside the rows, 1.37 mm past the end pins.
part("J1", "Milk-V Duo (USB-C down)", duo_pins,
     (DL - 1.6 / P, 7 - 1.37 / P, DR + 1.6 / P, 26 + 1.37 / P), "duo")

# Ethernet jack kit (AE-pulse-DIP + RJLD-260YC1), opening at the bottom edge.
# CN1 left, CN2 right, 8 holes apart, pin 6 at the top, pin 1 at the bottom.
K1, K2 = 26, 34
cn1 = ["GREEN_C", "GREEN_A", "TD_N", "TD_P", "RD_N", "RD_P"]
cn1n = ["GREEN-C", "GREEN-A", "TD-", "TD+", "RD-", "RD+"]
cn2 = ["GND", "YELLOW_A", "GND", "GND", None, None]
cn2n = ["YELLOW-C", "YELLOW-A", "GND", "GND", "TD-TCT", "RD-TCT"]
kit = []
for i in range(6):
    kit.append((K1, 26 - i, f"CN1-{i + 1} {cn1n[i]}", cn1[i]))
    kit.append((K2, 26 - i, f"CN2-{i + 1} {cn2n[i]}", cn2[i]))
kit[0] = (K1, 26, "CN1-1 GREEN-C", "GND")
half = (22.1 / P - 8) / 2
part("J3", "RJ45 kit", kit,
     (K1 - half, 21 - (22.1 / P - 5) + 1.85, K2 + half, 26 + 1.85), "jack")

# Ethernet: header J2 for the wires from the Duo's Ethernet holes, then
# R1..R4 (4.7 ohm) to CN1.
J2X = 20
part("J2", "Ethernet in", [(J2X, 21, "RX+", "RXP"), (J2X, 22, "RX-", "RXN"),
                           (J2X, 23, "TX+", "TXP"), (J2X, 24, "TX-", "TXN"),
                           (J2X, 25, "GND", "GND")],
     (J2X - 0.5, 20.5, J2X + 0.5, 25.5), "header")
for ref, row, a, b in [("R3", 21, "RXP", "RD_P"), ("R4", 22, "RXN", "RD_N"),
                       ("R1", 23, "TXP", "TD_P"), ("R2", 24, "TXN", "TD_N")]:
    part(ref, "4.7", [(21, row, "1", a), (25, row, "2", b)], (21, row, 25, row), "res")

# RS-485: LTC485 vertical, notch up. Left column 1 RO, 2 /RE, 3 DE, 4 DI;
# right column 8 VCC, 7 B, 6 A, 5 GND.
UX, UY = 13, 18
part("U1", "LTC485", [(UX, UY, "1 RO", None), (UX, UY + 1, "2 /RE", "DE_RE"),
                      (UX, UY + 2, "3 DE", "DE_RE"), (UX, UY + 3, "4 DI", "DMX_TX"),
                      (UX + 3, UY, "8 VCC", "VBUS"), (UX + 3, UY + 1, "7 B", "B"),
                      (UX + 3, UY + 2, "6 A", "A"), (UX + 3, UY + 3, "5 GND", "GND")],
     (UX - 0.3, UY - 0.5, UX + 3.3, UY + 3.5), "dip")
part("C1", "0.1u", [(UX + 4, UY, "+", "VBUS"), (UX + 4, UY + 3, "-", "GND")],
     (UX + 4, UY, UX + 4, UY + 3), "cap")
# JP1: 1 VCC (always transmit), 2 DE and /RE, 3 GP10.
part("JP1", "", [(12, 14, "1 VCC", "VBUS"), (12, 15, "2", "DE_RE"),
                    (12, 16, "3 GP10", "GP10")], (11.5, 13.5, 12.5, 16.5), "header")

# Output: J4 screw terminal (1 GND, 2 D-, 3 D+) to the panel XLR, TVS on
# A and B, 120 ohm termination R5 through JP2.
part("J4", "to XLR", [(24, 11, "1 GND", "GND"), (24, 13, "2 D-", "B"), (24, 15, "3 D+", "A")],
     (23.4, 10.2, 25.6, 15.8), "terminal")
part("D1", "TVS A", [(20, 15, "A", "A"), (20, 11, "G", "GND")], (20, 11, 20, 15), "res")
part("D2", "TVS B", [(22, 13, "B", "B"), (22, 9, "G", "GND")], (22, 9, 22, 13), "res")
part("R5", "120", [(19, 8, "1", "A"), (23, 8, "2", "B_T")], (19, 8, 23, 8), "res")
part("JP2", "", [(25, 8, "1", "B_T"), (26, 8, "2", "B")], (24.5, 7.5, 26.5, 8.5), "header")

# Status LED on GP0, and the resistors of the jack LEDs.
part("R8", "240", [(11, 26, "1", "GP0"), (15, 26, "2", "LED0")], (11, 26, 15, 26), "res")
part("D3", "LED", [(16, 26, "A", "LED0"), (16, 25, "K", "GND")], (16, 25, 16, 26), "led")
part("R6", "240", [(28, 13, "1", "GP7J"), (28, 17, "2", "GREEN_A")], (28, 13, 28, 17), "res")
part("R7", "240", [(31, 13, "1", "GP6J"), (31, 17, "2", "YELLOW_A")], (31, 13, 31, 17), "res")

# Wires on the component side, insulated: (net, from, to, note)
jumpers = [
    ("GP7", (11, 17), (28, 12), "GP7 to R6 (green LED of the jack)"),
    ("GP6", (11, 18), (31, 12), "GP6 to R7 (yellow LED of the jack)"),
]

# Extra points that belong to a net: jumper ends.
extra = {}
for net, a, b, _ in jumpers:
    extra.setdefault(net, []).append(a)
    extra.setdefault(net + "J", []).append(b)

# Nets routed on the bottom, in this order.
order = ["DMX_TX", "GP10", "DE_RE", "A", "B", "B_T", "VBUS", "GP7", "GP6",
         "GP7J", "GP6J", "GP0", "LED0", "RXP", "RXN", "TXP", "TXN", "RD_P",
         "RD_N", "TD_P", "TD_N", "GREEN_A", "YELLOW_A", "GND"]
# GP7 and GP7J are one net, joined by the jumper; same for GP6.
same = {"GP7J": "GP7", "GP6J": "GP6"}

# ---------------------------------------------------------------- checks
occupied = {}          # hole -> net or "#" (a pin with no net)
pins_of = {}
for p in parts:
    for c, r, pn, net in p["pins"]:
        key = (c, r)
        assert key not in occupied, f"two pins in {name(c, r)}: {p['ref']}"
        occupied[key] = net or "#"
        if net:
            pins_of.setdefault(net, []).append(key)
for net, pts in extra.items():
    for key in pts:
        assert key not in occupied, f"jumper end on a pin: {name(*key)}"
        occupied[key] = net
        pins_of.setdefault(net, []).append(key)
blocked = {(1, 1), (2, 1), (1, 2), (COLS, 1), (COLS - 1, 1), (COLS, 2),
           (1, ROWS), (2, ROWS), (1, ROWS - 1), (COLS, ROWS), (COLS - 1, ROWS),
           (COLS, ROWS - 1)}
for key in blocked:
    assert key not in occupied, f"part in a corner hole {name(*key)}"

wires = {}   # net -> list of paths (lists of holes)


def route(net, trees):
    """Connect every pin of net to one tree; returns the paths."""
    pts = pins_of[net]
    tree = {pts[0]}
    paths = []
    for target in pts[1:]:
        if target in tree:
            continue
        # Dijkstra from the tree to target, 4 directions, turn penalty.
        dist = {}
        heap = []
        for s in tree:
            for d in range(4):
                heapq.heappush(heap, (0, s, d, None))
                dist[(s, d)] = 0
        prev = {}
        found = None
        while heap:
            cost, cur, d, _ = heapq.heappop(heap)
            if cur == target:
                found = (cur, d)
                break
            if dist.get((cur, d), 1e9) < cost:
                continue
            for nd, (dc, dr) in enumerate(((1, 0), (-1, 0), (0, 1), (0, -1))):
                nxt = (cur[0] + dc, cur[1] + dr)
                if not (1 <= nxt[0] <= COLS and 1 <= nxt[1] <= ROWS):
                    continue
                if nxt in blocked:
                    continue
                o = occupied.get(nxt)
                if o is not None and o != net and nxt != target:
                    continue
                if o == "#":
                    continue
                nc = cost + 1 + (3 if nd != d and cur not in tree else 0)
                if nc < dist.get((nxt, nd), 1e9):
                    dist[(nxt, nd)] = nc
                    prev[(nxt, nd)] = (cur, d)
                    heapq.heappush(heap, (nc, nxt, nd, None))
        if not found:
            return None
        path = [found[0]]
        k = found
        while k in prev:
            k = prev[k]
            path.append(k[0])
        path.reverse()
        for h in path:
            occupied[h] = net
            tree.add(h)
        paths.append(path)
    return paths


failed = []
for net in order:
    res = route(net, None)
    if res is None:
        failed.append(net)
    else:
        wires[net] = res
if failed:
    print("could not route:", failed, file=sys.stderr)

# Every pin net must have been routed or be a single point.
for net, pts in pins_of.items():
    if net not in wires and len(pts) > 1 and net not in failed:
        print("not in order:", net, file=sys.stderr)

# Segments of different nets must not cross or overlap (they share no hole
# by construction, so a crossing would need a shared hole: none).
total = sum(len(p) - 1 for ps in wires.values() for p in ps)
print(f"routed {len(wires)} nets, {total} wire steps, failed {failed}")

# ---------------------------------------------------------------- drawing
S = 8.0      # px per mm
GAP = 25.0   # mm between the two views
NETCOL = {"GND": "#222", "VBUS": "#d22", "DMX_TX": "#e80", "A": "#06c",
          "B": "#0a6", "B_T": "#0a6", "DE_RE": "#a3c", "GP10": "#a3c",
          "GP0": "#c90", "LED0": "#c90", "GP7": "#390", "GP7J": "#390",
          "GREEN_A": "#390", "GP6": "#b70", "GP6J": "#b70", "YELLOW_A": "#b70"}
for n in ("RXP", "RXN", "RD_P", "RD_N"):
    NETCOL[n] = "#09a"
for n in ("TXP", "TXN", "TD_P", "TD_N"):
    NETCOL[n] = "#a50"


def view(ox, mirror, title):
    out = []

    def X(mm):
        return (ox + (BOARD_W - mm if mirror else mm)) * S

    def Y(mm):
        return (40 + mm) * S

    def H(c, r):
        x, y = hole(c, r)
        return X(x), Y(y)

    out.append(f'<text x="{X(0) if not mirror else X(BOARD_W)}" y="{Y(-8)}" font-size="22" font-weight="bold">{title}</text>')
    out.append(f'<rect x="{min(X(0), X(BOARD_W))}" y="{Y(0)}" width="{BOARD_W * S}" height="{BOARD_H * S}" fill="#f4e7c5" stroke="#865" stroke-width="2"/>')
    for mx, my in ((3, 3), (92, 3), (3, 69), (92, 69)):
        out.append(f'<circle cx="{X(mx)}" cy="{Y(my)}" r="{1.6 * S}" fill="#fff" stroke="#865"/>')
    # edge note
    out.append(f'<text x="{(X(0) + X(BOARD_W)) / 2}" y="{Y(BOARD_H) + 26}" font-size="16" text-anchor="middle">bottom edge: USB-C and RJ45 face this way</text>')
    for c in range(1, COLS + 1):
        x, _ = H(c, 1)
        if c % 5 == 0 or c == 1:
            out.append(f'<text x="{x}" y="{Y(1.6)}" font-size="11" text-anchor="middle" fill="#865">{c}</text>')
    for r in range(1, ROWS + 1):
        _, y = H(1, r)
        out.append(f'<text x="{X(0.9) if not mirror else X(0.9)}" y="{y + 4}" font-size="11" text-anchor="middle" fill="#865">{ROWNAMES[r - 1]}</text>')
    for c in range(1, COLS + 1):
        for r in range(1, ROWS + 1):
            if (c, r) in blocked:
                continue
            x, y = H(c, r)
            out.append(f'<circle cx="{x}" cy="{y}" r="{0.75 * S}" fill="#e2c27a" stroke="#b08a3a" stroke-width="1"/><circle cx="{x}" cy="{y}" r="{0.45 * S}" fill="#fff"/>')
    # parts (top view: solid; bottom view: faint outline)
    alpha = "0.25" if mirror else "1"
    for p in parts:
        c0, r0, c1, r1 = p["box"]
        xa, ya = H(c0, r0)
        xb, yb = H(c1, r1)
        xl, xr = min(xa, xb), max(xa, xb)
        k = p["kind"]
        if k in ("res", "cap", "led", "ecap"):
            (ca, ra), (cb, rb) = (p["pins"][0][0], p["pins"][0][1]), (p["pins"][1][0], p["pins"][1][1])
            pa, pb = H(ca, ra), H(cb, rb)
            out.append(f'<line x1="{pa[0]}" y1="{pa[1]}" x2="{pb[0]}" y2="{pb[1]}" stroke="#777" stroke-width="3" opacity="{alpha}"/>')
            mx, my = (pa[0] + pb[0]) / 2, (pa[1] + pb[1]) / 2
            horiz = ra == rb
            bw, bh = (2.4 * P * S, 0.9 * P * S) if k == "res" else (0.9 * P * S, 0.9 * P * S)
            if k == "res" and not horiz:
                bw, bh = bh, bw
            fill = {"res": "#d9c7a7", "cap": "#e8b04a", "led": "#9f9", "ecap": "#68a"}[k]
            if k == "ecap":
                out.append(f'<circle cx="{mx}" cy="{my}" r="{1.0 * P * S}" fill="{fill}" stroke="#333" opacity="{alpha}"/>')
            else:
                out.append(f'<rect x="{mx - bw / 2}" y="{my - bh / 2}" width="{bw}" height="{bh}" rx="6" fill="{fill}" stroke="#333" opacity="{alpha}"/>')
            if not mirror:
                out.append(f'<text x="{mx}" y="{my + 4}" font-size="11" text-anchor="middle" font-weight="bold">{p["ref"]} {p["label"]}</text>')
            continue
        fill = {"duo": "#3a6", "jack": "#bbb", "dip": "#333", "header": "#555",
                "terminal": "#2a7fd4", "box": "#ccc"}[k]
        op = "0.35" if k in ("duo", "jack") else "0.85"
        if mirror:
            op = "0.12"
        out.append(f'<rect x="{xl}" y="{min(ya, yb)}" width="{xr - xl}" height="{abs(yb - ya)}" rx="4" fill="{fill}" opacity="{op}" stroke="#222"/>')
        if not mirror:
            tx = (xl + xr) / 2
            ty = min(ya, yb) - 6 if k not in ("duo", "jack") else min(ya, yb) + 16
            col = "#000"
            out.append(f'<text x="{tx}" y="{ty}" font-size="12" text-anchor="middle" font-weight="bold" fill="{col}">{p["ref"]} {p["label"]}</text>')
        for c, r, pn, net in p["pins"]:
            x, y = H(c, r)
            out.append(f'<rect x="{x - 0.7 * S}" y="{y - 0.7 * S}" width="{1.4 * S}" height="{1.4 * S}" fill="none" stroke="#000" stroke-width="1.5"/>')
            if k in ("duo", "jack") and net and net != "#":
                inside = (c == DL) if k == "duo" else (c == K1)
                anchor = "start" if inside != mirror else "end"
                dx = 10 if anchor == "start" else -10
                if k == "duo":
                    lab = f"{pn} {net.replace('DMX_TX', 'GP4 TX')}"
                else:
                    lab = pn.split(" ", 1)[1].replace("GREEN", "GRN").replace("YELLOW", "YEL")
                out.append(f'<text x="{x + dx}" y="{y + 4}" font-size="10" text-anchor="{anchor}" fill="#000">{lab}</text>')
            elif k in ("dip", "header", "terminal") and not mirror:
                out.append(f'<text x="{x + (12 if k != "header" or c != 12 else -12)}" y="{y + 4}" font-size="10" text-anchor="{"start" if k != "header" or c != 12 else "end"}" fill="#000">{pn}</text>')
    # bottom wires
    wop = "0.55" if not mirror else "1"
    for net, paths in wires.items():
        col = NETCOL.get(net, "#555")
        for path in paths:
            pts = " ".join(f"{H(c, r)[0]},{H(c, r)[1]}" for c, r in path)
            out.append(f'<polyline points="{pts}" fill="none" stroke="{col}" stroke-width="{4 if mirror else 3}" stroke-linecap="round" stroke-linejoin="round" opacity="{wop}"/>')
            for c, r in path:
                x, y = H(c, r)
                if mirror:
                    out.append(f'<circle cx="{x}" cy="{y}" r="3" fill="{col}"/>')
    # jumpers on the top side
    if not mirror:
        for net, a, b, note in jumpers:
            pa, pb = H(*a), H(*b)
            out.append(f'<line x1="{pa[0]}" y1="{pa[1]}" x2="{pb[0]}" y2="{pb[1]}" stroke="{NETCOL.get(net)}" stroke-width="3" stroke-dasharray="10 6"/>')
        # Ethernet wires from the Duo's holes (off-grid) to J2.
        ex, ey = hole((DL + DR) / 2, 7)
        # Seen from the component side with USB-C down, left to right:
        # RX-, RX+, GND, TX-, TX+: the top-view order of pcb.md turned round,
        # assuming that view has USB-C up. The silkscreen names the holes.
        j2row = {"RXP": 21, "RXN": 22, "TXP": 23, "TXN": 24, "GND": 25}
        for i, net in enumerate(["RXN", "RXP", "GND", "TXN", "TXP"]):
            sx = X(ex + (i - 2) * P)
            sy = Y(ey - 1.37 - 1.6 + 1.6)  # about at the end of the board
            tx, ty = H(J2X, j2row[net])
            out.append(f'<path d="M{sx},{sy - 4} C{sx},{sy - 80} {tx - 120},{ty - 200 + i * 10} {tx},{ty}" fill="none" stroke="{NETCOL.get(net, "#222")}" stroke-width="2.5" stroke-dasharray="3 4"/>')
            out.append(f'<circle cx="{sx}" cy="{sy}" r="4" fill="#fff" stroke="#000"/>')
        out.append(f'<text x="{X(ex)}" y="{Y(ey - 3.5)}" font-size="10" text-anchor="middle">Duo Ethernet holes: RX- RX+ GND TX- TX+</text>')
    return out


W = (2 * BOARD_W + GAP + 20) * S
Hh = (BOARD_H + 40 + 50) * S
svg = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W:.0f}" height="{Hh:.0f}" viewBox="0 0 {W:.0f} {Hh:.0f}" font-family="sans-serif">',
       f'<rect width="{W:.0f}" height="{Hh:.0f}" fill="#fff"/>',
       f'<text x="{10 * S}" y="{12 * S}" font-size="28" font-weight="bold">Iris on a perfboard (Akizuki B type, 95 x 72 mm, 2.54 mm)</text>',
       f'<text x="{10 * S}" y="{18 * S}" font-size="16">Left: component side, the bottom wires shown through the board (faint). Right: solder side, mirrored, the wires to solder. Dashed: insulated wires on the component side.</text>',
       f'<text x="{10 * S}" y="{22.5 * S}" font-size="16">Holes are named by row letter and column number, as seen from the component side (row A at the top, column 1 at the left).</text>']
svg += view(10, False, "Component side")
svg += view(10 + BOARD_W + GAP, True, "Solder side (mirrored)")
# legend
ly = (40 + BOARD_H + 14) * S
items = [("GND", "GND"), ("VBUS", "VBUS 5 V"), ("DMX_TX", "GP4 to DI"), ("DE_RE", "DE, /RE, GP10"),
         ("A", "A / D+"), ("B", "B / D-"), ("GP0", "status LED"), ("GP7", "green LED"),
         ("GP6", "yellow LED"), ("RXP", "Ethernet RX"), ("TXP", "Ethernet TX")]
for i, (net, lab) in enumerate(items):
    x = (10 + (i % 6) * 32) * S
    y = ly + (i // 6) * 28
    svg.append(f'<line x1="{x}" y1="{y}" x2="{x + 40}" y2="{y}" stroke="{NETCOL[net]}" stroke-width="5"/><text x="{x + 48}" y="{y + 5}" font-size="16">{lab}</text>')
svg.append("</svg>")
import os
out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "perfboard.svg")
open(out, "w").write("\n".join(svg))

# Wiring list for the docs.
with open(out.replace(".svg", "-wires.txt"), "w") as f:
    for net in order:
        for path in wires.get(net, []):
            # compress to corners
            pts = [path[0]]
            for i in range(1, len(path) - 1):
                a, b, c = path[i - 1], path[i], path[i + 1]
                if (b[0] - a[0], b[1] - a[1]) != (c[0] - b[0], c[1] - b[1]):
                    pts.append(b)
            pts.append(path[-1])
            f.write(f"{same.get(net, net)}\t{' - '.join(name(*p) for p in pts)}\n")

# Parts list for the docs.
with open(out.replace(".svg", "-parts.txt"), "w") as f:
    for p in parts:
        used = [(c, r, pn, net) for c, r, pn, net in p["pins"]
                if p["ref"] not in ("J1", "J3") or (net and net != "#")]
        pins = ", ".join(f"{pn} {name(c, r)}" for c, r, pn, net in used)
        f.write(f"{p['ref']}\t{p['label']}\t{pins}\n")
