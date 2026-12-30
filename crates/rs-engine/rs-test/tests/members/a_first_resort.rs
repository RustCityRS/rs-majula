//! As a First Resort... at 647 (`quests/quest_a_first_resort`). Dialogue and journal are from
//! youtube H5bwrsnotqU (2009-02-09); Tess's later greeting from SeScHFmuPX0 (2008-02-03).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BANK: u16 = 762;
/// `^questlist_a_first_resort`: struct_643's param_847.
const ROW: u16 = 132;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
const HUNTER: usize = 21;
/// `%zogre = ^zogre_complete`, the low bits of `zombie_ogre`.
const ZOGRE_COMPLETE: i32 = 14;
/// Oo'glog's two bank booths stand at x 2555, the bankers west of them.
const BOOTH: (u16, u16) = (2555, 2837);
const STARTED: i32 = 1;
const AGREED: i32 = 10;

const TESS_CHOICES: &[&str] = &["What exactly", "So, about", "Can I help", "Bye"];
const BALNEA_CHOICES: &[&str] = &[
    "Um, yes",
    "What's the problem",
    "Okay, I'll bite",
    "But of course",
    "Shame on you",
    "Well, why not",
    "Sure thing",
];

fn varp(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .varps
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "afr_base") & 1023
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, zogre: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    if zogre {
        set_var(engine, &client, "zombie_ogre", ZOGRE_COMPLETE);
    }
    client
}

/// The Oo'glog spawn of that npc (the maps repeat the camp in square 40_86).
fn npc(engine: &Engine, name: &str) -> Nid {
    let want = *engine.cache.npcs.debugnames.get(name).expect("npc");
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.z() < 3000)
        .unwrap_or_else(|| panic!("{name} is spawned"))
        .npc
        .uid
        .nid()
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let nid = npc(engine, name);
    world::meet(engine, client.pid, nid);
    settle(engine, client, 2);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "{line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn bank_open(engine: &Engine, client: &HarnessClient) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(BANK)
}

/// Uses a booth from the customers' side.
fn booth(engine: &mut Engine, client: &mut HarnessClient, op: u8) -> bool {
    let loc = *engine
        .cache
        .locs
        .debugnames
        .get("afr_bankbooth")
        .expect("loc");
    engine.harness_telejump(client.pid, BOOTH.0 + 1, 0, BOOTH.1);
    settle(engine, client, 2);
    client.op_loc(op, BOOTH.0, BOOTH.1, loc);
    settle(engine, client, 4);
    bank_open(engine, client)
}

/// Banks with the ogress across the counter.
fn banker(engine: &mut Engine, client: &mut HarnessClient) -> bool {
    let nid = npc(engine, "afr_ogress_banker2");
    world::hold(engine, nid);
    engine.harness_telejump(client.pid, BOOTH.0 + 1, 0, BOOTH.1);
    settle(engine, client, 2);
    client.op_npc(3, nid);
    settle(engine, client, 4);
    bank_open(engine, client)
}

/// The quest list row's journal, raw: the colour tags are kept.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    client.if_button(1, com("questlist_v4:quests"), ROW, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    texts
}

fn plain(texts: &[String]) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in texts.join(" ").chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out
}

fn struck(texts: &[String], needle: &str) -> bool {
    let line = texts
        .iter()
        .find(|t| plain(std::slice::from_ref(t)).contains(needle))
        .unwrap_or_else(|| panic!("no journal line {needle:?}: {texts:?}"));
    line.contains("<str>")
}

#[test]
fn a_first_resort_journal_lists_the_requirements_and_strikes_the_met_ones() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afr_journal", false);
        let texts = journal(engine, &mut client);
        let all = plain(&texts);
        for line in [
            "As a First Resort...",
            "I can start this quest by speaking to Chief Tess, the chief",
            "To start this quest, I need to complete:",
            "To complete this quest I need:",
        ] {
            assert!(all.contains(line), "{line:?}: {all}");
        }
        for line in [
            "Zogre Flesh Eaters",
            "Level 48 Hunter",
            "Level 51 Firemaking",
            "Level 58 Woodcutting",
        ] {
            assert!(!struck(&texts, line), "{line} is not met: {texts:?}");
        }

        let mut client = login(engine, "afr_journal_met", true);
        let player = engine.harness_player_mut(client.pid).unwrap();
        for (stat, level) in [(HUNTER, 48), (FIREMAKING, 51), (WOODCUTTING, 58)] {
            player.stats.levels[stat] = level;
            player.stats.base_levels[stat] = level;
        }
        let texts = journal(engine, &mut client);
        for line in [
            "Zogre Flesh Eaters",
            "Level 48 Hunter",
            "Level 51 Firemaking",
            "Level 58 Woodcutting",
        ] {
            assert!(struck(&texts, line), "{line} is met: {texts:?}");
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn a_first_resort_starts_with_chief_tess_and_balnea_opens_the_bank() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afr_start", true);
        let tess = talk(engine, &mut client, "afr_ogress_chief", TESS_CHOICES);
        says(
            &tess,
            &[
                "What you want, skinny creature? We not open yet.",
                "What did she want?",
                "Uh, when you put it dat way, it sound less good.",
                "Can you go talk to bossy lady at de bank - see what she want?",
                "I'd be happy to.",
            ],
        );
        assert_eq!(stage(engine, &client), STARTED);
        assert!(!booth(engine, &mut client, 2), "no bank before Balnea");

        let again = talk(engine, &mut client, "afr_ogress_chief", &[]);
        says(&again, &["Hello, again, human. What you want now?"]);

        let balnea = talk(
            engine,
            &mut client,
            "afr_balnea_final_graphics",
            BALNEA_CHOICES,
        );
        says(
            &balnea,
            &[
                "I've just been talking to Chief Tess.",
                "Can we have a quick mindstorm together?",
                "I took a holiday!",
                "Don't you feel bad about exploiting these ogres",
                "Feel free to use the bank",
                "Um, not quite that either.",
                "Oh, it's sounding better and better.",
                "can you go talk to Chargurr",
                "the ball's now in your court.",
            ],
        );
        assert_eq!(stage(engine, &client), AGREED);
        assert!(struck(
            &journal(engine, &mut client),
            "speaking to Chief Tess"
        ));
        for op in [1, 2] {
            let mut client = login(engine, "afr_booth", true);
            set_var(engine, &client, "afr_base", AGREED);
            assert!(booth(engine, &mut client, op), "booth op {op} opens");
        }
        let mut client = login(engine, "afr_banker", true);
        set_var(engine, &client, "afr_base", AGREED);
        assert!(banker(engine, &mut client), "the banker's Bank opens");
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn a_first_resort_keeps_the_bank_shut_until_balnea_is_helped() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // Without Zogre Flesh Eaters the quest does not start.
        let mut client = login(engine, "afr_noreq", false);
        talk(engine, &mut client, "afr_ogress_chief", TESS_CHOICES);
        assert_eq!(stage(engine, &client), 0);
        talk(
            engine,
            &mut client,
            "afr_balnea_final_graphics",
            BALNEA_CHOICES,
        );
        assert_eq!(stage(engine, &client), 0);

        // Nor from Balnea before Chief Tess.
        let mut client = login(engine, "afr_notess", true);
        talk(
            engine,
            &mut client,
            "afr_balnea_final_graphics",
            BALNEA_CHOICES,
        );
        assert_eq!(stage(engine, &client), 0);

        for op in [1, 2] {
            assert!(!booth(engine, &mut client, op), "booth op {op} is shut");
        }
        assert!(!banker(engine, &mut client), "the banker does not bank");
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn a_first_resort_is_worth_one_quest_point() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut points = |name: &str, stage: i32| {
            let mut client = login(engine, name, false);
            set_var(engine, &client, "afr_base", stage);
            client.client_cheat("~quest_complete2");
            settle(engine, &mut client, 3);
            var(engine, &client, "qp")
        };
        let without = points("afr_qp0", AGREED);
        assert_eq!(points("afr_qp1", 200) - without, 1);
    });
}

const SPEARS: &[&str] = &["bronze_spear", "iron_spear", "bronze_spear", "iron_spear"];

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).expect(name).id
}

fn pack(engine: &mut Engine, client: &HarnessClient, objs: &[&str]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<TypeId> = objs.iter().map(|o| obj(engine, o)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    let pack = player.invs.get_mut(&inv).unwrap();
    pack.clear();
    for (slot, id) in (0..).zip(ids) {
        pack.set(slot, id, 1);
    }
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(id)
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    let pack = player.invs.get(&inv).unwrap();
    (0..28u16)
        .find(|&i| pack.get(i).is_some_and(|o| o.obj == id))
        .unwrap_or_else(|| panic!("no {name} in the pack"))
}

/// The Oo'glog copy of that loc.
fn place(engine: &Engine, name: &str) -> (u16, u16) {
    let id = loc(engine, name);
    (2480..2660u16)
        .flat_map(|x| (2780..2920u16).map(move |z| (x, z)))
        .find(|&(x, z)| engine.zones.loc_at(x, 0, z, id).is_some())
        .unwrap_or_else(|| panic!("{name} is placed"))
}

fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut messages = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        for (_, m) in HarnessClient::game_messages(&client.packets()) {
            messages.push(m);
        }
    }
    messages
}

fn use_on(engine: &mut Engine, client: &mut HarnessClient, name: &str, on: &str) -> Vec<String> {
    let (x, z) = place(engine, on);
    engine.harness_telejump(client.pid, x - 1, 0, z);
    settle(engine, client, 2);
    let (id, slot, held) = (
        loc(engine, on),
        slot_of(engine, client, name),
        obj(engine, name),
    );
    client.op_loc_t(x, z, id, rs_test::names::BACKPACK, slot, held);
    run(engine, client, 14)
}

fn varbits(engine: &Engine, client: &HarnessClient) -> (i32, i32) {
    let extra = var(engine, client, "afr_extra");
    ((extra >> 19) & 3, (extra >> 17) & 3)
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

fn level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u8) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[stat] = level;
    player.stats.base_levels[stat] = level;
}

#[test]
fn a_first_resort_fits_out_the_kitchen_hotel_and_salon() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afr_fitout", true);
        let c = &mut client;
        level(engine, c, FIREMAKING, 51);
        set_var(engine, c, "afr_base", AGREED);
        let t = talk(engine, c, "afr_ogress_chef_before", &["I think I could"]);
        says(
            &t,
            &[
                "You see dis fire?",
                "8 achey tree logs and 10 eucalyptus logs?",
            ],
        );
        assert_eq!(stage(engine, c), 20);

        // Short of logs, the pit takes nothing.
        pack(engine, c, &["achey_tree_logs"]);
        use_on(engine, c, "achey_tree_logs", "afr_chompey_fire_multi");
        assert_eq!(held(engine, c, "achey_tree_logs"), 1);
        assert_eq!(varbits(engine, c), (0, 0));

        let mut logs = vec!["achey_tree_logs"; 8];
        logs.extend(["eucalyptus_logs"; 10]);
        pack(engine, c, &logs);
        let t = talk(engine, c, "afr_ogress_chef_before", &[]);
        says(
            &t,
            &["I've brought the logs you need.", "put dem right dere"],
        );
        use_on(engine, c, "achey_tree_logs", "afr_chompey_fire_multi");
        assert_eq!(held(engine, c, "achey_tree_logs"), 0);
        assert_eq!(held(engine, c, "eucalyptus_logs"), 0);
        assert_eq!(varbits(engine, c), (1, 0));

        let t = talk(engine, c, "afr_ogress_chef_before", &["Fine, I'll get"]);
        says(
            &t,
            &["Dis wood make nice, big fire.", "Bring me 4 spears, den."],
        );
        assert_eq!(stage(engine, c), 30);
        pack(engine, c, SPEARS);
        let t = talk(engine, c, "afr_ogress_chef_before", &["Yes, I'd like"]);
        says(&t, &["put dem right up in big trees"]);
        use_on(engine, c, "iron_spear", "afr_chompey_cooking_multi");
        assert_eq!(
            held(engine, c, "iron_spear") + held(engine, c, "bronze_spear"),
            0
        );
        assert_eq!(varbits(engine, c), (1, 1));

        let t = talk(engine, c, "afr_ogress_chef_before", &["But of course"]);
        says(&t, &["Me wants 2 chompies, den."]);
        assert_eq!(stage(engine, c), 40);
        pack(engine, c, &["raw_chompy", "raw_chompy"]);
        let t = talk(engine, c, "afr_ogress_chef_before", &[]);
        says(&t, &["Shall I put 'em up for you?"]);
        use_on(engine, c, "raw_chompy", "afr_chompey_cooking_multi");
        assert_eq!(held(engine, c, "raw_chompy"), 0);
        assert_eq!(varbits(engine, c), (1, 2));

        let t = talk(engine, c, "afr_ogress_chef_before", &[]);
        says(&t, &["All you need do now is start de fire"]);
        assert_eq!(stage(engine, c), 50);
        pack(engine, c, &["tinderbox"]);
        let before = xp(engine, c, FIREMAKING);
        let messages = use_on(engine, c, "tinderbox", "afr_chompey_fire_multi");
        assert!(
            messages
                .iter()
                .any(|m| m == "The fire catches and the logs begin to burn."),
            "{messages:?}"
        );
        assert_eq!(varbits(engine, c), (2, 3));
        assert_eq!(xp(engine, c, FIREMAKING) - before, 5000);
        let t = talk(engine, c, "afr_ogress_chef_before", &[]);
        says(&t, &["The fire's all lit and ready to go."]);
        assert_eq!(stage(engine, c), 60);

        let t = talk(engine, c, "afr_balnea_final_graphics", &["Right-ho"]);
        says(
            &t,
            &["The cooking fire is lit", "Snurgh. Her name is Snurgh."],
        );
        assert_eq!(stage(engine, c), 70);

        let t = talk(engine, c, "afr_ogress_hotel", &["Sure, I'll bring"]);
        says(&t, &["Need stripy fluffsies from waggy-tail birdy."]);
        assert_eq!(stage(engine, c), 80);
        pack(engine, c, &["hunting_stripy_bird_feather"; 8]);
        let t = talk(engine, c, "afr_ogress_hotel", &[]);
        says(&t, &["I go make de pillows"]);
        assert_eq!(held(engine, c, "hunting_stripy_bird_feather"), 0);
        assert_eq!(stage(engine, c), 90);
        let t = talk(engine, c, "afr_ogress_hotel", &[]);
        says(&t, &["Does human want de leftover steaks?"]);

        let t = talk(
            engine,
            c,
            "afr_balnea_final_graphics",
            &["You're going to ask", "Yeah, sure"],
        );
        says(&t, &["You'll need to talk to Kringk"]);
        assert_eq!(stage(engine, c), 100);

        let t = talk(engine, c, "afr_ogress_hairdresser", &["Why, sure"]);
        says(
            &t,
            &[
                "How I do hair wiv no tools?",
                "4 wolf bones and 8 spined larupia furs",
            ],
        );
        assert_eq!(stage(engine, c), 110);
        let mut goods = vec!["wolf_bones"; 4];
        goods.extend(["hunting_fur_jaguar_perfect"; 5]);
        goods.extend(["hunting_fur_jaguar_shabby"; 3]);
        pack(engine, c, &goods);
        let t = talk(engine, c, "afr_ogress_hairdresser", &["You sure can!"]);
        says(&t, &["Thank you much, little creature."]);
        assert_eq!(held(engine, c, "wolf_bones"), 0);
        assert_eq!(held(engine, c, "hunting_fur_jaguar_perfect"), 0);
        assert_eq!(held(engine, c, "hunting_fur_jaguar_shabby"), 0);
        assert_eq!(stage(engine, c), 120);

        let t = talk(engine, c, "afr_balnea_final_graphics", &[]);
        says(&t, &["one-on-one mindshare with Seegud"]);
        assert_eq!(stage(engine, c), 130);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn a_first_resort_eucalyptus_is_cut_at_58_and_burns() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afr_eucalyptus", false);
        let c = &mut client;
        let tree = "afr_eucalyptus_tree_2x2";
        let (x, z) = place(engine, tree);
        let id = loc(engine, tree);
        level(engine, c, WOODCUTTING, 57);
        pack(engine, c, &["rune_axe"]);
        engine.harness_telejump(c.pid, x - 1, 0, z);
        settle(engine, c, 2);
        c.op_loc(1, x, z, id);
        run(engine, c, 20);
        assert_eq!(held(engine, c, "eucalyptus_logs"), 0);

        level(engine, c, WOODCUTTING, 58);
        let before = xp(engine, c, WOODCUTTING);
        for _ in 0..40 {
            if held(engine, c, "eucalyptus_logs") > 0 {
                break;
            }
            c.op_loc(1, x, z, id);
            run(engine, c, 10);
        }
        let logs = held(engine, c, "eucalyptus_logs");
        assert!(logs > 0, "no logs");
        assert_eq!(xp(engine, c, WOODCUTTING) - before, 1650 * logs as i32);

        level(engine, c, FIREMAKING, 99);
        engine.harness_telejump(c.pid, x - 4, 0, z - 4);
        pack(engine, c, &["tinderbox", "eucalyptus_logs"]);
        settle(engine, c, 2);
        let before = xp(engine, c, FIREMAKING);
        let (tinder, log) = (obj(engine, "tinderbox"), obj(engine, "eucalyptus_logs"));
        let (a, b) = (
            slot_of(engine, c, "eucalyptus_logs"),
            slot_of(engine, c, "tinderbox"),
        );
        c.if_button_t(
            rs_test::names::BACKPACK,
            a,
            log,
            rs_test::names::BACKPACK,
            b,
            tinder,
        );
        run(engine, c, 60);
        assert_eq!(xp(engine, c, FIREMAKING) - before, 1935);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

const PLANTS: [&str; 5] = [
    "afr_fever_grass",
    "afr_primweed",
    "afr_tansymum",
    "afr_stinkbloom",
    "afr_lavender",
];
/// The plant each stone colour (green, red, yellow, orange, purple) stands for,
/// by `%afr_insect_puzzle_setting`. STAND-IN: the script's own eight mappings.
const SETTINGS: [[usize; 5]; 8] = [
    [1, 2, 3, 4, 0],
    [4, 0, 1, 2, 3],
    [2, 3, 4, 0, 1],
    [3, 4, 0, 1, 2],
    [1, 3, 4, 2, 0],
    [2, 4, 1, 0, 3],
    [3, 0, 1, 4, 2],
    [4, 2, 3, 0, 1],
];
/// The stone colours of the mud, sulphur, copper, salt and thermal piles (pits 1 to 5).
const PILES: [&[usize]; 5] = [&[2, 1], &[4, 0], &[4, 1, 3], &[0, 1], &[2]];

fn pit_state(engine: &Engine, client: &HarnessClient, pit: usize) -> i32 {
    (var(engine, client, "afr_extra") >> (19 + 2 * pit)) & 3
}

/// Uses the tinderbox on that pit and reads whatever follows.
fn light(engine: &mut Engine, client: &mut HarnessClient, pit: &str) -> Conversation {
    let (x, z) = place(engine, pit);
    engine.harness_telejump(client.pid, x - 1, 0, z);
    settle(engine, client, 2);
    let (id, slot, tinder) = (
        loc(engine, pit),
        slot_of(engine, client, "tinderbox"),
        obj(engine, "tinderbox"),
    );
    client.op_loc_t(x, z, id, rs_test::names::BACKPACK, slot, tinder);
    converse(engine, client, &[], 40)
}

fn heard(t: &Conversation, line: &str) -> bool {
    t.messages.iter().any(|m| m == line)
}

#[test]
fn a_first_resort_clears_the_insects_from_seeguds_five_pools() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afr_spa", false);
        let c = &mut client;
        let t = talk(engine, c, "afr_ogress_shamen", &[]);
        says(&t, &["When you get old, you understand."]);

        set_var(engine, c, "afr_base", 130);
        let t = talk(engine, c, "afr_ogress_shamen", &[]);
        says(
            &t,
            &[
                "When you see yellow, egg-shaped rock: put in tansymum.",
                "Come back if you forget.",
            ],
        );
        assert_eq!(stage(engine, c), 140);
        let setting = SETTINGS[((var(engine, c, "afr_base") >> 29) & 7) as usize];

        for plant in PLANTS {
            let bush = format!("{plant}_bush");
            let id = loc(engine, &bush);
            let (x, z) = (2430..2660u16)
                .flat_map(|x| (2780..2920u16).map(move |z| (x, z)))
                .find(|&(x, z)| engine.zones.loc_at(x, 0, z, id).is_some())
                .unwrap_or_else(|| panic!("{bush} is placed"));
            pack(engine, c, &[]);
            engine.harness_telejump(c.pid, x - 1, 0, z);
            settle(engine, c, 2);
            c.op_loc(1, x, z, id);
            run(engine, c, 12);
            assert_eq!(held(engine, c, plant), 1, "{bush}");
        }

        let pile = "afr_pile_thermal_pool";
        let desc = engine.cache.locs.get_by_debugname(pile).unwrap().desc.clone();
        assert_eq!(
            desc.as_deref(),
            Some("A pile of long brown and yellow egg-shaped stones.")
        );

        // Seegud's own recipe fails: the children have swapped the stones.
        pack(engine, c, &["eucalyptus_logs", "afr_tansymum", "tinderbox"]);
        let said = use_on(engine, c, "eucalyptus_logs", "afr_pit5");
        assert!(said.iter().any(|m| m == "You place the eucalyptus logs in the fire pit."), "{said:?}");
        let said = use_on(engine, c, "afr_tansymum", "afr_pit5");
        assert!(said.iter().any(|m| m == "You place the tansymum in the fire pit."), "{said:?}");
        assert_eq!(pit_state(engine, c, 1), 0);
        assert_eq!(pit_state(engine, c, 5), 1);
        let (x, z) = place(engine, "afr_pit5");
        let id = loc(engine, "afr_pit5");
        c.op_loc(2, x, z, id);
        let said = run(engine, c, 6);
        for line in [
            "You have put the following items into the fire pit:",
            "Tansymum",
        ] {
            assert!(said.iter().any(|m| m == line), "{said:?}");
        }
        let t = light(engine, c, "afr_pit5");
        says(
            &t,
            &[
                "followed Seegud's instructions perfectly",
                "Hee hee hee",
                "Perhaps I should talk to Seegud",
            ],
        );
        assert!(heard(&t, "You let the fire die out."), "{:?}", t.messages);
        assert_eq!(stage(engine, c), 150);
        assert_eq!(pit_state(engine, c, 5), 0);
        assert_eq!(held(engine, c, "afr_tansymum"), 0);

        let t = talk(engine, c, "afr_ogress_shamen", &[]);
        says(&t, &["mix up my rocks", "Dat right, human. Good luck!"]);
        assert_eq!(stage(engine, c), 160);

        let wrong = PLANTS[(setting[2] + 1) % 5];
        pack(engine, c, &["eucalyptus_logs", wrong, "tinderbox"]);
        use_on(engine, c, wrong, "afr_pit5");
        use_on(engine, c, "eucalyptus_logs", "afr_pit5");
        let t = light(engine, c, "afr_pit5");
        for line in [
            "You attempt to light the fire.",
            "Perhaps I need to try a different combination of materials.",
            "You let the fire die out.",
        ] {
            assert!(heard(&t, line), "{:?}", t.messages);
        }
        assert_eq!(pit_state(engine, c, 5), 0);

        for (n, colours) in (1..).zip(PILES) {
            let pit = format!("afr_pit{n}");
            let mut load = vec!["eucalyptus_logs"];
            load.extend(colours.iter().map(|&colour| PLANTS[setting[colour]]));
            let mut carried = load.clone();
            carried.push("tinderbox");
            pack(engine, c, &carried);
            for item in load {
                use_on(engine, c, item, &pit);
            }
            let t = light(engine, c, &pit);
            assert!(
                heard(&t, "The pungent smell makes the insects disperse."),
                "{pit} {:?}",
                t.messages
            );
            assert_eq!(pit_state(engine, c, n), 3, "{pit}");
        }

        let t = talk(engine, c, "afr_ogress_shamen", &[]);
        says(&t, &["buzzed their last"]);
        assert_eq!(stage(engine, c), 170);
        let t = talk(engine, c, "afr_balnea_final_graphics", &[]);
        says(&t, &["there's still one last outstanding matter"]);
        assert_eq!(stage(engine, c), 180);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}
