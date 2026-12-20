//! DMX512 on a Linux UART (termios2 for the 250000 baud rate).

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

use crate::cli::Config;
use crate::sys;

const DMX_BAUD: u32 = 250_000;
/// One 0x00 byte = 99 us low + 11 us high (break and mark after break).
const BREAK_BAUD: u32 = 90_909;

pub struct Uart(File);

fn check(result: libc::c_int) -> io::Result<()> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn set_baud(fd: RawFd, baud: u32, two_stop_bits: bool) -> io::Result<()> {
    // SAFETY: termios2 is plain integers, so all zeros is a valid value, and
    // TCGETS2 and TCSETS2 take a pointer to one.
    unsafe {
        let mut t: libc::termios2 = std::mem::zeroed();
        check(libc::ioctl(fd, libc::TCGETS2, &mut t))?;
        t.c_iflag = 0;
        t.c_oflag = 0;
        t.c_lflag = 0;
        t.c_cflag = libc::BOTHER | libc::CS8 | libc::CLOCAL | libc::CREAD;
        if two_stop_bits {
            t.c_cflag |= libc::CSTOPB;
        }
        t.c_ispeed = baud;
        t.c_ospeed = baud;
        check(libc::ioctl(fd, libc::TCSETS2, &t))
    }
}

impl Uart {
    /// The error text says which step failed.
    pub fn open(device: &Path) -> Result<Self, String> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NOCTTY)
            .open(device)
            .map_err(|e| format!("open {}: {e}", device.display()))?;
        set_baud(file.as_raw_fd(), DMX_BAUD, true)
            .map_err(|e| format!("set {DMX_BAUD} baud on {}: {e}", device.display()))?;
        Ok(Self(file))
    }

    fn write_all(&mut self, mut data: &[u8]) {
        while !data.is_empty() {
            match self.0.write(data) {
                Ok(n) => data = &data[n..],
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                    ) => {}
                Err(e) => {
                    sys::log(format_args!("write: {e}"));
                    return;
                }
            }
        }
    }

    /// Waits until everything written has left the UART.
    fn drain(&self) {
        // SAFETY: TCSBRK with a non-zero argument only drains (tcdrain).
        unsafe { libc::ioctl(self.0.as_raw_fd(), libc::TCSBRK, 1) };
    }

    /// One DMX frame: break, mark after break, start code 0, then the channels.
    /// A failure of the break ioctls or of a baud change is ignored: the next
    /// frame tries again.
    pub fn send_frame(&mut self, c: &Config, dmx: &[u8; 512]) {
        let mut frame = [0; 513]; // start code 0
        frame[1..=c.channels].copy_from_slice(&dmx[..c.channels]);
        let fd = self.0.as_raw_fd();

        if c.baud_break {
            let _ = set_baud(fd, BREAK_BAUD, false);
            self.write_all(&[0]);
            self.drain();
            let _ = set_baud(fd, DMX_BAUD, true);
        } else {
            // SAFETY: these ioctls take no pointer.
            unsafe { libc::ioctl(fd, libc::TIOCSBRK, 0) };
            sys::sleep(Duration::from_micros(c.break_us.into()));
            // SAFETY: as above.
            unsafe { libc::ioctl(fd, libc::TIOCCBRK, 0) };
            sys::sleep(Duration::from_micros(c.mab_us.into()));
        }
        self.write_all(&frame[..=c.channels]);
        self.drain();
    }
}
