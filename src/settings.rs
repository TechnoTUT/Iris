//! What a controller may change over the network with ArtAddress: the
//! Port-Address and the node names. The command line gives the defaults; only
//! what differs from them is kept in the state file (`-s`).

use std::fs;
use std::io;
use std::path::Path;

use crate::artnet::{Address, LONG_NAME_LEN, SHORT_NAME_LEN};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// 15-bit Art-Net Port-Address.
    pub universe: u16,
    pub name: Vec<u8>,
    pub long_name: Vec<u8>,
}

/// One part of the Port-Address: bit 7 programs the low bits, 0 goes back to
/// the default ("the physical switches"), anything else leaves it alone.
fn program(current: u16, default: u16, value: u8, shift: u32, mask: u16) -> u16 {
    let part = mask << shift;
    match value {
        0 => (current & !part) | (default & part),
        v if v & 0x80 != 0 => (current & !part) | ((u16::from(v) & mask) << shift),
        _ => current,
    }
}

/// A name as iris keeps it: up to the first NUL, no control characters (the
/// state file has one value per line), at most `len - 1` bytes.
fn clean(name: &[u8], len: usize) -> Vec<u8> {
    name.iter()
        .take_while(|&&b| b != 0)
        .filter(|b| !b.is_ascii_control())
        .take(len - 1)
        .copied()
        .collect()
}

impl Settings {
    pub fn apply(&mut self, a: &Address, default: &Self) {
        let u = program(self.universe, default.universe, a.net, 8, 0x7f);
        let u = program(u, default.universe, a.sub, 4, 0x0f);
        self.universe = program(u, default.universe, a.sw_out, 0, 0x0f);
        // An empty name means "keep the one you have".
        for (field, new, len) in [
            (&mut self.name, a.name, SHORT_NAME_LEN),
            (&mut self.long_name, a.long_name, LONG_NAME_LEN),
        ] {
            let new = clean(new, len);
            if !new.is_empty() {
                *field = new;
            }
        }
    }

    /// The defaults, changed by what `path` holds. A missing file is not an
    /// error; a line that makes no sense is skipped.
    pub fn load(path: &Path, default: &Self) -> io::Result<Self> {
        let mut s = default.clone();
        let text = match fs::read(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(s),
            Err(e) => return Err(e),
        };
        for line in text.split(|&b| b == b'\n') {
            let Some(at) = line.iter().position(|&b| b == b'=') else {
                continue;
            };
            let value = &line[at + 1..];
            match &line[..at] {
                b"universe" => {
                    let n = std::str::from_utf8(value).ok().and_then(|v| v.parse().ok());
                    if let Some(n) = n.filter(|&n: &u16| n <= 0x7fff) {
                        s.universe = n;
                    }
                }
                b"name" if !value.is_empty() => s.name = clean(value, SHORT_NAME_LEN),
                b"long_name" if !value.is_empty() => s.long_name = clean(value, LONG_NAME_LEN),
                _ => {}
            }
        }
        Ok(s)
    }

    /// Writes what differs from the defaults, replacing the file in one step.
    pub fn save(&self, path: &Path, default: &Self) -> io::Result<()> {
        let mut text = Vec::new();
        if self.universe != default.universe {
            text.extend(format!("universe={}\n", self.universe).into_bytes());
        }
        for (key, value, default) in [
            ("name", &self.name, &default.name),
            ("long_name", &self.long_name, &default.long_name),
        ] {
            if value != default {
                text.extend(format!("{key}=").into_bytes());
                text.extend(value);
                text.push(b'\n');
            }
        }
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".new");
        fs::write(&temporary, text)?;
        fs::rename(&temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default() -> Settings {
        Settings {
            universe: 0x1234,
            name: b"Iris".to_vec(),
            long_name: b"long".to_vec(),
        }
    }

    fn address(net: u8, sub: u8, sw_out: u8) -> Address<'static> {
        Address {
            net,
            sub,
            sw_out,
            name: b"",
            long_name: b"",
        }
    }

    #[test]
    fn bit_7_programs_each_part_on_its_own() {
        let mut s = default();
        s.apply(&address(0x81, 0x7f, 0x7f), &default());
        assert_eq!(s.universe, 0x0134);
        s.apply(&address(0x7f, 0x85, 0x86), &default());
        assert_eq!(s.universe, 0x0156);
    }

    #[test]
    fn zero_goes_back_to_the_default_and_other_values_are_ignored() {
        let mut s = default();
        s.apply(&address(0x81, 0x81, 0x81), &default());
        s.apply(&address(0x05, 0x05, 0x05), &default());
        assert_eq!(s.universe, 0x0111);
        s.apply(&address(0x7f, 0x00, 0x7f), &default());
        assert_eq!(s.universe, 0x0131);
        s.apply(&address(0, 0, 0), &default());
        assert_eq!(s.universe, 0x1234);
    }

    #[test]
    fn empty_names_are_kept_and_long_ones_cut() {
        let mut s = default();
        s.apply(&address(0x7f, 0x7f, 0x7f), &default());
        assert_eq!(s, default());
        let a = Address {
            name: b"a\nbcdefghijklmnopqrstuvwxyz\0",
            long_name: &[b'y'; 64],
            ..address(0x7f, 0x7f, 0x7f)
        };
        s.apply(&a, &default());
        assert_eq!(s.name, b"abcdefghijklmnopq");
        assert_eq!(s.long_name, [b'y'; 63]);
    }

    #[test]
    fn the_state_file_keeps_only_what_differs() {
        let path = std::env::temp_dir().join(format!("iris-state-{}", std::process::id()));
        let mut s = default();
        s.universe = 7;
        s.save(&path, &default()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"universe=7\n");
        assert_eq!(Settings::load(&path, &default()).unwrap(), s);
        fs::write(&path, b"universe=40000\nnonsense\nname=\n").unwrap();
        assert_eq!(Settings::load(&path, &default()).unwrap(), default());
        fs::remove_file(&path).unwrap();
        assert_eq!(Settings::load(&path, &default()).unwrap(), default());
    }
}
