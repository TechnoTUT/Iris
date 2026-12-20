//! The few ASP3 service calls the application uses.
//!
//! Declared here instead of using the `itron` crate: its 0.1.9 declares
//! `HRTCNT` as 64 bits, which is 32 bits in this kernel. The types below were
//! compared with `sizeof` on the RV64 build.

/// `ER`, `ID` and `ER_UINT` are `int_t`.
type Er = i32;

/// `LOGTASK_PORTID`: the serial port that the log task opens.
pub const CONSOLE_PORT: i32 = 1;

extern "C" {
    pub fn dly_tsk(dlytim_us: u32) -> Er;
    pub fn get_tim(systim_us: *mut u64) -> Er;
    pub fn serial_opn_por(portid: i32) -> Er;
    fn serial_wri_dat(portid: i32, buf: *const u8, len: u32) -> Er;
}

pub struct Console;

impl core::fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        // SAFETY: the pointer and length come from a live `str`.
        let written = unsafe { serial_wri_dat(CONSOLE_PORT, s.as_ptr(), s.len() as u32) };
        if written < 0 {
            Err(core::fmt::Error)
        } else {
            Ok(())
        }
    }
}
