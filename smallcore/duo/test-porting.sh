#!/bin/sh
# Builds upstream's porting test (test/porting, 6 checks) for the Duo and a
# fip.bin, into build/test-porting. Run it with duo/run-on-board.sh.
set -eu
cd "$(dirname "$0")/.."
podman build -q -t iris-smallcore docker >/dev/null
podman run --rm -v "$PWD:/work:Z" -w /work/asp3_core iris-smallcore sh -c '
  set -e
  B=/work/build/test-porting
  mkdir -p $B/generated
  # CMake keeps an existing stub. The default one adds the serial driver, which
  # this target does not have.
  echo "INCLUDE(\"syssvc/syslog.cfg\");" >$B/generated/tecsgen.cfg
  cmake -S /work/asp3_core -B $B -G Ninja \
    -DCMAKE_TOOLCHAIN_FILE=/work/asp3_core/cmake/toolchain-riscv64.cmake \
    -DASP3_TARGET=cv1800b_duo_gcc \
    -DASP3_TARGET_DIR=/work/duo/target/cv1800b_duo_gcc \
    -DASP3_APPLDIR=/work/asp3_core/test/porting -DASP3_APPLNAME=test_porting \
    -DASP3_OMIT_DEFAULT_SYSSVC=ON \
    "-DASP3_EXTRA_APP_C_FILES=/work/asp3_core/test/porting/tap.c;/work/asp3_core/syssvc/syslog.c;/work/asp3_core/library/log_output.c" >/dev/null
  cmake --build $B >$B/build.log || { grep -v "^\[" $B/build.log; exit 1; }
  riscv64-unknown-elf-objcopy -O binary $B/asp.elf $B/asp.bin'
duo/make-fip.sh build/test-porting/asp.bin build/test-porting/fip.bin
