use std::sync::Arc;

use rs_crypto::isaac::IsaacPair;

use crate::game::{self, Len, Reply};
use crate::login::{self, Account, Denied, Login, LoginRequest};
use crate::store::Games;

/// Handshake: `0x0c`, protocol u16, game u16, server id u16, language u8.
const HANDSHAKE: u8 = 0x0c;
const PROTOCOL: u16 = 0x11;
/// After the handshake, or again from the update stream: switch to login.
const LOGIN: u8 = 0x0e;
/// Opens the update stream; followed by the game's CRC.
const UPDATE: u8 = 0x0f;
/// The reply to `UPDATE` when the client's CRC matches.
const CRC_OK: u8 = 0;
/// The reply when it doesn't, as RuneScape's JS5 answers an outdated client.
const CRC_OUTDATED: u8 = 6;
/// Update-stream blocks are 512 bytes; each one after the first starts with this.
const BLOCK: usize = 512;
const CONTINUATION: u8 = 0xff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Handshake,
    Mode,
    Crc,
    Update,
    /// After `0x0e`: the credentials-type byte.
    LoginType,
    /// After the nonce: the login packet.
    LoginPacket {
        kind: u8,
        nonce: u64,
    },
    /// The login is being checked; bytes wait in the buffer.
    Checking,
    /// Logged in. Game packets are logged until they are understood.
    Game,
}

/// What the session asks of its transport after taking some bytes.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// Send these bytes to the client.
    Send(Vec<u8>),
    /// Close the connection, with the reason for the log.
    Close(&'static str),
    /// Check this login, then call [`Session::login_checked`].
    Login(Box<LoginRequest>),
}

/// One client connection, fed the bytes it sends. Transport-free, so a
/// WebSocket and a test drive it the same way.
#[derive(Debug)]
pub struct Session {
    state: State,
    buf: Vec<u8>,
    game: Option<u16>,
    /// The logged-in account's name hash; the lobby's id for this player.
    player: u64,
    login: Option<Arc<Login>>,
    isaac: Option<IsaacPair>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        Self {
            state: State::Handshake,
            buf: Vec::new(),
            game: None,
            player: 0,
            login: None,
            isaac: None,
        }
    }

    /// A session that accepts account logins, checked by `login`.
    pub fn with_login(login: Arc<Login>) -> Self {
        Self {
            login: Some(login),
            ..Self::new()
        }
    }

    /// The answer to an [`Event::Login`]: sends the reply and, on success,
    /// moves to the game. Feed any bytes that came in meanwhile with
    /// [`Session::feed`] after this (an empty slice will do).
    pub fn login_checked(
        &mut self,
        request: &LoginRequest,
        result: Result<Account, Denied>,
    ) -> Vec<Event> {
        match result {
            Ok(account) => {
                tracing::info!(name = %account.display_name, game = ?self.game, "funorb: login");
                let mut isaac = request.isaac();
                self.player = account.name_hash;
                self.state = State::Game;
                let mut out = login::ok_reply(&account, request.flags);
                for (op, len, body) in game::login_pushes(self.game) {
                    out.extend(game::frame(op, len, &body, isaac.encode.take_next_value()));
                }
                self.isaac = Some(isaac);
                vec![Event::Send(out)]
            }
            Err(why) => {
                tracing::info!(?why, game = ?self.game, "funorb: login refused");
                vec![
                    Event::Send(login::denied_reply(why)),
                    Event::Close("login refused"),
                ]
            }
        }
    }

    /// The game id from the handshake, once it has arrived.
    pub fn game(&self) -> Option<u16> {
        self.game
    }

    /// Takes bytes from the client and returns what to do, in order.
    /// Stops at the first `Close`.
    pub fn feed(&mut self, games: &Games, bytes: &[u8]) -> Vec<Event> {
        let mut buf = std::mem::take(&mut self.buf);
        buf.extend_from_slice(bytes);
        let mut events = Vec::new();
        let mut pos = 0;
        loop {
            let rest = &buf[pos..];
            let step = match self.state {
                State::Handshake => self.handshake(games, rest),
                State::Mode => self.mode(rest),
                State::Crc => self.crc(games, rest),
                State::Update => self.update(games, rest),
                State::LoginType => self.login_type(rest),
                State::LoginPacket { kind, nonce } => self.login_packet(rest, kind, nonce),
                State::Checking => Step::More,
                State::Game => self.game_packet(rest),
            };
            match step {
                Step::More => break,
                Step::Took(n, event) => {
                    pos += n;
                    if let Some(event) = event {
                        let close = matches!(event, Event::Close(_));
                        events.push(event);
                        if close {
                            break;
                        }
                    }
                }
            }
        }
        buf.drain(..pos);
        self.buf = buf;
        events
    }

    fn handshake(&mut self, games: &Games, b: &[u8]) -> Step {
        if b.len() < 8 {
            return Step::More;
        }
        let protocol = u16::from_be_bytes([b[1], b[2]]);
        let game = u16::from_be_bytes([b[3], b[4]]);
        if b[0] != HANDSHAKE || protocol != PROTOCOL {
            return Step::close(8, "bad handshake");
        }
        if games.get(game).is_none() {
            return Step::close(8, "unknown game");
        }
        self.game = Some(game);
        self.state = State::Mode;
        Step::Took(8, None)
    }

    fn mode(&mut self, b: &[u8]) -> Step {
        match b.first() {
            None => Step::More,
            Some(&UPDATE) => {
                self.state = State::Crc;
                Step::Took(1, None)
            }
            Some(&LOGIN) if self.login.is_some() => {
                self.state = State::LoginType;
                Step::Took(1, None)
            }
            Some(&LOGIN) => Step::close(1, "login not configured"),
            Some(_) => Step::close(1, "unknown mode"),
        }
    }

    fn crc(&mut self, games: &Games, b: &[u8]) -> Step {
        if b.len() < 4 {
            return Step::More;
        }
        let crc = i32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        if Some(crc) != self.game.and_then(|g| games.get(g)).map(|g| g.crc) {
            return Step::Took(4, Some(Event::Send(vec![CRC_OUTDATED])));
        }
        self.state = State::Update;
        Step::Took(4, Some(Event::Send(vec![CRC_OK])))
    }

    fn update(&mut self, games: &Games, b: &[u8]) -> Step {
        match b.first() {
            None => return Step::More,
            // Switching to login: `mode` re-reads this byte.
            Some(&LOGIN) => {
                self.state = State::Mode;
                return Step::Took(0, None);
            }
            _ => {}
        }
        if b.len() < 6 {
            return Step::More;
        }
        match b[0] {
            // 1 is urgent and 0 prefetch; both are answered in order.
            kind @ (0 | 1) => {
                let archive = b[1];
                let group = u32::from_be_bytes([b[2], b[3], b[4], b[5]]);
                let game = self.game.and_then(|g| games.get(g));
                match game.and_then(|g| g.get(archive, group)) {
                    Some(container) => Step::Took(
                        6,
                        Some(Event::Send(response(archive, kind == 0, group, container))),
                    ),
                    // AlterOrb's server leaves a missing group unanswered and keeps the stream open.
                    None => {
                        tracing::debug!(archive, group, "funorb: no such group");
                        Step::Took(6, None)
                    }
                }
            }
            // Sent once after the CRC (`06 00 00 03 00 00`, `03 00 00 00 00 00` from Pool);
            // shattered-plans skips them too.
            2..=7 => Step::Took(6, None),
            _ => Step::close(6, "unknown update request"),
        }
    }
}

impl Session {
    fn login_type(&mut self, b: &[u8]) -> Step {
        let Some(&kind) = b.first() else {
            return Step::More;
        };
        let mut nonce = [0u8; 8];
        if getrandom::fill(&mut nonce).is_err() {
            return Step::close(1, "no randomness");
        }
        let nonce = u64::from_be_bytes(nonce);
        self.state = State::LoginPacket { kind, nonce };
        Step::Took(1, Some(Event::Send(login::challenge(nonce))))
    }

    fn login_packet(&mut self, b: &[u8], kind: u8, nonce: u64) -> Step {
        if b.len() < 3 {
            return Step::More;
        }
        let len = u16::from_be_bytes([b[1], b[2]]) as usize;
        if b[0] != login::LOGIN && b[0] != login::RECONNECT {
            return Step::close(1, "unknown login opcode");
        }
        if b.len() < 3 + len {
            return Step::More;
        }
        let Some(login) = &self.login else {
            return Step::close(3 + len, "login not configured");
        };
        match login::parse(b[0], &b[3..3 + len], kind, nonce, &login.key) {
            Ok(request) => {
                self.state = State::Checking;
                Step::Took(3 + len, Some(Event::Login(Box::new(request))))
            }
            Err(why) => Step::close(3 + len, why),
        }
    }

    /// One whole game packet: deciphers its opcode, answers it, and logs
    /// what isn't understood yet. Without a known length the rest of the
    /// bytes can't be framed, so they are logged and dropped.
    fn game_packet(&mut self, b: &[u8]) -> Step {
        let Some(&first) = b.first() else {
            return Step::More;
        };
        let Some(isaac) = self.isaac.as_mut() else {
            return Step::close(b.len(), "no cipher");
        };
        let opcode = first.wrapping_sub(isaac.decode.poll_next_value() as u8);
        let Some(len) = game::c2s_len(self.game, opcode) else {
            isaac.decode.take_next_value();
            tracing::info!(
                game = ?self.game,
                opcode,
                bytes = %b.iter().take(64).map(|c| format!("{c:02x}")).collect::<String>(),
                "funorb: unknown game packet"
            );
            return Step::Took(b.len(), None);
        };
        let (head, size) = match len {
            Len::Fixed(n) => (1, Some(n)),
            Len::Byte => (2, b.get(1).map(|&n| n as usize)),
            Len::Short => (
                3,
                b.get(1..3)
                    .map(|n| u16::from_be_bytes([n[0], n[1]]) as usize),
            ),
        };
        let Some(size) = size else {
            return Step::More;
        };
        if b.len() < head + size {
            return Step::More;
        }
        isaac.decode.take_next_value();
        let payload = &b[head..head + size];
        let taken = head + size;
        match game::handle(self.game, self.player, opcode, payload) {
            Reply::Disconnect => Step::close(taken, "client disconnected"),
            Reply::Send(packets) => {
                if opcode != 0 {
                    tracing::info!(
                        game = ?self.game,
                        opcode,
                        replies = ?packets.iter().map(|p| p.0).collect::<Vec<_>>(),
                        "funorb: answered game packet"
                    );
                }
                let mut out = Vec::new();
                for (op, len, body) in packets {
                    out.extend(game::frame(op, len, &body, isaac.encode.take_next_value()));
                }
                Step::Took(taken, Some(Event::Send(out)))
            }
            Reply::None => {
                if opcode != 0 {
                    tracing::info!(
                        game = ?self.game,
                        opcode,
                        payload = %payload.iter().take(64).map(|c| format!("{c:02x}")).collect::<String>(),
                        "funorb: unhandled game packet"
                    );
                }
                Step::Took(taken, None)
            }
        }
    }
}

enum Step {
    More,
    Took(usize, Option<Event>),
}

impl Step {
    fn close(n: usize, why: &'static str) -> Self {
        Step::Took(n, Some(Event::Close(why)))
    }
}

/// Frames one group: archive, group, then the container, split into 512-byte
/// blocks of which every one after the first begins with `0xff`.
///
/// A reply to a prefetch request has `0x80` set on its compression byte (the
/// container's first byte): the client (Geoblox `class_146.method_226`) reads
/// a 10-byte header (archive, group, compression, length), looks the reply up
/// in its prefetch queue when that bit is set and in its urgent queue
/// otherwise, and drops the connection when it finds no match.
pub(crate) fn response(archive: u8, prefetch: bool, group: u32, container: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(5 + container.len());
    body.push(archive);
    body.extend_from_slice(&group.to_be_bytes());
    body.extend_from_slice(container);
    if prefetch && !container.is_empty() {
        body[5] |= 0x80;
    }
    let mut out = Vec::with_capacity(body.len() + body.len() / (BLOCK - 1) + 1);
    let (first, mut rest) = body.split_at(body.len().min(BLOCK));
    out.extend_from_slice(first);
    while !rest.is_empty() {
        let (chunk, tail) = rest.split_at(rest.len().min(BLOCK - 1));
        out.push(CONTINUATION);
        out.extend_from_slice(chunk);
        rest = tail;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Game;

    const POOL: u16 = 0x3d;
    const POOL_CRC: i32 = -533_694_515;

    fn games() -> Games {
        let mut game = Game::new(POOL_CRC);
        game.insert(255, 3, vec![0, 0, 0, 0, 1, 7]);
        game.insert(9, 0, (0..2000u32).map(|i| i as u8).collect());
        let mut games = Games::default();
        games.insert(POOL, game);
        games
    }

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// The bytes Pool sends, from the browser trace against AlterOrb's server.
    #[test]
    fn pool_handshake_and_request() {
        let games = games();
        let mut s = Session::new();
        assert_eq!(
            s.feed(&games, &hex("0c0011003d1f43000fe03077cd")),
            vec![Event::Send(vec![0])]
        );
        assert_eq!(s.feed(&games, &hex("060000030000030000000000")), vec![]);
        let events = s.feed(&games, &hex("01ff00000003"));
        assert_eq!(events, vec![Event::Send(hex("ff00000003000000000107"))]);
    }

    #[test]
    fn requests_split_across_frames() {
        let games = games();
        let mut s = Session::new();
        s.feed(&games, &hex("0c0011003d1f43"));
        assert_eq!(s.feed(&games, &hex("000fe0")), vec![]);
        assert_eq!(
            s.feed(&games, &hex("3077cd01ff")),
            vec![Event::Send(vec![0])]
        );
        assert_eq!(s.feed(&games, &hex("00000003")).len(), 1);
    }

    #[test]
    fn missing_group_is_unanswered() {
        let games = games();
        let mut s = Session::new();
        s.feed(&games, &hex("0c0011003d1f43000fe03077cd"));
        assert_eq!(s.feed(&games, &hex("010100000000")), vec![]);
        assert_eq!(s.feed(&games, &hex("01ff00000003")).len(), 1);
    }

    #[test]
    fn wrong_crc_is_outdated() {
        let games = games();
        let mut s = Session::new();
        assert_eq!(
            s.feed(&games, &hex("0c0011003d1f43000f00000001")),
            vec![Event::Send(vec![6])]
        );
    }

    #[test]
    fn unknown_game_closes() {
        let games = games();
        let mut s = Session::new();
        assert!(matches!(
            s.feed(&games, &hex("0c001100191f4300"))[..],
            [Event::Close(_)]
        ));
    }

    /// Matches AlterOrb's framing: 9/0 (2000 bytes) is 512, then 0xff + 511 per block.
    #[test]
    fn large_group_framing() {
        let games = games();
        let container = games.get(POOL).unwrap().get(9, 0).unwrap();
        let out = response(9, false, 0, container);
        assert_eq!(out.len(), 5 + 2000 + 3);
        assert_eq!(out[512], 0xff);
        assert_eq!(out[1024], 0xff);
        assert_eq!(out[1536], 0xff);
        let mut back = Vec::new();
        for (i, chunk) in out.chunks(512).enumerate() {
            back.extend_from_slice(if i == 0 { chunk } else { &chunk[1..] });
        }
        assert_eq!(&back[5..], &container[..]);
    }

    /// Handshake, `0x0e 02`, the nonce, then the login packet the client builds.
    #[tokio::test]
    async fn login_exchange() {
        let games = games();
        let key = rs_crypto::rsa::parse_rsa_key_from_pem(crate::login::tests::TEST_KEY).unwrap();
        let mut s = Session::new();
        s.login = Some(Arc::new(Login::new(
            key,
            rs_db::Db::connect_lazy(
                &rs_db::DbConfig {
                    host: "localhost".into(),
                    port: 1,
                    name: String::new(),
                    user: String::new(),
                    pass: String::new(),
                },
                1,
            ),
            rs_db::Passwords::new("x"),
        )));
        assert_eq!(s.feed(&games, &hex("0c0011003d1f4300")), vec![]);
        let events = s.feed(&games, &[0x0e, 2]);
        let [Event::Send(challenge)] = &events[..] else {
            panic!("{events:?}")
        };
        assert_eq!((challenge.len(), challenge[0]), (9, 0));
        let nonce = u64::from_be_bytes(challenge[1..].try_into().unwrap());
        let key = &s.login.as_ref().unwrap().key;
        let packet = crate::login::tests::client_packet(key, nonce, 42, "secret");
        let (a, b) = packet.split_at(40);
        assert_eq!(s.feed(&games, a), vec![]);
        let events = s.feed(&games, b);
        let [Event::Login(request)] = &events[..] else {
            panic!("{events:?}")
        };
        assert_eq!(request.seeds[..2], [11, 22]);
        let account = Account {
            name_hash: 42,
            display_name: "Name".into(),
            staff_level: 0,
            member: false,
            unread_messages: 0,
        };
        let reply = s.login_checked(request, Ok(account));
        assert!(matches!(&reply[..], [Event::Send(r)] if r[0] == 0));

        // The client ciphers with the seeds, the server answers with seeds + 50.
        let mut client = rs_crypto::isaac::IsaacPair::from_client_seeds(&request.seeds);
        let (send, recv) = (&mut client.decode, &mut client.encode);
        // Arcanists after login: achievements (type 2), then profile get, in one frame.
        let mut bytes = vec![4u8.wrapping_add(send.take_next_value() as u8), 1, 2];
        bytes.extend([6u8.wrapping_add(send.take_next_value() as u8), 1, 0]);
        let (a, b) = bytes.split_at(4);
        let mut events = s.feed(&games, a);
        events.extend(s.feed(&games, b));
        let [Event::Send(ach), Event::Send(profile)] = &events[..] else {
            panic!("{events:?}")
        };
        assert_eq!(ach[0].wrapping_sub(recv.take_next_value() as u8), 3);
        assert_eq!(&ach[1..], &[1, 2]);
        assert_eq!(profile[0].wrapping_sub(recv.take_next_value() as u8), 5);
        assert_eq!(&profile[1..], &[6, 0, 0, 0x41, 0xd9, 0x12, 0xff]);
    }

    /// Prefetch (type 0) replies carry 0x80 on the compression byte; urgent (type 1) ones do not.
    #[test]
    fn prefetch_reply_flag() {
        let games = games();
        let container = games.get(POOL).unwrap().get(9, 0).unwrap();
        let pre = response(9, true, 0, container);
        let urgent = response(9, false, 0, container);
        assert_eq!(pre[0], 9);
        assert_eq!(pre[5], container[0] | 0x80);
        assert_eq!(urgent[5], container[0]);
        assert_eq!(pre[512], 0xff);
        assert_eq!(&pre[6..], &urgent[6..]);
    }
}
