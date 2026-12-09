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
    pub const HISCORE: u8 = 0x03;
    pub const ACHIEVEMENTS: u8 = 0x04;
    pub const LEVEL_PROGRESS: u8 = 0x05;
    pub const PROFILE: u8 = 0x06;
    pub const ENTER_MP: u8 = 0x09;
    pub const LEAVE_MP: u8 = 0x0a;
}

pub mod s2c {
    pub const KEEPALIVE: u8 = 0x00;
    pub const HISCORE: u8 = 0x02;
    pub const ACHIEVEMENTS: u8 = 0x03;
    pub const LEVEL_PROGRESS: u8 = 0x04;
    pub const PROFILE: u8 = 0x05;
    pub const LOBBY: u8 = 0x0a;
    pub const SOCIAL: u8 = 0x0d;
    pub const ENTER_MP: u8 = 0x0e;
    pub const LEAVE_MP: u8 = 0x0f;
}

/// `S2CPacket.LobbyAction.PLAYER_ID`: the lobby's id for this player.
const LOBBY_PLAYER_ID: u8 = 23;
/// `S2CPacket.SocialAction`: start of the friends/ignore list, then its end.
const SOCIAL_INITIALIZE: u8 = 4;
const SOCIAL_LOADED: u8 = 2;
/// The server name the friends list shows. `ClientHandler` sends the game's
/// name; ours is a placeholder until Tyler picks one.
const SERVER_NAME: &[u8] = b"FunOrb";

/// Game ids, as the login packet gives them.
pub mod games {
    pub const ARCANISTS: u16 = 19;
    pub const ARMIES_OF_GIELINOR: u16 = 68;
    pub const DUNGEON_ASSAULT: u16 = 32;
    pub const KICKABOUT: u16 = 69;
    pub const BACHELOR_FRIDGE: u16 = 70;
    pub const STEEL_SENTINELS: u16 = 71;
    pub const ZOMBIE_DAWN_MULTI: u16 = 72;
    pub const VOID_HUNTERS: u16 = 92;
}

/// A game's saved profile for a player who has none. Most games accept no
/// data, but Zombie Dawn Multi decodes the profile straight after asking
/// for it with no null check (`class_1.ts:6688-6691` calls
/// `class_326.method_707`, which reads byte 0 at `:621`; the s2c 5 handler
/// `class_136.ts:100-106` makes a zero length null), so the Java client
/// crashed the same way. This is a version-0 profile in the decoder's
/// shortest form (`class_326.ts:604+`), with the constructor's defaults
/// (`:358-432`) except four u24 colours, which the client randomises:
/// 0x7f7f7f is our choice.
fn default_profile(game: Option<u16>) -> &'static [u8] {
    match game {
        Some(games::ZOMBIE_DAWN_MULTI) => &[
            0x00, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x00,
            0x03, 0x08, 0xff, 0xff, 0x3a, 0x3b, 0x35,
        ],
        _ => &[],
    }
}

/// A server packet: opcode before ISAAC, length kind, payload.
type Packet = (u8, Len, &'static [u8]);

/// One-shot "extra data" requests a game sends after login, and the replies
/// that let it past "Loading extra data". Most are empty client packets;
/// the client sets a flag after sending it and waits for a reply to set
/// another. Every reply is the empty state of a player with no saved data.
/// Paths in comments are `rs-lazarus/out/funorb/<game>/src`.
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
    // Kickabout league "find my name" (`class_376.ts:51-66`, sent from
    // `class_40.ts:700`): `00 name 00 u8`. Server 83 (two-byte length) is
    // u24, a row count and the league (`class_293.ts:100-103`). Zero rows;
    // league 0 is our choice.
    (games::KICKABOUT, 54, &[(83, Len::Short, &[0, 0, 0, 0, 0])]),
];

/// Game packets with no reply, or whose request is not empty: their
/// lengths, so the stream stays framed.
const C2S_LENS: &[(u16, u8, Len)] = &[
    (games::KICKABOUT, 54, Len::Byte),
    // Steel Sentinels: 65, 68 and 70 are sent once each, together, when the
    // profile request completes (`class_11.ts:76-78`); the loading gate
    // (`class_49.method_985`) needs none of their replies. 64 is
    // u8 u8 i32 x4 (`class_200.ts:6332`), 66 two bytes (`class_147.ts:788`),
    // 69 the profile save (`class_147.ts:22844-22891`), 71 the loadout
    // save (`class_71.ts:325-335`).
    (games::STEEL_SENTINELS, 64, Len::Fixed(18)),
    (games::STEEL_SENTINELS, 65, Len::Fixed(0)),
    (games::STEEL_SENTINELS, 66, Len::Fixed(2)),
    (games::STEEL_SENTINELS, 68, Len::Fixed(0)),
    (games::STEEL_SENTINELS, 69, Len::Fixed(36)),
    (games::STEEL_SENTINELS, 70, Len::Fixed(0)),
    (games::STEEL_SENTINELS, 71, Len::Fixed(19)),
    // Bachelor Fridge: 64 asks for the saved game (`class_463.ts:40-43`,
    // sent from `class_1.ts:4074-4088`); with no reply the save stays empty
    // and the play button sends 78, "new game" (`class_397.ts:30`).
    (games::BACHELOR_FRIDGE, 64, Len::Fixed(0)),
    (games::BACHELOR_FRIDGE, 78, Len::Fixed(0)),
    // Void Hunters: the bare opcode, written when a game starts
    // (`class_1522.ts:65`).
    (games::VOID_HUNTERS, 71, Len::Fixed(0)),
];

/// Server packets a game waits for without asking: sent right after the
/// login reply.
const LOGIN_PUSHES: &[(u16, &[Packet])] = &[
    // Kickabout's loading gate (`class_105.ts:265-351`) waits for server 70
    // (two-byte length, 148 bytes; parsed at `class_1.ts:4117-4157` and
    // `class_162.ts:4338-4770`). All zeros is our choice.
    (games::KICKABOUT, &[(70, Len::Short, &[0; 148])]),
    // Dungeon Assault's gate (`class_122.ts:46-80`) waits for server 54
    // (one-byte length, `class_1.ts:1917-1932`: a count of unlock masks,
    // 0 here) and server 55 (704 bytes, `class_1.ts:1918-1921`, parsed by
    // `class_188.ts:722-1955`: zeros are an empty dungeon). No client
    // request for either was found, so they are pushed.
    (
        games::DUNGEON_ASSAULT,
        &[(54, Len::Byte, &[0]), (55, Len::Fixed(704), &[0; 704])],
    ),
];

/// What to send after the login reply, for this game.
pub fn login_pushes(game: Option<u16>) -> Vec<(u8, Len, Vec<u8>)> {
    LOGIN_PUSHES
        .iter()
        .filter(|e| Some(e.0) == game)
        .flat_map(|e| e.1.iter().map(|&(op, len, body)| (op, len, body.to_vec())))
        .collect()
}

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
        _ => {
            if let Some(e) = C2S_LENS.iter().find(|e| Some(e.0) == game && e.1 == opcode) {
                return Some(e.2);
            }
            return extra(game, opcode).map(|_| Len::Fixed(0));
        }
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
///
/// `player` is the lobby id: the account's name hash, the same value the
/// login reply sends (`ShatteredPlansServer` uses the login's user id).
pub fn handle(game: Option<u16>, player: u64, opcode: u8, payload: &[u8]) -> Reply {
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
        // A profile: type 0, its length, the data (none for most games), then
        // the CRC-32 of everything before it (Zombie Dawn `class_184.ts:944-947`).
        (c2s::PROFILE, Some(0)) => {
            let data = default_profile(game);
            let mut body = vec![0, data.len() as u8];
            body.extend_from_slice(data);
            body.extend_from_slice(&crc32fast::hash(&body).to_be_bytes());
            Reply::Send(vec![(s2c::PROFILE, Len::Byte, body)])
        }
        // Progress fetch `[0, slot]` (Brick-a-Brac class_161.method_1641).
        // The client takes queued requests in order and reads type, one byte
        // it ignores, then any saved values (class_182.method_1741); none
        // here. The ignored byte echoes the slot.
        (c2s::LEVEL_PROGRESS, Some(0)) => Reply::Send(vec![(
            s2c::LEVEL_PROGRESS,
            Len::Byte,
            vec![0, payload.get(1).copied().unwrap_or(0)],
        )]),
        // High-score fetch `[0, table u16, rows, cols]` (class_56.method_1065).
        // The reply must name the same table or the client disconnects;
        // a name count of 0 is an empty table (class_96.method_1281). Every
        // client's length table makes s2c 2 a two-byte length.
        (c2s::HISCORE, Some(0)) if payload.len() >= 3 => Reply::Send(vec![(
            s2c::HISCORE,
            Len::Short,
            vec![0, payload[1], payload[2], 0],
        )]),
        // `ClientHandler` ENTER_MP: enter, the player's id, then an empty
        // friends/ignore list (INITIALIZE with the server name and chat
        // filter 0, then LOADED).
        (c2s::ENTER_MP, _) => {
            let mut id = vec![LOBBY_PLAYER_ID];
            id.extend_from_slice(&player.to_be_bytes());
            let mut init = vec![SOCIAL_INITIALIZE];
            init.extend_from_slice(SERVER_NAME);
            init.extend_from_slice(&[0, 0]);
            Reply::Send(vec![
                (s2c::ENTER_MP, Len::Fixed(0), vec![]),
                (s2c::LOBBY, Len::Byte, id),
                (s2c::SOCIAL, Len::Byte, init),
                (s2c::SOCIAL, Len::Byte, vec![SOCIAL_LOADED]),
            ])
        }
        (c2s::LEAVE_MP, _) => Reply::Send(vec![(s2c::LEAVE_MP, Len::Fixed(0), vec![])]),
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
        let Reply::Send(p) = handle(None, 0, c2s::PROFILE, &[0]) else {
            panic!()
        };
        // CRC-32 of [0, 0].
        assert_eq!(
            p,
            vec![(s2c::PROFILE, Len::Byte, vec![0, 0, 0x41, 0xd9, 0x12, 0xff])]
        );
    }

    #[test]
    fn zombie_dawn_gets_a_default_profile() {
        let Reply::Send(p) = handle(Some(games::ZOMBIE_DAWN_MULTI), 0, c2s::PROFILE, &[0]) else {
            panic!()
        };
        let body = &p[0].2;
        assert_eq!(&body[..2], [0, 21]);
        assert_eq!(&body[23..], [0x3e, 0xaf, 0x53, 0xc3]);
    }

    #[test]
    fn achievements_type_2() {
        assert_eq!(
            handle(None, 0, c2s::ACHIEVEMENTS, &[2]),
            Reply::Send(vec![(s2c::ACHIEVEMENTS, Len::Byte, vec![2])])
        );
        assert_eq!(handle(None, 0, c2s::ACHIEVEMENTS, &[1]), Reply::None);
    }

    #[test]
    fn progress_and_hiscore_are_empty() {
        assert_eq!(
            handle(None, 0, c2s::LEVEL_PROGRESS, &[0, 1]),
            Reply::Send(vec![(s2c::LEVEL_PROGRESS, Len::Byte, vec![0, 1])])
        );
        assert_eq!(
            handle(None, 0, c2s::HISCORE, &[0, 0, 7, 10, 2]),
            Reply::Send(vec![(s2c::HISCORE, Len::Short, vec![0, 0, 7, 0])])
        );
        assert_eq!(handle(None, 0, c2s::LEVEL_PROGRESS, &[1, 0]), Reply::None);
    }

    #[test]
    fn enter_mp_sends_id_and_empty_friends_list() {
        let Reply::Send(p) = handle(None, 0x0102_0304_0506_0708, c2s::ENTER_MP, &[]) else {
            panic!("no reply");
        };
        let ops: Vec<u8> = p.iter().map(|x| x.0).collect();
        assert_eq!(ops, [0x0e, 0x0a, 0x0d, 0x0d]);
        assert_eq!(p[1].2, [23, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(p[2].2, b"\x04FunOrb\x00\x00");
        assert_eq!(p[3].2, [2]);
    }

    #[test]
    fn extras_are_per_game() {
        let arc = Some(games::ARCANISTS);
        assert_eq!(c2s_len(arc, 65), Some(Len::Fixed(0)));
        assert_eq!(c2s_len(Some(games::ARMIES_OF_GIELINOR), 65), None);
        assert_eq!(
            handle(arc, 0, 65, &[]),
            Reply::Send(vec![(74, Len::Fixed(11), vec![0; 11])])
        );
        let Reply::Send(p) = handle(Some(games::ARMIES_OF_GIELINOR), 0, 75, &[]) else {
            panic!()
        };
        assert_eq!(
            p,
            vec![(80, Len::Short, vec![0, 0]), (81, Len::Byte, vec![0])]
        );
    }

    #[test]
    fn per_game_lengths_and_pushes() {
        let kick = Some(games::KICKABOUT);
        assert_eq!(c2s_len(kick, 54), Some(Len::Byte));
        assert_eq!(
            handle(kick, 0, 54, &[0, b'a', 0, 16]),
            Reply::Send(vec![(83, Len::Short, vec![0; 5])])
        );
        let steel = Some(games::STEEL_SENTINELS);
        assert_eq!(c2s_len(steel, 65), Some(Len::Fixed(0)));
        assert_eq!(c2s_len(steel, 69), Some(Len::Fixed(36)));
        assert_eq!(handle(steel, 0, 65, &[]), Reply::None);
        assert_eq!(
            c2s_len(Some(games::BACHELOR_FRIDGE), 78),
            Some(Len::Fixed(0))
        );
        assert_eq!(c2s_len(Some(games::ARCANISTS), 54), None);

        let p = login_pushes(kick);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].0, p[0].2.len()), (70, 148));
        let ops: Vec<_> = login_pushes(Some(games::DUNGEON_ASSAULT))
            .iter()
            .map(|p| (p.0, p.1, p.2.len()))
            .collect();
        assert_eq!(ops, [(54, Len::Byte, 1), (55, Len::Fixed(704), 704)]);
        assert!(login_pushes(Some(games::ARCANISTS)).is_empty());
    }

    #[test]
    fn frame_adds_cipher_and_length() {
        assert_eq!(frame(80, Len::Short, &[0, 0], 0), vec![80, 0, 2, 0, 0]);
        assert_eq!(frame(3, Len::Byte, &[2], 0x1_00ff), vec![2, 1, 2]);
        assert_eq!(frame(0, Len::Fixed(0), &[], 5), vec![5]);
    }
}
