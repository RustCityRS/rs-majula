//! Forgettable Tale of a Drunken Dwarf at 647 (`quests/quest_forgettable_tale`), part 1:
//! Veldaban's offer, the Drunken Dwarf, the beer and the first Kelda seed.
//!
//! Stage values 10 (agreed to meet him), 20 (asked about the Red Axe) and 30 (first seed) are
//! content's own.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_LIST: i32 = 190 << 16 | 18;
const QUEST_ROW: i32 = 48;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;

const COOKING: usize = 7;
const FARMING: usize = 19;

const VELDABAN: (u16, u16) = (2826, 10215);
const DRUNK: (u16, u16) = (2912, 10222);
const BARMAN: (u16, u16) = (2841, 10197);
const BARMAID: (u16, u16) = (2916, 10195);

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// `forget_quest`, bits 0-7 of `forget_main_var`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "forget_main_var") & 0xFF
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn walkable(x: u16, z: u16) -> bool {
    !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000)
}

fn beside((x, z): (u16, u16)) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| walkable(x, z))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in beside `at` with the requirements met and the quest's varp at `main`.
fn login(engine: &mut Engine, name: &str, main: i32, at: (u16, u16)) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "forget_main_var", main);
    set_var(engine, &client, "giantdwarf_main", 50);
    set_var(engine, &client, "fishingcompo", 5);
    for (stat, level) in [(COOKING, 22), (FARMING, 17)] {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[stat] = level;
        player.stats.base_levels[stat] = level;
    }
    stand(engine, &mut client, at);
    client
}

fn stand(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16)) {
    let (x, z) = beside(at);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let p = n.npc.pathing.coord;
            p.x().abs_diff(c.x()) as u32 + p.z().abs_diff(c.z()) as u32
        })
        .unwrap_or_else(|| panic!("npc {npc} is spawned"))
        .npc
        .uid
        .nid();
    talk_to(client, nid);
    let t = converse(engine, client, choices, 600);
    assert!(
        t.unanswered.is_none(),
        "{:?} after {:?}",
        t.unanswered,
        t.texts
    );
    t
}

/// The camera run has no chat box for longer than `converse` waits: take the talk up again.
fn after_cutscene(engine: &mut Engine, client: &mut HarnessClient) {
    let t = converse(engine, client, &[], 100);
    says(
        &t,
        &["Well, here I am... at the drunken dwarf's relative's residence, who is also drunken."],
    );
    settle(engine, client, 3);
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn journal(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(QUEST_ROW);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    assert!(
        texts
            .iter()
            .any(|(_, t)| t.contains("Forgettable Tale of a Drunken Dwarf")),
        "{texts:?}"
    );
    texts
        .into_iter()
        .filter(|(c, _)| (JOURNAL_LINE_1..JOURNAL_LINE_1 + 40).contains(c))
        .map(|(_, t)| t)
        .filter(|t| !t.is_empty())
        .collect()
}

const DWARF: &str = "dwarf_city_drunken_dwarf_multi";
const RED_AXE: &str = "I need to know about the Red Axe...";
const LEADER: &str = "dwarf_city_black_guard_leader";

#[test]
fn the_quests_varp_is_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("forget_main_var")
            .expect("forget_main_var is registered");
        assert_eq!(varp.scope, VarPlayerScope::Perm);
    });
}

#[test]
fn veldaban_offers_and_the_player_goes_to_the_drunken_dwarf() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_start", 0, VELDABAN);
        let t = talk(
            engine,
            &mut client,
            LEADER,
            &["Accept Quest", "Yes", "Sounds like just the job for me!"],
        );
        says(
            &t,
            &[
                "Have you heard?",
                "You mean, half the world has suddenly become a farmer?",
                "We need some more information about what the Red Axe is up to.",
                "That's him, poor fellow.",
                "Excellent, good luck to you in your quest! May Guthix protect you!",
            ],
        );
        assert_eq!(stage(engine, &client), 10);
        after_cutscene(engine, &mut client);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(
            at.x().abs_diff(DRUNK.0) <= 3 && at.z().abs_diff(DRUNK.1) <= 3,
            "the cutscene ends at his house: {}, {}",
            at.x(),
            at.z()
        );
        assert!(walkable(at.x(), at.z()));
        assert!(journal(engine, &mut client).is_empty());
    });
}

#[test]
fn declining_keeps_the_quest_unstarted_until_the_player_agrees() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_decline", 0, VELDABAN);
        let t = talk(engine, &mut client, LEADER, &["Not Right Now"]);
        says(&t, &["Some other time, perhaps.", "Very well."]);
        assert_eq!(var(engine, &client, "forget_main_var"), 0);
        let t = talk(
            engine,
            &mut client,
            LEADER,
            &[
                "Accept Quest",
                "No.",
                "No, I try to stay away from drunken dwarves.",
            ],
        );
        says(
            &t,
            &[
                "He lives in his brother's house.",
                "Very well. Come back when you change your mind.",
            ],
        );
        assert_eq!(stage(engine, &client), 0);
        let t = talk(
            engine,
            &mut client,
            LEADER,
            &["Yes", "Sounds like just the job for me!"],
        );
        says(&t, &["He talks about kebabs a lot."]);
        assert!(!t.said("Have you heard?"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 10);
        after_cutscene(engine, &mut client);
        stand(engine, &mut client, VELDABAN);
        let t = talk(engine, &mut client, LEADER, &[]);
        says(
            &t,
            &[
                "How goes the search for the Red Axe?",
                "Haven't found them yet, sorry.",
            ],
        );
    });
}

#[test]
fn veldaban_wants_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_reqs", 0, VELDABAN);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[FARMING] = 16;
        let t = talk(engine, &mut client, LEADER, &["Accept Quest"]);
        assert!(!t.said("Very interested!"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "forget_main_var"), 0);
    });
}

#[test]
fn a_beer_gets_the_first_kelda_seed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_seed", 10, DRUNK);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(
            &t,
            &[
                "THE RED AXE WILL COME FOR YOU!",
                "right after you get me shome of the good shtuff!",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["No, sorry.", "The Laughing Miner?"]);
        give(engine, &client, 0, "beer", 1);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(
            &t,
            &[
                "Yes, here you go.",
                "Some of them original Kelda Stout!",
                "You're awfully smart for a human!",
            ],
        );
        assert_eq!(total(engine, &client, "beer"), 0);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 1);
        assert_eq!(stage(engine, &client), 30);
        assert_ne!(var(engine, &client, "forget_main_var") & (1 << 28), 0);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["Got me my Kelda stout?", "Not yet, no."]);
    });
}

#[test]
fn a_lost_seed_is_replaced() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_lost", 30 | (1 << 28), DRUNK);
        for slot in 0..28 {
            give(engine, &client, slot, "bronze_dagger", 1);
        }
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["You couldn't even... ah... eh... carry sheeds."]);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 0);
        let mut client = login(engine, "ft_lost2", 30 | (1 << 28), DRUNK);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["Oh, you bothersome human. Here."]);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 1);
    });
}

#[test]
fn before_the_quest_the_drunken_dwarf_only_chats() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_chat", 0, DRUNK);
        let t = talk(engine, &mut client, DWARF, &[]);
        says(
            &t,
            &[
                "Hello there! Are you alright?",
                "THE KEBABSH WILL COME FOR YOU!",
            ],
        );
        assert!(!t.said("Red Axe"), "{:?}", t.texts);
    });
}

#[test]
fn the_kings_axe_sells_beer_and_sends_the_player_east() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_barman", 30, BARMAN);
        give(engine, &client, 0, "coins", 10);
        let npc = "dwarf_city_barman_rich";
        let t = talk(engine, &mut client, npc, &["A beer please.", "Pay."]);
        says(&t, &["That'll be 1 gold coin please."]);
        assert_eq!(total(engine, &client, "beer"), 1);
        assert_eq!(total(engine, &client, "coins"), 9);
        let t = talk(
            engine,
            &mut client,
            npc,
            &["A dwarven stout please.", "Pay."],
        );
        says(&t, &["One dwarven stout, best in all of Keldagrim!"]);
        assert_eq!(total(engine, &client, "coins"), 7);
        let t = talk(engine, &mut client, npc, &["A Kelda stout please."]);
        says(&t, &["You might want to try the Laughing Miner in East."]);
    });
}

#[test]
fn the_laughing_miner_sells_beer_but_no_kelda_stout() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_barmaid", 30, BARMAID);
        give(engine, &client, 0, "coins", 2);
        let npc = "dwarf_city_barmaid_poor";
        let t = talk(
            engine,
            &mut client,
            npc,
            &["I'd like a beer please.", "Pay."],
        );
        says(&t, &["That'll be 2 gold coins.", "Thanks for your custom."]);
        assert_eq!(total(engine, &client, "beer"), 1);
        assert_eq!(total(engine, &client, "coins"), 0);
        let t = talk(
            engine,
            &mut client,
            npc,
            &["I'd like a Kelda stout please."],
        );
        says(&t, &["Sorry, we've stopped selling those."]);
    });
}
