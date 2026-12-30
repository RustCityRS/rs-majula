//! Defender of Varrock at 647 (`quests/quest_defender`, `areas/area_varrock/scripts/captain_rovin.rs2`).
//!
//! Sources: cache 786 (zemo_main 10 = started, 250 = complete; struct 655's requirements,
//! 2 quest points); rs-majula-spec 647/quests/defender_of_varrock.toml (rewards); dialogue from
//! the RS3 wiki transcript (Wayback 2025-08-20), not a dated 2011 source. The stages between 10
//! and 250 are this build's own.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_pack::types::NpcStat;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());
const QUEST_INTRO: u16 = 178;
const START_YES: i32 = 73;
const BACKPACK: i32 = 149 << 16;
/// Every armoured zombie the map spawns.
const ZOMBIES: [&str; 10] = [
    "armoured_zombie",
    "armoured_zombie_8150",
    "armoured_zombie_8151",
    "armoured_zombie_8152",
    "armoured_zombie_8153",
    "armoured_zombie_8154",
    "armoured_zombie_8155",
    "armoured_zombie_8156",
    "armoured_zombie_8157",
    "armoured_zombie_8158",
];
/// Cache 786's map.
const TRAIL: [(&str, (u16, u16)); 18] = [
    ("zemo_trail_b1_ground", (3209, 3686)),
    ("zemo_trail_d1_ground", (3198, 3670)),
    ("zemo_trail_d2_ground", (3200, 3661)),
    ("zemo_trail_e1_ground", (3203, 3663)),
    ("zemo_trail_e2_ground", (3204, 3661)),
    ("zemo_trail_c2_ground", (3208, 3663)),
    ("zemo_trail_f1_ground", (3210, 3648)),
    ("zemo_trail_f2_1bones_mid_01", (3202, 3644)),
    ("zemo_trail_g1_ground", (3200, 3656)),
    ("zemo_trail_g2_ground", (3200, 3644)),
    ("zemo_trail_g3_ground", (3201, 3633)),
    ("zemo_trail_k3_ground", (3233, 3639)),
    ("zemo_trail_o1_ground", (3241, 3643)),
    ("zemo_trail_p2_rocks_small_soft_03", (3245, 3660)),
    ("zemo_trail_s1_ground", (3249, 3635)),
    ("zemo_trail_s2_ground", (3254, 3632)),
    ("zemo_trail_t1_ground", (3242, 3641)),
    ("zemo_trail_t2_ground", (3240, 3641)),
];
const TRAPDOOR: (u16, u16) = (3240, 3606);
const DEFENCE: usize = 1;
const SMITHING: usize = 13;
const MINING: usize = 14;
const AGILITY: usize = 16;
const HUNTER: usize = 21;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("varp.pack names {name}"))
        .id
        .g2()
}

/// A player beside Captain Rovin with the requirements met (`ready`) and zemo_main at `stage`.
fn visit(engine: &mut Engine, ready: bool, stage: i32) -> HarnessClient {
    visit_npc(engine, "captain_rovin", ready, stage)
}

/// The same player, beside the spawned npc `name`.
fn visit_npc(engine: &mut Engine, name: &str, ready: bool, stage: i32) -> HarnessClient {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning("defender").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    world::meet(engine, client.pid, nid);
    let vars: Vec<(u16, i32)> = [
        ("zemo_base1", stage),
        ("squire", 7),
        ("demonstart", 3),
        ("crestquest", 11),
        ("ikov", 80),
        ("phoenixgang", 7),
        ("runemysteries", 6),
    ]
    .iter()
    .map(|&(n, v)| (varp(engine, n), v))
    .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (id, v) in vars {
        player.vars.set(id, VarValue::Int(v));
    }
    if ready {
        for s in [AGILITY, HUNTER] {
            player.stats.levels[s] = 51;
            player.stats.base_levels[s] = 51;
        }
        player.stats.levels[SMITHING] = 54;
        player.stats.base_levels[SMITHING] = 54;
        player.stats.levels[MINING] = 59;
        player.stats.base_levels[MINING] = 59;
    }
    for _ in 0..3 {
        engine.tick();
        client.packets();
    }
    talk_to(&mut client, nid);
    client
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = varp(engine, "zemo_base1");
    engine.harness_player(client.pid).unwrap().vars.get(v).as_int() & 0xFF
}

#[test]
fn rovin_refuses_a_player_below_the_skill_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visit(engine, false, 0);
        let talk = converse(engine, &mut client, &["Just exploring"], 200);
        assert!(talk.said("Well go and do it somewhere else!"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn rovin_opens_the_quest_window_for_a_qualified_player() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visit(engine, true, 0);
        let talk = converse(engine, &mut client, &["Just exploring", "Ooh, good"], 300);
        assert!(talk.said("HARTWIN, GET UP HERE!"), "{:?}", talk.texts);
        assert!(
            engine.harness_player(client.pid).unwrap().is_interface_open(QUEST_INTRO),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 0, "not started until Accept");
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn rovin_at_each_stage_talks_without_script_errors() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (at, line) in [
            (10, "Are you ready to get going"),
            (20, "Haven't you two made it"),
            (120, "what news from your scouting mission"),
            (130, "Have you spoken to that dwarf yet?"),
            (180, "Any progress on finding the descendant"),
        ] {
            let mut client = visit(engine, true, at);
            let talk = converse(engine, &mut client, &["No"], 300);
            assert!(
                talk.texts.iter().any(|t| t.to_lowercase().contains(&line.to_lowercase())),
                "stage {at}: {:?}",
                talk.texts
            );
            assert!(engine.script_errors.take().is_empty(), "stage {at}");
        }
    });
}

#[test]
fn rovin_completes_the_quest_with_2011_rewards() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visit(engine, true, 230);
        let before = engine.harness_player(client.pid).unwrap().stats.xp;
        converse(engine, &mut client, &[], 400);
        assert_eq!(stage(engine, &client), 250);
        let after = engine.harness_player(client.pid).unwrap().stats.xp;
        for (s, xp) in [(HUNTER, 150_000), (SMITHING, 100_000), (MINING, 100_000), (DEFENCE, 100_000), (AGILITY, 20_000)] {
            assert_eq!(after[s] - before[s], xp, "skill {s}");
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

fn has_item(engine: &Engine, client: &HarnessClient, name: &str) -> bool {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) > 0
}

fn give(engine: &mut Engine, client: &HarnessClient, name: &str) {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap().set(5, o, 1);
}

#[test]
fn quest_runs_from_the_scouting_report_to_completion() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // 120 -> 130: Rovin hears the Zemouregal report.
        let mut client = visit(engine, true, 120);
        let talk = converse(engine, &mut client, &[], 600);
        assert!(talk.said("Zemouregal! Are you sure?"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 130);
        // 130 -> 140: Thurgo hands out the scrap of paper.
        let mut client = visit_npc(engine, "thurgo", true, 130);
        let talk = converse(engine, &mut client, &["I'd like to ask about the Shield"], 900);
        assert!(talk.said("Well, you could go to Camdozaal."), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 140);
        assert!(has_item(engine, &client, "zemo_camdozaal_coords"));
        // 170 -> 180: Rovin gives the shield.
        let mut client = visit(engine, true, 170);
        converse(engine, &mut client, &[], 600);
        assert_eq!(stage(engine, &client), 180);
        assert!(has_item(engine, &client, "the_shield_of_arrav"));
        // 180: each descendant tries the shield without result; the Fitzharmon hint comes out.
        for (npc, opts) in [
            ("king_roald", vec!["Talk about the zombie"]),
            ("horvik_the_armourer", vec!["Talk about the zombie"]),
            ("curator", vec!["Talk about the zombie"]),
            ("reldo_normal", vec!["Talk about the zombie"]),
        ] {
            let mut client = visit_npc(engine, npc, true, 180);
            give(engine, &client, "the_shield_of_arrav");
            let talk = converse(engine, &mut client, &opts, 900);
            assert!(talk.texts.iter().any(|t| t.contains("zombie") || t.contains("Zombie")), "{npc}: {:?}", talk.texts);
            assert_eq!(stage(engine, &client), 180, "{npc}");
            assert!(engine.script_errors.take().is_empty(), "{npc}");
        }
        // 180 -> 230 is Dimintheis (the full-path test below).
    });
}

/// The dungeon's progress is kept: zemo_base2 holds the trail and the forge's flags.
#[test]
fn defenders_varps_are_saved() {
    runner::on_loaded_engine(|engine| {
        for name in ["zemo_base1", "zemo_base2"] {
            let varp = engine.cache.varps.get_by_debugname(name).unwrap();
            assert!(varp.scope == VarPlayerScope::Perm, "{name} is saved");
        }
    });
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for tick in 0..ticks {
        if tick % 20 == 0 {
            client.send(rs_protocol::network::game::client_prot::ClientProt::NoTimeout, &[]);
        }
        if let Some(player) = engine.harness_player_mut(client.pid) {
            life::set(player, 990 * life::SCALE);
        }
        engine.tick();
        let packets = client.packets();
        t.texts.extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(HarnessClient::game_messages(&packets).into_iter().map(|(_, m)| m));
    }
    t
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).unwrap_or_else(|| panic!("no obj {name}")).id
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = obj_id(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as u32
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = obj_id(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as u16
}

fn give_at(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj_id(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot.into(), o, 1);
}

/// Walks there as a click on the floor does: the server finds the way, or the test fails.
fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) {
    client.move_gameclick(to.0, to.1);
    for tick in 0..150 {
        if tick % 25 == 24 {
            client.move_gameclick(to.0, to.1);
        }
        settle(engine, client, 1);
        if coord(engine, client) == to {
            return;
        }
    }
    panic!("walking to {to:?}, stuck at {:?}", coord(engine, client));
}

/// The boxes and chat an op brings.
fn shown(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let mut t = settle(engine, client, 12);
    if !t.texts.is_empty() {
        let more = converse(engine, client, &[], 100);
        t.texts.extend(more.texts);
        t.messages.extend(more.messages);
    }
    t
}

/// Op 1 (or the held `obj`) on the loc at `at`, from where the player stands.
fn op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: Option<&str>,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    let id = loc_id(engine, loc);
    match obj {
        None => client.op_loc(1, at.0, at.1, id),
        Some(name) => {
            let slot = slot_of(engine, client, name);
            let o = obj_id(engine, name);
            client.op_loc_t(at.0, at.1, id, BACKPACK, slot, o);
        }
    }
    shown(engine, client)
}

/// The same from each walkable tile about the loc in turn, until it is reached.
fn reach(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: Option<&str>,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&d| d != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    for (dx, dz) in tiles {
        let (ax, az) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(ax, az, 0, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, ax, 0, az);
        settle(engine, client, 2);
        let t = op(engine, client, obj, loc, (x, z));
        if !t.messages.iter().any(|m| m == "I can't reach that!") {
            return t;
        }
    }
    panic!("{loc} at {:?} was never reached", (x, z));
}

/// Talks to a spawned npc (a long journey is moved), taking `choices`.
fn call_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"));
    world::meet(engine, client.pid, nid);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 900);
    assert!(talk.unanswered.is_none(), "{name}: {:?}", talk.unanswered);
    talk
}

/// Kills the armoured zombie nearest the player with the player's own attack (its life cut to
/// one hit), and returns the tile its red mist is left on.
fn kill_zombie(engine: &mut Engine, client: &mut HarnessClient) -> (u16, u16) {
    let ids: Vec<TypeId> = ZOMBIES
        .iter()
        .filter_map(|n| engine.cache.npcs.get_by_debugname(n).map(|t| t.id))
        .collect();
    let from = coord(engine, client);
    let mut found: Vec<(u16, Nid)> = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| ids.contains(&n.npc.uid.id()))
        .map(|n| {
            let c = n.npc.pathing.coord;
            (c.x().abs_diff(from.0).max(c.z().abs_diff(from.1)), n.npc.uid.nid())
        })
        .filter(|&(d, _)| d < 40)
        .collect();
    found.sort_by_key(|&(d, _)| d);
    for &(_, nid) in found.iter().take(6) {
        let Some(n) = engine.get_npc(nid) else { continue };
        let (at, kind) = (n.npc.pathing.coord, n.npc.uid.id());
        let Some(beside) = world::beside(0, at.x(), at.z()) else { continue };
        world::hold(engine, nid);
        engine.harness_telejump(client.pid, beside.0, 0, beside.1);
        settle(engine, client, 2);
        client.op_npc(2, nid);
        let mut last = (at.x(), at.z());
        for _ in 0..80 {
            match engine.get_npc_mut(nid) {
                Some(n) if n.npc.uid.id() == kind && n.npc.stats.levels[NpcStat::Hitpoints as usize] > 0 => {
                    n.npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
                    last = (n.npc.pathing.coord.x(), n.npc.pathing.coord.z());
                }
                _ => {
                    settle(engine, client, 8);
                    return last;
                }
            }
            settle(engine, client, 1);
        }
    }
    panic!("no armoured zombie near {from:?} died");
}

/// Kills three zombies and bottles each one's mist.
fn three_bottles(engine: &mut Engine, client: &mut HarnessClient) {
    let mut filled = held(engine, client, "zemo_mist_bottle_full");
    for _ in 0..6 {
        if filled >= 3 {
            return;
        }
        let at = kill_zombie(engine, client);
        reach(engine, client, Some("zemo_mist_bottle_empty"), "zemo_red_mist", at);
        filled = held(engine, client, "zemo_mist_bottle_full");
    }
    assert!(filled >= 3, "three bottles of mist, got {filled}");
}

/// From Rovin to the reward through the npcs the map spawns and the locs on it. No stage is set
/// by hand; long journeys are moved; the dungeon is walked.
#[test]
fn the_quest_plays_from_the_first_talk_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("defender_full").expect("login");
        settle(engine, &mut client, 10);
        let vars: Vec<(u16, i32)> = [
            ("squire", 7),
            ("demonstart", 3),
            ("crestquest", 11),
            ("ikov", 80),
            ("phoenixgang", 7),
            ("runemysteries", 6),
        ]
        .iter()
        .map(|&(n, v)| (varp(engine, n), v))
        .collect();
        let player = engine.harness_player_mut(client.pid).unwrap();
        for (id, v) in vars {
            player.vars.set(id, VarValue::Int(v));
        }
        for s in 0..player.stats.levels.len() {
            player.stats.levels[s] = 99;
            player.stats.base_levels[s] = 99;
            player.stats.xp[s] = 130_344_310;
        }
        // Brought along: each is sold, mined or baked elsewhere in the game.
        for (slot, name) in ["spade", "rune_pickaxe", "torch_lit", "blurite_ore", "redberry_pie"]
            .iter()
            .enumerate()
        {
            give_at(engine, &client, slot as u16, name);
        }

        // Rovin, the window, Hartwin, the graveyard.
        let rovin = call_on_start(engine, &mut client);
        assert!(rovin, "the quest window");
        assert_eq!(stage(engine, &client), 20);
        assert!(coord(engine, &client).1 > 3520, "in the Wilderness: {:?}", coord(engine, &client));

        for (loc, at) in TRAIL {
            reach(engine, &mut client, None, loc, at);
        }
        assert_eq!(held(engine, &client, "zemo_trail_key"), 1, "the grubby key");

        reach(engine, &mut client, None, "zemo_trapdoor", TRAPDOOR);
        assert_eq!(stage(engine, &client), 60);
        assert!(coord(engine, &client).1 > 9000, "under the temple: {:?}", coord(engine, &client));
        for z in [10, 11, 12] {
            let at = (50 * 64 + 37, 156 * 64 + z);
            let o = obj_id(engine, "zemo_mist_bottle_empty");
            engine.harness_telejump(client.pid, at.0, 0, at.1);
            settle(engine, &mut client, 2);
            client.op_obj(3, at.0, at.1, o);
            settle(engine, &mut client, 3);
        }
        assert_eq!(held(engine, &client, "zemo_mist_bottle_empty"), 3, "bottles");

        // The first door: walked to, opened with three bottles.
        three_bottles(engine, &mut client);
        walk(engine, &mut client, (3217, 10011));
        op(engine, &mut client, None, "zemo_base_gate_closed", (3216, 10011));
        assert_eq!(stage(engine, &client), 80);
        assert_eq!(coord(engine, &client), (3215, 10011), "through the first door");

        three_bottles(engine, &mut client);
        walk(engine, &mut client, (3219, 10037));
        op(engine, &mut client, None, "zemo_base_gate_closed2", (3220, 10037));
        assert_eq!(stage(engine, &client), 100);
        assert_eq!(coord(engine, &client), (3220, 10037), "through the second door");

        walk(engine, &mut client, (3241, 10032));
        op(engine, &mut client, None, "zemo_base_lvl2_balcony2", (3241, 10031));
        assert_eq!(stage(engine, &client), 120);
        assert_eq!(held(engine, &client, "poh_tablet_varrockteleport"), 1);

        call_on(engine, &mut client, "captain_rovin", &[]);
        assert_eq!(stage(engine, &client), 130);
        call_on(engine, &mut client, "thurgo", &["I'd like to ask about the Shield"]);
        assert_eq!(stage(engine, &client), 140);

        // Camdozaal: dig, mine, go down, the pie, the forge, the vision.
        engine.harness_telejump(client.pid, 3010, 0, 3497);
        settle(engine, &mut client, 3);
        let slot = slot_of(engine, &client, "spade");
        client.if_button(1, BACKPACK, slot, obj_id(engine, "spade"));
        settle(engine, &mut client, 6);
        assert_eq!(stage(engine, &client), 150);
        reach(engine, &mut client, Some("rune_pickaxe"), "zemo_ramano_entrance", (3010, 3498));
        assert_eq!(stage(engine, &client), 160);
        reach(engine, &mut client, None, "zemo_ramano_entrance", (3010, 3498));
        assert_eq!(coord(engine, &client), (3040, 9905), "down the hole");
        let ramarno = engine.cache.npcs.get_by_debugname("zemo_ramarno").unwrap().id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == ramarno)
            .map(|n| n.npc.uid.nid())
            .expect("Ramarno is spawned");
        world::meet(engine, client.pid, nid);
        settle(engine, &mut client, 3);
        let slot = slot_of(engine, &client, "redberry_pie");
        client.op_npc_t(nid, BACKPACK, slot, obj_id(engine, "redberry_pie"));
        settle(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "redberry_pie"), 0, "the pie");
        reach(engine, &mut client, Some("blurite_ore"), "the_sacred_forge", (3048, 9879));
        assert_eq!(held(engine, &client, "blurite_ore"), 0);
        call_on(engine, &mut client, "zemo_ramarno", &[]);
        assert_eq!(stage(engine, &client), 170);

        call_on(engine, &mut client, "captain_rovin", &[]);
        assert_eq!(stage(engine, &client), 180);
        assert_eq!(held(engine, &client, "the_shield_of_arrav"), 1);
        call_on(engine, &mut client, "zemo_dimintheis_original", &["Talk about the zombie"]);
        assert_eq!(stage(engine, &client), 230);
        let before = engine.harness_player(client.pid).unwrap().stats.xp;
        call_on(engine, &mut client, "captain_rovin", &[]);
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 250);
        let after = engine.harness_player(client.pid).unwrap().stats.xp;
        assert_eq!(after[HUNTER] - before[HUNTER], 150_000);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

/// Rovin's first talk, the quest window's Accept, and "let's get going".
fn call_on_start(engine: &mut Engine, client: &mut HarnessClient) -> bool {
    call_on(engine, client, "captain_rovin", &["Just exploring", "Ooh, good"]);
    if !engine.harness_player(client.pid).unwrap().is_interface_open(QUEST_INTRO) {
        return false;
    }
    client.if_button(1, (i32::from(QUEST_INTRO) << 16) | START_YES, 0xFFFF, TypeId::NULL);
    let talk = converse(engine, client, &["Okay, let's get going."], 300);
    settle(engine, client, 5);
    talk.unanswered.is_none()
}
