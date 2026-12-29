//! The 2011 Easter event's Holly: the Queen of Sunrise starts it (`easter11_miniquest` = 1) and
//! the Easter Bunny hands out the tools. Lines are the wiki transcript's (Transcript:Holly,
//! 2011 Easter event); the NPCs are spawned beside the player since no spawn tiles are sourced.

// 647 only: the Easter 2011 content lives in content/647 alone.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::player::StaffModLevel;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// Lumbridge, east of the castle.
const HOME: (u16, u16) = (3222, 3218);

fn visitor(engine: &mut Engine, npc: &str, stage: i32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("holly_hunter")
        .expect("login");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Maintainer;
    for _ in 0..3 {
        engine.tick();
    }
    engine.harness_telejump(client.pid, HOME.0, 0, HOME.1);
    for _ in 0..12 {
        engine.tick();
    }
    set_stage(engine, &client, stage);
    client.client_cheat(&format!("npcadd {npc}"));
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    let ty = engine.cache.npcs.get_by_debugname(npc).expect("npc").id;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            // The Land of Holly's own spawns are far from Lumbridge: take the one added here.
            n.npc.uid.id() == ty && n.npc.pathing.coord.x().abs_diff(HOME.0) < 16
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{npc} spawned"));
    (client, nid)
}

/// Ends a visitor's use before the next one. Its staff level was raised after it joined, so
/// removing it as staff would take from a count it was never added to.
fn retire(engine: &mut Engine, client: &HarnessClient) {
    engine
        .harness_player_mut(client.pid)
        .expect("the visitor")
        .staff_mod_level = StaffModLevel::Normal;
}

/// `easter11_miniquest`: bits 18-23 of varp `easter11_base`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine
        .cache
        .varps
        .get_by_debugname("easter11_base")
        .unwrap()
        .id;
    let base = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    (base >> 18) & 0x3f
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `easter11_earned_sunbeam_crown`: bit 0 of varp `easter11_base` (varpbit 9194), which the
/// emote tab reads for Invoke Spring.
fn earned_crown(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "easter11_base") & 1
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = engine
        .cache
        .varps
        .get_by_debugname("easter11_base")
        .unwrap()
        .id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let base = player.vars.get(v.g2()).as_int();
    let base = (base & !(0x3f << 18)) | (stage << 18);
    player.vars.set(v.g2(), VarValue::Int(base));
}

fn carried(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id: TypeId = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id)
}

/// Interface 178, quest_intro, and its Yes (com 73) and No (com 74) buttons.
const QUEST_INTRO: u16 = 178;
const START_YES: u16 = 73;
const START_NO: u16 = 74;

/// Asks the Queen of Sunrise for her task, answers the quest-start window and reads on.
fn ask_to_help(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    button: u16,
) -> Conversation {
    talk_to(client, nid);
    let asked = converse(
        engine,
        client,
        &["Do you have a task for me?", "I'll help you."],
        80,
    );
    assert!(asked.unanswered.is_none(), "{:?}", asked.unanswered);
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(QUEST_INTRO),
        "the quest-start window opens; {:?}",
        asked.texts
    );
    for line in ["Holly", "Speak to the Queen of Sunrise.", "None."] {
        assert!(
            asked.texts.iter().any(|t| t == line),
            "{line:?} in the window; {:?}",
            asked.texts
        );
    }
    let com = (i32::from(QUEST_INTRO) << 16) | i32::from(button);
    client.if_button(1, com, 0xFFFF, TypeId::NULL);
    converse(engine, client, &[], 80)
}

#[test]
fn the_queen_of_sunrise_starts_holly() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_queen_of_sunrise", 0);
        let talk = ask_to_help(engine, &mut client, nid, START_YES);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "I knew you would!",
            "Don't kill the evil hawthorn trees, they're mine.",
            "You can get a hatchet and tinderbox from the Easter Bunny.",
        ] {
            assert!(talk.said(line), "missing {line:?}; said {:?}", talk.texts);
        }
        assert_eq!(stage(engine, &client), 1, "Holly started");
    });
}

#[test]
fn declining_does_not_start_holly() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_queen_of_sunrise", 0);
        let talk = ask_to_help(engine, &mut client, nid, START_NO);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(stage(engine, &client), 0, "Holly not started");
    });
}

#[test]
fn the_easter_bunny_gives_a_hatchet_and_tinderbox_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_easter_bunny", 1);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Can you give me a hatchet and tinderbox?"],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("You're gonna cut down evil holly trees?"),
            "{:?}",
            talk.texts
        );
        assert_eq!(carried(engine, &client, "bronze_axe"), 1);
        assert_eq!(carried(engine, &client, "tinderbox"), 1);

        talk_to(&mut client, nid);
        let again = converse(
            engine,
            &mut client,
            &["Can you give me a hatchet and tinderbox?"],
            80,
        );
        assert!(
            again.said("You've already got a hatchet."),
            "{:?}",
            again.texts
        );
        assert_eq!(carried(engine, &client, "bronze_axe"), 1);
        assert_eq!(carried(engine, &client, "tinderbox"), 1);
    });
}

#[test]
fn the_leprechaun_explains_evil_trees() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_eviltree_leprechaun", 1);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["What are these evil trees?", "Legs?", "I'm off now."],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("Anything else I can 'elp ya with?"),
            "{:?}",
            talk.texts
        );
        assert!(talk.said("Just look at ya'self"), "{:?}", talk.texts);
    });
}

/// The type of the loc standing on `x`, `z` at level 0, by debugname.
fn loc_name(engine: &Engine, x: u16, z: u16) -> Option<String> {
    let zone = engine.zones.zone(x, 0, z)?;
    let loc = zone
        .locs
        .iter()
        .find(|loc| loc.visible() && loc.is_at(x, z))?;
    engine
        .cache
        .locs
        .get_by_id(loc.id())
        .map(|t| t.debugname.to_string())
}

fn tree_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).expect(name).id
}

/// `easter11_holly_tree_interacted`: bit 24 of varp `easter11_base`.
fn interacted(engine: &Engine, client: &HarnessClient) -> bool {
    let v = engine
        .cache
        .varps
        .get_by_debugname("easter11_base")
        .unwrap()
        .id;
    let base = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    (base >> 24) & 1 == 1
}

/// Runs `n` cycles for a client that stays connected: a keepalive every 50 cycles (the engine
/// drops a player silent for 100), and a touch on `touch` every 300 (it drops one without input
/// for 500).
fn wait(engine: &mut Engine, client: &mut HarnessClient, n: usize, at: (u16, u16), touch: TypeId) {
    for i in 1..=n {
        engine.tick();
        if i % 50 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        if i % 300 == 0 {
            client.op_loc(1, at.0, at.1, touch);
        }
    }
}

fn cycles(engine: &mut Engine, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
}

#[test]
fn an_evil_holly_tree_grows_falls_and_gives_the_fake_year() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _nid) = visitor(engine, "easter11_queen_of_sunrise", 1);
        client.client_cheat("give bronze_axe");
        client.client_cheat("locadd eviltree_sapling_1");
        cycles(engine, 3);
        let (x, z) = HOME;
        assert_eq!(
            loc_name(engine, x, z).as_deref(),
            Some("eviltree_sapling_1")
        );
        engine.harness_telejump(client.pid, x + 4, 0, z);
        cycles(engine, 3);

        // Nurturing starts the three minutes of growth; any interaction counts.
        let sapling = tree_id(engine, "eviltree_sapling_1");
        client.op_loc(1, x, z, sapling);
        cycles(engine, 10);
        assert!(interacted(engine, &client), "nurturing counts");
        assert_eq!(
            loc_name(engine, x, z).as_deref(),
            Some("eviltree_sapling_2")
        );
        wait(engine, &mut client, 300, (x, z), sapling);
        assert_eq!(loc_name(engine, x, z).as_deref(), Some("eviltree_normal"));

        // Chopping starts the seven minutes until it falls.
        let tree = tree_id(engine, "eviltree_normal");
        client.op_loc(1, x, z, tree);
        cycles(engine, 10);
        assert_ne!(
            loc_name(engine, x, z).as_deref(),
            Some("eviltree_normal_dead_f")
        );
        let lvl2 = tree_id(engine, "eviltree_normal_lvl2");
        wait(engine, &mut client, 700, (x, z), lvl2);
        assert_eq!(
            loc_name(engine, x, z).as_deref(),
            Some("eviltree_normal_dead_f")
        );

        // Searching the fallen tree gives the fake Year, once.
        let fallen = tree_id(engine, "eviltree_normal_dead_f");
        client.packets();
        client.op_loc(1, x, z, fallen);
        cycles(engine, 12);
        assert_eq!(carried(engine, &client, "easter11_year_fake"), 1);
        let msgs: Vec<String> = HarnessClient::game_messages(&client.packets())
            .into_iter()
            .map(|m| m.1)
            .collect();
        assert!(
            msgs.iter()
                .any(|m| m.contains("You find the Year in the trunk of the evil holly tree.")),
            "{msgs:?}"
        );
    });
}

#[test]
fn the_queen_takes_the_fake_year_and_the_handover_fails() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_queen_of_sunrise", 1);
        client.client_cheat("give easter11_year_fake");
        cycles(engine, 3);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Right, where's my reward?"], 120);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "You've got the Year! We can do the handover right now.",
            "I am soundly defeated, O Queen of Sunrise. The year is yours.",
            "I don't understand it! This is terrible and awful and bad!",
        ] {
            assert!(talk.said(line), "missing {line:?}; said {:?}", talk.texts);
        }
        assert_eq!(stage(engine, &client), 2, "the cutscene is seen");
        assert_eq!(
            carried(engine, &client, "easter11_year_fake"),
            0,
            "the Year is handed over"
        );

        talk_to(&mut client, nid);
        let again = converse(engine, &mut client, &["Where should I look for it?"], 80);
        assert!(again.unanswered.is_none(), "{:?}", again.unanswered);
        assert!(
            again.said("That must not have been the real Year, or not the whole Year."),
            "{:?}",
            again.texts
        );
        assert!(
            again.said("Maybe you should ask people around here."),
            "{:?}",
            again.texts
        );
    });
}

#[test]
fn the_queen_of_snow_hints_at_the_rocks_water_and_cloud() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_queen_of_snow", 2);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Where should I look for the true Year?"],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "Welcome to the Land of Holly and Hawthorn, noble visitor.",
            "Yes... I suppose you must find the true Year.",
            "Question the rocks; question the water; question the cloud.",
        ] {
            assert!(talk.said(line), "missing {line:?}; said {:?}", talk.texts);
        }
    });
}

fn spirit_gives_key_once(npc: &'static str, key: &'static str, line: &'static str) {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(move |engine| {
        let (mut client, nid) = visitor(engine, npc, 2);
        assert_eq!(carried(engine, &client, key), 0);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Where can I find the true Year?", "Goodbye."],
            160,
        );
        assert!(talk.unanswered.is_none(), "{npc}: {:?}", talk.unanswered);
        assert!(
            talk.said(line),
            "{npc}: missing {line:?}; said {:?}",
            talk.texts
        );
        assert_eq!(carried(engine, &client, key), 1, "{npc} gives its key");

        // Asking again does not hand over a second key.
        talk_to(&mut client, nid);
        converse(
            engine,
            &mut client,
            &["Where can I find the true Year?", "Goodbye."],
            160,
        );
        assert_eq!(carried(engine, &client, key), 1, "{npc} gives only one key");
    });
}

#[test]
fn the_stone_spirit_gives_its_key_once() {
    spirit_gives_key_once("easter11_spirit_stone", "easter11_key_stone", "...be warm.");
}

#[test]
fn the_river_spirit_gives_its_key_once() {
    spirit_gives_key_once(
        "easter11_spirit_river",
        "easter11_key_water",
        "Take this key.",
    );
}

#[test]
fn the_cloud_spirit_gives_its_key_once() {
    spirit_gives_key_once(
        "easter11_spirit_cloud",
        "easter11_key_cloud",
        "It is high in the air!",
    );
}

#[test]
fn the_river_spirit_reminds_a_key_holder() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_spirit_river", 2);
        client.client_cheat("give easter11_key_water");
        cycles(engine, 3);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Where can I find the true Year?", "Goodbye."],
            160,
        );
        assert!(
            talk.said("I gave you my key. You have my key."),
            "{:?}",
            talk.texts
        );
        assert_eq!(carried(engine, &client, "easter11_key_water"), 1);
    });
}

#[test]
fn the_spirits_do_not_ask_about_the_year_before_holly_starts() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_spirit_stone", 0);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Where can I find the true Year?"],
            60,
        );
        let options = talk.unanswered.expect("the menu has no such option");
        assert!(
            !options.iter().any(|o| o.contains("true Year")),
            "{options:?}"
        );
        assert_eq!(carried(engine, &client, "easter11_key_stone"), 0);
    });
}

/// Where the Land of Holly's NPCs stand (content/647/maps/n24_70, n24_71, n25_70, n27_71: the
/// tiles are our choice beside the maps' landmarks, no source gives them).
const SPAWNS: [(&str, u16, u16); 12] = [
    ("easter11_snowman", 1557, 4509),
    ("easter11_jack_frost", 1587, 4533),
    ("easter11_queen_of_snow", 1590, 4533),
    ("easter11_antipodean_squirrel", 1592, 4522),
    ("easter11_queen_of_sunrise", 1594, 4522),
    ("easter11_easter_bunny", 1596, 4520),
    ("easter11_eviltree_leprechaun", 1599, 4533),
    ("easter11_snow_imp", 1609, 4506),
    ("easter11_spirit_stone", 1609, 4537),
    ("easter11_spirit_river", 1619, 4503),
    ("easter11_spirit_cloud", 1576, 4548),
    ("easter11_queen_of_snow_hiding", 1761, 4578),
];

#[test]
fn the_land_of_holly_is_populated() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, x, z) in SPAWNS {
            let ty = engine.cache.npcs.get_by_debugname(name).expect("npc").id;
            let there = engine.npc_list.npcs.iter().flatten().any(|n| {
                n.npc.uid.id() == ty && n.npc.pathing.coord.x() == x && n.npc.pathing.coord.z() == z
            });
            assert!(there, "{name} is spawned at {x},{z}");
        }
    });
}

#[test]
fn completing_holly_gives_the_crown_and_the_emote() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "easter11_queen_of_sunrise", 50);
        let qp = varp(engine, &client, "qp");
        client.client_cheat("~easter11_holly_complete");
        cycles(engine, 6);
        let packets = client.packets();
        assert_eq!(stage(engine, &client), 60, "Holly complete");
        assert_eq!(carried(engine, &client, "easter11_sunbeam_crown"), 1);
        assert_eq!(varp(engine, &client, "qp"), qp, "no quest points");
        assert_eq!(earned_crown(engine, &client), 1, "Invoke Spring unlocked");
        assert_eq!(
            charges(engine, &client),
            2,
            "the crown starts with 2 charges"
        );
        let texts: Vec<String> = rs_test::server::settexts(&packets)
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        for line in [
            "You have completed Holly.",
            "A sunbeam crown",
            "Invoke Spring emote",
            "Members can speak to the",
            "Queen of Snow to earn an",
            "icicle crown.",
        ] {
            assert!(
                texts.iter().any(|t| t.contains(line)),
                "{line:?} on the scroll: {texts:?}"
            );
        }
        assert!(
            rs_test::server::messages(&packets)
                .iter()
                .any(|m| m.2 == "Congratulations! You have completed Holly."),
            "completion message"
        );
    });
}

/// The quest list reads `easter11_miniquest` itself (cache quest 189: masterquestvarpbit
/// easter11_miniquest, 1 to 60): not started at 0, started (yellow) at 1 to 59, done (green) at
/// 60. Quest 189 has no row in enum_2252, so there is nothing for the server to colour; the
/// handover's stage is the one the list shows.
#[test]
fn the_quest_list_state_follows_the_start_and_the_first_cutscene() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_queen_of_sunrise", 0);
        assert_eq!(stage(engine, &client), 0, "list: not started");
        ask_to_help(engine, &mut client, nid, START_YES);
        assert_eq!(stage(engine, &client), 1, "list: started");
        assert_eq!(earned_crown(engine, &client), 0, "no crown yet");

        client.client_cheat("give easter11_year_fake");
        cycles(engine, 3);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Should something have happened there?"],
            120,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "You've got the Year! We can do the handover right now.",
            "Snowie!",
            "I am soundly defeated, O Queen of Sunrise. The year is yours.",
            "Thanks, Snowie! It was fun!",
            "Stones, shoulder this cold globe; turn it to me.",
            "Cloud, cast your vital rain on this grey ground",
            "All spirits, join my alchemy, and sing This leaden winter into golden spring!",
            "Should something have happened there?",
            "I don't understand it! This is terrible and awful and bad!",
            "Okay, okay, okay, don't panic. Don't panic, Sunny...",
        ] {
            assert!(talk.said(line), "missing {line:?}; said {:?}", talk.texts);
        }
        assert_eq!(
            stage(engine, &client),
            2,
            "list: still started after the handover"
        );
        assert_eq!(carried(engine, &client, "easter11_year_fake"), 0);
        assert_eq!(carried(engine, &client, "easter11_year_real"), 0);
    });
}

/// Uses the obj in `slot` on the loc `loc` standing at `(lx, lz)`; the game messages that follow.
fn use_key(
    engine: &mut Engine,
    client: &mut HarnessClient,
    slot: u16,
    key: &str,
    loc: &str,
    (lx, lz): (u16, u16),
) -> Vec<String> {
    let obj = engine.cache.objs.get_by_debugname(key).unwrap().id;
    let loc = engine.cache.locs.get_by_debugname(loc).unwrap().id;
    client.packets();
    client.op_loc_t(lx, lz, loc, rs_test::names::BACKPACK, slot, obj);
    let mut said = Vec::new();
    for _ in 0..40 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn stand_at(engine: &mut Engine, client: &HarnessClient, x: u16, z: u16) {
    engine.harness_telejump(client.pid, x, 0, z);
    for _ in 0..3 {
        engine.tick();
    }
}

#[test]
fn the_three_keys_open_the_rocks_the_pool_and_the_steam_cloud() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "easter11_queen_of_snow", 2);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for (slot, key) in [
            (0, "easter11_key_stone"),
            (1, "easter11_key_water"),
            (2, "easter11_key_cloud"),
        ] {
            let obj = engine.cache.objs.get_by_debugname(key).unwrap().id;
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&inv)
                .unwrap()
                .set(slot, obj, 1);
        }
        let rocks = (1552, 4494);
        let pool = (1619, 4568);
        let cloud = (1687, 4579);

        // Searching the rocks.
        stand_at(engine, &client, 1551, 4495);
        let rock = engine
            .cache
            .locs
            .get_by_debugname("easter11_door_rock_multi")
            .unwrap()
            .id;
        client.packets();
        client.op_loc(1, rocks.0, rocks.1, rock);
        let mut said = Vec::new();
        for _ in 0..20 {
            engine.tick();
            said.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(
            said.iter()
                .any(|t| t.contains("Water is flowing around this rock")),
            "search; said {said:?}"
        );

        // The wrong key, and the keys out of order, change nothing.
        let said = use_key(
            engine,
            &mut client,
            1,
            "easter11_key_water",
            "easter11_door_rock_multi",
            rocks,
        );
        assert!(
            said.iter()
                .any(|t| t.contains("That key doesn't work. Perhaps a different one would.")),
            "water key on rocks; said {said:?}"
        );
        let said = use_key(
            engine,
            &mut client,
            2,
            "easter11_key_cloud",
            "easter11_door_rock_multi",
            rocks,
        );
        assert!(
            said.iter()
                .any(|t| t.contains("That key doesn't work. Perhaps a different one would.")),
            "cloud key on rocks; said {said:?}"
        );
        assert_eq!(stage(engine, &client), 2);
        stand_at(engine, &client, 1618, 4570);
        use_key(
            engine,
            &mut client,
            1,
            "easter11_key_water",
            "easter11_door_water_multi",
            pool,
        );
        assert_eq!(
            stage(engine, &client),
            2,
            "the pool needs the rocks open first"
        );

        // Stone key on the rocks: stage 30.
        stand_at(engine, &client, 1551, 4495);
        let said = use_key(
            engine,
            &mut client,
            0,
            "easter11_key_stone",
            "easter11_door_rock_multi",
            rocks,
        );
        assert!(
            said.iter()
                .any(|t| t.contains("You use the key and the stone disappears.")),
            "stone key; said {said:?}"
        );
        assert_eq!(stage(engine, &client), 30);
        assert_eq!(carried(engine, &client, "easter11_key_stone"), 0, "used up");

        // Water key on the pool: stage 31.
        stand_at(engine, &client, 1618, 4570);
        let said = use_key(
            engine,
            &mut client,
            1,
            "easter11_key_water",
            "easter11_door_water_multi",
            pool,
        );
        assert!(
            said.iter()
                .any(|t| t.contains("You use the key and the water drains away.")),
            "water key; said {said:?}"
        );
        assert_eq!(stage(engine, &client), 31);
        assert_eq!(carried(engine, &client, "easter11_key_water"), 0, "used up");

        // Cloud key on the steam cloud: stage 32 and the ice cave (map square 27_71).
        stand_at(engine, &client, 1686, 4580);
        let said = use_key(
            engine,
            &mut client,
            2,
            "easter11_key_cloud",
            "easter11_door_cloud_multi",
            cloud,
        );
        assert!(
            said.iter().any(|t| t
                .contains("You use the key and the cloud carries you up a chimney in the rock.")),
            "cloud key; said {said:?}"
        );
        assert_eq!(stage(engine, &client), 32);
        assert_eq!(carried(engine, &client, "easter11_key_cloud"), 0, "used up");
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(
            (c.x() >> 6, c.z() >> 6) == (27, 71),
            "in the ice cave, at {}, {}",
            c.x(),
            c.z()
        );
    });
}

/// The Queen of Snow in the ice cave (tr21 608-743): the tree to "I could help you appreciate
/// spring" (40 then 50), sculpting with a hammer and chisel (the sculpture varbit and 51), and
/// her cutscene (52).
#[test]
fn the_queen_of_snow_in_the_ice_cave_is_found_helped_and_shown_a_sculpture() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "easter11_queen_of_snow_hiding", 32);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "What are you doing here?",
                "You stole the Year!",
                "What do you mean, dark and empty?",
                "You mean you can't see anything except the winter?",
                "Perhaps I could help you to appreciate spring.",
            ],
            400,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "You found me.",
            "I'm sitting.",
            "I did not steal it. I didn't...",
            "Without ice and snow, what is there?",
            "That would help. If I could just see why spring is beautiful, I would feel able to let go of the Year.",
            "But for me to see it, you'd have to make something out of ice.",
        ] {
            assert!(talk.said(line), "missing {line:?}; said {:?}", talk.texts);
        }
        assert_eq!(stage(engine, &client), 50, "the offer is made");

        // Talking again before there is a sculpture.
        talk_to(&mut client, nid);
        let again = converse(engine, &mut client, &[], 60);
        assert!(
            again.said("You said you would make something to show me spring."),
            "{:?}",
            again.texts
        );

        // The block needs both tools.
        let block = (1756u16, 4573u16);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let hammer = engine.cache.objs.get_by_debugname("hammer").unwrap().id;
        let chisel = engine.cache.objs.get_by_debugname("chisel").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, hammer, 1);
        stand_at(engine, &client, block.0 - 1, block.1);
        use_key(
            engine,
            &mut client,
            0,
            "hammer",
            "easter11_ice_sculpture_multi",
            block,
        );
        assert_eq!(stage(engine, &client), 50, "no chisel, no sculpture");
        assert_eq!(sculpture(engine, &client), 0, "no chisel, no sculpture");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(1, chisel, 1);

        // A stag.
        let loc = engine
            .cache
            .locs
            .get_by_debugname("easter11_ice_sculpture_multi")
            .unwrap()
            .id;
        client.packets();
        client.op_loc_t(block.0, block.1, loc, rs_test::names::BACKPACK, 0, hammer);
        let carve = converse(
            engine,
            &mut client,
            &["The Easter Bunny bringing eggs."],
            80,
        );
        assert!(carve.unanswered.is_none(), "{:?}", carve.unanswered);
        assert!(
            carve.said("What are you going to carve?"),
            "{:?}",
            carve.texts
        );
        assert_eq!(stage(engine, &client), 51, "the sculpture is made");
        assert_eq!(sculpture(engine, &client), 3, "the Easter Bunny");

        // The Queen's cutscene (the npc stands by Lumbridge here: go back to it).
        stand_at(engine, &client, HOME.0, HOME.1);
        talk_to(&mut client, nid);
        let mut scene = converse(engine, &mut client, &["Does this help?"], 200);
        assert!(scene.unanswered.is_none(), "{:?}", scene.unanswered);
        // The fade to black ends the first read; the rest follows it.
        for _ in 0..3 {
            let more = converse(engine, &mut client, &[], 12);
            scene.texts.extend(more.texts);
        }
        for line in [
            "Yes. Yes, I think I can let go now.",
            "I've held on for longer than I should have, but still...this seems to be happening so quickly.",
            "I'm ready to let go.",
        ] {
            assert!(scene.said(line), "missing {line:?}; said {:?}", scene.texts);
        }
        assert_eq!(stage(engine, &client), 52, "the cutscene is seen");
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z()), (1593, 4522), "back at the Season Tree");
    });
}

/// `easter11_sculpture`: bits 29-31 of varp `easter11_base` (varpbit 9203).
fn sculpture(engine: &Engine, client: &HarnessClient) -> i32 {
    (varp(engine, client, "easter11_base") >> 29) & 7
}

/// Reads a talk through, across the fades that end one read of the dialogue.
fn scene(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    options: &[&'static str],
) -> Vec<String> {
    talk_to(client, nid);
    let talk = converse(engine, client, options, 200);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    let mut texts = talk.texts;
    for _ in 0..6 {
        // A silent client is logged out after 100 ticks.
        client.send(ClientProt::NoTimeout, &[]);
        texts.extend(converse(engine, client, options, 40).texts);
    }
    texts
}

fn assert_said(texts: &[String], lines: &[&str]) {
    // A chat box sets each wrapped line as its own text.
    let joined = texts.join(" ").replace("<br>", " ");
    for line in lines {
        assert!(joined.contains(line), "missing {line:?}; said {texts:?}");
    }
}

/// The true Year to the Queen of Sunrise, both answers (tr21 757-794), completion, the talks
/// after it (795-835), modifying the statue (836-851) and charging the crown at a fallen tree.
#[test]
fn the_true_year_completes_holly_and_the_aftercare_works() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (answer, line) in [
            (
                "It was just lying around in a cave.",
                "It would have been disastrous for spring to be held back.",
            ),
            (
                "The Queen of Snow was hiding it.",
                "I couldn't bring myself to let go.",
            ),
        ] {
            let (mut client, nid) = visitor(engine, "easter11_queen_of_sunrise", 52);
            client.client_cheat("give easter11_year_real");
            cycles(engine, 3);
            let texts = scene(engine, &mut client, nid, &[answer]);
            assert_said(
                &texts,
                &[
                    "You've found it! The real Year!",
                    line,
                    "All spirits, join my alchemy, and sing",
                ],
            );
            // The Queen of Snow speaks once the completion scroll is closed.
            engine.harness_close_modal(client.pid);
            let after = converse(engine, &mut client, &[], 40).texts;
            assert_said(&after, &["Mortal, I have my own task for you."]);
            assert_eq!(stage(engine, &client), 60, "complete");
            assert_eq!(carried(engine, &client, "easter11_year_real"), 0);
            assert_eq!(carried(engine, &client, "easter11_sunbeam_crown"), 1);
            assert_eq!(earned_crown(engine, &client), 1);
            retire(engine, &client);
        }

        let (mut client, nid) = visitor(engine, "easter11_queen_of_sunrise", 60);
        let texts = scene(
            engine,
            &mut client,
            nid,
            &["Has spring arrived properly now?"],
        );
        assert_said(&texts, &["Yes! Everything is shiny and nice."]);
        retire(engine, &client);

        let (mut client, nid) = visitor(engine, "easter11_queen_of_snow", 60);
        let texts = scene(
            engine,
            &mut client,
            nid,
            &["I've changed my mind about the sculpture I made."],
        );
        assert_said(&texts, &["I will always remember the first statue"]);

        // Modifying the statue.
        let (x, z) = (1756u16, 4573u16);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        client.client_cheat("give chisel");
        client.client_cheat("give hammer");
        stand_at(engine, &client, x - 1, z);
        let hammer = engine.cache.objs.get_by_debugname("hammer").unwrap().id;
        let slot = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap()
            .slots
            .iter()
            .position(|s| matches!(s, Some(i) if i.obj == hammer))
            .expect("a hammer") as u16;
        let block = engine
            .cache
            .locs
            .get_by_debugname("easter11_ice_sculpture_multi")
            .unwrap()
            .id;
        client.op_loc_t(x, z, block, rs_test::names::BACKPACK, slot, hammer);
        let carve = converse(engine, &mut client, &["A stag."], 80);
        assert!(carve.unanswered.is_none(), "{:?}", carve.unanswered);
        assert_eq!(sculpture(engine, &client), 1, "the stag");
        assert_eq!(stage(engine, &client), 60);

        // Back up into the ice cave through the steam cloud.
        let cloud = tree_id(engine, "easter11_door_cloud_multi");
        stand_at(engine, &client, 1686, 4580);
        client.op_loc(1, 1687, 4579, cloud);
        cycles(engine, 10);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x() >> 6, c.z() >> 6), (27, 71), "in the ice cave");

        // A searched fallen tree charges the crown, once per tree touched.
        let (tx, tz) = HOME;
        stand_at(engine, &client, tx, tz);
        client.client_cheat("locadd eviltree_sapling_2");
        cycles(engine, 3);
        stand_at(engine, &client, tx + 4, tz);
        let sapling = tree_id(engine, "eviltree_sapling_2");
        client.op_loc(1, tx, tz, sapling);
        cycles(engine, 10);
        assert!(interacted(engine, &client), "the touch counts after Holly");
        stand_at(engine, &client, tx, tz + 8);
        client.client_cheat("locadd eviltree_normal_dead_f");
        cycles(engine, 3);
        stand_at(engine, &client, tx + 4, tz + 8);
        let tz = tz + 8;
        let fallen = tree_id(engine, "eviltree_normal_dead_f");
        let before = charges(engine, &client);
        for _ in 0..2 {
            client.op_loc(1, tx, tz, fallen);
            cycles(engine, 12);
        }
        assert_eq!(charges(engine, &client), before + 2, "2 a tree");

        // 30 is the most it holds.
        set_charges(engine, &client, 29);
        stand_at(engine, &client, tx + 4, tz - 8);
        client.client_cheat("locadd eviltree_sapling_2");
        cycles(engine, 3);
        client.op_loc(1, tx, tz - 8, sapling);
        cycles(engine, 10);
        stand_at(engine, &client, tx + 4, tz);
        client.op_loc(1, tx, tz, fallen);
        cycles(engine, 12);
        assert_eq!(charges(engine, &client), 30, "capped");
    });
}

/// `easter11_sunbeam_crown_charges`: bits 2-9 of varp `easter11_base` (varpbit 9196).
fn charges(engine: &Engine, client: &HarnessClient) -> i32 {
    (varp(engine, client, "easter11_base") >> 2) & 0xff
}

fn set_base_bits(engine: &mut Engine, client: &HarnessClient, shift: u32, mask: i32, value: i32) {
    let v = engine
        .cache
        .varps
        .get_by_debugname("easter11_base")
        .unwrap()
        .id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let base = player.vars.get(v.g2()).as_int();
    let base = (base & !(mask << shift)) | (value << shift);
    player.vars.set(v.g2(), VarValue::Int(base));
}

fn set_charges(engine: &mut Engine, client: &HarnessClient, value: i32) {
    set_base_bits(engine, client, 2, 0xff, value);
}

/// A key that has been used on its door is not handed out again.
#[test]
fn the_spirits_give_no_second_key_once_it_is_used() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (npc, key, used) in [
            ("easter11_spirit_stone", "easter11_key_stone", 30),
            ("easter11_spirit_river", "easter11_key_water", 31),
            ("easter11_spirit_cloud", "easter11_key_cloud", 32),
        ] {
            let (mut client, nid) = visitor(engine, npc, used);
            talk_to(&mut client, nid);
            let talk = converse(
                engine,
                &mut client,
                &["Where can I find the true Year?", "Goodbye."],
                160,
            );
            assert!(talk.unanswered.is_none(), "{npc}: {:?}", talk.unanswered);
            assert_eq!(carried(engine, &client, key), 0, "{npc}");
            assert!(!talk.said("Take this key."), "{:?}", talk.texts);
            retire(engine, &client);
        }
    });
}

/// The members line on the scroll is for a player who has not finished Hawthorn
/// (`easter11_miniquest_members`, varpbit 9201, 3 when complete).
#[test]
fn the_scroll_drops_the_members_line_once_hawthorn_is_complete() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "easter11_queen_of_sunrise", 50);
        set_base_bits(engine, &client, 26, 3, 3);
        client.packets();
        client.client_cheat("~easter11_holly_complete");
        cycles(engine, 6);
        let texts: Vec<String> = rs_test::server::settexts(&client.packets())
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        assert!(
            texts.iter().any(|t| t.contains("Invoke Spring emote")),
            "{texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("Queen of Snow to earn an")),
            "{texts:?}"
        );
    });
}

/// The hammer and chisel lie in the ice room for the player to pick up.
#[test]
fn the_ice_room_has_a_hammer_and_a_chisel_on_the_floor() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "easter11_queen_of_sunrise", 40);
        for (name, x, z) in [("hammer", 1765u16, 4581u16), ("chisel", 1765, 4580)] {
            let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
            stand_at(engine, &client, x - 1, z);
            client.op_obj(3, x, z, obj);
            cycles(engine, 6);
            assert_eq!(carried(engine, &client, name), 1, "{name} picked up");
        }
    });
}

/// The tree's messages, read on screen in the 2011 recordings.
#[test]
fn the_evil_holly_tree_says_what_2011_said() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "easter11_queen_of_sunrise", 1);
        client.client_cheat("locadd eviltree_sapling_1");
        cycles(engine, 3);
        let (x, z) = HOME;
        engine.harness_telejump(client.pid, x + 4, 0, z);
        cycles(engine, 3);
        let sapling = tree_id(engine, "eviltree_sapling_1");
        client.packets();
        client.op_loc(2, x, z, sapling);
        let inspected = messages(engine, &mut client, 10);
        assert!(
            inspected.contains(&"This sapling will grow into an evil holly tree.".to_string()),
            "{inspected:?}"
        );
        client.op_loc(1, x, z, sapling);
        let nurtured = messages(engine, &mut client, 10);
        assert!(
            nurtured.contains(&"You begin tending to the sapling.".to_string()),
            "{nurtured:?}"
        );
        let mut grown = Vec::new();
        for _ in 0..7 {
            client.send(ClientProt::NoTimeout, &[]);
            grown.extend(messages(engine, &mut client, 45));
        }
        assert!(
            grown.contains(
                &"You dive out of the way as the sapling suddenly grows larger.".to_string()
            ),
            "{grown:?}"
        );
        let tree = tree_id(engine, "eviltree_normal");
        client.packets();
        op_loc3(&mut client, x, z, tree.g2());
        let texts = converse(engine, &mut client, &[], 20).texts;
        assert_said(
            &texts,
            &["There are no Woodcutting or Firemaking requirements to interact with it"],
        );
    });
}

/// OPLOC3 as 647's client sends it (the harness's `op_loc` covers options 1 and 2 only).
fn op_loc3(client: &mut HarnessClient, x: u16, z: u16, loc: u16) {
    let mut buf = rs_io::Packet::new(7);
    buf.p2_alt2(x);
    buf.p1_alt3(0);
    buf.p2_alt1(z);
    buf.p2(loc);
    client.send(ClientProt::OpLoc3, &buf.data[..7]);
}

fn messages(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}
