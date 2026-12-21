/* Milk-V Duo (CV1800B), small core C906L. */
#ifndef CV1800B_DUO_H
#define CV1800B_DUO_H

#define TARGET_NAME  "Milk-V Duo <C906L, RISC-V>"
#define CORE_CLK_MHZ     700
#define MTIMER_FREQ_MHZ  25
/* Busy-loop calibration of sil_dly_nse: not measured. */
#define SIL_DLY_TIM1     70
#define SIL_DLY_TIM2     44

/*
 * Status page, the last 4 KiB of the region reserved for the small core
 * (0x83f40000 to 0x84000000). Linux reads it with busybox devmem.
 *   +0x000  counter of the application
 *   +0x004  start-up stage: 1 reset, 2 kernel initialized, 0xdead exit
 *   +0x008  length of the low-level log
 *   +0x00c  state of the DMX task: 1 clock not ready, 2 sending, 3 UART stuck
 *   +0x100  low-level log text
 */
#define DUO_STATUS_COUNTER  0x83fff000UL
#define DUO_STATUS_STAGE    0x83fff004UL
#define DUO_STATUS_LOGLEN   0x83fff008UL
#define DUO_STATUS_LOG      0x83fff100UL
#define DUO_STATUS_LOGMAX   0x0f00U

#endif /* CV1800B_DUO_H */
