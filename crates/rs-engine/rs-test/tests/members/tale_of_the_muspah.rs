//! The Tale of the Muspah at 647 (`quests/quest_muspah`), part 1: the quest list entry, Erjolf's
//! secret outside the cave, and the way into the cave (stages 0, 5 and 10). Dialogue is the
//! 2013 and current wikis' transcripts; the stage values other than 0, 5 and 250 are ours.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;
const QUEST: &str = "mah1_perm1";
const STARTED: i32 = 5;
const ENTERED_CAVE: i32 = 10;
/// The cave opening (l42_58) and where it leads: the cave's first walkable tile in front of
/// the way out, and the surface tile in front of the opening.
const OPENING: (u16, u16) = (2737, 3729);
const IN_THE_CAVE: (u16, u16) = (3421, 5511);
const CAVE_EXIT: (u16, u16) = (3420, 5509);
const ON_THE_SURFACE: (u16, u16) = (2736, 3728);
const NORTH_ROCK: (u16, u16) = (3422, 5515);
const SOUTH_ROCK: (u16, u16) = (3422, 5518);

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, QUEST, stage);
    client
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, QUEST) & 0x3ff
}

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

fn no_errors(before: u64) {
    assert_eq!(
        counters::get(&COUNTERS.script_errors),
        before,
        "no script errors"
    );
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    assert!(
        walkable(x, level, z),
        "({x}, {z}) on level {level} is walkable"
    );
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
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
        // The one nearest the player: Erjolf and the cave's people stand in two copies of it.
        let (px, pz) = coord(engine, client);
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .min_by_key(|n| u32::from(n.1.abs_diff(px)) + u32::from(n.2.abs_diff(pz)))
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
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
            let more = converse(engine, client, choices, 800);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            first.extend(more.texts);
            last.texts = first;
            last.messages.extend(more.messages);
            return last;
        }
    }
    panic!(
        "{npc} was never reached: {:?} stage {} npcs {:?} errors {}",
        last.messages,
        stage(engine, client),
        npcs(engine, npc),
        counters::get(&COUNTERS.script_errors)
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

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        // A client that sends nothing is logged out in a long wait.
        client.send(ClientProt::NoTimeout, &[]);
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

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// `OPLOC1` (`p2_alt1(z) p2_alt1(loc) p1(ctrl) p2_alt2(x)`) or `OPLOC2` (`p2_alt1(loc)
/// p1_alt2(ctrl) p2_alt2(z) p2_alt3(x)`) on a loc, taking `choices`.
fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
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
    shown(engine, client, choices)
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

/// The walkable tiles within two of a tile on `level`, nearest first.
fn about((x, z): (u16, u16), level: u8) -> Vec<(u16, u16)> {
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(ax, az)| walkable(ax, level, az))
        .collect()
}

/// An op on a loc from each tile about it in turn, until it is reached; then its boxes.
fn reach(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    tile: (u16, u16),
    level: u8,
) -> Conversation {
    for at in about(tile, level) {
        tele(engine, client, at, level);
        let t = op_loc(engine, client, 1, loc, tile, &[]);
        if !t.messages.iter().any(|m| m == "I can't reach that!") {
            return t;
        }
    }
    panic!("{loc} at {tile:?} on level {level} was never reached");
}

/// An op on a loc that moves the player and says nothing (the canoe, the cave mouths), from each
/// tile about it in turn until it is reached. Not [`reach`]: the music name sent on arriving
/// would be read as a box, and the wait for it would idle the client out.
fn travel(engine: &mut Engine, client: &mut HarnessClient, loc: &str, tile: (u16, u16), level: u8) {
    let loc_id = id(engine, "loc", loc);
    for at in about(tile, level) {
        tele(engine, client, at, level);
        let mut p = ClientPacket::new();
        p.p2_alt1(tile.1 as i32)
            .p2_alt1(loc_id.int())
            .p1(0)
            .p2_alt2(tile.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let mut reached = true;
        for _ in 0..16 {
            client.send(ClientProt::NoTimeout, &[]);
            engine.tick();
            reached &= HarnessClient::game_messages(&client.packets())
                .iter()
                .all(|(_, m)| m != "I can't reach that!");
        }
        if reached {
            return;
        }
    }
    panic!("{loc} at {tile:?} on level {level} was never reached");
}

/// Erjolf outside the cave: with the skills, "Accept Quest" and keeping the secret starts the
/// quest.
#[test]
fn erjolf_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_start", 0);
        seasoned(engine, &client);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_erjolf_outside_multi",
            &["Accept Quest", "Okay, your secret is safe with me."],
        );
        says(
            &t,
            &[
                "Incredible! This'll show them!",
                "I thought there was nothing in the caves to get excited about.",
                "Great! Then follow me into the caves to see something amazing!",
            ],
        );
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(errors);
    });
}

/// Without the skills, or turning the quest or the secret down, nothing starts.
#[test]
fn erjolf_does_not_start_it_for_the_unready_or_unwilling() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_unready", 0);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_erjolf_outside_multi",
            &["Accept Quest"],
        );
        assert!(
            t.messages.iter().any(|m| m
                .contains("You do not meet the requirements to start : 'The Tale of the Muspah'.")),
            "requirements message: {:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 0);

        seasoned(engine, &client);
        talk_near(
            engine,
            &mut client,
            "mah1_erjolf_outside_multi",
            &["Not Right Now"],
        );
        assert_eq!(stage(engine, &client), 0);

        let t = talk_near(
            engine,
            &mut client,
            "mah1_erjolf_outside_multi",
            &["Accept Quest", "No thanks, I don't like secrets."],
        );
        says(&t, &["Well, you can carry on wondering."]);
        assert_eq!(stage(engine, &client), 0);
        no_errors(errors);
    });
}

/// The cave opening is shut to a player who has not been shown the secret, and leads in, at
/// stage 10, for one who has; the way out leads back.
#[test]
fn the_cave_opening_leads_in_and_out() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_cave", 0);
        reach(engine, &mut client, "cave_opening_42793", OPENING, 0);
        assert_ne!(
            coord(engine, &client),
            IN_THE_CAVE,
            "shut before the secret"
        );
        assert_eq!(stage(engine, &client), 0);

        set_var(engine, &client, QUEST, STARTED);
        let t = reach(engine, &mut client, "cave_opening_42793", OPENING, 0);
        settle(engine, &mut client, 6);
        assert_eq!(coord(engine, &client), IN_THE_CAVE, "{:?}", t.messages);
        assert_eq!(stage(engine, &client), ENTERED_CAVE);

        reach(
            engine,
            &mut client,
            "mah1_entrance_cave_to_surface",
            CAVE_EXIT,
            0,
        );
        settle(engine, &mut client, 6);
        assert_eq!(coord(engine, &client), ON_THE_SURFACE);
        assert_eq!(stage(engine, &client), ENTERED_CAVE);
        no_errors(errors);
    });
}

/// Erjolf waits across the stream; the flat rock is the jumping point.
#[test]
fn the_flat_rock_jumps_the_stream() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_jump", ENTERED_CAVE);
        let t = talk_near(engine, &mut client, "mah1_erjolf", &[]);
        says(
            &t,
            &[
                "Hey, over here! Jump across the stream to reach me. The flat rock is a good jumping point.",
            ],
        );
        tele(engine, &mut client, (3422, 5514), 0);
        let t = op_loc(
            engine,
            &mut client,
            1,
            "mah1_rock_flat_agility_weir_north",
            NORTH_ROCK,
            &[],
        );
        settle(engine, &mut client, 8);
        assert_eq!(coord(engine, &client), SOUTH_ROCK, "{:?}", t.messages);
        no_errors(errors);
    });
}

const BACKPACK: i32 = 149 << 16;
const PILE: (u16, u16) = (3411, 5541);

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

/// The backpack's first button op on the obj in a slot (`[if_button1,inventory:inv]` runs
/// `opheld1`).
fn use_item(engine: &mut Engine, client: &mut HarnessClient, obj: &str, slot: u16) -> Conversation {
    let obj = id(engine, "obj", obj);
    let mut p = ClientPacket::new();
    p.p4(BACKPACK).p2_alt3(obj.int()).p2_alt1(slot as i32);
    client.send(ClientProt::IfButton1, &p.finish());
    shown(engine, client, &[])
}

/// Erjolf teaches the rafts and hands out tools; a raft from the pile's driftwood and twelve
/// launches melt the twelve pieces of ice.
#[test]
fn the_ice_is_melted_with_fire_rafts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_ice", 12);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_erjolf",
            &[
                "Tell me more about your Trials.",
                "Perhaps I can help with your Trials.",
                "I'm ready to learn how to melt the ice.",
            ],
        );
        assert_eq!(stage(engine, &client), 20, "{:?}", t.texts);
        assert_eq!(
            (var(engine, &client, QUEST) >> 22) & 0xfff,
            0xfff,
            "all twelve pieces of ice are solid"
        );
        talk_near(
            engine,
            &mut client,
            "mah1_erjolf",
            &["I need some tools to melt the ice.", "Never mind."],
        );
        assert_eq!(stage(engine, &client), 25);
        for tool in ["knife", "spade", "tinderbox"] {
            assert_eq!(held(engine, &client, tool), 1, "{tool}");
        }
        reach(engine, &mut client, "mah1_driftwood_pile", PILE, 0);
        settle(engine, &mut client, 4);
        assert_eq!(held(engine, &client, "mah1_driftwood"), 1);
        let slot = (0..28u16)
            .find(|&s| {
                let o = id(engine, "obj", "mah1_driftwood");
                let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
                engine
                    .harness_player(client.pid)
                    .unwrap()
                    .invs
                    .get(&inv)
                    .unwrap()
                    .has_at(s, o)
            })
            .unwrap();
        use_item(engine, &mut client, "mah1_driftwood", slot);
        settle(engine, &mut client, 2);
        assert_eq!(held(engine, &client, "mah1_fire_raft"), 1);
        for s in 10..21 {
            give(engine, &client, s, "mah1_fire_raft");
        }
        tele(engine, &mut client, IN_THE_CAVE, 0);
        let mut said = Vec::new();
        for _ in 0..12 {
            let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
            let o = id(engine, "obj", "mah1_fire_raft");
            let s = (0..28u16)
                .find(|&s| {
                    engine
                        .harness_player(client.pid)
                        .unwrap()
                        .invs
                        .get(&inv)
                        .unwrap()
                        .has_at(s, o)
                })
                .expect("a raft to launch");
            let t = use_item(engine, &mut client, "mah1_fire_raft", s);
            settle(engine, &mut client, 6);
            said.extend(t.texts);
        }
        assert_eq!((var(engine, &client, QUEST) >> 22) & 0xfff, 0);
        assert_eq!(stage(engine, &client), 30, "{said:?}");
        assert!(
            said.iter().any(|l| l.contains("Well done, outerlander!")),
            "{said:?}"
        );
        no_errors(errors);
    });
}

const STATUE: (u16, u16) = (3368, 3034);

/// Part 3: Erjolf sends the player to the natural historian, who is told the creature (the
/// teletab), Erjolf hears of it, the statue is dug up with a spade and Ali the Wise, found there,
/// tells it all and gives the Camelot teletab once.
#[test]
fn the_research_trip() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_research", 30);
        seasoned(engine, &client);
        talk_near(
            engine,
            &mut client,
            "mah1_erjolf",
            &["What should we do now?", "Yes, look at the creature."],
        );
        assert_eq!(stage(engine, &client), 65);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_natural_historian_multi",
            &[
                "Don't you know what a yeti looks like?",
                "Are you any good at identifying creatures?",
                "Okay, I can start describing it now.",
                "It's red.",
                "It has two arms.",
                "It has no legs, like a snail.",
                "It has spikes, which run down its spine.",
                "It has a spiky tail, with vicious spines.",
                "It has pincers, like a crab.",
                "No, I need to remind myself what it looks like first.",
            ],
        );
        assert!(
            t.said("Oh dear, that doesn't sound right at all. I don't think I've ever heard of anything like that."),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 70);
        settle(engine, &mut client, 10);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_natural_historian_multi",
            &[
                "Okay, I can start describing it now.",
                "It's yellow.",
                "It has four arms.",
                "It has no legs, like a snail.",
                "It has spikes, which run down its spine.",
                "It has a spiky tail, with vicious spines.",
                "It has pincers, like a crab.",
                "Where can I find out more about this creature?",
            ],
        );
        assert_eq!(
            stage(engine, &client),
            75,
            "errors {} {:?}",
            counters::get(&COUNTERS.script_errors),
            t.texts
        );
        assert_eq!(held(engine, &client, "poh_tablet_lumbridgeteleport"), 1);
        assert_eq!(var(engine, &client, "mah1_perm2") >> 6 & 3, 1, "covered");
        let t = talk_near(engine, &mut client, "mah1_erjolf", &["Never mind."]);
        says(
            &t,
            &["You're back! What did the natural historian say about the creature?"],
        );
        give(engine, &client, 5, "spade");
        reach(engine, &mut client, "mah1_muspah_statue_multi", STATUE, 0);
        settle(engine, &mut client, 8);
        assert_eq!(stage(engine, &client), 100);
        assert_eq!(var(engine, &client, "mah1_perm2") >> 6 & 3, 3, "revealed");
        for choices in [
            &[
                "Who are you?",
                "I've found a creature just like this statue.",
                "Never mind.",
            ][..],
            &[
                "Why do you think the creature I've found is a myth?",
                "If the Muspah is a myth, how could I have found it?",
                "Never mind.",
            ][..],
            &[
                "How can I clear the ice from around the Muspah?",
                "Never mind.",
            ][..],
        ] {
            talk_near(engine, &mut client, "mah1_ali_the_wise_multi", choices);
        }
        assert_eq!(stage(engine, &client), 120);
        talk_near(
            engine,
            &mut client,
            "mah1_ali_the_wise_multi",
            &[
                "Can you help me get back to the Muspah cave?",
                "Never mind.",
            ],
        );
        let t = talk_near(
            engine,
            &mut client,
            "mah1_ali_the_wise_multi",
            &[
                "Can you help me get back to the Muspah cave?",
                "Never mind.",
            ],
        );
        assert_eq!(
            held(engine, &client, "poh_tablet_camelotteleport"),
            1,
            "{:?}",
            t.texts
        );
        says(&t, &["I'm sorry, I don't have any more teletabs for you."]);
        assert_eq!(stage(engine, &client), 125);
        no_errors(errors);
    });
}

/// A stack in a backpack slot.
fn give_n(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

/// The cave beyond the weir has a second copy, 64 squares east, with Erjolf's bridge built.
const BRIDGE_CAVE_X: u16 = 3456;
const BESIDE_ERJOLF: (u16, u16) = (3421, 5520);
const BRIDGE_START: (u16, u16) = (3485, 5538);
const BRIDGE: (u16, u16) = (3485, 5539);
const ISLAND: (u16, u16) = (3486, 5543);
const ICE_BLOCK: (u16, u16) = (3487, 5544);
const SAPPHIRE_ROCK: (u16, u16) = (3476, 5533);

/// Erjolf's bridge, the sapphires bored and enchanted, the Muspah woken, Erjolf's flight, and
/// Jhallan asking for help (stages 125 to 160).
#[test]
fn the_muspah_is_woken() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_wake", 125);
        seasoned(engine, &client);
        tele(engine, &mut client, BESIDE_ERJOLF, 0);
        let t = talk_near(engine, &mut client, "mah1_erjolf", &[]);
        says(
            &t,
            &["Of course it exists, it's right here! What else did you find out?"],
        );
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 130);
        assert!(coord(engine, &client).0 >= BRIDGE_CAVE_X);

        reach(engine, &mut client, "mah1_pier_raft_top_south", BRIDGE, 0);
        settle(engine, &mut client, 6);
        assert_eq!(coord(engine, &client), ISLAND, "from {BRIDGE_START:?}");

        let t = reach(
            engine,
            &mut client,
            "mah1_frozen_creature_bore",
            ICE_BLOCK,
            0,
        );
        says(
            &t,
            &["You need four cut sapphires before you can bore in to the ice."],
        );
        give(engine, &client, 0, "knife");
        for slot in 1..5 {
            give(engine, &client, slot, "sapphire");
        }
        reach(
            engine,
            &mut client,
            "mah1_frozen_creature_bore",
            ICE_BLOCK,
            0,
        );
        settle(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "sapphire"), 0);
        assert_ne!(var(engine, &client, "mah1_perm2") & (1 << 29), 0);

        let t = talk_near(engine, &mut client, "mah1_erjolf", &[]);
        says(
            &t,
            &["How are you getting on with thawing out the creature?"],
        );

        tele(engine, &mut client, ISLAND, 0);
        let t = reach(
            engine,
            &mut client,
            "mah1_frozen_creature_enchant",
            ICE_BLOCK,
            0,
        );
        says(
            &t,
            &["To enchant the jewels in the ice you need 4 water runes and 4 cosmic runes."],
        );
        give_n(engine, &client, 1, "waterrune", 4);
        give_n(engine, &client, 2, "cosmicrune", 4);
        let t = reach(
            engine,
            &mut client,
            "mah1_frozen_creature_enchant",
            ICE_BLOCK,
            0,
        );
        says(&t, &["It's...it's alive!"]);
        assert_eq!(stage(engine, &client), 150);
        assert_eq!(held(engine, &client, "waterrune"), 0);
        assert_eq!(held(engine, &client, "cosmicrune"), 0);

        // The Erjolf who crossed the bridge is gone again.
        settle(engine, &mut client, 40);
        let t = talk_near(engine, &mut client, "mah1_erjolf", &[]);
        says(&t, &["Is it gone yet? The monster? Only..."]);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_ali_the_wise_multi",
            &["I cleared the ice from around the Muspah!", "Never mind."],
        );
        says(&t, &["I'm glad to see my advice helped you."]);
        let t = talk_near(
            engine,
            &mut client,
            "mah1_nightmare_creature_multi",
            &[
                "I only wanted to help!",
                "That's okay.",
                "What were you doing in the ice?",
                "Tell me about the rejuvenation ritual.",
                "So what do you need now?",
                "Never mind.",
            ],
        );
        says(
            &t,
            &[
                "Do you see, human? Does your mind race to comprehend what I have become?",
                "Good for you.",
            ],
        );
        assert_eq!(stage(engine, &client), 160);

        give(engine, &client, 3, "bronze_pickaxe");
        reach(
            engine,
            &mut client,
            "mah1_gemrock_ice_sapphire_01_multi",
            SAPPHIRE_ROCK,
            0,
        );
        settle(engine, &mut client, 10);
        assert_eq!(held(engine, &client, "uncut_sapphire"), 1);
        no_errors(errors);
    });
}

const CANOE: (u16, u16) = (2691, 3792);
const CANOE_HOME: (u16, u16) = (2692, 3793);
const RETURN_CANOE: (u16, u16) = (2855, 3934);
const CANOE_LANDING: (u16, u16) = (2856, 3933);
const BURIAL_ENTRANCE: (u16, u16) = (2865, 3923);
const BURIAL_EXIT: (u16, u16) = (2842, 10365);
const OUTSIDE_BURIAL: (u16, u16) = (2866, 3922);
const BENEATH: (u16, u16) = (2843, 10364);
const JHALLAN_MIDDLE: (u16, u16) = (2845, 10354);
const FAR_END: (u16, u16) = (2820, 10308);
const FOLLOW_ME: &str = "Yes, follow me. We'll find somewhere you can rest.";
const PEACEFUL: &str = "Is this spot peaceful enough for you?";

/// Every Jhallan's distance from a tile.
fn jhallans_from(engine: &Engine, (x, z): (u16, u16)) -> Vec<u16> {
    npcs(engine, "jhallan")
        .into_iter()
        .map(|n| n.1.abs_diff(x).max(n.2.abs_diff(z)))
        .collect()
}

/// Erjolf's advice, the canoe carved and ridden, the cave under the ritual site, and Jhallan
/// led to a new resting place (stages 160 to 205).
#[test]
fn jhallan_is_led_to_a_new_resting_place() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_sleep", 160);
        seasoned(engine, &client);
        tele(engine, &mut client, BESIDE_ERJOLF, 0);
        let t = talk_near(engine, &mut client, "mah1_erjolf", &[]);
        says(
            &t,
            &[
                "Hey, Erjolf?",
                "You did a good job making those fire rafts, a canoe should be no problem.",
                "I had better go and find Erjolf.",
            ],
        );
        settle(engine, &mut client, 10);
        assert_eq!(stage(engine, &client), 185);

        give(engine, &client, 0, "bronze_axe");
        let t = reach(engine, &mut client, "mah1_canoe_multi", CANOE, 0);
        says(&t, &["Here I go again, making boats."]);
        assert_eq!(stage(engine, &client), 190);
        assert_eq!((var(engine, &client, "mah1_perm2") >> 8) & 3, 2);

        travel(engine, &mut client, "mah1_canoe_multi", CANOE, 0);
        assert_eq!(coord(engine, &client), CANOE_LANDING);
        travel(engine, &mut client, "mah1_return_canoe", RETURN_CANOE, 0);
        assert_eq!(coord(engine, &client), CANOE_HOME);
        travel(engine, &mut client, "mah1_canoe_multi", CANOE, 0);
        assert_eq!(coord(engine, &client), CANOE_LANDING);

        travel(
            engine,
            &mut client,
            "mah1_burial_cave_entrance",
            BURIAL_ENTRANCE,
            0,
        );
        assert_eq!(coord(engine, &client), BENEATH);
        travel(engine, &mut client, "mah1_burial_cave_exit", BURIAL_EXIT, 0);
        assert_eq!(coord(engine, &client), OUTSIDE_BURIAL);
        travel(
            engine,
            &mut client,
            "mah1_burial_cave_entrance",
            BURIAL_ENTRANCE,
            0,
        );
        assert_eq!(jhallans_from(engine, JHALLAN_MIDDLE), vec![0]);

        let t = talk_near(engine, &mut client, "jhallan", &[FOLLOW_ME]);
        says(
            &t,
            &["Are you ready to guide me to a peaceful...hibernation spot now?"],
        );
        assert_eq!(stage(engine, &client), 200);
        settle(engine, &mut client, 3);

        // He stops when asked, waits where he was, and comes along again.
        let t = talk_near(
            engine,
            &mut client,
            "jhallan",
            &["Can you stop following me?"],
        );
        says(&t, &["Yes, oh brave adventurer?"]);
        settle(engine, &mut client, 3);
        assert_eq!(jhallans_from(engine, JHALLAN_MIDDLE), vec![0]);
        let t = talk_near(engine, &mut client, "jhallan", &[FOLLOW_ME]);
        says(&t, &["Hello again."]);

        let t = talk_near(engine, &mut client, "jhallan", &[PEACEFUL]);
        assert!(
            !t.texts.iter().any(|l| l.starts_with("How wonderful")),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 200);

        tele(engine, &mut client, FAR_END, 0);
        settle(engine, &mut client, 10);
        assert_eq!(npcs(engine, "jhallan").len(), 1);
        assert!(
            jhallans_from(engine, FAR_END)[0] <= 2,
            "he caught up: {:?}",
            npcs(engine, "jhallan")
        );
        let t = talk_near(engine, &mut client, "jhallan", &[PEACEFUL]);
        assert!(
            t.texts.iter().any(|l| l.starts_with("How wonderful")),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 205);
        settle(engine, &mut client, 10);
        assert_eq!(npcs(engine, "jhallan_7449").len(), 1);
        no_errors(errors);
    });
}

const RESTING: (u16, u16) = (2820, 10307);
const MAGIC: usize = 6;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
const MINING: usize = 14;

fn loc_stands(engine: &Engine, name: &str, (x, z): (u16, u16)) -> bool {
    let loc = id(engine, "loc", name);
    engine
        .zones
        .zone(x, 0, z)
        .is_some_and(|zone| zone.get_loc(x, z, loc).is_some())
}

fn xp(engine: &Engine, client: &HarnessClient) -> [i32; 4] {
    let stats = &engine.harness_player(client.pid).unwrap().stats;
    [MAGIC, MINING, WOODCUTTING, FIREMAKING].map(|s| stats.xp[s])
}

/// Sapphires bored in and enchanted around Jhallan, the tail to Erjolf, and what is said after.
#[test]
fn jhallan_is_entombed_and_the_quest_completed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "mu_end", 205);
        seasoned(engine, &client);
        travel(
            engine,
            &mut client,
            "mah1_burial_cave_entrance",
            BURIAL_ENTRANCE,
            0,
        );
        settle(engine, &mut client, 3);

        let t = talk_near(engine, &mut client, "jhallan_7449", &[]);
        says(
            &t,
            &["You need four cut Sapphires before you can bore in to the ice."],
        );
        for slot in 0..4 {
            give(engine, &client, slot, "sapphire");
        }
        give(engine, &client, 4, "knife");
        // Boring says nothing, so click from each tile beside him until the sapphires are used.
        let (nid, x, z, _) = npcs(engine, "jhallan_7449")[0];
        for (ax, az) in [(x - 1, z), (x, z - 1), (x + 2, z), (x, z + 2)] {
            if held(engine, &client, "sapphire") == 0 || !walkable(ax, 0, az) {
                continue;
            }
            tele(engine, &mut client, (ax, az), 0);
            talk_to(&mut client, nid);
            settle(engine, &mut client, 6);
        }
        assert_eq!(held(engine, &client, "sapphire"), 0);
        assert!(loc_stands(engine, "mah1_refrozen_jhallan_sapphire", RESTING));

        let t = talk_near(engine, &mut client, "jhallan_7450", &[]);
        says(
            &t,
            &["To enchant the jewels in the ice you need 4 water runes and 4 cosmic runes."],
        );
        give_n(engine, &client, 5, "waterrune", 4);
        give_n(engine, &client, 6, "cosmicrune", 4);
        let t = talk_near(engine, &mut client, "jhallan_7450", &[]);
        says(
            &t,
            &[
                "At last, I...can rest again.",
                "Behold, the tail...of the Muspah!",
                "Jhallan gives you the Muspah's tail.",
                "And now, continue...with the hibernation.",
            ],
        );
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 210);
        assert_eq!(held(engine, &client, "mah1_trophy"), 1);
        assert_eq!(held(engine, &client, "waterrune"), 0);
        assert!(npcs(engine, "jhallan_7449").is_empty());
        assert!(loc_stands(engine, "mah1_refrozen_jhallan", RESTING));

        // A lost tail is had again from the cave (the 2011 obj's destroy text).
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        let tail = id(engine, "obj", "mah1_trophy");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .delete(tail, 1);
        assert_eq!(held(engine, &client, "mah1_trophy"), 0);
        travel(
            engine,
            &mut client,
            "mah1_burial_cave_entrance",
            BURIAL_ENTRANCE,
            0,
        );
        assert_eq!(held(engine, &client, "mah1_trophy"), 1);

        let before = xp(engine, &client);
        let points = var(engine, &client, "qp");
        tele(engine, &mut client, CANOE_LANDING, 0);
        tele(engine, &mut client, CANOE_HOME, 0);
        let t = talk_near(engine, &mut client, "mah1_erjolf_canoe_multi", &[]);
        says(
            &t,
            &[
                "Still hanging around here?",
                "Really? You're great!",
                "You give Erjolf the Muspah's tail.",
                "You have completed The Tale of the Muspah!",
            ],
        );
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 250);
        assert_eq!(held(engine, &client, "mah1_trophy"), 0);
        assert_eq!(var(engine, &client, "qp"), points + 1);
        let after = xp(engine, &client);
        assert_eq!(
            [0, 1, 2, 3].map(|i| after[i] - before[i]),
            [10_000, 8_000, 8_000, 5_000]
        );
        let t = talk_near(engine, &mut client, "mah1_erjolf_canoe_multi", &[]);
        says(&t, &["Glad I could help.", "Bye."]);

        // The natural historian's lamp, once.
        let t = talk_near(engine, &mut client, "mah1_natural_historian_multi", &[]);
        says(
            &t,
            &[
                "Hello, I've come to claim a reward.",
                "The historian carefully hands you an antique lamp.",
            ],
        );
        assert_eq!(held(engine, &client, "mah1_museum_reward_lamp"), 1);
        let t = talk_near(engine, &mut client, "mah1_natural_historian_multi", &[]);
        says(&t, &["I do hope so."]);
        assert_eq!(held(engine, &client, "mah1_museum_reward_lamp"), 1);

        let t = talk_near(engine, &mut client, "mah3_ali_the_wise_multi", &[]);
        says(&t, &["So this is your place?"]);
        no_errors(errors);
    });
}
