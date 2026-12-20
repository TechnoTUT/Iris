//! The application tasks. ASP3 creates them from `app.cfg`.
#![no_std]

mod asp3;

use core::fmt::Write;

/// Prints a line each second with the system time, to show that a Rust task
/// runs and that the kernel's timer wakes it.
#[no_mangle]
pub extern "C" fn rust_task(_exinf: isize) {
    let mut console = asp3::Console;
    let mut count: u32 = 0;
    loop {
        let mut now: u64 = 0;
        // SAFETY: `now` is a valid place for the kernel to write to.
        let er = unsafe { asp3::get_tim(&mut now) };
        let _ = write!(console, "rust_task {count}: time {now} us, get_tim {er}\r\n");
        count += 1;
        // SAFETY: called from task context.
        unsafe { asp3::dly_tsk(1_000_000) };
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
