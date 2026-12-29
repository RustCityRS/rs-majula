//! Olaf's Quest at 2011: the start, the windswept tree, Olaf's carvings, the delivery to Ingrid and
//! Volf, the fire and Sven's last map.
//!
//! Lines and messages are the 2011 wiki's (Olaf's Quest, dialogue transcript). Stage numbers
//! 10 (started) and 20 (carvings given) are content's own; the finished stage 80 is the cache's
//! (`masterquestvarpbit=olaf_quest_var,10,80`).

// 647 only: the quest's scripts live in content/647 alone.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server::Arg;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_test::world;
use rs_ver::TypeId;

/// Ingrid, n41_57 local (46, 14).
const INGRID: (u16, u16) = (2670, 3662);
/// Volf, n41_57 local (35, 50).
const VOLF: (u16, u16) = (2659, 3698);
/// The fire pit, l42_58 local (36, 16).
const FIRE: (u16, u16) = (2724, 3728);
const TREASURE_MAP_IF: u16 = 254;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_INTRO: u16 = 178;
const YES: u16 = 73;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
/// The windswept tree, a 2x2 loc at l42_58 local (60, 22).
const TREE: (u16, u16) = (2748, 3734);
/// A tile west of the tree.
const BESIDE_TREE: (u16, u16) = (2747, 3734);
/// Olaf's spawn, l42_58 local (36, 17).
const OLAF: (u16, u16) = (2724, 3729);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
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

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "olaf_var") & 0x3FF
}

fn npc_nid(engine: &Engine, name: &str) -> rs_util::Nid {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[WOODCUTTING] = 50;
        player.stats.base_levels[FIREMAKING] = 40;
    }
    // The start requires The Fremennik Trials (wiki Template:Questreq): its quest varp is `viking`, done at 10.
    set_varp(engine, &client, "viking", 10);
    give(engine, &client, 0, "bronze_axe", 1);
    client
}

fn go(engine: &mut Engine, client: &HarnessClient, at: (u16, u16)) {
    engine.harness_telejump(client.pid, at.0, 0, at.1);
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    talk_npc(engine, client, "olaf", choices)
}

fn talk_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let nid = npc_nid(engine, npc);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 wiki shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

/// Clicks the tree and returns the game messages of the next `ticks`.
fn chop(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let tree = id(engine, "loc", "olaf_windswept_tree");
    client.op_loc(1, TREE.0, TREE.1, tree);
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

/// The wiki's start requirements: The Fremennik Trials, 40 Firemaking, 50 Woodcutting. Short of any
/// one, Olaf tells his story but the quest-start window does not open and the quest stays unstarted.
#[test]
fn olaf_start_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_r");
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        // (trials, firemaking, woodcutting): each short in turn.
        for (trials, fm, wc) in [(9, 40, 50), (10, 39, 50), (10, 40, 49)] {
            set_varp(engine, &client, "viking", trials);
            {
                let player = engine.harness_player_mut(client.pid).unwrap();
                player.stats.base_levels[FIREMAKING] = fm;
                player.stats.base_levels[WOODCUTTING] = wc;
            }
            let t = talk(engine, &mut client, &[]);
            says(&t, &["Wait! Would you do me a favour?"]);
            assert!(
                !engine
                    .harness_player(client.pid)
                    .unwrap()
                    .is_interface_open(QUEST_INTRO),
                "no start window short of {trials}/{fm}/{wc}; {:?}",
                t.texts
            );
            assert_eq!(
                stage(engine, &client),
                0,
                "not started short of {trials}/{fm}/{wc}"
            );
            assert!(!t.said("Okay, I'll help you out."));
        }
        no_script_errors(engine, "olaf requirements");
    });
}

#[test]
fn olaf_start_to_carvings() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "olaf_a");
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        assert_eq!(stage(engine, &client), 0);

        // The start: Olaf's story, then the quest-start window, then Yes.
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Who is that? Identify yourself!",
                "Nothing... Just carving these horribly broken pieces of driftwood.",
                "Wait! Would you do me a favour?",
            ],
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO),
            "the quest-start window opens; {:?}",
            t.texts
        );
        client.if_button(
            1,
            (i32::from(QUEST_INTRO) << 16) | i32::from(YES),
            0xFFFF,
            TypeId::NULL,
        );
        let t = converse(engine, &mut client, &[], 200);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors in the start: {:?}",
            t.messages
        );
        says(
            &t,
            &[
                "Okay, I'll help you out.",
                "If you help me out, then I'll gladly hand it over.",
                "Could you bring me some of that wood so I can work it?",
                "Yes...great eyes...they run in the family.",
            ],
        );
        assert_eq!(stage(engine, &client), 10, "Olaf's Quest started");

        // Before the logs.
        let t = talk(engine, &mut client, &[]);
        says(&t, &["So... Got the logs for me yet?"]);

        // The windswept tree.
        go(engine, &client, BESIDE_TREE);
        settle(engine, &mut client, 2);
        let msgs = chop(engine, &mut client, 30);
        assert!(
            msgs.iter()
                .any(|m| m == "You swing your hatchet at the tree."),
            "{msgs:?}"
        );
        assert!(
            msgs.iter()
                .any(|m| m == "You get some logs from the windswept tree."),
            "{msgs:?}"
        );
        assert_eq!(held(engine, &client, "olaf_windswept_logs"), 1);
        let msgs = chop(engine, &mut client, 6);
        assert!(
            msgs.iter()
                .any(|m| m == "You do not think you will need more logs than you already have."),
            "{msgs:?}"
        );
        assert_eq!(held(engine, &client, "olaf_windswept_logs"), 1);

        // Olaf carves.
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Olaf. I cut some logs from the tree. Here's the wood.",
                "Wonderful! I'll carve them up now.",
                "Olaf carves furiously.",
                "Done!",
                "This is for my wife, Ingrid. I'm sure she will love it. Tell her it's tribal or something.",
                "Yes. Hurry back! And don't forget the story: I'm not here, I'm someplace far away.",
            ],
        );
        assert_eq!(held(engine, &client, "olaf_windswept_logs"), 0);
        assert_eq!(held(engine, &client, "olaf_woodcarvinga"), 1);
        assert_eq!(held(engine, &client, "olaf_woodcarvingb"), 1);
        assert_eq!(stage(engine, &client), 20);
        no_script_errors(engine, "olaf_start_to_carvings");
    });
}

/// Sets a varp to `value`.
fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// The bits `lo..=hi` of olaf_extra_var.
fn extra_bits(engine: &Engine, client: &HarnessClient, lo: u32, hi: u32) -> i32 {
    (varp(engine, client, "olaf_extra_var") >> lo) & ((1 << (hi - lo + 1)) - 1)
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28u16)
        .find(|&s| backpack.get(s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("{name} in the backpack"))
}

fn fill_backpack(engine: &mut Engine, client: &HarnessClient) {
    for s in 0..28 {
        give(engine, client, s, "logs", 1);
    }
}

fn clear_backpack(engine: &mut Engine, client: &HarnessClient) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let inv = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    inv.clear();
}

#[test]
fn olaf_delivery_fire_map() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_b");
        set_varp(engine, &client, "olaf_var", 20);
        set_varp(engine, &client, "olaf_extra_var", 1); // the fire goes out at accept
        give(engine, &client, 0, "olaf_woodcarvinga", 1);
        give(engine, &client, 1, "olaf_woodcarvingb", 1);
        assert_eq!(extra_bits(engine, &client, 2, 3), 0);
        assert_eq!(extra_bits(engine, &client, 4, 5), 0);

        // Ingrid.
        go(engine, &client, (INGRID.0 + 1, INGRID.1));
        settle(engine, &mut client, 2);
        let t = talk_npc(engine, &mut client, "olaf_ingrid", &[]);
        says(
            &t,
            &[
                "Excuse me, but are you Ingrid? The same Ingrid that is married to Olaf Hradson?",
                "How wonderful! I assumed from the way the big oaf always referred to the rigging as 'big strings' that he couldn't navigate his way out of a soggy paper bag. So, can I see the gift he sent?",
                "It's tribal! Very tribal! I watched the natives carve it myself.",
                "Well, since you have come such a long way, you can have this. I baked it this morning, so it's still nice and fresh.",
            ],
        );
        assert_eq!(held(engine, &client, "olaf_woodcarvinga"), 0);
        assert_eq!(held(engine, &client, "bread"), 1);
        assert_eq!(extra_bits(engine, &client, 2, 3), 1);

        // Volf, first without the carving.
        give(engine, &client, 1, "bread", 1);
        go(engine, &client, (VOLF.0 + 1, VOLF.1));
        settle(engine, &mut client, 2);
        let t = talk_npc(engine, &mut client, "olaf_volf", &[]);
        says(
            &t,
            &[
                "Well, I'm sure it's around here somewhere. I'll get back to you later when I find where I left it.",
            ],
        );
        assert_eq!(extra_bits(engine, &client, 4, 5), 0);
        assert_eq!(held(engine, &client, "shark"), 0);
        give(engine, &client, 1, "olaf_woodcarvingb", 1);
        let t = talk_npc(engine, &mut client, "olaf_volf", &[]);
        says(
            &t,
            &[
                "Volf? Son of Olaf Hradson?",
                "Wait! Here, take this. I was going to have it for my lunch, but I suppose you can have it in payment.",
            ],
        );
        assert_eq!(held(engine, &client, "olaf_woodcarvingb"), 0);
        assert_eq!(held(engine, &client, "shark"), 1);
        assert_eq!(extra_bits(engine, &client, 4, 5), 1);

        // Olaf with a full backpack: no planks.
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        let kept = held(engine, &client, "shark");
        fill_backpack(engine, &client);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "So...cold...need...fire.",
                "Just get the...fire burning again. I have...some driftwood...you can use...when you can carry it.",
            ],
        );
        assert_eq!(held(engine, &client, "olaf_woodplank"), 0);
        assert_eq!(stage(engine, &client), 20);
        clear_backpack(engine, &client);
        give(engine, &client, 0, "shark", kept as u32);
        give(engine, &client, 1, "bread", 1);
        give(engine, &client, 2, "tinderbox", 1);

        // With space: the planks.
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Just get the...fire burning. Use...these.",
                "Well, at least give me the map like you promised!",
                "Too...cold...to...hear...whining.",
            ],
        );
        assert_eq!(held(engine, &client, "olaf_woodplank"), 1);
        assert_eq!(stage(engine, &client), 30);

        // Dropped planks: Olaf gives more.
        let slot = slot_of(engine, &client, "olaf_woodplank");
        give(engine, &client, slot, "logs", 1);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &["Well, here, have another load. And get it right this time."],
        );
        assert_eq!(held(engine, &client, "olaf_woodplank"), 1);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "So...very...cold. Almost cold enough to tear up an old map with my fevered shivering.",
            ],
        );

        // The planks on the embers.
        assert_eq!(extra_bits(engine, &client, 0, 1), 1, "the fire is out");
        let fire = id(engine, "loc", "olaf_multi_fire");
        let plank = id(engine, "obj", "olaf_woodplank");
        let slot = slot_of(engine, &client, "olaf_woodplank");
        client.op_loc_t(FIRE.0, FIRE.1, fire, BACKPACK, slot, plank);
        let mut msgs = Vec::new();
        for _ in 0..12 {
            engine.tick();
            msgs.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(
            msgs.iter()
                .any(|m| m == "You managed to get the fire going!"),
            "{msgs:?}"
        );
        assert_eq!(held(engine, &client, "olaf_woodplank"), 0);
        assert_eq!(extra_bits(engine, &client, 0, 1), 0, "the fire burns");
        assert_eq!(stage(engine, &client), 40);

        // Olaf after the fire: food first (the shark in the backpack), then the map.
        let t = talk(
            engine,
            &mut client,
            &["Alright, here, have some food. Now give me the map."],
        );
        says(
            &t,
            &[
                "Ahhhhhhhh... Much better.",
                "Well, okay...but could I have a little of that food first? I've had nothing but seaweed and biscuits for the past week.",
                "Oh... That was a banquet compared to the stuff I've been living off.",
                "I think that the map may well be cursed.",
                "It was the last one my grandfather, Sven the Helmsman, ever made.",
                "That or bring me some food before I starve. Whichever.",
            ],
        );
        assert_eq!(held(engine, &client, "olaf_treasuremap"), 1);
        assert_eq!(
            held(engine, &client, "shark") + held(engine, &client, "bread"),
            1,
            "Olaf ate one piece of food"
        );
        assert_eq!(stage(engine, &client), 50);

        // With the map in hand.
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &["Hey! I'm trying to carve and you're standing in my light! Move it!"],
        );

        // Lost the map, no space then space.
        let slot = slot_of(engine, &client, "olaf_treasuremap");
        client.if_button(1, BACKPACK, slot, id(engine, "obj", "olaf_treasuremap"));
        settle(engine, &mut client, 2);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(TREASURE_MAP_IF),
            "reading the map opens the treasure map"
        );
        clear_backpack(engine, &client);
        fill_backpack(engine, &client);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "You lost the treasured map of Sven the Helmsman? How dare you!",
                "You don't even have free space for a new one! Go away and don't bother me until you do.",
            ],
        );
        clear_backpack(engine, &client);
        let t = talk(engine, &mut client, &[]);
        says(&t, &["You'd best take better care of this one, or else!"]);
        assert_eq!(held(engine, &client, "olaf_treasuremap"), 1);
        no_script_errors(engine, "olaf_delivery_fire_map");
    });
}

/// Run `ticks` cycles and return the game messages sent.
fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn lever(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Vec<String> {
    client.if_button(
        1,
        com(&format!("olaf2_skull_puzzle:{name}")),
        0xFFFF,
        TypeId::NULL,
    );
    run(engine, client, 2)
}

/// Dig into the cave, the skeleton's key, the skull puzzle and the boulder out.
#[test]
fn olaf_cave_puzzle() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_c");
        set_varp(engine, &client, "olaf_var", 50);
        give(engine, &client, 0, "spade", 1);
        go(engine, &client, BESIDE_TREE);
        settle(engine, &mut client, 2);

        // Dig.
        let spade = id(engine, "obj", "spade");
        client.if_button(1, BACKPACK, 0, spade);
        let said = run(engine, &mut client, 8);
        assert!(said.iter().any(|m| m == "You dig a hole..."), "{said:?}");
        assert!(
            said.iter()
                .any(|m| m == "...and fall into a dark and slimy pit!"),
            "{said:?}"
        );
        let (x, _, z) = coord(engine, &client);
        assert!(
            (2688..=2751).contains(&x) && (10112..=10175).contains(&z),
            "in the cave: {x},{z}"
        );
        assert_eq!(stage(engine, &client), 60, "the dig leads on to the cave");

        // A lvl40 skeleton drops a key.
        let want = [
            "olaf2_undead_viking_lvl40",
            "olaf2_undead_viking_lvl40_b",
            "olaf2_undead_viking_lvl40_c",
        ]
        .map(|n| id(engine, "npc", n));
        let (nid, nx, nz) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| want.contains(&n.npc.uid.id()))
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("a lvl40 skeleton fremennik is spawned");
        go(engine, &client, (nx + 1, nz));
        settle(engine, &mut client, 2);
        let keys: Vec<TypeId> = (1..=5)
            .map(|n| id(engine, "obj", &format!("olaf2_gate_key_{n}")))
            .collect();
        // The drop is the killer's alone for a while.
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        let mut dropped = None;
        let mut diag = Vec::new();
        for _ in 0..30 {
            {
                let player = engine.harness_player_mut(client.pid).unwrap();
                // The xp too: xp paid for a kill sets the level from it, and no life comes back
                // above the level's own.
                for s in [0usize, 1, 2, 3, 4, 6] {
                    player.stats.xp[s] = 130_344_310;
                    player.stats.levels[s] = 99;
                    player.stats.base_levels[s] = 99;
                }
                life::set(player, 99 * life::SCALE);
            }
            let stats = &mut engine.get_npc_mut(nid).unwrap().npc.stats.levels;
            stats[NpcStat::Hitpoints as usize] = 1;
            stats[NpcStat::Defence as usize] = 1;
            client.op_npc(2, nid);
            let said = run(engine, &mut client, 12);
            diag.push(format!(
                "player {:?} npc {:?} said {said:?}",
                coord(engine, &client),
                engine.get_npc(nid).map(|n| (
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                    n.npc.stats.levels[NpcStat::Hitpoints as usize]
                ))
            ));
            // The skeleton may have moved: look for the key around it.
            'near: for dx in 0..=4u16 {
                for dz in 0..=4u16 {
                    let (kx, kz) = (nx + dx - 2, nz + dz - 2);
                    for (n, key) in keys.iter().enumerate() {
                        if engine
                            .zones
                            .zone(kx, 0, kz)
                            .is_some_and(|zn| zn.get_obj(kx, kz, *key, Some(me)).is_some())
                        {
                            dropped = Some((kx, kz, n + 1));
                            break 'near;
                        }
                    }
                }
            }
            if dropped.is_some() {
                break;
            }
        }
        let (kx, kz, which) = dropped.unwrap_or_else(|| {
            panic!(
                "the skeleton drops a Fremennik key: {:?}",
                &diag[..diag.len().min(4)]
            )
        });
        go(engine, &client, (kx, kz));
        settle(engine, &mut client, 1);
        let key = keys[which - 1];
        let key_name = format!("olaf2_gate_key_{which}");
        client.op_obj(3, kx, kz, key);
        run(engine, &mut client, 4);
        assert_eq!(held(engine, &client, &key_name), 1);
        // Only one of the keys at a time.
        engine.harness_add_obj(kx, 0, kz, key, 1);
        client.op_obj(3, kx, kz, key);
        let said = run(engine, &mut client, 4);
        assert!(
            said.iter()
                .any(|m| m == "You already have one of those keys."),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, &key_name), 1);

        // The skull wall and its levers.
        go(engine, &client, (2707, 10146));
        settle(engine, &mut client, 2);
        let wall = id(engine, "loc", "olaf2_skull_puzzle_wall");
        // A life point comes back every 10 ticks, but not while the window is open: one that falls
        // due then comes with the hit, which closes the window. Open it right after one came back.
        life::set(engine.harness_player_mut(client.pid).unwrap(), 98 * life::SCALE);
        for _ in 0..=10 {
            run(engine, &mut client, 1);
            if life::get(engine, client.pid) > 98 * life::SCALE {
                break;
            }
        }
        assert!(
            life::get(engine, client.pid) > 98 * life::SCALE,
            "a life point comes back: life {}, level {}",
            life::get(engine, client.pid),
            engine.harness_player(client.pid).unwrap().stats.levels[3]
        );
        client.op_loc(1, 2707, 10147, wall);
        run(engine, &mut client, 4);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(253),
            "the skull puzzle opens"
        );
        // Wrong: confirm with the disks as they stand.
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            life::set(player, 99 * life::SCALE);
        }
        let before = life::get(engine, client.pid);
        let said = lever(engine, &mut client, "olaf2_lever_confirm");
        assert!(
            said.iter().any(|m| {
                m == "A rock on a stick swings out of the wall and strikes you in the head."
            }),
            "{said:?}"
        );
        assert_eq!(before - life::get(engine, client.pid), 30);
        assert_eq!(extra_bits(engine, &client, 17, 28), 0);
        assert_eq!((varp(engine, &client, "olaf2_extra_var") >> 1) & 1, 0);

        // The hit closes the window (damage_self); open the wall again.
        client.op_loc(1, 2707, 10147, wall);
        run(engine, &mut client, 4);
        // Right: each lever once, every disk is turned twice and reaches 2.
        for name in [
            "olaf2_lever_right",
            "olaf2_lever_top",
            "olaf2_lever_left",
            "olaf2_lever_bottom",
        ] {
            lever(engine, &mut client, name);
        }
        let said = lever(engine, &mut client, "olaf2_lever_confirm");
        assert!(
            said.iter()
                .any(|m| m == "Something in the wall goes 'clunk'."),
            "{said:?}"
        );
        assert_eq!((varp(engine, &client, "olaf2_extra_var") >> 1) & 1, 1);

        // Searching the solved wall leads through, and back.
        for (from, to) in [
            ((2707, 10147), (2706, 10147)),
            ((2706, 10147), (2707, 10147)),
        ] {
            go(engine, &client, from);
            settle(engine, &mut client, 2);
            client.op_loc(1, 2707, 10147, wall);
            run(engine, &mut client, 8);
            assert_eq!((coord(engine, &client).0, coord(engine, &client).2), to);
        }

        // The boulder out.
        go(engine, &client, (2693, 10124));
        settle(engine, &mut client, 2);
        let bnid = npc_nid(engine, "olaf2_cave_boulder");
        client.op_npc(1, bnid);
        let said = run(engine, &mut client, 10);
        for line in [
            "You push the boulder.",
            "You squeeze through the narrow crack in the cliff face.",
            "You exit the cave. From this side you can't even make out how to get into the cave!",
            "You'll likely need to dig to get back inside.",
        ] {
            assert!(said.iter().any(|m| m == line), "{line}: {said:?}");
        }
        let (x, _, z) = coord(engine, &client);
        assert!(x.abs_diff(TREE.0) < 6 && z.abs_diff(TREE.1) < 6, "{x},{z}");
        no_script_errors(engine, "cave puzzle");
    });
}

/// The cave's walkway row: z 56 of l42_158 (z 10168), the gaps at x 34 and 36.
const WALK_Z: u16 = 10168;
const WALK_X0: u16 = 2688;

fn walk_at(x: u16) -> (u16, u16) {
    (WALK_X0 + x, WALK_Z)
}

fn varbit(engine: &Engine, client: &HarnessClient, lo: u32, hi: u32) -> i32 {
    (varp(engine, client, "olaf2_extra_var") >> lo) & ((1 << (hi - lo + 1)) - 1)
}

fn set_extra(engine: &mut Engine, client: &HarnessClient, lo: u32, hi: u32, value: i32) {
    let cur = varp(engine, client, "olaf2_extra_var");
    let mask = ((1 << (hi - lo + 1)) - 1) << lo;
    set_varp(
        engine,
        client,
        "olaf2_extra_var",
        (cur & !mask) | ((value << lo) & mask),
    );
}

/// The walkway: barrels repair the two gaps, no running, and a slip lands the player by Olaf's
/// camp with the repairs kept.
#[test]
fn olaf_walkway() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_w");
        set_varp(engine, &client, "olaf_var", 50);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.base_levels[16] = 1;
            player.stats.levels[16] = 1;
        }
        // The supplies lie about the cave.
        for (x, z, name) in [
            (28u16, 52u16, "olaf2_walkway_repair_barrel"),
            (21, 52, "olaf2_walkway_repair_rope"),
        ] {
            let o = id(engine, "obj", name);
            let zone = engine.zones.zone(WALK_X0 + x, 0, 10112 + z).unwrap();
            assert!(
                zone.get_obj(WALK_X0 + x, 10112 + z, o, None).is_some(),
                "{name} lies at {x},{z}"
            );
        }

        // Before the repair: the walker stops short of the gap.
        set_extra(engine, &client, 3, 4, 0);
        go(engine, &client, walk_at(31));
        settle(engine, &mut client, 1);
        let (wx, wz) = walk_at(33);
        client.move_gameclick(wx, wz);
        let said = run(engine, &mut client, 8);
        assert!(
            said.iter()
                .any(|m| m.starts_with("Whoops, there is no walkway there.")),
            "{said:?} at {:?} extra {}",
            coord(engine, &client),
            varp(engine, &client, "olaf2_extra_var")
        );

        // A click past the unrepaired gap does not carry the player over it.
        go(engine, &client, walk_at(31));
        settle(engine, &mut client, 1);
        let (wx, wz) = walk_at(36);
        client.move_gameclick(wx, wz);
        run(engine, &mut client, 10);
        assert!(
            coord(engine, &client).0 <= walk_at(33).0,
            "{:?}",
            coord(engine, &client)
        );

        // Use a barrel on each gap.
        give(engine, &client, 0, "olaf2_walkway_repair_barrel_inv", 2);
        let barrel = id(engine, "obj", "olaf2_walkway_repair_barrel_inv");
        for (spot, hotspot, bit) in [
            (33u16, "olaf2_invis_hotspot_barrel1", 3u32),
            (35, "olaf2_invis_hotspot_barrel2", 4),
        ] {
            go(engine, &client, walk_at(spot));
            settle(engine, &mut client, 1);
            let slot = slot_of(engine, &client, "olaf2_walkway_repair_barrel_inv");
            let loc = id(engine, "loc", hotspot);
            let (hx, hz) = walk_at(spot + 1);
            client.op_loc_t(hx, hz, loc, BACKPACK, slot, barrel);
            run(engine, &mut client, 4);
            assert_eq!(varbit(engine, &client, bit, bit), 1, "{hotspot}");
        }
        assert_eq!(held(engine, &client, "olaf2_walkway_repair_barrel_inv"), 0);

        // Running is not allowed on the walkway.
        // The player may slip first (a dice roll), so try a bounded number of times.
        let mut said = Vec::new();
        for _ in 0..20 {
            let player = engine.harness_player_mut(client.pid).unwrap();
            life::set(player, 99 * life::SCALE);
            set_varp(engine, &client, "option_run", 1);
            go(engine, &client, walk_at(40));
            said = run(engine, &mut client, 3);
            if said
                .iter()
                .any(|m| m.starts_with("You can't run on this walkway"))
            {
                break;
            }
        }
        assert!(
            said.iter()
                .any(|m| m.starts_with("You can't run on this walkway")
                    && m.ends_with("it is far, far too slippery.")),
            "{said:?}"
        );
        assert_eq!(varp(engine, &client, "option_run"), 0);

        // Standing on it long enough, the player slips: bounded retries.
        let mut fell = false;
        let mut said = Vec::new();
        for _ in 0..80 {
            {
                let player = engine.harness_player_mut(client.pid).unwrap();
                life::set(player, 99 * life::SCALE);
            }
            go(engine, &client, walk_at(40));
            said.extend(run(engine, &mut client, 4));
            let (x, _, z) = coord(engine, &client);
            if x.abs_diff(TREE.0) < 6 && z.abs_diff(TREE.1) < 6 {
                fell = true;
                break;
            }
        }
        assert!(fell, "the player slips and falls: {said:?}");
        assert!(
            said.iter().any(|m| m == "You slip and fall of the slippery, rotten walkway! You end up washed up on the coast a little north of Olaf Hradson's camp."),
            "{said:?}"
        );
        // The repairs stay, and the failures are counted.
        assert_eq!(varbit(engine, &client, 3, 3), 1);
        assert_eq!(varbit(engine, &client, 4, 4), 1);
        assert!(varbit(engine, &client, 5, 11) >= 1);
        no_script_errors(engine, "walkway");
    });
}

fn gate_is(engine: &Engine, name: &str) -> bool {
    let loc = id(engine, "loc", name);
    engine
        .zones
        .zone(GATE.0, 0, GATE.1)
        .is_some_and(|zone| zone.get_loc(GATE.0, GATE.1, loc).is_some())
}

/// The lock each of the five keys fits, by the handle its cache model draws (24144 a cross, 24145 a square,
/// 24147 a triangle, 24143 a star, 24146 the round one): "it must be matched with the key handle" (2011 wiki).
const KEY_SHAPES: [&str; 5] = ["cross", "square", "triangle", "star", "circle"];

/// The rusty gate at l42_158 local (37, 56).
const GATE: (u16, u16) = (2725, 10168);

fn lock(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Vec<String> {
    client.if_button(
        1,
        com(&format!("olaf2_lock_gate:{name}")),
        0xFFFF,
        TypeId::NULL,
    );
    run(engine, client, 2)
}

/// The rusty gate: its lock opens when the shape matching the key in hand is chosen, and the key
/// is spent.
fn lock_open(engine: &Engine, client: &HarnessClient) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(252)
}

#[test]
fn olaf_gate() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_g");
        set_varp(engine, &client, "olaf_var", 50);
        // Both gaps repaired: nobody stands at the gate otherwise.
        set_extra(engine, &client, 3, 4, 3);
        let gate = id(engine, "loc", "olaf2_rusty_gate_puzzle");
        let shapes = KEY_SHAPES.map(|shape| format!("olaf2_{shape}_lock_button"));
        for (n, shape) in shapes.iter().enumerate() {
            let key = format!("olaf2_gate_key_{}", n + 1);
            // A slip off the walkway puts the player by the tree: that key starts again.
            let mut opened = false;
            for _ in 0..40 {
                go(engine, &client, (GATE.0 - 1, GATE.1));
                settle(engine, &mut client, 1);
                if held(engine, &client, &key) == 0 {
                    give(engine, &client, 0, &key, 1);
                }
                keep_alive(engine, &client);
                // A hit closes the lock.
                world::calm(engine, GATE.0, GATE.1, 30);
                assert!(
                    gate_is(engine, "olaf2_rusty_gate_puzzle"),
                    "closed at start"
                );
                client.op_loc(1, GATE.0, GATE.1, gate);
                let said = run(engine, &mut client, 4);
                // A slip takes three ticks to end by the tree, and shuts the lock at once.
                if !lock_open(engine, &client) {
                    run(engine, &mut client, 4);
                }
                if coord(engine, &client).2 != GATE.1 {
                    continue;
                }
                assert!(
                    lock_open(engine, &client),
                    "the lock opens: {said:?}, {:?}",
                    coord(engine, &client)
                );
                assert!(
                    engine.harness_player(client.pid).is_some(),
                    "{key}: player present after the lock opens"
                );
                // Any other shape does nothing.
                for wrong in shapes.iter().filter(|w| *w != shape) {
                    lock(engine, &mut client, wrong);
                    assert_eq!(held(engine, &client, &key), 1, "{key} kept");
                    assert!(
                        gate_is(engine, "olaf2_rusty_gate_puzzle"),
                        "{wrong} keeps it shut"
                    );
                }
                if !lock_open(engine, &client) {
                    run(engine, &mut client, 4);
                    if coord(engine, &client).2 != GATE.1 {
                        continue;
                    }
                }
                // The matching shape opens the gate and takes the key.
                assert!(
                    engine.harness_player(client.pid).is_some(),
                    "{key}: player present before the right shape"
                );
                lock(engine, &mut client, shape);
                assert!(
                    engine.harness_player(client.pid).is_some(),
                    "{key}: player present after the right shape"
                );
                let kept = held(engine, &client, &key);
                run(engine, &mut client, 4);
                if coord(engine, &client).2 != GATE.1 {
                    continue;
                }
                assert_eq!(kept, 0, "{key} spent");
                assert_eq!(
                    (coord(engine, &client).0, coord(engine, &client).2),
                    (GATE.0 + 1, GATE.1),
                    "{shape} opens it and the player is through"
                );
                // The gate shuts again of itself.
                assert!(gate_is(engine, "olaf2_rusty_gate_puzzle"), "shut again");
                opened = true;
                break;
            }
            assert!(opened, "{key}: through the gate");
        }
        no_script_errors(engine, "gate");
    });
}

/// "You do not need a key to open the gate when travelling in the other direction (east-to-west)."
/// (2011 wiki "Brine Rat Cavern", revision 4207092.)
#[test]
fn olaf_gate_opens_from_the_east_without_a_key() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_e");
        set_varp(engine, &client, "olaf_var", 50);
        set_extra(engine, &client, 3, 4, 3);
        let gate = id(engine, "loc", "olaf2_rusty_gate_puzzle");
        // A slip off the walkway puts the player by the tree: try again.
        let mut through = false;
        for _ in 0..40 {
            keep_alive(engine, &client);
            go(engine, &client, (GATE.0 + 1, GATE.1));
            settle(engine, &mut client, 1);
            client.op_loc(1, GATE.0, GATE.1, gate);
            for _ in 0..6 {
                engine.tick();
                assert!(!lock_open(engine, &client), "no lock from the east");
                through |= coord(engine, &client) == (GATE.0, 0, GATE.1);
            }
            if through {
                break;
            }
        }
        assert!(through, "through the gate, east to west");
        no_script_errors(engine, "gate from the east");
    });
}

/// The client draws the fire pit and the walkway from the quest's own varps, so it must be sent them;
/// and the skull's disks stand turned until each lever is pulled once.
#[test]
fn olaf_the_client_sees_the_fire_the_walkway_and_the_disks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_v");
        set_varp(engine, &client, "olaf_var", 30);
        set_varp(engine, &client, "olaf_extra_var", 1);
        set_varp(engine, &client, "olaf2_extra_var", 0);
        give(engine, &client, 0, "olaf_woodplank", 1);
        go(engine, &client, (FIRE.0, FIRE.1 - 1));
        settle(engine, &mut client, 2);

        // The embers' own option: a tinderbox is needed (2011 wiki, revision 545901).
        let fire = id(engine, "loc", "olaf_multi_fire");
        client.op_loc(1, FIRE.0, FIRE.1, fire);
        run(engine, &mut client, 4);
        assert_eq!(stage(engine, &client), 30, "no tinderbox, no fire");
        give(engine, &client, 1, "tinderbox", 1);
        client.op_loc(1, FIRE.0, FIRE.1, fire);
        let extra = id(engine, "varp", "olaf_extra_var").g2();
        let mut sent = Vec::new();
        for _ in 0..4 {
            engine.tick();
            sent.extend(rs_test::server::varps(&client.packets()));
        }
        assert_eq!(stage(engine, &client), 40, "the fire is lit");
        assert!(sent.contains(&(extra, 0)), "the client is told: {sent:?}");

        // A repaired gap.
        set_varp(engine, &client, "olaf_var", 60);
        give(engine, &client, 0, "olaf2_walkway_repair_barrel_inv", 1);
        go(engine, &client, walk_at(33));
        settle(engine, &mut client, 1);
        let barrel = id(engine, "obj", "olaf2_walkway_repair_barrel_inv");
        let hotspot = id(engine, "loc", "olaf2_invis_hotspot_barrel1");
        let (hx, hz) = walk_at(34);
        client.op_loc_t(hx, hz, hotspot, BACKPACK, 0, barrel);
        let walkway = id(engine, "varp", "olaf2_extra_var").g2();
        let mut sent = Vec::new();
        for _ in 0..4 {
            engine.tick();
            sent.extend(rs_test::server::varps(&client.packets()));
        }
        assert!(
            sent.iter().any(|&(v, n)| v == walkway && (n >> 3) & 1 == 1),
            "the client is told of the repair: {sent:?}"
        );

        // The disks: half a turn off when the puzzle opens, straight after each lever once.
        // The walkway can throw the player off in the ticks after the repair: a fall under way ends
        // first, on the coast, then the player is put at the wall.
        go(engine, &client, (2707, 10147));
        settle(engine, &mut client, 6);
        go(engine, &client, (2707, 10147));
        settle(engine, &mut client, 2);
        keep_alive(engine, &client);
        client.op_loc(1, 2707, 10147, id(engine, "loc", "olaf2_skull_puzzle_wall"));
        let mut angles = std::collections::HashMap::new();
        let mut see = |engine: &mut Engine, client: &mut HarnessClient| {
            for _ in 0..4 {
                engine.tick();
                for (_, args) in rs_test::server::scripts(&client.packets()) {
                    if let [
                        Arg::Int(com),
                        Arg::Int(512),
                        Arg::Int(angle),
                        Arg::Int(0),
                        Arg::Int(0),
                    ] = args[..]
                    {
                        angles.insert(com, angle);
                    }
                }
            }
            let mut now: Vec<i32> = angles.values().copied().collect();
            now.sort_unstable();
            now
        };
        assert_eq!(see(engine, &mut client), [1024; 4], "half a turn off");
        for name in ["right", "top", "left", "bottom"] {
            client.if_button(
                1,
                com(&format!("olaf2_skull_puzzle:olaf2_lever_{name}")),
                0xFFFF,
                TypeId::NULL,
            );
            let now = see(engine, &mut client);
            assert_eq!(now.len(), 4, "{name}");
        }
        assert_eq!(see(engine, &mut client), [0; 4], "the skull is whole");
        no_script_errors(engine, "what the client sees");
    });
}

/// A skeleton leaves its bones every time, and no second key to a player who carries one (2011 wiki
/// "Skeleton fremennik", revision 4133720, with its life points of 250, 350 and 400).
#[test]
fn olaf_skeleton_leaves_bones_and_no_second_key() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_s");
        set_varp(engine, &client, "olaf_var", 60);
        for (level, life) in [(40, 250), (50, 350), (60, 400)] {
            let nid = npc_nid(engine, &format!("olaf2_undead_viking_lvl{level}"));
            let levels = &engine.get_npc(nid).unwrap().npc.stats.levels;
            assert_eq!(levels[NpcStat::Hitpoints as usize], life, "level {level}");
        }
        give(engine, &client, 1, "olaf2_gate_key_1", 1);
        let nid = npc_nid(engine, "olaf2_undead_viking_lvl50");
        let at = engine.get_npc(nid).unwrap().npc.pathing.coord;
        go(engine, &client, (at.x() + 1, at.z()));
        settle(engine, &mut client, 2);
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        let bones = id(engine, "obj", "bones");
        let keys: Vec<TypeId> = (1..=5)
            .map(|n| id(engine, "obj", &format!("olaf2_gate_key_{n}")))
            .collect();
        let lies = |engine: &Engine, obj: TypeId| {
            (at.x() - 8..=at.x() + 8).any(|x| {
                (at.z() - 8..=at.z() + 8).any(|z| {
                    engine
                        .zones
                        .zone(x, 0, z)
                        .is_some_and(|zn| zn.get_obj(x, z, obj, Some(me)).is_some())
                })
            })
        };
        for _ in 0..40 {
            keep_alive(engine, &client);
            if let Some(npc) = engine.get_npc_mut(nid) {
                let levels = &mut npc.npc.stats.levels;
                if levels[NpcStat::Hitpoints as usize] > 0 {
                    levels[NpcStat::Hitpoints as usize] = 1;
                    levels[NpcStat::Defence as usize] = 1;
                }
            }
            client.op_npc(2, nid);
            run(engine, &mut client, 8);
            if lies(engine, bones) {
                break;
            }
        }
        assert!(lies(engine, bones), "the skeleton's bones");
        for key in keys {
            assert!(!lies(engine, key), "no key for a player who has one");
        }
        no_script_errors(engine, "skeleton");
    });
}

/// The chest of the wreck, l42_158 local (52, 52).
const CHEST: (u16, u16) = (2740, 10164);
const DEFENCE: usize = 1;

fn ulfric(engine: &Engine) -> Vec<rs_util::Nid> {
    let want = id(engine, "npc", "olaf2_ulfric");
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .collect()
}

fn open_chest(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let chest = id(engine, "loc", "olaf2_chest_closed");
    client.op_loc(1, CHEST.0, CHEST.1, chest);
    run(engine, client, 8)
}

fn keep_alive(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for s in [0usize, 1, 2, 3, 4, 6] {
        player.stats.levels[s] = 99;
        player.stats.base_levels[s] = 99;
    }
    life::set(player, 99 * life::SCALE);
}

/// The chest calls up Ulfric; with him dead and 6 free slots it pays the reward and ends the quest.
#[test]
fn olaf_finish() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_u");
        set_varp(engine, &client, "olaf_var", 50);
        go(engine, &client, (CHEST.0 - 1, CHEST.1));
        settle(engine, &mut client, 2);
        keep_alive(engine, &client);

        let said = open_chest(engine, &mut client);
        assert!(
            said.iter().any(|m| m
                == "You open the chest and the vengeful spirit of a Fremennik captain appears!"),
            "{said:?}"
        );
        let found = ulfric(engine);
        assert_eq!(found.len(), 1, "Ulfric rises");
        let nid = found[0];
        // A second try does not raise a second one.
        open_chest(engine, &mut client);
        assert_eq!(ulfric(engine).len(), 1, "one Ulfric");

        for _ in 0..30 {
            if ulfric(engine).is_empty() {
                break;
            }
            keep_alive(engine, &client);
            if let Some(npc) = engine.get_npc_mut(nid) {
                let levels = &mut npc.npc.stats.levels;
                if levels[NpcStat::Hitpoints as usize] > 0 {
                    levels[NpcStat::Hitpoints as usize] = 1;
                    levels[NpcStat::Defence as usize] = 1;
                }
            }
            client.op_npc(2, nid);
            run(engine, &mut client, 10);
        }
        assert!(ulfric(engine).is_empty(), "Ulfric died");
        assert_eq!(
            extra_bits(engine, &client, 15, 15),
            1,
            "olaf2_killed_ulfric"
        );
        assert_eq!(
            stage(engine, &client),
            50,
            "the chest still has to be opened"
        );

        // Fewer than six free slots: nothing is paid.
        go(engine, &client, (CHEST.0 - 1, CHEST.1));
        settle(engine, &mut client, 2);
        clear_backpack(engine, &client);
        for s in 0..23 {
            give(engine, &client, s, "logs", 1);
        }
        open_chest(engine, &mut client);
        assert_eq!(held(engine, &client, "coins"), 0, "5 free slots");
        assert_eq!(stage(engine, &client), 50);
        assert!(ulfric(engine).is_empty(), "he stays dead");

        clear_backpack(engine, &client);
        for s in 0..22 {
            give(engine, &client, s, "logs", 1);
        }
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[DEFENCE];
        let said = open_chest(engine, &mut client);
        assert!(
            said.iter()
                .any(|m| m == "You find a note in the chest... and a huge heap of treasure!"),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, "coins"), 20_000);
        assert_eq!(held(engine, &client, "ruby"), 4);
        assert_eq!(held(engine, &client, "olaf2_ulfric_note"), 1);
        assert_eq!(stage(engine, &client), 80);
        // The points are recounted from the quests: the tutorial's 1, The Fremennik Trials' 3 and 1.
        assert_eq!(varp(engine, &client, "qp"), 5, "quest points");
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[DEFENCE] - xp;
        assert_eq!(gained, 120_000, "12,000 Defence xp");

        // The note opens its parchment.
        engine.harness_close_modal(client.pid);
        run(engine, &mut client, 2);
        let note = id(engine, "obj", "olaf2_ulfric_note");
        let slot = slot_of(engine, &client, "olaf2_ulfric_note");
        client.if_button(1, BACKPACK, slot, note);
        run(engine, &mut client, 2);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(255),
            "the parchment opens"
        );

        // A lost note comes out of the chest again, and nothing else does.
        clear_backpack(engine, &client);
        open_chest(engine, &mut client);
        assert_eq!(held(engine, &client, "olaf2_ulfric_note"), 1);
        assert_eq!(held(engine, &client, "coins"), 0);
        no_script_errors(engine, "finish");
    });
}

/// The journal's text, opened from its quest list row.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.if_button(1, com("questlist_v4:quests"), 122, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    engine.harness_close_modal(client.pid);
    texts.join(" ")
}

/// Brine rats need 47 Slayer and leave their bones and meat.
#[test]
fn olaf_brine_rats() {
    const SLAYER: usize = 18;
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_r");
        set_varp(engine, &client, "olaf_var", 80);
        let nid = npc_nid(engine, "olaf2_brine_rats");
        let at = engine.get_npc(nid).unwrap().npc.pathing.coord;
        go(engine, &client, (at.x() + 1, at.z()));
        settle(engine, &mut client, 2);
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        let bones = id(engine, "obj", "bones");
        let meat = id(engine, "obj", "raw_rat_meat");

        // The rat on 1 hitpoint: at 46 it is never harmed, at 47 one of these swings lands.
        for level in [46, 47] {
            let mut dropped = false;
            for _ in 0..30 {
                keep_alive(engine, &client);
                let player = engine.harness_player_mut(client.pid).unwrap();
                player.stats.levels[SLAYER] = level;
                player.stats.base_levels[SLAYER] = level;
                let Some(npc) = engine.get_npc_mut(nid) else {
                    break;
                };
                npc.npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
                npc.npc.stats.levels[NpcStat::Defence as usize] = 1;
                let at = npc.npc.pathing.coord;
                client.op_npc(2, nid);
                run(engine, &mut client, 8);
                for x in at.x() - 2..=at.x() + 2 {
                    for z in at.z() - 2..=at.z() + 2 {
                        dropped |= engine.zones.zone(x, 0, z).is_some_and(|zn| {
                            zn.get_obj(x, z, bones, Some(me)).is_some()
                                && zn.get_obj(x, z, meat, Some(me)).is_some()
                        });
                    }
                }
                if dropped {
                    break;
                }
            }
            assert_eq!(dropped, level == 47, "bones and rat meat at {level} Slayer");
        }

        // The journal is the game's own, earlier lines struck out.
        engine.harness_close_modal(client.pid);
        let text = journal(engine, &mut client);
        for line in [
            "Having spoken to Olaf Hradson",
            "I have found the treasure and defeated Ulfric.",
            "QUEST COMPLETE!",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
        set_varp(engine, &client, "olaf_var", 60);
        let text = journal(engine, &mut client);
        assert!(
            text.contains("I have gained access to Sven"),
            "stage 60: {text}"
        );
        assert!(!text.contains("QUEST COMPLETE!"), "stage 60: {text}");
        no_script_errors(engine, "brine rats");
    });
}

/// Local (x, z) of the brine rat cave, mapsquare (42,158).
fn cave(x: u16, z: u16) -> (u16, u16) {
    (WALK_X0 + x, 10112 + z)
}

/// Walks there by clicking, clicking again when a fight takes the player off the way. False when
/// the player does not arrive, a slip off the walkway included.
fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) -> bool {
    for _ in 0..40 {
        let (x, _, z) = coord(engine, client);
        if (x, z) == to {
            return true;
        }
        if z < 10000 {
            return false;
        }
        keep_alive(engine, client);
        client.move_gameclick(to.0, to.1);
        run(engine, client, 5);
    }
    let (x, _, z) = coord(engine, client);
    (x, z) == to
}

/// Takes the barrel that spawns at `at`.
fn take_barrel(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16)) {
    let barrel = id(engine, "obj", "olaf2_walkway_repair_barrel");
    let had = held(engine, client, "olaf2_walkway_repair_barrel_inv");
    assert!(
        walk(engine, client, at),
        "walk to the barrel at {at:?}: {:?}",
        coord(engine, client)
    );
    client.op_obj(3, at.0, at.1, barrel);
    let said = run(engine, client, 6);
    assert_eq!(
        held(engine, client, "olaf2_walkway_repair_barrel_inv"),
        had + 1,
        "{said:?}"
    );
}

/// Walks the cave leg by leg: one click does not route across the whole of it.
fn walk_legs(engine: &mut Engine, client: &mut HarnessClient, legs: &[(u16, u16)]) -> bool {
    legs.iter().all(|&(x, z)| walk(engine, client, cave(x, z)))
}

/// Kills the skeleton behind the skull wall nearest to the player and takes its key. Returns the key's number.
fn skeleton_key(engine: &mut Engine, client: &mut HarnessClient) -> usize {
    let want: Vec<TypeId> = ["40", "40_b", "40_c", "50", "50_b", "50_c", "60", "60_b"]
        .iter()
        .map(|n| id(engine, "npc", &format!("olaf2_undead_viking_lvl{n}")))
        .collect();
    let keys: Vec<TypeId> = (1..=5)
        .map(|n| id(engine, "obj", &format!("olaf2_gate_key_{n}")))
        .collect();
    let (px, _, pz) = coord(engine, client);
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| want.contains(&n.npc.uid.id()))
        .filter(|n| {
            let c = n.npc.pathing.coord;
            c.x() < cave(33, 0).0 && c.z() >= cave(0, 40).1
        })
        .min_by_key(|n| {
            let c = n.npc.pathing.coord;
            c.x().abs_diff(px).max(c.z().abs_diff(pz))
        })
        .map(|n| n.npc.uid.nid())
        .expect("a skeleton fremennik is spawned");
    let me = engine.harness_player(client.pid).unwrap().uid.username37();
    let mut at = (px, pz);
    for _ in 0..40 {
        keep_alive(engine, client);
        if let Some(npc) = engine.get_npc_mut(nid) {
            at = (npc.npc.pathing.coord.x(), npc.npc.pathing.coord.z());
            let levels = &mut npc.npc.stats.levels;
            if levels[NpcStat::Hitpoints as usize] > 0 {
                levels[NpcStat::Hitpoints as usize] = 1;
                levels[NpcStat::Defence as usize] = 1;
            }
            client.op_npc(2, nid);
        }
        run(engine, client, 8);
        for x in at.0 - 2..=at.0 + 2 {
            for z in at.1 - 2..=at.1 + 2 {
                for (n, key) in keys.iter().enumerate() {
                    if engine
                        .zones
                        .zone(x, 0, z)
                        .is_some_and(|zn| zn.get_obj(x, z, *key, Some(me)).is_some())
                    {
                        client.op_obj(3, x, z, *key);
                        run(engine, client, 8);
                        assert_eq!(
                            held(engine, client, &format!("olaf2_gate_key_{}", n + 1)),
                            1
                        );
                        return n + 1;
                    }
                }
            }
        }
    }
    panic!("no key from the skeleton");
}

/// From the tree down the hole, to the skull wall and through it, solving it the first time.
fn into_the_far_room(engine: &mut Engine, client: &mut HarnessClient) {
    go(engine, client, BESIDE_TREE);
    settle(engine, client, 2);
    let slot = slot_of(engine, client, "spade");
    let spade = id(engine, "obj", "spade");
    client.if_button(1, BACKPACK, slot, spade);
    run(engine, client, 8);
    assert_eq!(coord(engine, client).2 / 64, 158, "dug into the cave");
    let to_wall = [
        (13, 9),
        (20, 8),
        (27, 9),
        (34, 10),
        (42, 10),
        (47, 13),
        (43, 17),
        (46, 22),
        (47, 27),
        (40, 28),
        (34, 30),
        (27, 31),
        (22, 34),
        (20, 35),
    ];
    assert!(
        walk_legs(engine, client, &to_wall),
        "entrance to skull wall: {:?}",
        coord(engine, client)
    );
    let wall = id(engine, "loc", "olaf2_skull_puzzle_wall");
    let (wx, wz) = cave(19, 35);
    if (varp(engine, client, "olaf2_extra_var") >> 1) & 1 == 0 {
        for _ in 0..3 {
            keep_alive(engine, client);
            client.op_loc(1, wx, wz, wall);
            run(engine, client, 4);
            for name in ["right", "top", "left", "bottom", "confirm"] {
                lever(engine, client, &format!("olaf2_lever_{name}"));
            }
            if (varp(engine, client, "olaf2_extra_var") >> 1) & 1 == 1 {
                break;
            }
        }
        assert_eq!(
            (varp(engine, client, "olaf2_extra_var") >> 1) & 1,
            1,
            "skull wall solved"
        );
        run(engine, client, 2);
    }
    client.op_loc(1, wx, wz, wall);
    run(engine, client, 8);
    let (x, _, z) = coord(engine, client);
    assert!(x < wx, "through the skull wall: {x},{z}");
}

/// Olaf's Quest from the first words to the reward. Only The Fremennik Trials' end state, the
/// skills and the tools (axe, tinderbox, spade) are given; everything else is earned.
#[test]
fn olaf_whole_quest() {
    const AGILITY: usize = 16;
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "olaf_all");
        give(engine, &client, 1, "tinderbox", 1);
        give(engine, &client, 2, "spade", 1);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.base_levels[AGILITY] = 99;
            player.stats.levels[AGILITY] = 99;
        }

        // Olaf, the tree, Olaf.
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        talk(engine, &mut client, &[]);
        client.if_button(
            1,
            (i32::from(QUEST_INTRO) << 16) | i32::from(YES),
            0xFFFF,
            TypeId::NULL,
        );
        converse(engine, &mut client, &[], 200);
        go(engine, &client, BESIDE_TREE);
        settle(engine, &mut client, 2);
        chop(engine, &mut client, 30);
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        talk(engine, &mut client, &[]);

        // Ingrid and Volf give the food.
        for (npc, at) in [("olaf_ingrid", INGRID), ("olaf_volf", VOLF)] {
            go(engine, &client, (at.0 + 1, at.1));
            settle(engine, &mut client, 2);
            talk_npc(engine, &mut client, npc, &[]);
        }

        // The planks, the fire, the map.
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        talk(engine, &mut client, &[]);
        let fire = id(engine, "loc", "olaf_multi_fire");
        let plank = id(engine, "obj", "olaf_woodplank");
        let slot = slot_of(engine, &client, "olaf_woodplank");
        client.op_loc_t(FIRE.0, FIRE.1, fire, BACKPACK, slot, plank);
        run(engine, &mut client, 12);
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        talk(
            engine,
            &mut client,
            &["Alright, here, have some food. Now give me the map."],
        );
        assert_eq!(held(engine, &client, "olaf_treasuremap"), 1);

        // Down the hole and through the skull wall.
        into_the_far_room(engine, &mut client);

        // A skeleton's key and two barrels, both in the room behind the wall.
        let mut key = skeleton_key(engine, &mut client);
        assert!(
            walk_legs(engine, &mut client, &[(16, 43), (16, 49), (22, 49)]),
            "to the barrels: {:?}",
            coord(engine, &client)
        );
        take_barrel(engine, &mut client, cave(28, 52));
        take_barrel(engine, &mut client, cave(25, 48));

        // The walkway and the gate. A slip puts the player back by the tree: dig and come again.
        let barrel = id(engine, "obj", "olaf2_walkway_repair_barrel_inv");
        let gate = id(engine, "loc", "olaf2_rusty_gate_puzzle");
        // The chest is opened from the south: the wreck closes the other sides.
        let beside_chest = (CHEST.0, CHEST.1 - 1);
        let across = [(43, 55), (49, 55), (54, 50), (52, 51)];
        let mut there = false;
        for _ in 0..60 {
            let (x, _, z) = coord(engine, &client);
            if z < 10000 {
                into_the_far_room(engine, &mut client);
                continue;
            }
            if (x, z) == beside_chest {
                there = true;
                break;
            }
            if x > GATE.0 {
                walk_legs(engine, &mut client, &across);
                continue;
            }
            keep_alive(engine, &client);
            let gap = [(1u32, 33u16, 3u32), (2, 35, 4)]
                .into_iter()
                .find(|&(_, _, bit)| varbit(engine, &client, bit, bit) == 0);
            if let Some((n, stand, _)) = gap {
                if walk(engine, &mut client, walk_at(stand)) {
                    let slot = slot_of(engine, &client, "olaf2_walkway_repair_barrel_inv");
                    let hotspot = id(engine, "loc", &format!("olaf2_invis_hotspot_barrel{n}"));
                    let (hx, hz) = walk_at(stand + 1);
                    client.op_loc_t(hx, hz, hotspot, BACKPACK, slot, barrel);
                    run(engine, &mut client, 4);
                }
            } else if (1..=5).all(|n| held(engine, &client, &format!("olaf2_gate_key_{n}")) == 0) {
                // A fall past the gate costs another key.
                key = skeleton_key(engine, &mut client);
            } else if walk(engine, &mut client, walk_at(36)) {
                let shape = KEY_SHAPES[key - 1];
                client.op_loc(1, GATE.0, GATE.1, gate);
                run(engine, &mut client, 4);
                lock(engine, &mut client, &format!("olaf2_{shape}_lock_button"));
                run(engine, &mut client, 6);
            }
        }
        assert!(
            there,
            "past the gate to the chest: {:?}",
            coord(engine, &client)
        );

        // The wreck, Ulfric and the chest.
        keep_alive(engine, &client);
        open_chest(engine, &mut client);
        let nid = *ulfric(engine).first().expect("Ulfric rises");
        for _ in 0..30 {
            if ulfric(engine).is_empty() {
                break;
            }
            keep_alive(engine, &client);
            if let Some(npc) = engine.get_npc_mut(nid) {
                let levels = &mut npc.npc.stats.levels;
                if levels[NpcStat::Hitpoints as usize] > 0 {
                    levels[NpcStat::Hitpoints as usize] = 1;
                    levels[NpcStat::Defence as usize] = 1;
                }
            }
            client.op_npc(2, nid);
            run(engine, &mut client, 10);
        }
        assert!(
            walk(engine, &mut client, beside_chest),
            "{:?}",
            coord(engine, &client)
        );
        open_chest(engine, &mut client);
        assert_eq!(stage(engine, &client), 80, "Olaf's Quest complete");
        assert_eq!(held(engine, &client, "coins"), 20_000);
        assert_eq!(held(engine, &client, "ruby"), 4);
        no_script_errors(engine, "whole quest");
    });
}
