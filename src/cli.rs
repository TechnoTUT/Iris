//! Command line, in the getopt style of the options.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use crate::artnet;

pub const USAGE: &str = "  -d DEV    UART that drives the RS-485 transmitter (default /dev/ttyS2)
  -u N      Art-Net Port-Address to output, 0..32767 (default 0)
  -r HZ     DMX frame rate, 1..44 (default 40)
  -c N      channels sent per frame, 24..512 (default 512)
  -B US     break length in us, at least 88 (default 120)
  -M US     mark after break in us, at least 8 (default 16)
  -b        make the break with a slow 0x00 byte instead of TIOCSBRK
  -t SEC    send zeros when no Art-Net arrives for SEC seconds (default: hold)
  -R PRIO   use SCHED_FIFO with this priority (1..99)
  -p PORT   UDP port (default 6454)
  -w PORT   serve the HTTP API to read and change the settings (default: off)
  -n NAME   node short name in ArtPollReply (default Iris)
  -v        log to stderr
  -s FILE   keep what ArtAddress changes (universe, names) across restarts
  -S PATH   do not drive a UART: hand the frames to the Duo's small core
            through shared memory (PATH is /dev/mem); -B, -M and -b are unused
";

#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub device: PathBuf,
    /// 15-bit Art-Net Port-Address.
    pub universe: u16,
    pub rate_hz: u32,
    /// Channels sent per frame, even, 24 to 512.
    pub channels: usize,
    pub break_us: u32,
    pub mab_us: u32,
    /// Make the break with a slow 0x00 byte instead of TIOCSBRK.
    pub baud_break: bool,
    /// 0: hold the last frame when Art-Net stops.
    pub timeout_s: u32,
    /// 0: normal scheduling.
    pub rt_priority: i32,
    pub port: u16,
    pub name: Vec<u8>,
    pub verbose: bool,
    /// `None`: drive the UART here; else publish for the small core.
    pub shm: Option<PathBuf>,
    /// Where changes made with ArtAddress are kept.
    pub state: Option<PathBuf>,
    /// TCP port of the HTTP API.
    pub web_port: Option<u16>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// `-h`
    Help,
    UnknownOption(char),
    MissingValue(char),
    OutOfRange,
}

/// Leading integer of `s`, 0 if there is none (like `atoi`).
fn number(s: &[u8]) -> i64 {
    let s = s.trim_ascii_start();
    let (sign, digits) = match s.first() {
        Some(b'-') => (-1, &s[1..]),
        Some(b'+') => (1, &s[1..]),
        _ => (1, s),
    };
    sign * digits
        .iter()
        .take_while(|d| d.is_ascii_digit())
        .fold(0_i64, |n, d| {
            n.saturating_mul(10).saturating_add(i64::from(d - b'0'))
        })
}

fn in_range(value: i64, min: u32, max: u32) -> Result<u32, Error> {
    u32::try_from(value)
        .ok()
        .filter(|v| (min..=max).contains(v))
        .ok_or(Error::OutOfRange)
}

/// `args` without the program name.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Config, Error> {
    let mut c = Config {
        device: PathBuf::from("/dev/ttyS2"),
        universe: 0,
        rate_hz: 40,
        channels: 512,
        break_us: 120,
        mab_us: 16,
        baud_break: false,
        timeout_s: 0,
        rt_priority: 0,
        port: artnet::PORT,
        name: b"Iris".to_vec(),
        verbose: false,
        shm: None,
        state: None,
        web_port: None,
    };
    // Range checks wait until all options are read: the last one wins.
    let (mut universe, mut rate, mut channels) = (0, 40, 512);
    let (mut break_us, mut mab_us) = (120, 16);
    let mut web = None;

    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let bytes = arg.as_bytes();
        if bytes == b"--" {
            break;
        }
        if bytes.len() < 2 || bytes[0] != b'-' {
            continue;
        }
        let mut at = 1;
        while at < bytes.len() {
            let option = bytes[at];
            at += 1;
            match option {
                b'b' => c.baud_break = true,
                b'v' => c.verbose = true,
                b'h' => return Err(Error::Help),
                b'd' | b'u' | b'r' | b'c' | b'B' | b'M' | b't' | b'R' | b'p' | b'n' | b'S'
                | b's' | b'w' => {
                    // The value is the rest of this argument, or the next one.
                    let value = if at < bytes.len() {
                        bytes[at..].to_vec()
                    } else {
                        args.next()
                            .ok_or(Error::MissingValue(char::from(option)))?
                            .into_vec()
                    };
                    at = bytes.len();
                    let n = number(&value);
                    match option {
                        b'd' => c.device = PathBuf::from(OsString::from_vec(value)),
                        b'u' => universe = n,
                        b'r' => rate = n,
                        b'c' => channels = n,
                        b'B' => break_us = n,
                        b'M' => mab_us = n,
                        b't' => c.timeout_s = u32::try_from(n.max(0)).unwrap_or(u32::MAX),
                        b'R' => c.rt_priority = i32::try_from(n).unwrap_or(0),
                        b'p' => c.port = n as u16,
                        b'n' => c.name = value,
                        b'w' => web = Some(n),
                        b's' => c.state = Some(PathBuf::from(OsString::from_vec(value))),
                        _ => c.shm = Some(PathBuf::from(OsString::from_vec(value))),
                    }
                }
                _ => return Err(Error::UnknownOption(char::from(option))),
            }
        }
    }
    c.universe = in_range(universe, 0, 32767)? as u16;
    c.web_port = web
        .map(|n| in_range(n, 1, 65535).map(|n| n as u16))
        .transpose()?;
    c.rate_hz = in_range(rate, 1, 44)?;
    let channels = in_range(channels, 24, 512)? as usize;
    c.channels = channels + channels % 2; // DMX512-A: keep the slot count even
    c.break_us = in_range(break_us, 88, i32::MAX as u32)?;
    c.mab_us = in_range(mab_us, 8, i32::MAX as u32)?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Config, Error> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn every_option_line_of_the_usage_is_indented() {
        assert!(USAGE.lines().all(|line| line.starts_with("  ")));
    }

    #[test]
    fn limits_are_inclusive() {
        for (option, min, max) in [("-u", 0, 32767), ("-r", 1, 44), ("-c", 24, 512)] {
            assert!(run(&[option, &min.to_string()]).is_ok());
            assert!(run(&[option, &max.to_string()]).is_ok());
            assert_eq!(
                run(&[option, &(min - 1).to_string()]),
                Err(Error::OutOfRange)
            );
            assert_eq!(
                run(&[option, &(max + 1).to_string()]),
                Err(Error::OutOfRange)
            );
        }
        assert_eq!(run(&["-B", "87"]), Err(Error::OutOfRange));
        assert_eq!(run(&["-M", "7"]), Err(Error::OutOfRange));
        assert!(run(&["-B", "88", "-M", "8"]).is_ok());
    }

    #[test]
    fn odd_channel_count_is_rounded_up() {
        assert_eq!(run(&["-c", "25"]).unwrap().channels, 26);
    }

    #[test]
    fn values_may_be_attached_and_flags_clustered() {
        let c = run(&["-bvd/dev/x", "-u3"]).unwrap();
        assert!(c.baud_break && c.verbose);
        assert_eq!((c.device, c.universe), (PathBuf::from("/dev/x"), 3));
    }

    #[test]
    fn help_unknown_option_and_missing_value() {
        assert_eq!(run(&["-h"]), Err(Error::Help));
        assert_eq!(run(&["-x"]), Err(Error::UnknownOption('x')));
        assert_eq!(run(&["-d"]), Err(Error::MissingValue('d')));
    }
}
