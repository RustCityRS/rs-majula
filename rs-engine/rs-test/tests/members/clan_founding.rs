//! Founding a clan at the Clan Camp at 647 (the clans update of 12 April 2011):
//! the clan charter used on a player, the invitation, the Scribe's registering
//! branch (name box, confirmation, taken names), the database's founding and
//! the vexillum. The engine takes the parts a script cannot (rs-runec has no
//! clan commands): rs-engine `clan_founding.rs`.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::{ClanFounded, ClanMember, ClanRecord, DbRequest, DbResponse, Engine, with_engine};
use rs_protocol::network::game::client_prot::{ClientProt, ResumePStringDialog};
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::{BACKPACK, com};
use rs_test::talk::{converse, settexts, talk_to};
use rs_test::{runner, server};
use rs_util::Nid;
use rs_util::base37::to_userhash;
use rs_ver::TypeId;
use std::iter;
use std::sync::Mutex;
use std::time::Instant;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

static TURN: Mutex<()> = Mutex::new(());

const NONE: u16 = u16::MAX;
const OWNER: &str = "charter_holder";
const FOUNDERS: [&str; 4] = [
    "founder_one",
    "founder_two",
    "founder_three",
    "founder_four",
];

struct World {
    requests: UnboundedReceiver<DbRequest>,
    responses: UnboundedSender<DbResponse>,
}

impl World {
    fn new(engine: &mut Engine) -> World {
        let (request_tx, requests) = unbounded_channel();
        let (responses, response_rx) = unbounded_channel();
        engine.db_tx = Some(request_tx);
        engine.db_rx = response_rx;
        engine.db_lease = Some(Instant::now());
        World {
            requests,
            responses,
        }
    }

    /// Logs a player in, in a clan or none, with the clan's table delivered.
    fn login(
        &mut self,
        engine: &mut Engine,
        name: &str,
        clan: Option<ClanRecord>,
    ) -> HarnessClient {
        let mut client = engine.harness_login_returning(name).expect("login");
        self.responses
            .send(DbResponse::Clan {
                user37: to_userhash(name),
                clan: clan.map(Box::new),
            })
            .unwrap();
        client.send(ClientProt::NoTimeout, &[]);
        engine.cycle();
        client.packets();
        self.take();
        client
    }

    /// The founding's requests to the database (the world asks for other
    /// things too).
    fn take(&mut self) -> Vec<DbRequest> {
        iter::from_fn(|| self.requests.try_recv().ok())
            .filter(|request| {
                matches!(
                    request,
                    DbRequest::ClanNameCheck { .. }
                        | DbRequest::ClanFound { .. }
                        | DbRequest::ClanJoin { .. }
                )
            })
            .collect()
    }
}

fn member(name: &str, rank: i16) -> ClanMember {
    ClanMember {
        name_hash: to_userhash(name),
        display_name: name.into(),
        rank,
        recruiter: false,
        rcw_leader: false,
        job: String::new(),
    }
}

/// The clan the five found, as the database answers.
fn founded_clan() -> ClanRecord {
    ClanRecord {
        id: 9,
        name: "The Spoons".into(),
        allow_guests: false,
        rank_talk: 0,
        rank_kick: 0,
        members: iter::once(member(OWNER, 126))
            .chain(FOUNDERS.iter().map(|name| member(name, 0)))
            .collect(),
        banned: vec![],
        vars: vec![],
    }
}

/// A clan some other player is in.
fn other_clan() -> ClanRecord {
    ClanRecord {
        id: 4,
        name: "The Forks".into(),
        members: vec![member("the_forker", 126)],
        ..founded_clan()
    }
}

/// A player beside the Scribe, who stands where `n46_51.jm2` puts them.
fn scribe_side(engine: &mut Engine) -> (Nid, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname("clan_camp_scribe")
        .expect("npc.pack names the Scribe")
        .id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .expect("the Scribe is spawned");
    // Directly south of him, where the video's player stands.
    (nid, x, y, z - 1)
}

/// Everyone in the camp beside the Scribe, the owner with a clan charter.
fn camp(
    engine: &mut Engine,
    world: &mut World,
    owner_clan: Option<ClanRecord>,
) -> (HarnessClient, Vec<HarnessClient>, Nid) {
    engine.harness_reset();
    let (nid, x, y, z) = scribe_side(engine);
    let mut owner = world.login(engine, OWNER, owner_clan);
    let mut founders: Vec<HarnessClient> = FOUNDERS
        .iter()
        .map(|name| world.login(engine, name, None))
        .collect();
    for client in iter::once(&mut owner).chain(founders.iter_mut()) {
        engine.harness_telejump(client.pid, x, y, z);
    }
    for _ in 0..3 {
        engine.cycle();
    }
    for client in iter::once(&mut owner).chain(founders.iter_mut()) {
        client.packets();
    }
    give(engine, &owner, "clan_charter");
    (owner, founders, nid)
}

fn give(engine: &mut Engine, client: &HarnessClient, name: &str) {
    let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, obj, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(TypeId::new(obj.g2()))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn shown(engine: &Engine, client: &HarnessClient) -> String {
    engine
        .harness_player(client.pid)
        .unwrap()
        .shown_name()
        .to_string()
}

fn opened(packets: &[(u16, Vec<u8>)], interface: u16) -> bool {
    server::subs(packets)
        .iter()
        .any(|&(sub, _)| sub == interface)
}

fn messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

/// The charter used on `target`, Yes, and `target` accepting.
fn sign(engine: &mut Engine, owner: &mut HarnessClient, target: &mut HarnessClient) {
    owner.op_player_t(target.pid, BACKPACK, 0, charter(engine));
    engine.cycle();
    owner.packets();
    owner.resume_pausebutton(com("multi2:multi2a"), NONE);
    engine.cycle();
    target.packets();
    target.resume_pausebutton(com("clan_start_invite:com_18"), NONE);
    engine.cycle();
}

fn charter(engine: &Engine) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname("clan_charter")
        .unwrap()
        .id
}

fn with_camp(
    owner_clan: Option<ClanRecord>,
    run: impl FnOnce(&mut Engine, &mut World, HarnessClient, Vec<HarnessClient>, Nid) + Send + 'static,
) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(move |engine| {
        with_engine(engine, |engine| {
            let mut world = World::new(engine);
            let (owner, founders, nid) = camp(engine, &mut world, owner_clan);
            let _ = engine.script_errors.take();
            run(engine, &mut world, owner, founders, nid);
            engine.db_tx = None;
        });
    });
}

/// The charter used on a player asks "Confirm asking X to help found your
/// clan?"; Yes sends the request ("Sending request to X to help found your
/// clan.") and shows X the invitation; X accepting tells the holder "X has
/// accepted the invitation to found a clan with you!" and counts a signature.
#[test]
fn a_charter_used_on_a_player_asks_them_and_they_sign() {
    with_camp(None, |engine, _world, mut owner, mut founders, _| {
        let name = shown(engine, &founders[0]);
        owner.op_player_t(founders[0].pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        let packets = owner.packets();
        assert!(opened(&packets, 228), "the Yes/No box opens");
        let texts: Vec<String> = settexts(&packets).into_iter().map(|(_, t)| t).collect();
        assert!(
            texts.contains(&format!("Confirm asking {name} to help found your clan?")),
            "{texts:?}"
        );
        assert!(texts.contains(&"Yes.".to_string()) && texts.contains(&"No.".to_string()));
        assert!(!opened(&founders[0].packets(), 1093), "nothing asked yet");

        owner.resume_pausebutton(com("multi2:multi2a"), NONE);
        engine.cycle();
        assert_eq!(
            messages(&owner.packets()),
            [format!(
                "Sending request to {name} to help found your clan."
            )]
        );
        assert!(opened(&founders[0].packets(), 1093), "the invitation opens");
        assert_eq!(varp(engine, &owner, "clan_charter_signatures_varp"), 0);

        founders[0].resume_pausebutton(com("clan_start_invite:com_18"), NONE);
        engine.cycle();
        assert_eq!(
            messages(&owner.packets()),
            [format!(
                "{name} has accepted the invitation to found a clan with you!"
            )]
        );
        assert_eq!(varp(engine, &owner, "clan_charter_signatures_varp"), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// No: nothing is sent. Decline: nothing is signed, and the player can be asked
/// again. Nobody is asked twice, nor the holder, nor a player in a clan, and a
/// holder who is in a clan asks nobody.
#[test]
fn a_charter_asks_only_those_who_can_sign() {
    with_camp(None, |engine, world, mut owner, mut founders, _| {
        // No.
        owner.op_player_t(founders[0].pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        owner.packets();
        owner.resume_pausebutton(com("multi2:multi2b"), NONE);
        engine.cycle();
        assert!(!opened(&founders[0].packets(), 1093));
        assert!(messages(&owner.packets()).is_empty());

        // Decline.
        owner.op_player_t(founders[0].pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        owner.packets();
        owner.resume_pausebutton(com("multi2:multi2a"), NONE);
        engine.cycle();
        owner.packets();
        founders[0].packets();
        founders[0].if_button(1, com("clan_start_invite:com_28"), NONE, TypeId::NULL);
        engine.cycle();
        assert!(messages(&owner.packets()).is_empty());
        assert_eq!(varp(engine, &owner, "clan_charter_signatures_varp"), 0);

        // Asked again, asked twice: the second asks nothing of the player
        // while the first invitation is open.
        owner.op_player_t(founders[0].pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        assert!(opened(&owner.packets(), 228), "asked again after Decline");
        owner.resume_pausebutton(com("multi2:multi2a"), NONE);
        engine.cycle();
        owner.packets();
        owner.op_player_t(founders[0].pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        assert!(!opened(&owner.packets(), 228), "an invitation stands");

        // The holder, and a player in a clan.
        let own_pid = owner.pid;
        owner.op_player_t(own_pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        assert!(!opened(&owner.packets(), 228));
        let mut member = world.login(engine, "the_forker", Some(other_clan()));
        let (_, x, y, z) = scribe_side(engine);
        engine.harness_telejump(member.pid, x, y, z);
        for _ in 0..3 {
            engine.cycle();
        }
        owner.packets();
        member.packets();
        owner.op_player_t(member.pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        assert!(!opened(&owner.packets(), 228), "they are in a clan already");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// A holder in a clan signs nobody up; four signatures are the most.
#[test]
fn a_charter_takes_four_signatures_and_none_from_a_clan_member() {
    with_camp(
        Some(other_clan()),
        |engine, _world, mut owner, founders, _| {
            owner.op_player_t(founders[0].pid, BACKPACK, 0, charter(engine));
            engine.cycle();
            assert!(!opened(&owner.packets(), 228), "the holder is in a clan");
        },
    );
    with_camp(None, |engine, _world, mut owner, mut founders, _| {
        for founder in &mut founders {
            sign(engine, &mut owner, founder);
        }
        assert_eq!(varp(engine, &owner, "clan_charter_signatures_varp"), 4);
        let mut fifth = engine.harness_login_returning("fifth_founder").unwrap();
        let (_, x, y, z) = scribe_side(engine);
        engine.harness_telejump(fifth.pid, x, y, z);
        for _ in 0..3 {
            engine.cycle();
        }
        owner.packets();
        owner.op_player_t(fifth.pid, BACKPACK, 0, charter(engine));
        engine.cycle();
        assert!(!opened(&owner.packets(), 228), "the charter is full");
        fifth.packets();
    });
}

/// A founder who logs out is off the charter.
#[test]
fn a_founder_who_logs_out_is_off_the_charter() {
    with_camp(None, |engine, _world, mut owner, mut founders, _| {
        sign(engine, &mut owner, &mut founders[0]);
        sign(engine, &mut owner, &mut founders[1]);
        assert_eq!(varp(engine, &owner, "clan_charter_signatures_varp"), 2);
        engine.harness_open_side(founders[1].pid, 182);
        engine.cycle();
        founders[1].if_button(1, com("logout:button2"), NONE, TypeId::NULL);
        for _ in 0..8 {
            engine.cycle();
        }
        assert!(engine.harness_player(founders[1].pid).is_none());
        assert_eq!(varp(engine, &owner, "clan_charter_signatures_varp"), 1);
    });
}

/// The Scribe offers to register the clan only for a full charter.
#[test]
fn the_scribe_registers_only_a_full_charter() {
    with_camp(None, |engine, _world, mut owner, mut founders, nid| {
        sign(engine, &mut owner, &mut founders[0]);
        owner.packets();
        talk_to(&mut owner, nid);
        let said = converse(engine, &mut owner, &[], 60);
        assert!(
            said.said("How wonderful to see you again"),
            "{:?}",
            said.texts
        );
        let options = said.unanswered.expect("a menu");
        assert!(
            !options.iter().any(|o| o.contains("My charter is full")),
            "{options:?}"
        );

        for founder in &mut founders[1..] {
            sign(engine, &mut owner, founder);
        }
        owner.packets();
        talk_to(&mut owner, nid);
        let said = converse(engine, &mut owner, &[], 60);
        let options = said.unanswered.expect("a menu");
        assert_eq!(
            options.iter().map(|o| o.trim()).collect::<Vec<_>>(),
            [
                "My charter is full. May I register my new clan?",
                "Tell me about clans.",
                "I've got to go now."
            ]
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The name typed in the name box waits for the database; a taken name says
/// "That clan name already exists. Please choose a new one." and opens the box
/// again; a free one is confirmed ("Please confirm your chosen clan name.",
/// the name, "Choose a different name."); Yes founds the clan with the four as
/// Recruits, and every founder is sent the clan.
#[test]
fn the_scribe_registers_the_clan_and_the_database_founds_it() {
    with_camp(None, |engine, world, mut owner, mut founders, nid| {
        for founder in &mut founders {
            sign(engine, &mut owner, founder);
        }
        owner.packets();
        talk_to(&mut owner, nid);
        let said = converse(engine, &mut owner, &["My charter is full"], 60);
        assert!(said.said("May I register my new clan?"));
        assert!(
            engine
                .harness_player(owner.pid)
                .unwrap()
                .is_interface_open(1094),
            "the name box is open: {:?}",
            said.texts
        );
        let user37 = to_userhash(OWNER);

        // A name the box forbids is not taken: nothing is asked.
        for bad in [
            "The & Spoons",
            "A name of more than twenty characters",
            "   ",
        ] {
            owner.send_msg(&ResumePStringDialog { text: bad.into() });
            engine.cycle();
            assert!(world.take().is_empty(), "{bad:?}");
        }

        // A taken name.
        owner.send_msg(&ResumePStringDialog {
            text: "The Spoons".into(),
        });
        engine.cycle();
        let requests = world.take();
        assert!(
            matches!(&requests[..], [DbRequest::ClanNameCheck { user37: u, name }]
                if *u == user37 && name == "The Spoons"),
            "{} requests",
            requests.len()
        );
        world
            .responses
            .send(DbResponse::ClanNameChecked {
                user37,
                name: "The Spoons".into(),
                taken: true,
            })
            .unwrap();
        let said = converse(engine, &mut owner, &[], 20);
        assert_eq!(
            said.messages,
            ["That clan name already exists. Please choose a new one."]
        );
        assert!(
            engine
                .harness_player(owner.pid)
                .unwrap()
                .is_interface_open(1094),
            "the name box is open again"
        );

        // A free name, and "Choose a different name."
        owner.send_msg(&ResumePStringDialog {
            text: "The Spoons".into(),
        });
        engine.cycle();
        world.take();
        world
            .responses
            .send(DbResponse::ClanNameChecked {
                user37,
                name: "The Spoons".into(),
                taken: false,
            })
            .unwrap();
        let said = converse(engine, &mut owner, &["Choose a different"], 20);
        assert!(
            said.said("Please confirm your chosen clan name."),
            "{:?}",
            said.texts
        );
        assert!(said.said("The Spoons"));
        assert!(
            engine
                .harness_player(owner.pid)
                .unwrap()
                .is_interface_open(1094),
            "the name box is open again"
        );
        assert!(world.take().is_empty(), "nothing is founded yet");

        // The confirmed name founds the clan.
        owner.send_msg(&ResumePStringDialog {
            text: "The Spoons".into(),
        });
        engine.cycle();
        world.take();
        world
            .responses
            .send(DbResponse::ClanNameChecked {
                user37,
                name: "The Spoons".into(),
                taken: false,
            })
            .unwrap();
        converse(engine, &mut owner, &["The Spoons"], 20);
        let requests = world.take();
        let expected: Vec<u64> = FOUNDERS.iter().map(|name| to_userhash(name)).collect();
        assert!(
            matches!(&requests[..], [DbRequest::ClanFound { user37: u, name, founders }]
                if *u == user37 && name == "The Spoons" && *founders == expected),
            "{} requests",
            requests.len()
        );

        world
            .responses
            .send(DbResponse::ClanFounded {
                user37,
                founded: ClanFounded::Founded(9),
                clan: Some(Box::new(founded_clan())),
            })
            .unwrap();
        owner.send(ClientProt::NoTimeout, &[]);
        engine.cycle();
        let packets = owner.packets();
        assert_eq!(
            messages(&packets),
            FOUNDERS
                .iter()
                .map(|name| format!("{name} has joined your clan"))
                .collect::<Vec<_>>()
        );
        let owner_pid = owner.pid;
        for client in iter::once(&mut owner).chain(founders.iter_mut()) {
            let packets = if client.pid == owner_pid {
                packets.clone()
            } else {
                client.packets()
            };
            assert_eq!(
                packets
                    .iter()
                    .filter(|(op, _)| *op == ServerProt::ClansettingsFull as u16)
                    .count(),
                1,
                "the clan is sent once"
            );
        }
        assert_eq!(varp(engine, &owner, "clan_charter_signatures_varp"), 0);
        assert_eq!(varp(engine, &owner, "clan_member_varp"), 1);
        assert_eq!(varp(engine, &founders[2], "clan_member_varp"), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// A name another clan took after it was checked: "That clan name already
/// exists. Please choose a new one."
#[test]
fn a_name_taken_in_the_meantime_is_said_so() {
    with_camp(None, |engine, world, mut owner, _founders, _| {
        let user37 = to_userhash(OWNER);
        world
            .responses
            .send(DbResponse::ClanFounded {
                user37,
                founded: ClanFounded::NameTaken,
                clan: None,
            })
            .unwrap();
        engine.cycle();
        assert_eq!(
            messages(&owner.packets()),
            ["That clan name already exists. Please choose a new one."]
        );
    });
}

/// "Can I have a clan vexillum?": "Why, of course!" and a vexillum for a clan
/// member, "You need to be in a clan first." for anyone else.
#[test]
fn the_scribe_gives_a_vexillum_to_a_clan_member() {
    with_camp(None, |engine, world, mut owner, _founders, nid| {
        owner.op_npc(3, nid);
        let said = converse(engine, &mut owner, &[], 60);
        assert!(said.said("Can I have a clan vexillum?"), "{:?}", said.texts);
        assert!(said.said("You need to be in a clan first."));
        assert_eq!(held(engine, &owner, "clan_flag"), 0);

        world
            .responses
            .send(DbResponse::Clan {
                user37: to_userhash(OWNER),
                clan: Some(Box::new(founded_clan())),
            })
            .unwrap();
        engine.cycle();
        owner.packets();
        owner.op_npc(3, nid);
        let said = converse(engine, &mut owner, &[], 60);
        assert!(said.said("Why, of course!"), "{:?}", said.texts);
        assert!(said.said("The scribe hands you a vexillum."));
        assert_eq!(held(engine, &owner, "clan_flag"), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}
