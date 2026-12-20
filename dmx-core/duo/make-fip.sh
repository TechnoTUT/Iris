#!/bin/sh
# Makes a fip.bin whose small-core image (BLCP_2ND) is the given flat binary,
# from the SDK build tree of milkv-duo-debian.
#   duo/make-fip.sh <small-core.bin> <out fip.bin>
set -eu
[ $# = 2 ] || { echo "usage: $0 <small-core.bin> <fip.bin>" >&2; exit 1; }
SDK=${SDK:-$HOME/milkv/work/duo-buildroot-sdk}
B=$SDK/fsbl/build/cv1800b_milkv_duo_sd
IMG=$(realpath "$1")
OUT=$(realpath -m "$2")
. "$B/blmacros.env"
cd "$SDK/fsbl"
python3 ./plat/cv180x/fiptool.py genfip "$OUT" \
  --MONITOR_RUNADDR="$MONITOR_RUNADDR" --BLCP_2ND_RUNADDR="$BLCP_2ND_RUNADDR" \
  --CHIP_CONF="$B/chip_conf.bin" \
  --NOR_INFO="$(printf '%072d' 0 | tr 0 F)" --NAND_INFO=00000000 \
  --BL2="$B/bl2.bin" --BLCP_IMG_RUNADDR=0x05200200 --BLCP_PARAM_LOADADDR=0 \
  --BLCP=test/empty.bin --BLCP_2ND="$IMG" \
  --MONITOR=../opensbi/build/platform/generic/firmware/fw_dynamic.bin \
  --LOADER_2ND="$SDK/u-boot-2021.10/build/cv1800b_milkv_duo_sd/u-boot-raw.bin" \
  --compress=lzma >/dev/null 2>&1
