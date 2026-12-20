//! Step 3c: a Rust task that blinks GP0, woken by the kernel's timer.
#![no_std]

use core::ptr::{read_volatile, write_volatile};

const PINMUX_IIC0_SCL: *mut u32 = 0x0300_104c as *mut u32;
const GPIOA_DATA: *mut u32 = 0x0302_0000 as *mut u32;
const GPIOA_DIR: *mut u32 = 0x0302_0004 as *mut u32;
const LED_BIT: u32 = 1 << 28;
/// Status page, see `cv1800b_duo.h`: toggle count, and the kernel's time in
/// microseconds (low 32 bits) at the last toggle.
const STATUS_COUNTER: *mut u32 = 0x83ff_f000 as *mut u32;
const STATUS_TIME_US: *mut u32 = 0x83ff_f00c as *mut u32;

extern "C" {
    fn dly_tsk(dlytim_us: u32) -> i32;
    fn get_tim(systim_us: *mut u64) -> i32;
}

#[no_mangle]
pub extern "C" fn blink_task(_exinf: isize) {
    let mut count: u32 = 0;
    // SAFETY: the addresses are GPIOA, the pad function register and the status
    // page of the CV1800B; only this task uses the LED's bit. The service calls
    // are made from task context with a valid pointer.
    unsafe {
        write_volatile(GPIOA_DIR, read_volatile(GPIOA_DIR) | LED_BIT);
        loop {
            // U-Boot puts the pad back to IIC0_SCL, so set it every time.
            write_volatile(PINMUX_IIC0_SCL, 3);
            write_volatile(GPIOA_DATA, read_volatile(GPIOA_DATA) ^ LED_BIT);
            let mut now: u64 = 0;
            get_tim(&mut now);
            count = count.wrapping_add(1);
            write_volatile(STATUS_TIME_US, now as u32);
            write_volatile(STATUS_COUNTER, count);
            dly_tsk(500_000);
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
