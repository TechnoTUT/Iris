#!/bin/sh
# Puts a fip.bin on the boot partition of the running Duo, reboots it, and
# prints the small core's status page (see cv1800b_duo.h) and log.
# Use an experimental SD card: a bad fip.bin needs the card rewritten on a PC.
#   duo/run-on-board.sh <fip.bin> [ssh destination]
set -eu
fip=$1
host=${2:-root@192.168.42.1}
addr=${host#*@}
run() { timeout 60 ssh -o ConnectTimeout=30 -o ServerAliveInterval=3 -o ServerAliveCountMax=2 "$host" "$@"; }

run 'set -e; mkdir -p /tmp/b; mount /dev/mmcblk0p1 /tmp/b; cat >/tmp/b/fip.bin
     sync; sha256sum /tmp/b/fip.bin; umount /tmp/b; sync' <"$fip"
sha256sum "$fip"
run 'systemctl reboot --force'
timeout 40 sh -c "while ping -c1 -W1 $addr >/dev/null 2>&1; do sleep 1; done"
timeout 70 sh -c "until ping -c1 -W1 $addr >/dev/null 2>&1; do sleep 2; done"
run 'd() { busybox devmem $1; }
     echo "stage $(d 0x83fff004) loglen $(d 0x83fff008)"
     n=$(($(d 0x83fff008)))
     [ $n -le 3840 ] || n=0
     i=0
     while [ $i -lt $n ]; do d $((0x83fff100 + i)); i=$((i + 4)); done' |
  python3 -c '
import sys
lines = sys.stdin.read().split("\n")
print(lines[0])
data = b"".join(int(w, 16).to_bytes(4, "little") for w in lines[1:] if w)
n = int(lines[0].split()[-1], 16)
print(data[:n].decode(errors="replace"))'
