//! One Small Favour at 647 (`quests/quest_one_small_favour`): start with Yanni Salika, and the
//! hand-in that pays a key ring and two lamps (spec rs-majula-spec 647/quests/one_small_favour.toml).

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
const SMITHING: usize = 13;
const HERBLORE: usize = 15;
const AGILITY: usize = 16;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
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

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "one_small_favour")
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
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
        engine.cycle();
    }
    client.packets();
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| walkable(x, level, z))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Stands beside the npc and clicks Talk-to.
fn click(engine: &mut Engine, client: &mut HarnessClient, npc: &str) {
    let want = id(engine, "npc", npc);
    let (nid, level, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("the npc is spawned");
    world::calm(engine, x, z, 12);
    let (sx, sz) = beside(x, level, z);
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
}

/// Talks to `npc`, taking `choices`.
fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) -> Conversation {
    click(engine, client, npc);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}


fn set_stat(engine: &mut Engine, client: &HarnessClient, stat: usize, level: i32) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[stat] = level as _;
    player.stats.base_levels[stat] = level as _;
}

/// Logs in having met every requirement, at stage `stage`.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "runemysteries", 6);
    set_var(engine, &client, "druidquest", 4);
    set_var(engine, &client, "junglepotion", 12);
    set_var(engine, &client, "zombiequeen", 15);
    set_stat(engine, &client, AGILITY, 36);
    set_stat(engine, &client, CRAFTING, 25);
    set_stat(engine, &client, HERBLORE, 18);
    set_stat(engine, &client, SMITHING, 30);
    set_var(engine, &client, "one_small_favour", stage);
    client
}

const START: [&str; 3] = [
    "Is there anything else interesting to do around here?",
    "Ok, see you in a tick!",
    "I'll get going then!",
];

#[test]
fn yanni_starts_the_quest_only_with_every_requirement() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_start", 0);
        set_stat(engine, &client, SMITHING, 29);
        click(engine, &mut client, "shiloantiques");
        let t = converse(engine, &mut client, &START[..1], 300);
        assert!(
            t.unanswered.as_ref().is_some_and(|o| !o.iter().any(|s| s.starts_with("Ok, see you"))),
            "{:?}",
            t.unanswered
        );
        assert_eq!(stage(engine, &client), 0, "a requirement short");

        set_stat(engine, &client, SMITHING, 30);
        talk(engine, &mut client, "shiloantiques", &START);
        assert_eq!(stage(engine, &client), 5, "started");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "script errors");
    });
}

#[test]
fn yanni_pays_a_key_ring_and_two_lamps_on_the_hand_in() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_finish", 220);
        give(engine, &client, 0, "favour_mahogany_log");
        let qp = var(engine, &client, "qp");
        talk(
            engine,
            &mut client,
            "shiloantiques",
            &["Here's the red mahogany you asked for."],
        );
        assert_eq!(stage(engine, &client), 285, "complete");
        // Quest points are re-summed: the four prerequisites (1+4+1+2) plus this quest's 2, from the points held before.
        assert_eq!(var(engine, &client, "qp") - qp, 10, "quest points");
        assert_eq!(held(engine, &client, "favour_key_ring"), 1);
        assert_eq!(held(engine, &client, "thosf_reward_lamp"), 2);
        assert_eq!(held(engine, &client, "favour_mahogany_log"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "script errors");
    });
}

#[test]
fn yanni_reissues_a_lost_lamp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_lamp", 285);
        give(engine, &client, 0, "thosf_reward_lamp");
        talk(
            engine,
            &mut client,
            "shiloantiques",
            &["I've lost one of my lamps."],
        );
        assert_eq!(held(engine, &client, "thosf_reward_lamp"), 2);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "script errors");
    });
}

const AGGIE_TALK: &str = "Talk about One Small Favour.";

#[test]
fn aggie_johanhus_fred_and_seth_pass_the_favour_along() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_chain", 20);
        talk(
            engine,
            &mut client,
            "aggie",
            &[
                AGGIE_TALK,
                "Let me guess, you're going to ask me to do you a favour?",
                "No way...I've had enough of doing favours for people.",
            ],
        );
        assert_eq!(stage(engine, &client), 20, "declined");
        let mut client = login(engine, "favour_chain2", 20);
        let said = talk(
            engine,
            &mut client,
            "aggie",
            &[
                AGGIE_TALK,
                "Let me guess, you're going to ask me to do you a favour?",
                "Oh, Ok, I'll see if I can find Jimmy.",
            ],
        );
        assert!(
            engine.harness_player(client.pid).is_some(),
            "player gone after Aggie: {:?} {:?}",
            said.texts,
            said.messages
        );
        assert_eq!(stage(engine, &client), 25, "agreed to find Jimmy");

        talk(
            engine,
            &mut client,
            "favour_johanhus_ulsbrecht",
            &[
                "I'm looking for Jimmy the Chisel.",
                "And I suppose you need me to do you a favour?",
                "Ok, Jimmy has to be worth more than a few scrawny chickens!",
            ],
        );
        assert_eq!(stage(engine, &client), 30, "agreed to Johanhus's deal");

        talk(
            engine,
            &mut client,
            "fred_the_farmer",
            &["I need to talk to you about Jimmy."],
        );
        assert_eq!(stage(engine, &client), 35, "told Fred");

        talk(
            engine,
            &mut client,
            "favour_seth_groats",
            &["Oh, ok! I guess it's not that much further to Varrock!"],
        );
        assert_eq!(stage(engine, &client), 40, "sent to Horvik");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "script errors");
    });
}

#[test]
fn seth_takes_five_chicken_cages_and_the_news_runs_back_to_aggie() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_return", 195);
        talk(engine, &mut client, "favour_seth_groats", &[]);
        assert_eq!(stage(engine, &client), 195, "no cages");
        for slot in 0..4 {
            give(engine, &client, slot, "favour_chicken_cage");
        }
        talk(engine, &mut client, "favour_seth_groats", &[]);
        assert_eq!(stage(engine, &client), 195, "four cages");
        assert_eq!(held(engine, &client, "favour_chicken_cage"), 4);
        give(engine, &client, 4, "favour_chicken_cage");
        talk(engine, &mut client, "favour_seth_groats", &[]);
        assert_eq!(stage(engine, &client), 200, "Seth has the cages");
        assert_eq!(held(engine, &client, "favour_chicken_cage"), 0);

        talk(
            engine,
            &mut client,
            "favour_johanhus_ulsbrecht",
            &["You're in luck, I've managed to swing that chicken deal for you."],
        );
        assert_eq!(stage(engine, &client), 205, "Jimmy released");

        talk(engine, &mut client, "aggie", &[AGGIE_TALK]);
        assert_eq!(stage(engine, &client), 210, "Aggie told");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "script errors");
    });
}

#[test]
fn the_ham_trapdoor_climbs_down_and_the_ladder_climbs_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_trapdoor", 0);
        // The trapdoor stands open once its multivar (marketthief bits 14-15) reads 1.
        set_var(engine, &client, "marketthief", 1 << 14);
        let (sx, sz) = beside(3165, 0, 3252);
        engine.harness_telejump(client.pid, sx, 0, sz);
        settle(engine, &mut client, 3);
        assert!(walkable(3149, 0, 9652), "the tile below the trapdoor");
        assert!(walkable(3165, 0, 3251), "the tile above the ladder");
        let open = loc_id(engine, "ham_multi_trapdoor");
        client.op_loc(1, 3165, 3252, open);
        settle(engine, &mut client, 8);
        let (_, z) = coord(engine, &client);
        assert!(z > 9000, "down in the HAM cellar, at z {z}");

        let ladder = loc_id(engine, "osf_ham_ladder");
        client.op_loc(1, 3149, 9653, ladder);
        settle(engine, &mut client, 8);
        let (_, z) = coord(engine, &client);
        assert!(z < 4000, "back on the surface, at z {z}");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "script errors");
    });
}
