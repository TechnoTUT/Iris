#!/usr/bin/env python3
"""Changes the universe or the name of an Art-Net node with ArtAddress."""
import argparse
import socket
import struct
import sys

PORT = 6454
HDR = b"Art-Net\0"

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("ip", help="address of the node")
group = parser.add_mutually_exclusive_group()
group.add_argument("--universe", type=int, help="15-bit Port-Address, 0..32767")
group.add_argument("--reset", action="store_true", help="back to the node's own universe")
parser.add_argument("--name", help="short name, up to 17 bytes")
args = parser.parse_args()
if args.universe is not None and not 0 <= args.universe <= 32767:
    parser.error("--universe must be 0..32767")

net = sub = out = 0x7F  # no change
if args.reset:
    net = sub = out = 0
elif args.universe is not None:
    net = 0x80 | args.universe >> 8
    sub = 0x80 | (args.universe >> 4 & 0x0F)
    out = 0x80 | (args.universe & 0x0F)
name = (args.name or "").encode()[:17]

packet = (HDR + struct.pack("<H", 0x6000) + bytes([0, 14, net, 1])
          + name.ljust(18, b"\0") + bytes(64) + bytes([0x7F] * 4)
          + bytes([out, 0x7F, 0x7F, 0x7F, sub, 255, 0]))
with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
    s.bind(("", PORT))  # the node answers to port 6454
    s.settimeout(3)
    s.sendto(packet, (args.ip, PORT))
    try:
        while True:
            reply, sender = s.recvfrom(1024)
            if len(reply) > 190 and reply[:10] == HDR + b"\x00\x21":
                break
    except TimeoutError:
        sys.exit(f"no reply from {args.ip}")
universe = reply[18] << 8 | reply[19] << 4 | reply[190]
short = reply[26:44].split(b"\0")[0].decode(errors="replace")
print(f"{sender[0]}: universe {universe}, name {short}")
