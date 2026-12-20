/*
 * Step 3b: an ASP3 task that blinks GP0 by busy-waiting on rdtime, so that the
 * kernel's timer is not needed yet.
 */
#include <kernel.h>
#include <sil.h>
#include "cv1800b_duo.h"
#include "app.h"

#define PINMUX_IIC0_SCL  ((void *)0x0300104c)
#define GPIOA_DATA       ((void *)0x03020000)
#define GPIOA_DIR        ((void *)0x03020004)
#define LED_BIT          (1U << 28)
#define HALF_PERIOD      12500000U   /* rdtime runs at 25 MHz */

static uint64_t
rdtime(void)
{
    uint64_t t;

    Asm("rdtime %0" : "=r"(t));
    return(t);
}

void
blink_task(EXINF exinf)
{
    uint32_t count = 0U;
    uint64_t next = rdtime();

    sil_wrw_mem(GPIOA_DIR, sil_rew_mem(GPIOA_DIR) | LED_BIT);
    while (true) {
        /* U-Boot puts the pad back to IIC0_SCL, so set it every time. */
        sil_wrw_mem(PINMUX_IIC0_SCL, 3U);
        sil_wrw_mem(GPIOA_DATA, sil_rew_mem(GPIOA_DATA) ^ LED_BIT);
        sil_wrw_mem((void *)DUO_STATUS_COUNTER, ++count);
        next += HALF_PERIOD;
        while (rdtime() < next) ;
    }
}
