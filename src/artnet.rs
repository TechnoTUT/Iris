//! The part of Art-Net that iris speaks: ArtDmx in, ArtPoll answered,
//! ArtAddress to change the universe and the names.

pub const PORT: u16 = 6454;
pub const POLL_REPLY_LEN: usize = 239;
const ID: &[u8; 8] = b"Art-Net\0";
const OP_POLL: u16 = 0x2000;
const OP_POLL_REPLY: u16 = 0x2100;
const OP_DMX: u16 = 0x5000;
const OP_ADDRESS: u16 = 0x6000;
const ADDRESS_LEN: usize = 107;
/// Name fields, with their closing NUL.
pub const SHORT_NAME_LEN: usize = 18;
pub const LONG_NAME_LEN: usize = 64;
pub const LONG_NAME: &str = "Iris Art-Net to DMX512 (TechnoTUT)";

#[derive(Debug, PartialEq, Eq)]
pub enum Packet<'a> {
    Dmx {
        /// 15-bit Port-Address.
        address: u16,
        sequence: u8,
        /// 1 to 512 channels.
        data: &'a [u8],
    },
    Poll,
    Address(Address<'a>),
}

/// The fields of ArtAddress that iris obeys.
#[derive(Debug, PartialEq, Eq)]
pub struct Address<'a> {
    pub net: u8,
    pub sub: u8,
    /// Of the first output port, the only one.
    pub sw_out: u8,
    pub name: &'a [u8],
    pub long_name: &'a [u8],
}

/// `None` for anything that is not a complete ArtDmx, ArtPoll or ArtAddress.
pub fn parse(packet: &[u8]) -> Option<Packet<'_>> {
    if packet.len() < 12 || packet[..8] != ID[..] {
        return None;
    }
    match u16::from_le_bytes([packet[8], packet[9]]) {
        OP_POLL => Some(Packet::Poll),
        // Byte 13 is the BindIndex: 0 and 1 are the root device, which is us.
        OP_ADDRESS if packet.len() >= ADDRESS_LEN && packet[13] <= 1 => {
            Some(Packet::Address(Address {
                net: packet[12],
                sub: packet[104],
                sw_out: packet[100],
                name: &packet[14..32],
                long_name: &packet[32..96],
            }))
        }
        OP_DMX if packet.len() >= 18 => {
            let length = usize::from(u16::from_be_bytes([packet[16], packet[17]]));
            if !(1..=512).contains(&length) {
                return None;
            }
            Some(Packet::Dmx {
                address: u16::from_le_bytes([packet[14], packet[15] & 0x7f]),
                sequence: packet[12],
                data: packet.get(18..18 + length)?,
            })
        }
        _ => None,
    }
}

/// Copies `text` into a zeroed field, always leaving a NUL at the end.
fn fill_text(field: &mut [u8], text: &[u8]) {
    let n = text.len().min(field.len() - 1);
    field[..n].copy_from_slice(&text[..n]);
}

/// How the node is doing, for NodeReport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    Ok,
    /// Nothing arrives for our universe.
    Idle,
    /// The output does not send.
    Fault,
}

/// A minimal ArtPollReply: one output port, DMX512.
// One argument for each field that changes; a struct would only move them.
#[allow(clippy::too_many_arguments)]
pub fn poll_reply(
    universe: u16,
    udp_port: u16,
    short_name: &[u8],
    long_name: &[u8],
    programmed: bool,
    ip: [u8; 4],
    packets: u32,
    report: Report,
) -> [u8; POLL_REPLY_LEN] {
    let mut r = [0; POLL_REPLY_LEN];
    r[..8].copy_from_slice(ID);
    r[8..10].copy_from_slice(&OP_POLL_REPLY.to_le_bytes());
    r[10..14].copy_from_slice(&ip);
    r[14..16].copy_from_slice(&udp_port.to_le_bytes());
    r[17] = 1; // firmware version
    r[18] = ((universe >> 8) & 0x7f) as u8; // NetSwitch
    r[19] = ((universe >> 4) & 0x0f) as u8; // SubSwitch
                                            // Status1: indicators normal; the port-address was set on the node (0xd0)
                                            // or over the network (0xe0).
    r[23] = if programmed { 0xe0 } else { 0xd0 };
    r[24] = 0xff; // ESTA manufacturer 0x7ff0: prototype / not registered
    r[25] = 0x7f;
    fill_text(&mut r[26..44], short_name);
    fill_text(&mut r[44..108], long_name);
    // "#code [count] text", with the codes of Art-Net 4 table 3: 0x0001 power
    // on tests successful, 0x0002 hardware tests failed.
    let text = match report {
        Report::Ok => format!("#0001 [{packets:04}] OK"),
        Report::Idle => format!("#0001 [{packets:04}] OK, no ArtDmx"),
        Report::Fault => format!("#0002 [{packets:04}] small core not sending"),
    };
    fill_text(&mut r[108..172], text.as_bytes());
    r[173] = 1; // NumPorts
    r[174] = 0x80; // port 1: output, DMX512
                   // GoodOutputA: data is being transmitted
    r[182] = if report == Report::Fault { 0 } else { 0x80 };
    r[190] = (universe & 0x0f) as u8; // SwOut
    r[200] = 0x00; // Style: StNode
    r[212] = 0x0e; // Status2: DHCP-capable, 15-bit port-address
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art_dmx(address: u16, length: u16, data: &[u8]) -> Vec<u8> {
        let mut p = b"Art-Net\0\x00\x50\x00\x0e\x07\x00".to_vec();
        p.extend(address.to_le_bytes());
        p.extend(length.to_be_bytes());
        p.extend(data);
        p
    }

    #[test]
    fn art_dmx_gives_address_sequence_and_data() {
        assert_eq!(
            parse(&art_dmx(0x0123, 2, &[9, 8])),
            Some(Packet::Dmx {
                address: 0x0123,
                sequence: 7,
                data: &[9, 8]
            })
        );
    }

    #[test]
    fn art_dmx_length_outside_1_to_512_is_ignored() {
        assert!(parse(&art_dmx(0, 0, &[])).is_none());
        assert!(parse(&art_dmx(0, 512, &[0; 512])).is_some());
        assert!(parse(&art_dmx(0, 513, &[0; 513])).is_none());
    }

    #[test]
    fn truncated_or_foreign_packets_are_ignored() {
        assert!(parse(&art_dmx(0, 4, &[1, 2, 3])).is_none());
        assert!(parse(b"Art-Net\0\x00\x20\x00").is_none());
        assert!(parse(b"Art-Nex\0\x00\x20\x00\x0e").is_none());
    }

    #[test]
    fn art_address_gives_the_programmed_fields() {
        let mut p = b"Art-Net\0\x00\x60\x00\x0e".to_vec();
        p.resize(107, 0);
        (p[12], p[100], p[104]) = (0x81, 0x82, 0x83);
        p[14] = b'n';
        let Some(Packet::Address(a)) = parse(&p) else {
            panic!("not an ArtAddress");
        };
        assert_eq!(
            (a.net, a.sub, a.sw_out, a.name[0]),
            (0x81, 0x83, 0x82, b'n')
        );
        assert!(parse(&p[..106]).is_none());
        p[13] = 2;
        assert!(parse(&p).is_none());
    }

    #[test]
    fn poll_reply_splits_port_address_and_truncates_name() {
        let r = poll_reply(
            0x7abc,
            6454,
            &[b'x'; 30],
            b"long",
            false,
            [192, 168, 42, 1],
            3,
            Report::Ok,
        );
        assert_eq!((r[18], r[19], r[190]), (0x7a, 0x0b, 0x0c));
        assert_eq!(&r[10..16], &[192, 168, 42, 1, 0x36, 0x19]);
        assert_eq!(&r[26..43], &[b'x'; 17]);
        assert_eq!(r[43], 0);
        assert_eq!(&r[108..123], b"#0001 [0003] OK");
        assert_eq!(r[182], 0x80);
    }

    #[test]
    fn poll_reply_reports_idle_and_fault() {
        let reply = |report| poll_reply(0, 6454, b"n", b"l", false, [0; 4], 7, report);
        let idle = reply(Report::Idle);
        assert_eq!(&idle[108..134], b"#0001 [0007] OK, no ArtDmx");
        let fault = reply(Report::Fault);
        assert_eq!(&fault[108..143], b"#0002 [0007] small core not sending");
        assert_eq!(fault[182], 0, "GoodOutputA: nothing is transmitted");
    }
}
