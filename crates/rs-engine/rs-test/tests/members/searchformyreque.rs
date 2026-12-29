//! In Search of the Myreque at 647 (spec rs-majula-spec 647/quests/searchformyreque.toml): the
//! start at Vanstrom Klause in Canifis (needs Nature Spirit), stage %routequest 5, and the
//! reward of 600 xp in five skills plus 2 quest points. %routequest is the cache's varp 387.

#![cfg(all(since_647, before_742))]

use crate::client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{converse, settexts, talk_to};
use rs_vm::subject::ScriptSubject;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const HITPOINTS: usize = 3;
const CRAFTING: usize = 12;
const AGILITY: usize = 16;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

fn get(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = varp(engine, name);
    engine.harness_player(client.pid).unwrap().vars.get(id).as_int()
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

/// Walk beside Vanstrom Klause (multi npc 2020 shows him until the ambush) and open his dialogue.
fn reach_vanstrom(engine: &mut Engine, client: &mut HarnessClient) {
    // Vanstrom Klause, seated in Canifis (multi npc 2020 shows him until the ambush).
    reach_npc(engine, client, "multi_vanstrom_stranger_entity");
}

/// Walk beside the npc with this debugname and open its dialogue.
fn reach_npc(engine: &mut Engine, client: &mut HarnessClient, debugname: &str) {
    reach_npc_on(engine, client, debugname, None);
}

/// [`reach_npc`], taking the spawn on this level when the npc stands on more than one.
fn reach_npc_on(engine: &mut Engine, client: &mut HarnessClient, debugname: &str, level: Option<u8>) {
    let vanstrom = engine
        .cache
        .npcs
        .get_by_debugname(debugname)
        .expect("the npc")
        .id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == vanstrom && level.is_none_or(|l| n.npc.pathing.coord.y() == l))
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .expect("Vanstrom is spawned");
    let mut reached = false;
    let mut msgs = Vec::new();
    for attempt in 0..12usize {
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)])
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| !rsmod::is_flagged(ax, az, y, 0x100 | 0x200000))
            .collect();
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, y, at.1);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        talk_to(client, nid);
        let mut seen = false;
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            msgs.extend(HarnessClient::game_messages(&packets));
            if !rs_test::talk::settexts(&packets).is_empty() {
                seen = true;
                break;
            }
        }
        if seen {
            reached = true;
            break;
        }
    }
    assert!(
        reached,
        "Vanstrom was never reached: {:?} {:?}",
        engine.script_errors.take(),
        msgs
    );
}

#[test]
fn in_search_of_the_myreque_starts_and_pays_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("myreque_647").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        let (druidspirit, qp) = (varp(engine, "druidspirit"), varp(engine, "qp"));
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(druidspirit, VarValue::Int(110));
        // Already counted: Nature Spirit's 2 and Unstable Foundations' 1, so only this quest's 2 move %qp.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(qp, VarValue::Int(3));

        reach_vanstrom(engine, &mut client);
        let start = converse(
            engine,
            &mut client,
            &[
                "Why do they need help? Are they in trouble?",
                "Perhaps I could help you out here.",
                "Yes, I'll do it!",
            ],
            400,
        );
        assert_eq!(start.unanswered, None, "{:?}", start.texts);
        assert!(
            start.said("That's great news, my friend, really great news! Perhaps the many peoples of Morytania now have an additional hero that they can come to rely upon!"),
            "{:?}",
            start.texts
        );
        assert_eq!(get(engine, &client, "routequest"), 5, "started");

        // The reward.
        let before_qp = engine.harness_player(client.pid).unwrap().vars.get(qp).as_int();
        let before: Vec<i32> = [ATTACK, DEFENCE, STRENGTH, HITPOINTS, CRAFTING]
            .iter()
            .map(|&s| xp(engine, &client, s))
            .collect();
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,routequest_complete]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("routequest_complete");
        for _ in 0..8 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "routequest"), 105, "complete");
        for (i, &s) in [ATTACK, DEFENCE, STRENGTH, HITPOINTS, CRAFTING].iter().enumerate() {
            assert_eq!(xp(engine, &client, s) - before[i], 6000, "600 xp in stat {s}");
        }
        assert_eq!(
            engine.harness_player(client.pid).unwrap().vars.get(qp).as_int() - before_qp,
            2,
            "2 quest points"
        );
        assert!(
            engine.script_errors.take().is_empty(),
            "no script errors"
        );
    });
}

#[test]
fn in_search_of_the_myreque_needs_nature_spirit() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("myreque_gate_647").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        reach_vanstrom(engine, &mut client);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("Hmm, well, I am a little concerned about some friends of mine. Nothing for you to worry about though."),
            "{:?}",
            talk.texts
        );
        assert_eq!(get(engine, &client, "routequest"), 0, "not started without Nature Spirit");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

fn obj(engine: &Engine, name: &str) -> rs_ver::TypeId {
    *engine
        .cache
        .objs
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = obj(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let id = varp(engine, "routequest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id, VarValue::Int(stage));
}

fn login_at_cyreg(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let client: HarnessClient = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let druidspirit = varp(engine, "druidspirit");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(druidspirit, VarValue::Int(110));
    set_stage(engine, &client, stage);
    // Mort'ton's Afflicted attack while the long quiz runs.
    set_level(engine, &client, HITPOINTS, 99);
    // 2011's hitpoints are the life points varp (ten to the level), not the stat.
    // %life_points is bits 1 to 15 of varplayer_1240.
    let life_points = varp(engine, "varplayer_1240");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(life_points, VarValue::Int(990 << 1));
    client
}

/// Sets a level outright: awarding xp queues the level-up dialogue, which gets in the way.
fn set_level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[stat] = level;
    player.stats.levels[stat] = level;
}

fn condition(engine: &Engine, client: &HarnessClient) -> (u16, u16, i32) {
    let p = engine.harness_player(client.pid).unwrap();
    (p.pathing.coord.x(), p.pathing.coord.z(), (get(engine, client, "varplayer_1240") >> 1) & 0x7fff)
}

/// Right-click Row on the Mort'ton rowboat (OPLOC2) at its tile.
fn row_boat(engine: &mut Engine, client: &mut HarnessClient) -> String {
    let loc = *engine.cache.locs.debugnames.get("route_rowboat_mortton").expect("loc");
    let mut p = ClientPacket::new();
    p.p2_alt1(loc.int())
        .p1_alt2(0)
        .p2_alt2(3284)
        .p2_alt3(3523);
    client.send(ClientProt::OpLoc2, &p.finish());
    let before = condition(engine, client);
    let talk = converse(engine, client, &[], 30);
    let mut changes = vec![(0, before), (1, condition(engine, client))];
    let mut messages = Vec::new();
    for tick in 2..62 {
        engine.tick();
        messages.extend(HarnessClient::game_messages(&client.packets()));
        let now = condition(engine, client);
        if changes.last().map(|c| c.1) != Some(now) {
            changes.push((tick, now));
        }
    }
    format!("{:?} {changes:?} {messages:?} {:?}", talk.texts, engine.script_errors.take())
}

#[test]
fn myreque_cyreg_answers_boat_and_fare() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_cyreg647", 5);
        give(engine, &client, 0, "steel_longsword", 1);
        give(engine, &client, 1, "steel_sword", 2);
        give(engine, &client, 2, "steel_dagger", 1);
        give(engine, &client, 3, "steel_mace", 1);
        give(engine, &client, 4, "steel_warhammer", 1);
        reach_npc(engine, &mut client, "route_cyreg_paddlehorn");
        let talk = converse(
            engine,
            &mut client,
            &[
                "Well, I guess they'll just die without weapons",
                "Resourceful enough to get their own steel weapons?",
                "If you don't tell me, their deaths are on your head!",
                "What kind of a man are you to say that you don't care?",
            ],
            600,
        );
        assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
        assert!(talk.said("I don't have anything which I can use against them at this time."), "{:?}", talk.texts);
        assert_eq!(get(engine, &client, "routequest"), 15, "boatman agreed");

        // Pouch of 5 and 3 planks: he takes the planks and the boat is ready.
        give(engine, &client, 5, "druid_pouch", 5);
        give(engine, &client, 6, "woodplank", 3);
        give(engine, &client, 7, "coins", 100);
        reach_npc(engine, &mut client, "route_cyreg_paddlehorn");
        let talk = converse(
            engine,
            &mut client,
            // The box can still read as open for a tick after the answer, so the answer is on offer twice.
            &["Give wooden planks to Cyreg.", "Give wooden planks to Cyreg."],
            600,
        );
        assert!(talk.said("Very well, You can take the boat."), "{:?}", talk.texts);
        assert_eq!(get(engine, &client, "routequest"), 20, "boat repaired");
        assert_eq!(held(engine, &client, "woodplank"), 0, "planks taken");

        // Without the blessed sickle he will not row.
        let seen = row_boat(engine, &mut client);
        assert_eq!(get(engine, &client, "routequest"), 20, "no sickle, no trip: {seen}");
        assert_eq!(held(engine, &client, "coins"), 100);

        // With it, ten coins are paid and the Hollows are reached.
        give(engine, &client, 8, "silver_sickle_blessed", 1);
        let seen = row_boat(engine, &mut client);
        assert_eq!(get(engine, &client, "routequest"), 25, "entered the Hollows: {talk:?} {seen}", talk = talk.texts);
        assert_eq!(held(engine, &client, "coins"), 90, "10 coins fare");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

#[test]
fn myreque_cyreg_wrong_answer_changes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_cyreg2_647", 5);
        give(engine, &client, 0, "steel_longsword", 1);
        give(engine, &client, 1, "steel_sword", 2);
        give(engine, &client, 2, "steel_dagger", 1);
        give(engine, &client, 3, "steel_mace", 1);
        give(engine, &client, 4, "steel_warhammer", 1);
        reach_npc(engine, &mut client, "route_cyreg_paddlehorn");
        let _ = converse(
            engine,
            &mut client,
            &["Oh come on, you can tell me!", "I'll give you some cash", "Ok, thanks."],
            300,
        );
        assert_eq!(get(engine, &client, "routequest"), 10, "spoke to the boatman only");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

fn give_worn(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj(engine, name);
    let inv = *engine.cache.invs.debugnames.get("worn").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

#[test]
fn myreque_boat_needs_five_pouch_items_and_ring_of_charos_waives_fare() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_boat647", 20);
        give(engine, &client, 0, "silver_sickle_blessed", 1);
        give(engine, &client, 1, "druid_pouch", 4);
        give(engine, &client, 2, "coins", 100);
        // Four pouch items are not enough.
        reach_npc(engine, &mut client, "route_cyreg_paddlehorn");
        row_boat(engine, &mut client);
        assert_eq!(get(engine, &client, "routequest"), 20, "four pouch items, no trip");
        assert_eq!(held(engine, &client, "coins"), 100);

        // Five are, and a worn Ring of charos (a) waives the fare.
        let mut client = login_at_cyreg(engine, "myreque_boat2_647", 20);
        give(engine, &client, 0, "silver_sickle_blessed", 1);
        give(engine, &client, 1, "druid_pouch", 5);
        give(engine, &client, 2, "coins", 100);
        give_worn(engine, &client, 12, "ring_of_charos_unlocked");
        reach_npc(engine, &mut client, "route_cyreg_paddlehorn");
        row_boat(engine, &mut client);
        assert_eq!(get(engine, &client, "routequest"), 25, "entered the Hollows");
        assert_eq!(held(engine, &client, "coins"), 100, "no fare with the ring");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// View on the quest list's row (questlist_v4:quests) and the journal's first line (qj1).
const QUEST_LIST: i32 = 190 << 16 | 18;
const ROUTEQUEST_ROW: i32 = 65;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;

/// The journal's text once View is clicked on the quest's row, its colour tags taken off.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(ROUTEQUEST_ROW);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    let mut plain = String::new();
    for line in 0..60 {
        let text = texts
            .iter()
            .find(|(c, _)| *c == JOURNAL_LINE_1 + line)
            .map_or("", |(_, t)| t.as_str());
        let mut tag = false;
        for ch in text.chars() {
            match ch {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => plain.push(ch),
                _ => {}
            }
        }
        plain.push(' ');
    }
    plain
}

/// The journal opens at every stage the walkthrough passes through, with that stage's own text.
#[test]
fn myreque_journal_reads_each_stage() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_journal647", 0);
        let cases: &[(i32, &[&str])] = &[
            (0, &["of the Dog Inn", "Nature Spirit", "level 97 foe"]),
            (5, &["Vanstrom Klause asked me to take some", "1 x Steel longsword", "2 x Steel sword"]),
            (10, &["boatman won't take me to the Myreque's hideout", "Vanstrom did say I have to be persuasive"]),
            (15, &["persuaded the boatman", "Ghasts"]),
            (20, &["but I can use his"]),
            (25, &["The boatman loaned me the use of his boat"]),
            (52, &["Curpile", "some questions"]),
            (60, &["I need to look for the members"]),
            (65, &["Veliaf is busy", "Sani Piliu", "Harold Evans", "Radigad Ponfit", "Polmafi Fredygris", "Ivan Strom"]),
            (70, &["I tried talking to Veliaf but he was still busy"]),
            (85, &["killed the hell hound and saved the rest of the Myreque"]),
            (97, &["double crossing"]),
            (100, &["double crossing"]),
            (105, &["QUEST COMPLETE", "Vanstrom Klause to deliver weapons", "quicker route between Mort'ton and Canifis"]),
        ];
        for (stage, phrases) in cases {
            set_stage(engine, &client, *stage);
            let text = journal(engine, &mut client);
            for phrase in *phrases {
                assert!(
                    text.contains(phrase),
                    "stage {stage}: journal lacks {phrase:?}, reads {text:?}"
                );
            }
            assert!(
                engine.script_errors.take().is_empty(),
                "stage {stage}: no script errors"
            );
        }
    });
}

// ---- Part 3: the Hollows and Curpile ----

const RUNG_BITS: [u32; 3] = [20, 21, 22];

fn rung_fixed(engine: &Engine, client: &HarnessClient, n: usize) -> bool {
    (get(engine, client, "routequestmulti") >> RUNG_BITS[n]) & 1 == 1
}

fn set_rungs(engine: &mut Engine, client: &HarnessClient, bits: i32) {
    let id = varp(engine, "routequestmulti");
    let now = engine.harness_player(client.pid).unwrap().vars.get(id).as_int();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id, VarValue::Int(now | bits));
}

/// Click option `op` (1 or 5) of the loc `name` at (x, z).
fn click_loc(engine: &mut Engine, client: &mut HarnessClient, name: &str, op: u8, x: u16, z: u16) {
    let loc = *engine.cache.locs.debugnames.get(name).unwrap_or_else(|| panic!("no loc {name}"));
    let mut p = ClientPacket::new();
    if op == 5 {
        p.p2_alt2(loc.int()).p2_alt2(x as i32).p1_alt1(0).p2_alt1(z as i32);
        client.send(ClientProt::OpLoc5, &p.finish());
    } else {
        p.p2_alt1(z as i32).p2_alt1(loc.int()).p1(0).p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    }
    for _ in 0..12 {
        engine.tick();
        client.packets();
    }
}

/// Mend the three bridge rungs at (3502, 3428..=3430), standing south of each.
fn mend_bridge(engine: &mut Engine, client: &mut HarnessClient) {
    for (n, z) in (3428u16..=3430).enumerate() {
        engine.harness_telejump(client.pid, 3502, 0, z - 1);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        click_loc(engine, client, "swamp_bridge1", 5, 3502, z);
        assert!(rung_fixed(engine, client, n), "rung {n} mended");
    }
}

#[test]
fn myreque_bridge_repair_takes_planks_nails_and_keeps_hammer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_bridge647", 25);
        give(engine, &client, 0, "woodplank", 3);
        give(engine, &client, 1, "nails", 30);
        give(engine, &client, 2, "hammer", 1);
        mend_bridge(engine, &mut client);
        assert_eq!(held(engine, &client, "woodplank"), 0, "3 planks used");
        assert_eq!(held(engine, &client, "nails"), 0, "10 nails a rung");
        assert_eq!(held(engine, &client, "hammer"), 1, "hammer kept");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// Answers by the options on offer. `right` takes the true answer, otherwise the last option.
fn pick_answer(options: &[String], right: bool) -> usize {
    if !right {
        return 4;
    }
    let want = ["Cyreg Paddlehorn", "Drakan", "Santi Peliou", "Polmafi Ferdygris", "Ivan Strom", "Veliaf Hurtz"];
    let key = want
        .iter()
        .find(|w| options.iter().any(|o| o.trim().starts_with(**w)))
        .expect("a known question");
    let answer = if *key == "Santi Peliou" { "Sani Piliu" } else { key };
    options.iter().position(|o| o.trim().starts_with(answer)).expect("answer on offer")
}

/// Talk to Curpile, claim the weapons and answer the three questions.
fn curpile_quiz(engine: &mut Engine, client: &mut HarnessClient, right: bool) -> Vec<String> {
    reach_npc(engine, client, "curpile_fyod");
    let mut said = Vec::new();
    let mut convo = converse(engine, client, &["I've come to help the Myreque"], 400);
    for _ in 0..4 {
        said.extend(convo.texts.clone());
        said.extend(convo.messages.clone());
        let Some(options) = convo.unanswered.clone() else { break };
        let pick = pick_answer(&options, right);
        client.resume_pausebutton((234 << 16) | (2 + pick as i32), 0xFFFF);
        convo = converse(engine, client, &[], 400);
    }
    said
}

fn give_weapons(engine: &mut Engine, client: &HarnessClient) {
    give(engine, client, 0, "steel_longsword", 1);
    give(engine, client, 1, "steel_sword", 2);
    give(engine, client, 2, "steel_dagger", 1);
    give(engine, client, 3, "steel_mace", 1);
    give(engine, client, 4, "steel_warhammer", 1);
}

#[test]
fn myreque_curpile_right_answers_reach_stage_55() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_quiz647", 52);
        give_weapons(engine, &client);
        let said = curpile_quiz(engine, &mut client, true).join(" ");
        assert!(said.contains("Ok, I believes ya"), "{said}");
        assert_eq!(get(engine, &client, "routequest"), 55, "questions answered");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

#[test]
fn myreque_curpile_wrong_answers_knock_out_to_the_boat_keeping_the_bridge() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_knock647", 52);
        give_weapons(engine, &client);
        set_rungs(engine, &client, 7 << 20);
        let said = curpile_quiz(engine, &mut client, false).join(" ");
        assert!(said.contains("you got them all wrong"), "{said}");
        for _ in 0..30 {
            engine.tick();
        }
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z()), (3522, 3285), "back at the Mort'ton boat");
        assert_eq!(get(engine, &client, "routequest"), 52, "stage kept");
        for n in 0..3 {
            assert!(rung_fixed(engine, &client, n), "rung {n} still mended");
        }
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

// ---- Part 4: the Myreque cave and its members ----

/// The player's (x, level, z).
fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// Squeeze past the stalagmite (OPLOC2) at (3492, 9824) with level 25 Agility.
fn squeeze_in(engine: &mut Engine, client: &mut HarnessClient) {
    set_level(engine, client, AGILITY, 50);
    let loc = *engine
        .cache
        .locs
        .debugnames
        .get("route_stalagmite_cave_entrace")
        .expect("loc");
    let (x, z) = (3492u16, 9824u16);
    let (mut tries, mut messages) = (Vec::new(), Vec::new());
    for (ax, az) in [(x - 1, z), (x, z + 1), (x + 1, z), (x, z - 1), (x - 1, z + 1)] {
        if rsmod::is_flagged(ax, az, 0, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, ax, 0, az);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        let mut p = ClientPacket::new();
        p.p2_alt1(loc.int()).p1_alt2(0).p2_alt2(z as i32).p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
        let convo = converse(engine, client, &[], 30);
        for _ in 0..10 {
            engine.tick();
            messages.extend(HarnessClient::game_messages(&client.packets()));
        }
        tries.push(((ax, az), at(engine, client), convo.texts));
        if at(engine, client).0 >= 3500 {
            return;
        }
    }
    panic!(
        "never squeezed past: {tries:?} {messages:?} stage {} {:?}",
        get(engine, client, "routequest"),
        engine.script_errors.take()
    );
}

fn spoken(engine: &Engine, client: &HarnessClient) -> i32 {
    (get(engine, client, "routequestmulti") >> 10) & 31
}

/// Talk to a Myreque member in the chamber, answering choice boxes with `choices`.
fn talk_member(engine: &mut Engine, client: &mut HarnessClient, name: &str, choices: &[&str]) -> Vec<String> {
    reach_npc_on(engine, client, name, Some(2));
    let convo = converse(engine, client, choices, 600);
    assert_eq!(convo.unanswered, None, "{name}: {:?}", convo.texts);
    let mut said = convo.texts;
    said.extend(convo.messages);
    said
}

#[test]
fn myreque_stalagmite_squeeze_reaches_the_myreque_and_the_tunnel_leads_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_squeeze647", 60);
        squeeze_in(engine, &mut client);
        assert_eq!(at(engine, &client), (3505, 2, 9832), "the chamber the Myreque stand in");
        click_loc(engine, &mut client, "route_cavewalltunnel", 1, 3505, 9831);
        assert_eq!(at(engine, &client), (3491, 0, 9824), "back out to the Hollows tunnel");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

#[test]
fn myreque_members_introductions_and_weapon_hand_over() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_members647", 60);
        squeeze_in(engine, &mut client);

        talk_member(engine, &mut client, "route_veliaf_hurtz", &["Ok, thanks."]);
        assert_eq!(get(engine, &client, "routequest"), 65, "met Veliaf");
        talk_member(engine, &mut client, "route_veliaf_hurtz", &["Not yet, I'll go do that now."]);
        assert_eq!(get(engine, &client, "routequest"), 65, "the others come first");

        let members = [
            "route_sani_piliu",
            "route_harold_evans",
            "radigad_ponfit",
            "polmafi_ferdygris",
            "route_ivan_strom",
        ];
        for (n, name) in members.iter().enumerate() {
            talk_member(engine, &mut client, name, &["Ok, thanks."]);
            assert_eq!(spoken(engine, &client), (1 << (n + 1)) - 1, "{name} spoken to");
        }

        // One sword short: nothing is taken.
        give_weapons(engine, &client);
        give(engine, &client, 1, "steel_sword", 1);
        let said = talk_member(engine, &mut client, "route_veliaf_hurtz", &["Ok, I'll go get them."]);
        assert!(said.join(" ").contains("you don't seem to have"), "{said:?}");
        assert_eq!(get(engine, &client, "routequest"), 65, "a sword is missing");
        assert_eq!(held(engine, &client, "steel_longsword"), 1, "nothing taken");

        give_weapons(engine, &client);
        reach_npc_on(engine, &mut client, "route_veliaf_hurtz", Some(2));
        for _ in 0..40 {
            if get(engine, &client, "routequest") == 70 {
                break;
            }
            converse(engine, &mut client, &[], 4);
        }
        assert_eq!(get(engine, &client, "routequest"), 70, "the cutscene is due");
        for name in [
            "steel_longsword",
            "steel_sword",
            "steel_dagger",
            "steel_mace",
            "steel_warhammer",
        ] {
            assert_eq!(held(engine, &client, name), 0, "{name} handed over");
        }
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

// ---- Part 5: the cutscene, the hellhound and the way out ----

/// The skeleton hellhound, if one stands: (nid, x, level, z, life points).
fn hellhound(engine: &Engine) -> Option<(rs_util::Nid, u16, u8, u16, u16)> {
    let id = engine.cache.npcs.get_by_debugname("skeleton_hellhound").expect("the npc").id;
    engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.id() == id).map(|n| {
        let c = n.npc.pathing.coord;
        let hp = n.npc.stats.levels[NpcStat::Hitpoints as usize];
        (n.npc.uid.nid(), c.x(), c.y(), c.z(), hp)
    })
}

fn on_floor(engine: &Engine, x: u16, z: u16, name: &str) -> bool {
    let id = obj(engine, name);
    engine
        .zones
        .zone(x, 0, z)
        .is_some_and(|zone| zone.get_obj(x, z, id, None).is_some())
}

#[test]
fn myreque_cutscene_leaves_the_hellhound_and_it_drops_bones_and_rubies() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_ambush647", 70);
        set_level(engine, &client, ATTACK, 99);
        set_level(engine, &client, STRENGTH, 99);
        set_level(engine, &client, DEFENCE, 99);
        squeeze_in(engine, &mut client);
        reach_npc_on(engine, &mut client, "route_veliaf_hurtz", Some(2));
        let mut private = false;
        let mut said = Vec::new();
        let mut trail = Vec::new();
        // Fewer ticks than the server's 500-tick idle logout.
        for _ in 0..100 {
            if get(engine, &client, "routequest") == 80 {
                break;
            }
            client.send(ClientProt::NoTimeout, &[]);
            let talk = converse(engine, &mut client, &[], 4);
            said.extend(talk.texts);
            // A debug build tells the player of a script error.
            said.extend(talk.messages);
            let Some(player) = engine.harness_player(client.pid) else {
                panic!("logged out: {trail:?} {said:?} {:?}", engine.script_errors.take());
            };
            let c = player.pathing.coord;
            if trail.last() != Some(&(c.x(), c.y(), c.z())) {
                trail.push((c.x(), c.y(), c.z()));
            }
            // Region space starts east of every static map.
            private |= c.x() >= 6400;
        }
        assert_eq!(
            get(engine, &client, "routequest"),
            80,
            "the ambush: {trail:?} {said:?} {:?}",
            engine.script_errors.take()
        );
        assert!(private, "the cutscene plays in the player's own copy of the chamber");
        for _ in 0..3 {
            engine.tick();
        }
        let (x, level, z) = at(engine, &client);
        assert!((3496..3520).contains(&x) && (9824..9856).contains(&z) && level == 0, "{:?}", (x, level, z));

        let (nid, .., hp) = hellhound(engine).expect("the hellhound stands");
        assert_eq!(hp, 950, "2011's life points");
        engine
            .npc_list
            .npcs
            .iter_mut()
            .flatten()
            .find(|n| n.npc.uid.nid() == nid)
            .unwrap()
            .npc
            .stats
            .levels[NpcStat::Hitpoints as usize] = 1;
        let mut last = (0, 0);
        for i in 0..200 {
            let Some((nid, x, _, z, _)) = hellhound(engine) else { break };
            last = (x, z);
            if i % 8 == 0 {
                client.op_npc(2, nid);
            }
            engine.tick();
            client.packets();
        }
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "routequest"), 85, "the Myreque are saved");
        // Private for a while, then everyone's.
        for i in 0..110 {
            if i % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
        }
        client.packets();
        let (x, z) = last;
        for (dx, dz) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            assert!(on_floor(engine, x + dx, z + dz, "big_bones"), "big bones at +{dx},{dz} of {last:?}");
        }
        assert!(on_floor(engine, x + 2, z, "uncut_ruby"), "ruby at {last:?}");
        assert!(on_floor(engine, x + 2, z - 1, "uncut_ruby"), "second ruby at {last:?}");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// Click option 1 of the loc at (x, z) from the tiles around it until `done`.
fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    x: u16,
    z: u16,
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) {
    for (ax, az) in [(x, z - 1), (x - 1, z), (x + 1, z), (x, z + 1), (x, z)] {
        if rsmod::is_flagged(ax, az, 0, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, ax, 0, az);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        click_loc(engine, client, name, 1, x, z);
        converse(engine, client, &[], 10);
        if done(engine, client) {
            return;
        }
    }
    panic!(
        "{name} did nothing: at {:?} stage {} {:?}",
        at(engine, client),
        get(engine, client, "routequest"),
        engine.script_errors.take()
    );
}

#[test]
fn myreque_way_out_and_the_stranger_complete_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login_at_cyreg(engine, "myreque_exit647", 85);
        squeeze_in(engine, &mut client);
        reach_npc_on(engine, &mut client, "route_veliaf_hurtz", Some(0));
        let talk = converse(engine, &mut client, &["How do I get out of here?", "Ok, thanks."], 400);
        assert_eq!(get(engine, &client, "routequest"), 90, "told the way out: {:?}", talk.texts);

        use_loc(engine, &mut client, "thrttavernbasementfalsewall", 3480, 9837, |e, c| {
            get(e, c, "routequest") == 95
        });
        use_loc(engine, &mut client, "thrttavernbasementladder", 3477, 9846, |e, c| {
            get(e, c, "routequest") == 97 && at(e, c).2 < 6000
        });

        let before: Vec<i32> = [ATTACK, DEFENCE, STRENGTH, HITPOINTS, CRAFTING]
            .iter()
            .map(|&s| xp(engine, &client, s))
            .collect();
        let qp = get(engine, &client, "qp");
        reach_npc(engine, &mut client, "multi_vanstrom_stranger_entity");
        let mut said = Vec::new();
        for _ in 0..60 {
            let talk = converse(engine, &mut client, &[], 4);
            said.extend(talk.texts);
            // A debug build tells the player of a script error.
            said.extend(talk.messages);
            if get(engine, &client, "routequest") == 105 {
                break;
            }
        }
        for _ in 0..8 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "routequest"), 105, "complete: {said:?}");
        for (i, &s) in [ATTACK, DEFENCE, STRENGTH, HITPOINTS, CRAFTING].iter().enumerate() {
            assert_eq!(xp(engine, &client, s) - before[i], 6000, "600 xp in stat {s}");
        }
        // The recount also picks up the Nature Spirit points the login set (2 + 2).
        assert_eq!(get(engine, &client, "qp") - qp, 4, "2 quest points and Nature Spirit's 2");

        // The trapdoor behind the inn leads back down.
        client.packets();
        use_loc(engine, &mut client, "thrt_tavern_trap_door", 3495, 3465, |e, c| {
            at(e, c) == (3477, 0, 9845)
        });
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}
