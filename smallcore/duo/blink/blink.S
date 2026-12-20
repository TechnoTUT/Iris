/*
 * Smallest program for the C906L: blinks GP0 (header pin 1, XGPIOA[28]) at
 * 1 Hz and counts the toggles at 0x83fff000, so that Linux can see it run
 * (busybox devmem 0x83fff000). No ASP3, no stack, no interrupts.
 */
#define PINMUX_IIC0_SCL 0x0300104c
#define GPIOA_DATA      0x03020000
#define GPIOA_DIR       0x03020004
#define LED_BIT         (1 << 28)
#define COUNTER         0x83fff000
#define HALF_PERIOD     12500000        /* rdtime runs at 25 MHz */

        .section .text.start, "ax"
        .globl _start
_start:
        csrr    t0, mhartid
        bnez    t0, park
        csrw    mie, zero

        li      s0, LED_BIT
        li      t0, GPIOA_DIR
        lw      t1, 0(t0)
        or      t1, t1, s0
        sw      t1, 0(t0)

        li      s1, 0                   /* toggle count */
        li      s2, COUNTER
        /*
         * Set the pad function on every toggle: the small core starts before
         * U-Boot, whose board init puts the pad back to IIC0_SCL.
         */
1:      li      t0, PINMUX_IIC0_SCL     /* function 3: XGPIOA[28] */
        li      t1, 3
        sw      t1, 0(t0)
        li      t0, GPIOA_DATA
        lw      t1, 0(t0)
        xor     t1, t1, s0
        sw      t1, 0(t0)
        addi    s1, s1, 1
        sw      s1, 0(s2)
        fence
        rdtime  t2
        li      t3, HALF_PERIOD
        add     t2, t2, t3
2:      rdtime  t4
        bltu    t4, t2, 2b
        j       1b

park:   wfi
        j       park
