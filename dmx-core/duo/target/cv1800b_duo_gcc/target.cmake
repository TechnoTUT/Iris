# Copyright: TOPPERS Project contributors of the file this follows; see ../LICENSE.
# Changed for duo-asp3 from upstream's polarfire_soc_kit_gcc/target.cmake.
# Milk-V Duo (CV1800B), small core C906L. Based on upstream's PolarFire SoC
# target and chip definitions.
set(TARGETDIR ${ASP3_TARGET_DIR})
set(CHIPDIR ${ASP3_TARGET_DIR}/../chip)

list(APPEND ASP3_CFG_FILES ${TARGETDIR}/target_kernel.cfg)
list(APPEND ASP3_KERNEL_CFG_TRB_FILES ${TARGETDIR}/target_kernel.py)
list(APPEND ASP3_CHECK_TRB_FILES ${TARGETDIR}/target_check.py)
list(APPEND ASP3_INCLUDE_DIRS ${TARGETDIR} ${CHIPDIR})
# The image is loaded where it runs; no semihosting.
list(APPEND ASP3_COMPILE_DEFS TOPPERS_OMIT_DATA_INIT)
list(APPEND ASP3_LINK_OPTIONS -Wl,--build-id=none)
set(ASP3_LDSCRIPT ${TARGETDIR}/cv1800b_duo.ld)
list(APPEND ASP3_TARGET_C_FILES ${TARGETDIR}/target_kernel_impl.c)

list(APPEND ASP3_COMPILE_OPTIONS
    -march=rv64gc -mabi=lp64d -mcmodel=medany -msmall-data-limit=8
    -mstrict-align -mno-save-restore -fsigned-char)
list(APPEND ASP3_LINK_OPTIONS -march=rv64gc -mabi=lp64d)
list(APPEND ASP3_ARCH_C_FILES ${CHIPDIR}/chip_kernel_impl.c
    ${CHIPDIR}/chip_support.S)

include(${ASP3_ROOT_DIR}/arch/riscv_gcc/common/arch.cmake)

list(REMOVE_ITEM ASP3_LINK_LIBS c)
list(APPEND ASP3_ARCH_C_FILES ${CHIPDIR}/libc_stub.c)
