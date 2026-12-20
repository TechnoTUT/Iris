/* Target dependent part for the Milk-V Duo small core. */
#include "kernel_impl.h"
#include <sil.h>
#include "target_syssvc.h"

/* Runs before .bss is cleared. */
void
hardware_init_hook(void)
{
    sil_wrw_mem((void *)DUO_STATUS_COUNTER, 0U);
    sil_wrw_mem((void *)DUO_STATUS_LOGLEN, 0U);
    sil_wrw_mem((void *)DUO_STATUS_STAGE, 1U);
}

void
target_initialize(void)
{
    chip_initialize();
    sil_wrw_mem((void *)DUO_STATUS_STAGE, 2U);
}

__attribute__((weak))
void software_term_hook(void)
{
}

void
target_exit(void)
{
    software_term_hook();
    chip_terminate();
    sil_wrw_mem((void *)DUO_STATUS_STAGE, 0xdeadU);
    while (true) {
        Asm("wfi");
    }
}

void
target_fput_log(char c)
{
    uint32_t len = sil_rew_mem((void *)DUO_STATUS_LOGLEN);

    if (len < DUO_STATUS_LOGMAX) {
        sil_wrb_mem((void *)(DUO_STATUS_LOG + len), (uint8_t)c);
        sil_wrw_mem((void *)DUO_STATUS_LOGLEN, len + 1U);
    }
}
