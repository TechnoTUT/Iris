//! The part of Art-Net that iris speaks: ArtDmx in, ArtPoll answered.

pub const PORT: u16 = 6454;
pub const POLL_REPLY_LEN: usize = 239;
const ID: &[u8; 8] = b"Art-Net\0";
const OP_POLL: u16 = 0x2000;
const OP_POLL_REPLY: u16 = 0x2100;
const OP_DMX: u16 = 0x5000;
const LONG_NAME: &str = "dmx-gateway Art-Net to DMX512 (TechnoTUT)";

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
}

/// `None` for anything that is not a complete ArtDmx or ArtPoll.
pub fn parse(packet: &[u8]) -> Option<Packet<'_>> {
    if packet.len() < 12 || packet[..8] != ID[..] {
        return None;
    }
    match u16::from_le_bytes([packet[8], packet[9]]) {
        OP_POLL => Some(Packet::Poll),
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

/// A minimal ArtPollReply: one output port, DMX512.
pub fn poll_reply(
    universe: u16,
    udp_port: u16,
    short_name: &[u8],
    ip: [u8; 4],
    packets: u32,
) -> [u8; POLL_REPLY_LEN] {
    let mut r = [0; POLL_REPLY_LEN];
    r[..8].copy_from_slice(ID);
    r[8..10].copy_from_slice(&OP_POLL_REPLY.to_le_bytes());
    r[10..14].copy_from_slice(&ip);
    r[14..16].copy_from_slice(&udp_port.to_le_bytes());
    r[17] = 1; // firmware version
    r[18] = ((universe >> 8) & 0x7f) as u8; // NetSwitch
    r[19] = ((universe >> 4) & 0x0f) as u8; // SubSwitch
    r[23] = 0xd2; // Status1: indicators normal, port-address by programming
    r[24] = 0xff; // ESTA manufacturer 0x7ff0: prototype / not registered
    r[25] = 0x7f;
    fill_text(&mut r[26..44], short_name);
    fill_text(&mut r[44..108], LONG_NAME.as_bytes());
    fill_text(
        &mut r[108..172],
        format!("#0001 [{packets:04}] OK").as_bytes(),
    );
    r[173] = 1; // NumPorts
    r[174] = 0x80; // port 1: output, DMX512
    r[182] = 0x80; // GoodOutputA: data is being transmitted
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
    fn poll_reply_splits_port_address_and_truncates_name() {
        let r = poll_reply(0x7abc, 6454, &[b'x'; 30], [192, 168, 42, 1], 3);
        assert_eq!((r[18], r[19], r[190]), (0x7a, 0x0b, 0x0c));
        assert_eq!(&r[10..16], &[192, 168, 42, 1, 0x36, 0x19]);
        assert_eq!(&r[26..43], &[b'x'; 17]);
        assert_eq!(r[43], 0);
        assert_eq!(&r[108..123], b"#0001 [0003] OK");
    }
}
