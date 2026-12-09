//! The lobby's login reply as the 647 client reads it, with more than one
//! world behind the lobby.

use super::{AccountVars, LobbyConfig, LobbyEngine, Pending, Reply, Stage};
use crate::script::LobbyVm;
use crate::script::tests::{assets, connection};
use rs_db::{AccountDetails, Claim, Db, DbConfig, LobbyWorld, LogBatch, LoginDevice, Passwords};
use rs_engine::{ClientIO, LoginRequest, world_list};
use rs_protocol::LoginResponse;
use rs_util::base37::to_userhash;
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Semaphore;
use tokio::sync::mpsc::unbounded_channel;
use tokio::task::JoinSet;

/// A ready lobby with an empty login script. Nothing here reaches its
/// database: a login starts at the reply to its claim.
fn lobby() -> LobbyEngine {
    let assets = assets("[login,_]");
    let (ether, _) = unbounded_channel();
    let (_, ether_rx) = unbounded_channel();
    let (_, logins) = unbounded_channel();
    let now = Instant::now();
    let db = DbConfig {
        host: "127.0.0.1".into(),
        port: 9,
        name: "lobby".into(),
        user: "lobby".into(),
        pass: String::new(),
    };
    LobbyEngine {
        config: LobbyConfig {
            id: 1,
            instance: 1,
            revision: env!("REV").parse().unwrap(),
            capacity: 10,
            auto_register: false,
            block_multilog: false,
            passwords: Arc::new(Passwords::new("")),
            site_origin: None,
            max_playing_per_ip: rs_engine::MAX_PLAYING_PER_IP,
        },
        db: Db::connect_lazy(&db, 1),
        vm: LobbyVm::new(&assets),
        assets,
        ether,
        ether_rx,
        logins,
        ready: true,
        lease: now,
        next_status: now,
        status_running: false,
        pending: HashMap::new(),
        players: HashMap::new(),
        leaving: HashSet::new(),
        jobs: JoinSet::new(),
        running: HashMap::new(),
        hashing: Arc::new(Semaphore::new(1)),
        next_attempt: 0,
        auth_jobs: 0,
        worlds: world_list(Vec::new()),
        account_vars: AccountVars {
            email: None,
            guardian: None,
        },
        logs: LogBatch::default(),
    }
}

/// A world as `world_status` lists it to the lobby.
fn world(id: i16, address: &str, members: bool) -> LobbyWorld {
    LobbyWorld {
        id,
        address: address.into(),
        members,
        players: 0,
        location: String::new(),
        country: 0,
        activity: None,
    }
}

/// Logs `name` in once the database has claimed its session, as
/// [`LobbyEngine::complete`] does, and returns the first bytes its client
/// gets: the login reply.
fn log_in(lobby: &mut LobbyEngine, name: &str) -> Vec<u8> {
    let ClientIO {
        handle,
        packet_tx: _open,
        mut bytes_rx,
        ..
    } = connection();
    let user37 = to_userhash(name);
    let attempt = 7;
    lobby.pending.insert(
        user37,
        Pending {
            request: LoginRequest {
                handle,
                username: name.into(),
                password: "".into(),
                low_memory: false,
                remote_addr: SocketAddr::from((Ipv4Addr::LOCALHOST, 43594)),
                uid: None,
                reconnect: false,
                device: LoginDevice::default(),
                display_mode: 0,
                client_session: 1,
            },
            started: Instant::now(),
            attempt,
            cancelled: false,
            staff: 0,
            unread: 0,
            member: true,
            jcoins: 0,
            last_login_day: 0,
            last_login_ip: Ipv4Addr::UNSPECIFIED,
            play_age: 60,
            muted_for: None,
            account: Some(AccountDetails {
                display_name: name.into(),
                gender: None,
                underage: false,
                chat_consent: false,
                advert_consent: false,
                date_of_birth_days: None,
                dob_requested: false,
                subscribed: false,
                members_until_ms: None,
                loyalty_points: 0,
                email_status: 0,
                account_guardian: false,
                card_expires_days: None,
                grace_expires_days: None,
                recovery_days: None,
            }),
            stage: Stage::Claiming,
        },
    );
    let claimed = Claim::Claimed {
        save: None,
        took_over: None,
        chat_filters: [0; 3],
    };
    lobby
        .complete(Reply::Claim(user37, attempt, Some(claimed)))
        .unwrap();
    assert!(
        lobby.players.contains_key(&user37),
        "{name} is in the lobby"
    );
    bytes_rx.try_recv().unwrap()
}

/// Reads a reply the way the 647 client's `Packet` does.
struct ClientPacket<'a>(&'a [u8]);

impl ClientPacket<'_> {
    fn take(&mut self, n: usize) -> u64 {
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        head.iter().fold(0, |v, &b| v << 8 | u64::from(b))
    }

    /// `gjstr2`: a 0 version byte, then the text up to a 0.
    fn gjstr2(&mut self) -> String {
        assert_eq!(self.take(1), 0, "Bad version number in gjstr2");
        let end = self.0.iter().position(|&b| b == 0).unwrap();
        let text = String::from_utf8(self.0[..end].to_vec()).unwrap();
        self.0 = &self.0[end + 1..];
        text
    }
}

/// The world a 647 client loaded from a world's page plays on after the
/// lobby's login reply. Line numbers are RustCityRS/rs-client-java-647; the
/// deployed `public/647/client.jar` does the same in `jba.a(Z)` and `qg.a(B)`.
///
/// It starts on the page's world, its jav_config `worldid` and codebase host
/// (client.java:1510, 1547). The reply ends with the lobby's "auto world"
/// (the client's `::autoworld` command answers "auto world selected"),
/// 65535 for none (SeqType.java:295-300). While the client is still on its
/// page's world, it then moves to the auto world if there is one
/// (SeqType.java:305-307, Class257.java:27-31, VarbitType.java:51-54).
/// The test's players are signed clients below staff level 2, as the gate
/// in SeqType.java:305 needs.
fn plays_on(page: (i32, &str), reply: &[u8]) -> (i32, String) {
    assert_eq!(reply[0], LoginResponse::LoginOk as u8);
    assert_eq!(usize::from(reply[1]), reply.len() - 2);
    let mut p = ClientPacket(&reply[2..]);
    // SeqType.java:270-294, in order: mod levels and flags, members until
    // and left, membership, jcoins, recovery, messages, last login day and
    // IP, email, card and grace days, birth date flag, display name, members
    // stats, play age, name check.
    for size in [1, 1, 1, 1, 1, 8, 5, 1, 4, 2, 2, 2, 4, 1, 2, 2, 1] {
        p.take(size);
    }
    p.gjstr2();
    for size in [1, 4, 1] {
        p.take(size);
    }
    let auto = match p.take(2) {
        65535 => -1,
        id => id as i32,
    };
    let address = p.gjstr2();
    assert!(p.0.is_empty(), "the reply ends with the auto world");
    if auto == -1 {
        (page.0, page.1.to_owned())
    } else {
        (auto, address)
    }
}

/// The two deployed 647 worlds behind one lobby, as on world1/world2
/// .tylertelis.com: a client loaded from World 2's page plays on World 2,
/// one from World 1's page on World 1, whichever world the lobby lists
/// first.
#[tokio::test]
async fn clients_play_on_the_world_of_the_page_that_loaded_them() {
    let mut lobby = lobby();
    let worlds = vec![
        world(1, "world1.tylertelis.com", false),
        world(2, "world2.tylertelis.com", true),
    ];
    lobby
        .complete(Reply::Status(Instant::now(), worlds, Vec::new()))
        .unwrap();
    for (name, page) in [
        ("from world2", (2, "world2.tylertelis.com")),
        ("from world1", (1, "world1.tylertelis.com")),
    ] {
        let reply = log_in(&mut lobby, name);
        assert_eq!(
            plays_on(page, &reply),
            (page.0, page.1.to_owned()),
            "{name}: a client loaded from World {}'s page",
            page.0
        );
    }
}

/// The recovery-questions day the lobby sends.
mod recovery {
    use super::super::*;

    fn account(recovery_days: Option<i32>) -> AccountDetails {
        AccountDetails {
            display_name: "Zezima".to_owned(),
            gender: None,
            underage: false,
            chat_consent: true,
            advert_consent: false,
            date_of_birth_days: None,
            dob_requested: false,
            subscribed: false,
            members_until_ms: None,
            loyalty_points: 0,
            email_status: 0,
            account_guardian: false,
            card_expires_days: None,
            grace_expires_days: None,
            recovery_days,
        }
    }

    /// A new account has no recovery questions, which the lobby shows as
    /// "Not Set" for a day of 0; it used to send the day the account was
    /// made, so every account read "Set".
    #[test]
    fn a_fresh_account_has_no_recovery_day() {
        assert_eq!(recovery_day(&account(None)), 0);
    }

    #[test]
    fn set_questions_show_the_day_they_took_effect() {
        let day = RUNEDAY_EPOCH_DAYS + 8955;
        assert_eq!(recovery_day(&account(Some(day))), 8955);
        // A day the lobby could read as "none" is nudged to 1, as for cards.
        assert_eq!(recovery_day(&account(Some(RUNEDAY_EPOCH_DAYS))), 1);
    }
}
