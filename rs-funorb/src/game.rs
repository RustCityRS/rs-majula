//! Packets after login: the part of the FunOrb protocol every game shares.
//!
//! Opcodes are added to the next ISAAC value: client packets with the login
//! seeds, server packets with each seed plus 50. Ids and lengths below are
//! from the Shattered Plans fan server (github.com/lexi-lambda/shattered-plans,
//! `C2SPacket.Type`, `S2CPacket`, `ClientHandler`); the server-side lengths
//! match the Arcanists client's own table (`class_323` sets
//! `class_59.field_457`: 1 = 16, 2 = -2, 3 = -1, 5 = -1, 6 = -2 ...).

/// How a client packet's length is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Len {
    Fixed(usize),
    /// One length byte after the opcode.
    Byte,
    /// Two length bytes after the opcode, big-endian.
    Short,
}

pub mod c2s {
    pub const KEEPALIVE: u8 = 0x00;
    pub const DISCONNECT: u8 = 0x01;
    pub const ACHIEVEMENTS: u8 = 0x04;
    pub const PROFILE: u8 = 0x06;
}

pub mod s2c {
    pub const KEEPALIVE: u8 = 0x00;
    pub const ACHIEVEMENTS: u8 = 0x03;
    pub const PROFILE: u8 = 0x05;
}

/// Game ids, as the login packet gives them.
pub mod games {
    pub const ARCANISTS: u16 = 19;
    pub const ARMIES_OF_GIELINOR: u16 = 68;
}

/// A server packet: opcode before ISAAC, length kind, payload.
type Packet = (u8, Len, &'static [u8]);

/// One-shot "extra data" requests a game sends after login, and the replies
/// that let it past "Loading extra data". Each is an empty client packet;
/// the client sets a flag after sending it and waits for a reply to set
/// another. Every reply is the empty state of a player with no saved data.
const EXTRAS: &[(u16, u8, &[Packet])] = &[
    // Arcanists: `class_285` sends 65 once; `class_1` case 165-178 reads
    // server 74 (length 11 in `class_59.field_457`) as u16, u64, u8 and
    // sets `class_176.field_1683`.
    (games::ARCANISTS, 65, &[(74, Len::Fixed(11), &[0; 11])]),
    // Armies of Gielinor: `class_152` sends 69 and 75; `class_86.method_1751`
    // waits for `class_204.field_2113`, `class_502.field_5062` and
    // `class_309.field_3156` (with the profile and achievements).
    // Server 75 (length 12 in `class_436.field_4456`) is six byte pairs,
    // read by `class_453.method_4133`; 255 is the client's own "none" (-1).
    (
        games::ARMIES_OF_GIELINOR,
        69,
        &[(
            75,
            Len::Fixed(12),
            &[255, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255, 0],
        )],
    ),
    // Server 80 (length -2) is the saved army, read by
    // `class_181.method_2390`: version byte 0, then a count byte 0.
    // Server 81 (length -1) is never asked for: the server pushed it. A first
    // byte 0 sets `field_3156` with no saved game (`class_1` case 161-166).
    // When the real server sent it is not known; it goes with the army here.
    (
        games::ARMIES_OF_GIELINOR,
        75,
        &[(80, Len::Short, &[0, 0]), (81, Len::Byte, &[0])],
    ),
];

fn extra(game: Option<u16>, opcode: u8) -> Option<&'static [Packet]> {
    EXTRAS
        .iter()
        .find(|e| Some(e.0) == game && e.1 == opcode)
        .map(|e| e.2)
}

/// The length of a client packet: the opcodes all games share, then the
/// game's own.
pub fn c2s_len(game: Option<u16>, opcode: u8) -> Option<Len> {
    Some(match opcode {
        0x00 | 0x01 | 0x09 | 0x0a | 0x11 => Len::Fixed(0),
        0x02 => Len::Fixed(3),
        0x07 => Len::Fixed(2),
        0x03..=0x06 | 0x08 | 0x0b..=0x10 | 0x12 => Len::Byte,
        _ => return extra(game, opcode).map(|_| Len::Fixed(0)),
    })
}

/// What the server does with one whole client packet.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    None,
    /// Server packets to send: opcode (before ISAAC), length kind, payload.
    Send(Vec<(u8, Len, Vec<u8>)>),
    Disconnect,
}

/// Answers the packets that end "Loading extra data": the achievements
/// request (type 2) and the profile request (type 0, `ProfileAction.GET`).
pub fn handle(game: Option<u16>, opcode: u8, payload: &[u8]) -> Reply {
    if let Some(packets) = extra(game, opcode) {
        return Reply::Send(
            packets
                .iter()
                .map(|&(op, len, body)| (op, len, body.to_vec()))
                .collect(),
        );
    }
    match (opcode, payload.first()) {
        (c2s::KEEPALIVE, _) => Reply::Send(vec![(s2c::KEEPALIVE, Len::Fixed(0), vec![])]),
        (c2s::DISCONNECT, _) => Reply::Disconnect,
        // `ClientHandler`: answers type 2 with a single byte 2.
        (c2s::ACHIEVEMENTS, Some(2)) => Reply::Send(vec![(s2c::ACHIEVEMENTS, Len::Byte, vec![2])]),
        // An empty profile: no data, then the CRC-32 of the two bytes before it.
        (c2s::PROFILE, Some(0)) => {
            let mut body = vec![0, 0];
            body.extend_from_slice(&crc32fast::hash(&body).to_be_bytes());
            Reply::Send(vec![(s2c::PROFILE, Len::Byte, body)])
        }
        _ => Reply::None,
    }
}

/// One server packet with its opcode ciphered by `next`.
pub fn frame(opcode: u8, len: Len, payload: &[u8], next: u32) -> Vec<u8> {
    let mut out = vec![opcode.wrapping_add(next as u8)];
    match len {
        Len::Fixed(_) => {}
        Len::Byte => out.push(payload.len() as u8),
        Len::Short => out.extend_from_slice(&(payload.len() as u16).to_be_bytes()),
    }
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_reply_has_crc() {
        let Reply::Send(p) = handle(None, c2s::PROFILE, &[0]) else {
            panic!()
        };
        // CRC-32 of [0, 0].
        assert_eq!(
            p,
            vec![(s2c::PROFILE, Len::Byte, vec![0, 0, 0x41, 0xd9, 0x12, 0xff])]
        );
    }

    #[test]
    fn achievements_type_2() {
        assert_eq!(
            handle(None, c2s::ACHIEVEMENTS, &[2]),
            Reply::Send(vec![(s2c::ACHIEVEMENTS, Len::Byte, vec![2])])
        );
        assert_eq!(handle(None, c2s::ACHIEVEMENTS, &[1]), Reply::None);
    }

    #[test]
    fn extras_are_per_game() {
        let arc = Some(games::ARCANISTS);
        assert_eq!(c2s_len(arc, 65), Some(Len::Fixed(0)));
        assert_eq!(c2s_len(Some(games::ARMIES_OF_GIELINOR), 65), None);
        assert_eq!(
            handle(arc, 65, &[]),
            Reply::Send(vec![(74, Len::Fixed(11), vec![0; 11])])
        );
        let Reply::Send(p) = handle(Some(games::ARMIES_OF_GIELINOR), 75, &[]) else {
            panic!()
        };
        assert_eq!(
            p,
            vec![(80, Len::Short, vec![0, 0]), (81, Len::Byte, vec![0])]
        );
    }

    #[test]
    fn frame_adds_cipher_and_length() {
        assert_eq!(frame(80, Len::Short, &[0, 0], 0), vec![80, 0, 2, 0, 0]);
        assert_eq!(frame(3, Len::Byte, &[2], 0x1_00ff), vec![2, 1, 2]);
        assert_eq!(frame(0, Len::Fixed(0), &[], 5), vec![5]);
    }
}
