//! The Fremennik Isles at 647 (`quests/quest_fremennik_isles`), Part 1: the start at Mord, the
//! ferries, the King of Jatizso's tuna and ore, and the jester's chest. Stage values above 5 are
//! ours (no source gives them); the lines are the 2013 transcript's.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const NO_SLOT: u16 = u16::MAX;

/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;

const STARTED: i32 = 5;
const CAT_WANTS_TUNA: i32 = 10;
const ORE_ASKED: i32 = 20;
const ORE_PAID: i32 = 25;
const BRIEFED: i32 = 30;
const ENTERTAINED: i32 = 35;
const REPORTED: i32 = 40;
const ROPE_ASKED: i32 = 45;
const LOGS_ASKED: i32 = 50;
const BRIDGES_ASKED: i32 = 55;
const BRIDGES_DONE: i32 = 60;
const TAX_WINDOWS: i32 = 65;
const TAX_BEARDS: i32 = 70;
const TAX_DONE: i32 = 75;
const SLUG2_BRIEFED: i32 = 80;
const ENTERTAINED2: i32 = 85;
const REPORTED2: i32 = 90;
const DECREE_GIVEN: i32 = 95;
const RITES_ARMOUR: i32 = 100;
const RITES_SHIELD: i32 = 105;
const HUNT_ASSIGNED: i32 = 110;
const CAVE_ENTERED: i32 = 115;
const TROLLS_DONE: i32 = 120;
const KING_SLAIN: i32 = 125;
const COMPLETE: i32 = 340;

/// Cache 786's map: the chest (l37_59), and the ferrymen's tiles.
const CHEST: (u16, u16) = (2407, 3800);
const JATIZSO_DOCK: (u16, u16) = (2421, 3781);
const NEITIZNOT_DOCK: (u16, u16) = (2311, 3781);
const RELLEKKA_DOCK: (u16, u16) = (2644, 3709);

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16, u8)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .collect()
}

/// Talks to an npc that wanders or stands in a cell: from each walkable tile near it in turn,
/// until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let mut last = Conversation::default();
    for attempt in 0..12usize {
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=3)
            .flat_map(|r| {
                [
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, -r),
                    (r, -r),
                    (-r, r),
                ]
            })
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        // A short look first: a talk that never starts must not idle the client out. The
        // first box's lines are kept for what the talk said.
        let mut first: Vec<String> = Vec::new();
        let mut chat: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            chat.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
            if !first.is_empty() {
                break;
            }
        }
        last = Conversation::default();
        last.messages = chat;
        if !first.is_empty() {
            let more = converse(engine, client, choices, 300);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            first.extend(more.texts);
            last.texts = first;
            last.messages.extend(more.messages);
            return last;
        }
    }
    let at = npcs(engine, npc);
    let near: Vec<(u16, u16)> = at
        .first()
        .map(|&(_, x, z, l)| {
            (0..7u16)
                .flat_map(|a| (0..7u16).map(move |b| (x + a - 3, z + b - 3)))
                .filter(|&(ax, az)| walkable(ax, l, az))
                .collect()
        })
        .unwrap_or_default();
    panic!(
        "{npc} at {at:?} was never reached: {:?}; walkable near: {near:?}",
        last.messages
    );
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "289 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn tells(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "289 has {line:?}; chat {:?} (texts {:?})",
        t.messages,
        t.texts
    );
}

#[track_caller]
fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine
        .harness_player(client.pid)
        .expect("the player is still in the world")
        .pathing
        .coord;
    (c.x(), c.z())
}

/// `OPLOC1` (`p2_alt1(z) p2_alt1(loc) p1(ctrl) p2_alt2(x)`) or `OPLOC2` (`p2_alt1(loc)
/// p1_alt2(ctrl) p2_alt2(z) p2_alt3(x)`) on a loc, taking `choices`.
fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    at: (u16, u16),
    choices: &[&str],
) -> Conversation {
    send_loc(engine, client, op, loc, at);
    shown(engine, client, choices)
}

fn send_loc(engine: &Engine, client: &mut HarnessClient, op: u8, loc: &str, (x, z): (u16, u16)) {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    if op == 1 {
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    } else {
        p.p2_alt1(loc.int())
            .p1_alt2(0)
            .p2_alt2(z as i32)
            .p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
    }
}

/// What an op shows: a short look first (an op that only writes to the chat must not idle the
/// client out), then the boxes, taking `choices`.
fn shown(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut first: Vec<String> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    for _ in 0..12 {
        engine.tick();
        let packets = client.packets();
        first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        if !first.is_empty() {
            break;
        }
    }
    let mut t = Conversation {
        messages: chat,
        ..Default::default()
    };
    if !first.is_empty() {
        let more = converse(engine, client, choices, 400);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        t.messages.extend(more.messages);
    }
    t.texts = first;
    t
}

/// What the chat is told over `ticks` (an op that opens no box).
fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        engine.tick();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    t
}

/// Level 99 in every skill (its xp, in tenths) and full life: no level-up box follows a reward,
/// and a fall is survived.
fn seasoned(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

/// Whole value of `fris_r1`: the quest's bits are 0-9 and the rest are 0.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "fris_r1") & 0x3ff
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "fris_r1", stage);
    // Trials of the Fremennik done (`^viking_complete`).
    set_var(engine, &client, "viking", 10);
    seasoned(engine, &client);
    world::ready_to_fight(&mut client);
    settle(engine, &mut client, 1);
    client
}

fn give_n(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, n: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, n as _);
}

/// Stands beside `(x, z)` on level 0.
fn beside(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    let at = [(0i16, -1i16), (0, 1), (-1, 0), (1, 0)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| walkable(ax, 0, az))
        .expect("a tile beside");
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    settle(engine, client, 3);
}

/// `op` on the first spawned `npc`, from beside it, and what it shows.
fn op_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, ..) = npcs(engine, npc)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    world::meet(engine, client.pid, nid);
    settle(engine, client, 3);
    client.op_npc(op, nid);
    shown(engine, client, choices)
}

/// With Trials done, Mord tells of the King and the quest starts.
#[test]
fn mord_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_start", 0);
        let t = talk_near(
            engine,
            &mut client,
            "fris_r_ferryman_rellekka",
            &["I'm too busy to help your King."],
        );
        says(
            &t,
            &[
                "The King of Jatizso has requested that I take you to him, as he has an important task for you.",
                "I guess I won't be getting paid for finding you then.",
            ],
        );
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Without Trials done, Mord says nothing and the quest stays unstarted.
#[test]
fn mord_waits_for_the_trials() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_notrials", 0);
        set_var(engine, &client, "viking", 5);
        let (nid, x, z, _) = npcs(engine, "fris_r_ferryman_rellekka")[0];
        beside(engine, &mut client, (x, z));
        client.op_npc(1, nid);
        let t = watch(engine, &mut client, 10);
        assert!(t.texts.is_empty(), "no talk: {:?}", t.texts);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

/// Mord's menu ferries to Jatizso, and his Travel option goes both ways.
#[test]
fn mord_ferries() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_ferry", STARTED);
        let t = talk_near(
            engine,
            &mut client,
            "fris_r_ferryman_rellekka",
            &["Can you ferry me to Jatizso?"],
        );
        says(&t, &["Of course."]);
        tells(&t, "Leaving Rellekka for Jatizso.");
        assert_eq!(coord(engine, &client), JATIZSO_DOCK);

        let t = op_npc(engine, &mut client, 3, "fris_r_ferryman_izso", &[]);
        tells(&t, "Leaving Jatizso for Rellekka.");
        settle(engine, &mut client, 3);
        assert_eq!(coord(engine, &client), RELLEKKA_DOCK);

        op_npc(engine, &mut client, 3, "fris_r_ferryman_rellekka", &[]);
        settle(engine, &mut client, 3);
        assert_eq!(coord(engine, &client), JATIZSO_DOCK);
        no_errors(engine);
    });
}

/// Maria ferries to Neitiznot and back, and tells of the Burgher.
#[test]
fn maria_ferries() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_maria", 0);
        // Her first box is the menu itself, so no short look first (it would eat the options).
        let (nid, x, z, _) = npcs(engine, "fris_r_ferry_rellikka")[0];
        beside(engine, &mut client, (x, z));
        client.op_npc(1, nid);
        let t = converse(
            engine,
            &mut client,
            &[
                "Tell me about Burgher Mawnis Burowgar.",
                "I just stopped to say 'hello'.",
            ],
            40,
        );
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        says(&t, &["Thanks, and good luck with the Burgher's tasks."]);

        // A first jump from Rellekka to Neitiznot lost the player in the harness (no log said
        // why); one visit to the dock first, as the probe had, keeps it. Not understood.
        engine.harness_telejump(client.pid, NEITIZNOT_DOCK.0, 0, NEITIZNOT_DOCK.1 + 2);
        settle(engine, &mut client, 3);
        let t = op_npc(engine, &mut client, 3, "fris_r_ferry_rellikka", &[]);
        tells(&t, "Leaving Rellekka for Neitiznot.");
        settle(engine, &mut client, 3);
        assert_eq!(coord(engine, &client), NEITIZNOT_DOCK);

        let t = op_npc(engine, &mut client, 3, "fris_r_ferry_iznot", &[]);
        tells(&t, "Leaving Neitiznot for Rellekka.");
        settle(engine, &mut client, 3);
        assert_eq!(coord(engine, &client), RELLEKKA_DOCK);
        no_errors(engine);
    });
}

/// The King asks for tuna, and takes the player's fish for Hrafn when it comes.
#[test]
fn king_asks_for_tuna_and_hrafn_is_fed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_king", STARTED);
        let t = op_npc(engine, &mut client, 1, "fris_r_king", &[]);
        says(&t, &["Hrafn will only eat raw tuna."]);
        assert_eq!(stage(engine, &client), CAT_WANTS_TUNA);

        let t = op_npc(engine, &mut client, 1, "fris_r_king", &[]);
        says(&t, &["Do you have a piece of raw tuna for Hrafn?"]);
        assert_eq!(stage(engine, &client), CAT_WANTS_TUNA);

        give_n(engine, &client, 0, "raw_tuna", 1);
        let t = op_npc(engine, &mut client, 1, "fris_r_king", &[]);
        says(
            &t,
            &[
                "One is satisfied with the freshness of the tuna. The humans have acted satisfactorily in this matter.",
            ],
        );
        tells(&t, "You feed Hrafn the tuna.");
        assert_eq!(held(engine, &client, "raw_tuna"), 0);
        assert_eq!(stage(engine, &client), ORE_ASKED);
        no_errors(engine);
    });
}

/// The guard gives the King the player's Fremennik name, not the login name; a player with none
/// stored is given the default one.
#[test]
fn guard_uses_the_fremennik_name() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (who, stored, name) in [
            ("fris_named", (14 << 22) | (1 << 26), "Thordar"),
            ("fris_unnamed", 0, "Raklak"),
        ] {
            let mut client = login(engine, who, STARTED);
            set_var(engine, &client, "godbook_multi", stored);
            let t = op_npc(engine, &mut client, 1, "fris_r_king", &[]);
            says(&t, &[&format!("This is {name} your majesty.")]);
            no_errors(engine);
        }
    });
}

/// Who may speak through `chatnpc_specific` in each of the quest's scripts: the npcs that stand
/// where that dialogue happens.
const SPEAKERS: &[(&str, &[&str])] = &[
    (
        "fris_burgher.rs2",
        &["fris_r_burgher_crown", "fris_r_engineer", "fris_r_gaurdcaptain", "frisb_bouncer_2"],
    ),
    ("fris_caves.rs2", &["frisb_n_brg_grd_troll_cave", "frisb_n_phy"]),
    ("fris_gunnars.rs2", &["fris_r_ferry_rellikka", "fris_r_ferryman_rellekka"]),
    (
        "fris_jatizso.rs2",
        &["fris_r_chancellor", "fris_r_guardizso", "fris_r_king", "fris_r_kingscat"],
    ),
    ("fris_king.rs2", &["fris_r_engineer", "fris_r_gaurdcaptain"]),
    ("fris_tax.rs2", &["fris_r_chancellor"]),
];

#[test]
fn no_one_speaks_from_elsewhere() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../content/647/scripts/quests/quest_fremennik_isles/scripts");
    let mut files = 0;
    for entry in std::fs::read_dir(dir).expect("the quest's scripts") {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_str().unwrap().to_owned();
        let allowed = SPEAKERS.iter().find(|s| s.0 == file).map_or(&[][..], |s| s.1);
        let script = std::fs::read_to_string(&path).unwrap();
        for call in script.split("~chatnpc_specific(").skip(1) {
            // The head is the argument before the quoted line.
            let args = &call[..call.find("\"<p,").unwrap_or(call.len())];
            let head = args.trim_end_matches([' ', ',']).rsplit(',').next().unwrap().trim();
            assert!(allowed.contains(&head), "{file}: {head} is not there to speak");
        }
        files += 1;
    }
    assert!(files >= SPEAKERS.len());
}

/// The ore is taken for 5000 coins, from the bank-less inventory as plain ore or as notes.
#[test]
fn ore_is_paid_for() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_ore", ORE_ASKED);
        op_npc(engine, &mut client, 1, "fris_r_king", &[]);
        assert_eq!(stage(engine, &client), ORE_ASKED);
        assert_eq!(held(engine, &client, "coins"), 0);

        give_n(engine, &client, 0, "mithril_ore", 6);
        let t = op_npc(engine, &mut client, 1, "fris_r_king", &[]);
        says(&t, &["Thank you "]);
        says(
            &t,
            &[
                "Thorkel Silkbeard takes six lumps of mithril ore.",
                "Thorkel Silkbeard hands you 5000 coins.",
            ],
        );
        assert_eq!(held(engine, &client, "mithril_ore"), 0);
        assert_eq!(held(engine, &client, "coins"), 5000);
        assert_eq!(stage(engine, &client), ORE_PAID);
        no_errors(engine);

        let mut client = login(engine, "fris_ore_noted", ORE_ASKED);
        give_n(engine, &client, 0, "cert_mithril_ore", 6);
        op_npc(engine, &mut client, 1, "fris_r_king", &[]);
        assert_eq!(held(engine, &client, "cert_mithril_ore"), 0);
        assert_eq!(held(engine, &client, "coins"), 5000);
        assert_eq!(stage(engine, &client), ORE_PAID);
        no_errors(engine);
    });
}

/// The chest opens and gives the jester's four pieces once the king has sent the player to it.
#[test]
fn chest_gives_the_jester_costume() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_chest", ORE_ASKED);
        // Each side in turn, until one reaches the chest.
        let mut opened = false;
        for (dx, dz) in [
            (0i16, -1i16),
            (0, 1),
            (-1, 0),
            (1, 0),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ] {
            let at = (
                CHEST.0.wrapping_add_signed(dx),
                CHEST.1.wrapping_add_signed(dz),
            );
            if !walkable(at.0, 0, at.1) {
                continue;
            }
            engine.harness_telejump(client.pid, at.0, 0, at.1);
            settle(engine, &mut client, 3);
            op_loc(engine, &mut client, 1, "fris_chest_closed", CHEST, &[]);
            let open = id(engine, "loc", "fris_chest_open");
            if engine
                .zones
                .zone(CHEST.0, 0, CHEST.1)
                .is_some_and(|zone| zone.get_loc(CHEST.0, CHEST.1, open).is_some())
            {
                opened = true;
                break;
            }
        }
        assert!(opened, "the chest opens from one of its sides");
        let t = op_loc(engine, &mut client, 1, "fris_chest_open", CHEST, &[]);
        assert!(
            t.texts.is_empty(),
            "the chest is shut to the unsent: {:?}",
            t.texts
        );
        assert_eq!(held(engine, &client, "frisd_jester_hat"), 0);

        set_var(engine, &client, "fris_r1", ORE_PAID);
        for (choice, obj, line) in [
            (
                "Take the jester's hat.",
                "frisd_jester_hat",
                "You take the jester's hat. It's pointy.",
            ),
            (
                "Take the jester's top.",
                "frisd_jester_top",
                "You take the jester's top. It's top.",
            ),
            (
                "Take the jester's tights.",
                "frisd_jester_legs",
                "You take the jester's tights. They're tight.",
            ),
            (
                "Take the jester's boots.",
                "frisd_jester_boots",
                "You take the jester's boots. They're, err, booty!",
            ),
        ] {
            // The menu is the first box, so no short look first.
            send_loc(engine, &mut client, 1, "fris_chest_open", CHEST);
            let t = converse(engine, &mut client, &[choice], 40);
            assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
            tells(&t, line);
            assert_eq!(held(engine, &client, obj), 1, "{obj}");
        }
        no_errors(engine);
    });
}

/// A bit of `fris_r1`: bit 18 is `fris_m_b3`, bit 19 `fris_m_b4`.
fn bit(engine: &Engine, client: &HarnessClient, n: u32) -> i32 {
    (var(engine, client, "fris_r1") >> n) & 1
}

/// Puts the four jester pieces on (hat, top, legs, boots) and nothing in the hands.
fn wear_jester(engine: &mut Engine, client: &HarnessClient) {
    let worn = *engine.cache.invs.debugnames.get("worn").unwrap();
    let pieces = [
        (0u16, "frisd_jester_hat"),
        (4, "frisd_jester_top"),
        (7, "frisd_jester_legs"),
        (10, "frisd_jester_boots"),
    ];
    for (slot, name) in pieces {
        let o = id(engine, "obj", name);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
            .unwrap()
            .set(slot, o, 1);
    }
}

/// Clicks component `com` (interface and com).
fn press(client: &mut HarnessClient, com: i32) {
    let mut p = ClientPacket::new();
    p.p4(com).p2_alt3(-1).p2_alt1(-1);
    client.send(ClientProt::IfButton1, &p.finish());
}

/// Every packet of the jester's show: five performances, then the rest of its clock.
fn perform(engine: &mut Engine, client: &mut HarnessClient) -> (Conversation, Vec<(u16, Vec<u8>)>) {
    let mut t = Conversation::default();
    let mut all = Vec::new();
    for tick in 0..45 {
        if tick < 30 && tick % 6 == 0 {
            press(client, (506 << 16) | (2 + tick / 6 * 2));
        }
        if tick % 10 == 9 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        all.extend(packets);
    }
    (t, all)
}

/// Each of `lines` is said over someone's head (the npc's block holds the text).
#[track_caller]
fn overheard(packets: &[(u16, Vec<u8>)], lines: &[&str]) {
    for line in lines {
        assert!(
            packets
                .iter()
                .any(|(_, b)| b.windows(line.len()).any(|w| w == line.as_bytes())),
            "{line:?} is not said"
        );
    }
}

/// Slug takes the password, briefs, and the wrong one gets nothing.
#[test]
fn slug_takes_the_password() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_slug_bad", ORE_PAID);
        op_npc(
            engine,
            &mut client,
            1,
            "fris_spymaster",
            &["The blue fish leap northwards at dawn."],
        );
        assert_eq!(stage(engine, &client), ORE_PAID);

        let mut client = login(engine, "fris_slug", ORE_PAID);
        op_npc(
            engine,
            &mut client,
            1,
            "fris_spymaster",
            &["Free stuff please.", "I am ready."],
        );
        assert_eq!(stage(engine, &client), BRIEFED);
        no_errors(engine);
    });
}

/// Five performances in the costume end the show and the Burgher thanks the jester.
#[test]
fn the_jester_show() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_show", BRIEFED);
        let t = op_npc(engine, &mut client, 1, "fris_r_burgher", &[]);
        assert_eq!(stage(engine, &client), BRIEFED, "{:?}", t.texts);

        wear_jester(engine, &client);
        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        let (t, packets) = perform(engine, &mut client);
        assert_eq!(stage(engine, &client), ENTERTAINED, "{:?}", t.texts);
        // The court calls for acts and talks of its plans while the fool performs
        // (MJuqbU2n_xw, 338-349 s), and the minimap comes back at the end.
        overheard(
            &packets,
            &[
                "Jig, you fool",
                "Juggle, fool",
                "Pie in your face",
                "How many militia have you trained?",
                "Seventeen so far.",
                "I will fix them as soon as I can.",
                "The jester's not bad.",
            ],
        );
        assert_eq!(server::minimap_states(&packets), [0]);
        says(
            &t,
            &["Well, thank you, that was much better than the last jester."],
        );
        no_errors(engine);
    });
}

/// Slug's report: right answers pay 2500, a wrong one sends the player back.
#[test]
fn slug_takes_the_report() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_report", ENTERTAINED);
        let t = op_npc(
            engine,
            &mut client,
            1,
            "fris_spymaster",
            &[
                "Yes I have.",
                "They will be ready in two days.",
                "Seventeen militia have been trained.",
                "There are two bridges to repair.",
            ],
        );
        tells(&t, "Slug Hemligssen hands you 2500 coins.");
        assert_eq!(held(engine, &client, "coins"), 2500);
        assert_eq!(stage(engine, &client), REPORTED);

        let mut client = login(engine, "fris_report_bad", ENTERTAINED);
        op_npc(
            engine,
            &mut client,
            1,
            "fris_spymaster",
            &["Yes I have.", "They are ready now."],
        );
        assert_eq!(held(engine, &client, "coins"), 0);
        assert_eq!(stage(engine, &client), BRIEFED);
        no_errors(engine);
    });
}

/// Test of Trust, rope, logs, the bridges and the new target, in turn.
#[test]
fn neitiznot_hand_ins_and_bridges() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_bridges", REPORTED);
        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        assert_eq!(stage(engine, &client), ROPE_ASKED);

        give_n(engine, &client, 0, "rope", 8);
        talk_near(engine, &mut client, "fris_r_engineer", &[]);
        assert_eq!(held(engine, &client, "coins"), 1000);
        assert_eq!(held(engine, &client, "rope"), 8);
        assert_eq!(stage(engine, &client), LOGS_ASKED);

        give_n(engine, &client, 5, "arctic_pine_split", 8);
        let t = talk_near(engine, &mut client, "fris_r_burgher", &[]);
        tells(&t, "Thakkrad Sigmundson hands you 1500 coins.");
        assert_eq!(held(engine, &client, "coins"), 2500);
        assert_eq!(stage(engine, &client), BRIDGES_ASKED);

        give(engine, &client, 6, "knife");
        for (loc, at) in [
            ("frisb_bridge_3_s", (2314, 3840)),
            ("frisb_bridge_4_s", (2355, 3840)),
        ] {
            beside(engine, &mut client, at);
            send_loc(engine, &mut client, 2, loc, at);
            watch(engine, &mut client, 12);
        }
        assert_eq!(bit(engine, &client, 18), 1);
        assert_eq!(bit(engine, &client, 19), 1);
        assert_eq!(held(engine, &client, "rope"), 0);
        assert_eq!(held(engine, &client, "arctic_pine_split"), 0);

        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        assert_eq!(held(engine, &client, "coins"), 4000);
        assert_eq!(stage(engine, &client), BRIDGES_DONE);
        no_errors(engine);
    });
}

/// A bridge is left alone before the engineer has asked for it.
#[test]
fn bridges_wait_for_the_ask() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_bridge_early", LOGS_ASKED);
        give_n(engine, &client, 0, "rope", 4);
        give_n(engine, &client, 1, "arctic_pine_split", 4);
        give(engine, &client, 2, "knife");
        beside(engine, &mut client, (2314, 3840));
        send_loc(engine, &mut client, 2, "frisb_bridge_3_s", (2314, 3840));
        watch(engine, &mut client, 12);
        assert_eq!(bit(engine, &client, 18), 0);
        assert_eq!(held(engine, &client, "rope"), 4);
        no_errors(engine);
    });
}

/// A tax talk at round 1: the player enters `amount` when asked, then takes `choice`.
fn window_tax(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    amount: i32,
    choice: &str,
) -> Conversation {
    let mut t = talk_near(engine, client, npc, &[]);
    client.resume_p_countdialog(amount);
    // A refused amount opens no more boxes: converse would wait for one until the client idles out.
    let more = if choice.is_empty() {
        watch(engine, client, 8)
    } else {
        converse(engine, client, &[choice], 400)
    };
    assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
    t.texts.extend(more.texts);
    t.messages.extend(more.messages);
    t
}

/// What `fris_r2` holds of the six tax bits (weapon, ore, fish, armour, pub, cook).
fn collected(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "fris_r2") & 0x3f
}

/// The window tax round, the facial hair tax round and the return to the King, in turn.
#[test]
fn tax_round_collects_and_returns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_tax", BRIDGES_DONE);
        let t = talk_near(engine, &mut client, "fris_r_king", &[]);
        says(
            &t,
            &["I now appoint you official tax collector of Jatizso!"],
        );
        tells(
            &t,
            "Thorkel Silkbeard hands you an empty money bag, which bears the symbol of King Sorvott IV.",
        );
        assert_eq!(stage(engine, &client), TAX_WINDOWS);
        assert_eq!(held(engine, &client, "frisd_taxbag_empty"), 1);

        // Back to the king before any tax is in: Thorkel says what to do again.
        let t = talk_near(engine, &mut client, "fris_r_king", &[]);
        says(
            &t,
            &["You need to speak with some of the citizens of Jatizso"],
        );
        assert_eq!(stage(engine, &client), TAX_WINDOWS);

        // A wrong amount is not taken.
        let t = window_tax(engine, &mut client, "frisd_weaponmerchant", 5000, "");
        assert!(
            !t.messages.iter().any(|m| m.contains("puts")),
            "{:?}",
            t.messages
        );
        says(&t, &["That's not right. I'm not paying you that much!"]);
        assert_eq!(collected(engine, &client), 0);

        let t = window_tax(
            engine,
            &mut client,
            "frisd_weaponmerchant",
            6000,
            "But, rules",
        );
        says(&t, &["But we only paid our Island Tax last week!"]);
        tells(&t, "Skuli Myrka puts 6000gp into the tax bag.");
        assert_eq!(collected(engine, &client), 0b000001);
        assert_eq!(held(engine, &client, "frisd_taxbag_light"), 1);
        assert_eq!(held(engine, &client, "frisd_taxbag_empty"), 0);

        let t = window_tax(engine, &mut client, "frisd_oremerchant", 8000, "But, rules");
        says(&t, &["I am now the royal tax collector."]);
        tells(&t, "Hring Hring puts 8000gp into the tax bag.");
        let t = window_tax(engine, &mut client, "frisd_cook", 5000, "But, rules");
        says(&t, &["I have been appointed by the King to collect taxes."]);
        tells(&t, "Keepa Kettilon puts 5000gp into the tax bag.");
        assert_eq!(held(engine, &client, "frisd_taxbag_hefty"), 1);

        // The same shopkeeper is not taxed twice.
        let t = op_npc(engine, &mut client, 1, "frisd_cook", &[]);
        assert!(
            !t.messages.iter().any(|m| m.contains("puts")),
            "{:?}",
            t.messages
        );

        // Vanligga: the player pays her tax.
        give_n(engine, &client, 20, "coins", 5000);
        let t = window_tax(
            engine,
            &mut client,
            "vanligga_gastfrihet",
            5000,
            "This tax does seem",
        );
        says(
            &t,
            &["I suppose I could pay the tax for you.", "I owe you one."],
        );
        tells(&t, "You put 5000gp into the tax bag.");
        assert_eq!(held(engine, &client, "coins"), 0);
        assert_eq!(collected(engine, &client), 0b110011);
        assert_eq!(held(engine, &client, "frisd_taxbag_bulging"), 1);

        let t = talk_near(engine, &mut client, "fris_r_king", &[]);
        says(
            &t,
            &["I've collected the Window Taxes as instructed.", "Beards!"],
        );
        assert_eq!(stage(engine, &client), TAX_BEARDS);
        assert_eq!(collected(engine, &client), 0);

        for (npc, who) in [
            ("frisd_cook", "Keepa Kettilon"),
            ("frisd_fishmerchant", "Flosi Dalksson"),
            ("frisd_armourmerchant", "Raum Urda-Stein"),
            ("frisd_oremerchant", "Hring Hring"),
            ("frisd_weaponmerchant", "Skuli Myrka"),
        ] {
            let t = talk_near(engine, &mut client, npc, &["But, rules"]);
            tells(&t, &format!("{who} puts 1000gp into the tax bag."));
        }
        assert_eq!(collected(engine, &client), 0b101111);

        let t = talk_near(engine, &mut client, "fris_r_king", &[]);
        says(
            &t,
            &[
                "I have taken money from those with significant facial hair.",
                "Go to Neitiznot with all haste!",
            ],
        );
        assert_eq!(stage(engine, &client), TAX_DONE);
        no_errors(engine);
    });
}

/// Eric the beggar throws a cabbage when taxed.
#[test]
fn eric_throws_a_cabbage() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_eric", TAX_BEARDS);
        op_npc(engine, &mut client, 1, "frisd_beggertax", &[]);
        settle(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "cabbage"), 1);
        assert_eq!(stage(engine, &client), TAX_BEARDS);
        no_errors(engine);
    });
}

/// The tile of the woodcutting stump outside Neitiznot (found in the loaded map).
fn stump(engine: &Engine) -> (u16, u16) {
    let loc = id(engine, "loc", "iznot_shield_stump");
    for x in 2280u16..2360 {
        for z in 3770u16..3850 {
            if let Some(zone) = engine.zones.zone(x, 0, z)
                && zone.get_loc(x, z, loc).is_some()
            {
                return (x, z);
            }
        }
    }
    panic!("the stump is in the map");
}

/// Slug sends the player in again, the jester shows a second time and Slug takes the second report.
#[test]
fn second_show_and_report() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_second", TAX_DONE);
        wear_jester(engine, &client);
        op_npc(engine, &mut client, 1, "fris_spymaster", &[]);
        assert_eq!(stage(engine, &client), SLUG2_BRIEFED);

        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        let (t, packets) = perform(engine, &mut client);
        assert_eq!(stage(engine, &client), ENTERTAINED2, "{:?}", t.texts);
        overheard(
            &packets,
            &[
                "Then we are ready to launch our raid at dawn?",
                "And may the Troll King be short-lived!",
            ],
        );
        assert_eq!(server::minimap_states(&packets), [0]);
        says(
            &t,
            &["Well, thank you, that was much better than the last jester."],
        );

        // He wanders: `talk_near` finds him again.
        let t = talk_near(
            engine,
            &mut client,
            "fris_spymaster",
            &[
                "Yes, I am.",
                "They are in a secluded bay, near Etceteria.",
                "They will be given some potions.",
                "I have been helping Neitiznot.",
            ],
        );
        tells(&t, "The Spymaster hands you 2500 coins.");
        assert_eq!(held(engine, &client, "coins"), 2500);
        assert_eq!(stage(engine, &client), REPORTED2);

        let mut client = login(engine, "fris_second_bad", ENTERTAINED2);
        op_npc(
            engine,
            &mut client,
            1,
            "fris_spymaster",
            &[
                "Yes, I am.",
                "They are in a secluded bay, near Etceteria.",
                "They will be given some fine ale and meat.",
            ],
        );
        assert_eq!(held(engine, &client, "coins"), 0);
        assert_eq!(stage(engine, &client), SLUG2_BRIEFED);
        no_errors(engine);
    });
}

/// The King hands over the decree, the Burgher takes it, and the rites are asked in turn.
#[test]
fn decree_and_rites() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_decree", REPORTED2);
        let t = talk_near(engine, &mut client, "fris_r_king", &[]);
        tells(&t, "King Sorvott hands you a document.");
        assert_eq!(held(engine, &client, "frisd_reciept"), 1);
        assert_eq!(stage(engine, &client), DECREE_GIVEN);

        let t = talk_near(engine, &mut client, "fris_r_burgher", &[]);
        // The decree's report is the player's line, the answer Mawnis's: King Sorvott is not in
        // this hall. Each box sends the speaker's name just before the line.
        let speaker = |line: &str| {
            let i = t
                .texts
                .iter()
                .position(|text| text.contains(line))
                .unwrap_or_else(|| panic!("no {line:?} in {:?}", t.texts));
            t.texts[i - 1].as_str()
        };
        let report = speaker("King Sorvott has spies");
        assert!(
            !["King Gjuki Sorvott IV", "Mawnis Burowgar"].contains(&report),
            "the player reports, not {report}"
        );
        assert_eq!(speaker("Well, if he thinks"), "Mawnis Burowgar");
        assert_eq!(held(engine, &client, "frisd_reciept"), 0);
        assert_eq!(stage(engine, &client), RITES_ARMOUR);

        // Not yet: no armour.
        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        assert_eq!(stage(engine, &client), RITES_ARMOUR);

        // Thakkrad cures three hides at 5 coins each.
        give_n(engine, &client, 0, "yak_hide", 3);
        give_n(engine, &client, 1, "coins", 100);
        talk_near(
            engine,
            &mut client,
            "fris_r_engineer",
            &["Cure my yak-hide, please.", "Cure all my hides."],
        );
        assert_eq!(held(engine, &client, "yak_hide"), 0);
        assert_eq!(held(engine, &client, "yak_hide_cured"), 3);
        assert_eq!(held(engine, &client, "coins"), 85);

        give(engine, &client, 2, "yak_hide_armour_body");
        give(engine, &client, 3, "yak_hide_armour_greaves");
        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        assert_eq!(stage(engine, &client), RITES_SHIELD);

        // The shield is not done yet.
        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        assert_eq!(stage(engine, &client), RITES_SHIELD);

        // Logs split on the stump, then the shield hammered together there.
        let at = stump(engine);
        give_n(engine, &client, 4, "arctic_pine_log", 5);
        beside(engine, &mut client, at);
        send_loc(engine, &mut client, 1, "iznot_shield_stump", at);
        watch(engine, &mut client, 3);
        client.resume_pausebutton(com("skillmulti2010:a"), NO_SLOT);
        let t = watch(engine, &mut client, 12);
        tells(&t, "You make a split log of Arctic pine.");
        assert_eq!(held(engine, &client, "arctic_pine_split"), 1);
        assert_eq!(held(engine, &client, "arctic_pine_log"), 4);

        // Five asked for with four held: four are split, then the logs have run out.
        send_loc(engine, &mut client, 1, "iznot_shield_stump", at);
        watch(engine, &mut client, 3);
        press(&mut client, com("skillmulti2010_numbers:com_6"));
        watch(engine, &mut client, 1);
        client.resume_pausebutton(com("skillmulti2010:a"), NO_SLOT);
        let mut t = Conversation::default();
        for _ in 0..10 {
            client.send(ClientProt::NoTimeout, &[]);
            t.messages.extend(watch(engine, &mut client, 5).messages);
        }
        tells(&t, "You have run out of an Arctic Pine Log");
        assert_eq!(held(engine, &client, "arctic_pine_split"), 5);
        give_n(engine, &client, 4, "arctic_pine_log", 4);
        press(&mut client, com("skillmulti2010_numbers:com_5"));
        watch(engine, &mut client, 1);

        give(engine, &client, 5, "rope");
        give(engine, &client, 6, "nails_bronze");
        give(engine, &client, 7, "hammer");
        let stump_loc = id(engine, "loc", "iznot_shield_stump");
        let log = id(engine, "obj", "arctic_pine_log");
        client.op_loc_t(at.0, at.1, stump_loc, BACKPACK, 4, log);
        watch(engine, &mut client, 12);
        assert_eq!(held(engine, &client, "fremmenik_round_shield"), 1);
        assert_eq!(held(engine, &client, "arctic_pine_log"), 2);
        assert_eq!(held(engine, &client, "rope"), 0);
        assert_eq!(held(engine, &client, "nails_bronze"), 0);
        assert_eq!(held(engine, &client, "hammer"), 1);

        talk_near(engine, &mut client, "fris_r_burgher", &[]);
        assert_eq!(stage(engine, &client), HUNT_ASSIGNED);
        no_errors(engine);
    });
}

/// The cave trapdoor's tile, cache 786's `l36_60` (60,54) on level 0.
const CAVE_TRAPDOOR: (u16, u16) = (2364, 3894);

fn level_of(engine: &Engine, client: &HarnessClient) -> u8 {
    engine.harness_player(client.pid).unwrap().pathing.coord.y()
}

/// Stands beside `(x, z)` on `level`.
fn beside_on(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    let tile = |(dx, dz): (i16, i16)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
    // A side with no wall between first: the npcs wander.
    let open = [(0i8, -1i8), (0, 1), (-1, 0), (1, 0)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| (dx as i16, dz as i16));
    let any = (1i16..=2).flat_map(|r| [(0i16, -r), (0, r), (-r, 0), (r, 0), (r, r), (-r, -r)]);
    let at = open
        .chain(any)
        .map(tile)
        .find(|&(ax, az)| walkable(ax, level, az))
        .expect("a tile beside");
    engine.harness_telejump(client.pid, at.0, level, at.1);
    settle(engine, client, 3);
}

/// The trapdoor takes the player down into the caves: the cutscene, then stage 115.
fn enter_caves(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    beside(engine, client, CAVE_TRAPDOOR);
    send_loc(
        engine,
        client,
        1,
        "fris_troll_trapdoor_nurse",
        CAVE_TRAPDOOR,
    );
    shown(engine, client, &[])
}

/// The trapdoor leads down, the cutscene runs, and the tenth counted troll opens the bridge.
#[test]
fn ten_kills_unlock_bridge() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_caves", HUNT_ASSIGNED);
        let t = enter_caves(engine, &mut client);
        says(&t, &["Hold your ground men!", "Charge!"]);
        assert_eq!(stage(engine, &client), CAVE_ENTERED);
        assert_eq!(level_of(engine, &client), 1);

        // Nine kills so far: the next counted troll is the tenth.
        set_var(engine, &client, "fris_r1", CAVE_ENTERED | (9 << 10));
        let (nid, x, z, level) = npcs(engine, "fris_baby_troll_pc")
            .into_iter()
            .next()
            .expect("a counted troll is spawned");
        // The others attack first, and whoever they fight cannot fight this one.
        world::calm(engine, x, z, 20);
        beside_on(engine, &mut client, (x, z), level);
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        let mut said: Vec<String> = Vec::new();
        for tick in 0..400 {
            if tick % 10 == 0 {
                client.op_npc(2, nid);
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            let packets = client.packets();
            said.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
            if stage(engine, &client) == TROLLS_DONE {
                break;
            }
        }
        assert_eq!(stage(engine, &client), TROLLS_DONE, "{said:?}");
        assert!(
            said.iter()
                .any(|m| m == "You have defeated enough trolls to attack the King."),
            "{said:?}"
        );
        no_errors(engine);
    });
}

/// The caves' trolls that give less experience count towards the ten.
#[test]
fn lowxp_trolls_count() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_lowxp", CAVE_ENTERED);
        set_var(engine, &client, "fris_r1", CAVE_ENTERED | (9 << 10));
        let (nid, x, z, level) = npcs(engine, "fris_baby_troll_lowxp")
            .into_iter()
            .next()
            .expect("a low experience troll is spawned");
        beside_on(engine, &mut client, (x, z), level);
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        for tick in 0..400 {
            if tick % 10 == 0 {
                client.op_npc(2, nid);
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            client.packets();
            if stage(engine, &client) == TROLLS_DONE {
                break;
            }
        }
        assert_eq!(stage(engine, &client), TROLLS_DONE);
        no_errors(engine);
    });
}

/// Bork gives each supply once; a full pack gets only what fits.
#[test]
fn bork_gives_supplies_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_bork", CAVE_ENTERED);
        let (nid, x, z, level) = npcs(engine, "frisb_n_phy")
            .into_iter()
            .next()
            .expect("Bork is spawned");
        beside_on(engine, &mut client, (x, z), level);
        let supplies = ["tuna", "strength4", "3doseprayerrestore"];
        for want in [[8, 0, 0], [8, 2, 0], [8, 2, 4], [8, 2, 4]] {
            client.op_npc(1, nid);
            shown(engine, &mut client, &[]);
            let got = supplies.map(|name| held(engine, &client, name));
            assert_eq!(got, want);
        }
        no_errors(engine);

        // A pack with room for two: only two come.
        let mut client = login(engine, "fris_bork_full", CAVE_ENTERED);
        for slot in 0..26 {
            give(engine, &client, slot, "hammer");
        }
        beside_on(engine, &mut client, (x, z), level);
        client.op_npc(1, nid);
        shown(engine, &mut client, &[]);
        assert_eq!(held(engine, &client, "tuna"), 2);
        no_errors(engine);
    });
}

/// Over the bridge to the King, the kill, the head, and the hand-in with its rewards.
#[test]
fn king_kill_to_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_king", TROLLS_DONE);
        let qp = var(engine, &client, "qp");
        engine.harness_telejump(client.pid, 2385, 1, 10264);
        settle(engine, &mut client, 3);
        send_loc(engine, &mut client, 1, "frisb_bridge_6_n", (2385, 10263));
        settle(engine, &mut client, 3);
        assert_eq!(coord(engine, &client), (2385, 10259));
        let (nid, x, z, level) = npcs(engine, "fris_troll_king_true")
            .into_iter()
            .next()
            .expect("the King is in his chamber");
        assert_eq!(level, 1);
        assert!(walkable(x, level, z));

        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        for tick in 0..400 {
            if tick % 10 == 0 {
                client.op_npc(2, nid);
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            client.packets();
            if stage(engine, &client) == KING_SLAIN {
                break;
            }
        }
        assert_eq!(stage(engine, &client), KING_SLAIN);
        settle(engine, &mut client, 10);
        // 2011 gives the point with the kill (wiki revid 557273). The recount also takes in
        // the Trials' 3 points, set after login.
        assert_eq!(var(engine, &client, "qp"), qp + 3 + 1);

        // The body lies where he stood; decapitating it gives the head once.
        beside_on(engine, &mut client, (x, z), level);
        op_loc(
            engine,
            &mut client,
            1,
            "fris_troll_king_dead_head",
            (x, z),
            &[],
        );
        assert_eq!(held(engine, &client, "frisr_trollkinghead"), 1);

        let (nid, x, z, level) = npcs(engine, "fris_r_burgher")
            .into_iter()
            .next()
            .expect("the Burgher is spawned");
        beside_on(engine, &mut client, (x, z), level);
        client.op_npc(1, nid);
        let t = shown(engine, &mut client, &["Attack", "Attack"]);
        says(
            &t,
            &[
                "Hail, Champion of Neitiznot.",
                "Fare thee well, kinsmen of Neitiznot.",
            ],
        );
        // The scroll (mirror 544121's rewards).
        says(
            &t,
            &[
                "You have completed the Fremennik Isles",
                "Fremennik royal helm, 1 QP",
            ],
        );
        assert_eq!(stage(engine, &client), COMPLETE);
        assert_eq!(held(engine, &client, "fris_kingly_helm"), 1);
        assert_eq!(held(engine, &client, "frisr_trollkinghead"), 0);
        let xp = |engine: &Engine, stat: usize| {
            engine.harness_player(client.pid).unwrap().stats.xp[stat] - 130_344_310
        };
        // Attack twice; Construction, Crafting, Woodcutting.
        // 4 more from the killing blow of 1 damage.
        assert_eq!(xp(engine, 0), 200_004);
        assert_eq!(xp(engine, 22), 50_000);
        assert_eq!(xp(engine, 12), 50_000);
        assert_eq!(xp(engine, 8), 100_000);
        // The recount also takes in the Trials' 3 points, set after login.
        assert_eq!(var(engine, &client, "qp"), qp + 3 + 1);
        no_errors(engine);
    });
}

/// Neitiznot's arctic pines are cut once the quest is started, and do not fall.
#[test]
fn arctic_pine_is_cut_once_started() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_pine", 0);
        let pine = id(engine, "loc", "arctic_pine");
        let mut pines: Vec<(u16, u16)> = Vec::new();
        for x in 2300..2430u16 {
            for z in 3770..3880u16 {
                if engine
                    .zones
                    .zone(x, 0, z)
                    .is_some_and(|zone| zone.get_loc(x, z, pine).is_some())
                {
                    pines.push((x, z));
                }
            }
        }
        assert!(!pines.is_empty(), "Neitiznot has arctic pines");
        give(engine, &client, 0, "rune_axe");
        let mut reached = None;
        'search: for at in pines {
            for (dx, dz) in [(-1i16, 0i16), (0, -1), (2, 0), (0, 2), (-1, 1), (1, -1)] {
                let beside = (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz));
                if !walkable(beside.0, 0, beside.1) {
                    continue;
                }
                engine.harness_telejump(client.pid, beside.0, 0, beside.1);
                settle(engine, &mut client, 3);
                set_var(engine, &client, "fris_r1", STARTED);
                send_loc(engine, &mut client, 1, "arctic_pine", at);
                settle(engine, &mut client, 30);
                if held(engine, &client, "arctic_pine_log") > 0 {
                    reached = Some((at, beside));
                    break 'search;
                }
            }
        }
        let (at, stood) = reached.expect("a pine is cut from beside it");
        assert!(
            engine
                .zones
                .zone(at.0, 0, at.1)
                .is_some_and(|zone| zone.get_loc(at.0, at.1, pine).is_some()),
            "the pine still stands"
        );

        // Not started: nothing is cut.
        let mut client = login(engine, "fris_pine_early", 0);
        give(engine, &client, 0, "rune_axe");
        engine.harness_telejump(client.pid, stood.0, 0, stood.1);
        settle(engine, &mut client, 3);
        send_loc(engine, &mut client, 1, "arctic_pine", at);
        settle(engine, &mut client, 30);
        assert_eq!(held(engine, &client, "arctic_pine_log"), 0);
        no_errors(engine);
    });
}

/// A yak leaves its bones, hide, hair and meat.
#[test]
fn yaks_drop_their_hide() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_yak", CAVE_ENTERED);
        let (nid, x, z, level) = npcs(engine, "yak")
            .into_iter()
            .next()
            .expect("a yak is spawned");
        beside_on(engine, &mut client, (x, z), level);
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        let drops = ["bones", "yak_hide", "yak_hair", "yak_meat_raw"]
            .map(|name| engine.cache.objs.get_by_debugname(name).unwrap().id);
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        let lying = |engine: &Engine| {
            let (x, z) = (x as i32, z as i32);
            drops.map(|obj| {
                (x - 12..=x + 12).any(|a| {
                    (z - 12..=z + 12).any(|b| {
                        let (a, b) = (a as u16, b as u16);
                        engine.zones.zone(a, level, b).is_some_and(|zone| {
                            zone.get_obj(a, b, obj, Some(me)).is_some()
                                || zone.get_obj(a, b, obj, None).is_some()
                        })
                    })
                })
            })
        };
        for tick in 0..300 {
            // Drops lie for 200 ticks: look while they do.
            if lying(engine) == [true; 4] {
                break;
            }
            if tick % 10 == 0 {
                client.op_npc(2, nid);
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
        }
        client.packets();
        assert_eq!(lying(engine), [true; 4]);
        no_errors(engine);
    });
}

/// The armour shop is one building: Raum can pay its window tax in place of Hring (2011 wiki
/// Raum oldid 549253).
#[test]
fn raum_pays_the_window_tax() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_raum", TAX_WINDOWS);
        give(engine, &client, 0, "frisd_taxbag_empty");
        op_npc(engine, &mut client, 1, "frisd_armourmerchant", &[]);
        client.resume_p_countdialog(5000);
        let t = watch(engine, &mut client, 8);
        says(&t, &["That's not right. I'm not paying you that much!"]);
        assert_eq!(collected(engine, &client), 0);
        for _ in 0..6 {
            op_npc(engine, &mut client, 1, "frisd_armourmerchant", &[]);
            client.resume_p_countdialog(8000);
            watch(engine, &mut client, 5);
            if collected(engine, &client) != 0 {
                break;
            }
        }
        assert_eq!(collected(engine, &client), 0b001000);
        assert_eq!(held(engine, &client, "frisd_taxbag_light"), 1);

        // The building has paid: Hring pays nothing more.
        let t = op_npc(engine, &mut client, 1, "frisd_oremerchant", &[]);
        assert!(!t.messages.iter().any(|m| m.contains("puts")), "{:?}", t.messages);
        assert_eq!(collected(engine, &client), 0b001000);

        window_tax(engine, &mut client, "frisd_weaponmerchant", 6000, "But, rules");
        window_tax(engine, &mut client, "frisd_cook", 5000, "But, rules");
        give_n(engine, &client, 20, "coins", 5000);
        window_tax(engine, &mut client, "vanligga_gastfrihet", 5000, "This tax does seem");
        let t = talk_near(engine, &mut client, "fris_r_king", &[]);
        says(&t, &["I've collected the Window Taxes as instructed."]);
        assert_eq!(stage(engine, &client), TAX_BEARDS);
        no_errors(engine);
    });
}

/// The shield cannot be made before the Burgher's lesson (Sal's quest page, 2011).
#[test]
fn shield_waits_for_the_lesson() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_early", RITES_ARMOUR);
        let at = stump(engine);
        give_n(engine, &client, 4, "arctic_pine_log", 2);
        give(engine, &client, 5, "rope");
        give(engine, &client, 6, "nails_bronze");
        give(engine, &client, 7, "hammer");
        beside(engine, &mut client, at);
        let stump_loc = id(engine, "loc", "iznot_shield_stump");
        let log = id(engine, "obj", "arctic_pine_log");
        client.op_loc_t(at.0, at.1, stump_loc, BACKPACK, 4, log);
        watch(engine, &mut client, 12);
        assert_eq!(held(engine, &client, "fremmenik_round_shield"), 0);
        assert_eq!(held(engine, &client, "arctic_pine_log"), 2);
        no_errors(engine);
    });
}

/// The King's throw: Protect from Melee draws it, a player with no protection prayer gets it too,
/// Protect from Missiles negates it, and the King does not move (2011 wiki "Ice Troll King" revid
/// 537611, "The Fremennik Isles" revid 557273).
#[test]
fn protect_from_melee_throws_the_player() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fris_knock", TROLLS_DONE);
        engine.harness_telejump(client.pid, 2385, 1, 10264);
        settle(engine, &mut client, 3);
        send_loc(engine, &mut client, 1, "frisb_bridge_6_n", (2385, 10263));
        settle(engine, &mut client, 3);
        let (_, x, z, level) = npcs(engine, "fris_troll_king_true")
            .into_iter()
            .next()
            .expect("the King is in his chamber");
        // Tiles from the King's three by three to the player.
        let gap = |(px, pz): (u16, u16)| {
            let out = |p: u16, low: u16| low.saturating_sub(p).max(p.saturating_sub(low + 2));
            out(px, x).max(out(pz, z))
        };
        // prayer14, Protect from Melee.
        set_var(engine, &client, "activated_prayers", 1 << 14);
        beside_on(engine, &mut client, (x, z), level);
        let mut far = 0;
        for tick in 0..20 {
            // Full life: a dead player wakes far from the King too.
            seasoned(engine, &client);
            if tick % 5 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            client.packets();
            far = far.max(gap(coord(engine, &client)));
        }
        assert!((2..=11).contains(&far), "thrown back in the chamber, not {far} tiles from the King");
        assert_eq!(level_of(engine, &client), 1);

        // No prayer: thrown in time (1 attack in 4; 250 ticks hold some 35 attacks). Protect
        // from Missiles (prayer13): never.
        for (prayers, thrown) in [(0, true), (1 << 13, false)] {
            set_var(engine, &client, "activated_prayers", prayers);
            beside_on(engine, &mut client, (x, z), level);
            let mut far = 0;
            for tick in 0..250 {
                seasoned(engine, &client);
                if tick % 5 == 0 {
                    client.send(ClientProt::NoTimeout, &[]);
                }
                engine.tick();
                client.packets();
                far = far.max(gap(coord(engine, &client)));
                if far >= 2 {
                    break;
                }
            }
            assert_eq!(far >= 2, thrown, "prayers {prayers}: {far} tiles from the King");
        }
        let (_, kx, kz, _) = npcs(engine, "fris_troll_king_true")[0];
        assert_eq!((kx, kz), (x, z));
        no_errors(engine);
    });
}
