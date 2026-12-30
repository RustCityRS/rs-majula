//! Turael's slayer tasks and the enchanted gem (`skill_slayer`), Slayer.wiki (May 2011) and
//! https://www.youtube.com/watch?v=46F9awzZtDc.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;
const GOBLINS: i32 = 2;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.debugnames.get(name).unwrap().g2()
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v)
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v, VarValue::Int(value));
}

fn gem(engine: &Engine) -> TypeId {
    *engine.cache.objs.debugnames.get("slayer_gem").unwrap()
}

/// (backpack slot, how many) of the enchanted gem.
fn gems(engine: &Engine, client: &HarnessClient) -> (Option<u16>, u32) {
    let o = gem(engine);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    ((0..28).find(|&s| inv.has_at(s, o)), inv.total(o))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    ticks(engine, &mut client, 10);
    client
}

fn beside(x: u16, z: u16) -> impl Iterator<Item = (u16, u16)> {
    [(0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (-1, -1)]
        .into_iter()
        .map(move |(dx, dz): (i16, i16)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
}

/// A spawned npc of that name on the ground level: its nid and tile.
fn set_varbit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (varp, lsb) = (bit.basevar, bit.start_bit as u32);
    let mask = ((1i64 << (bit.end_bit as u32 - lsb + 1)) - 1) as i32;
    let vars = &mut engine.harness_player_mut(client.pid).unwrap().vars;
    let kept = vars.get(varp).as_int() & !(mask << lsb);
    vars.set(varp, VarValue::Int(kept | ((value & mask) << lsb)));
}

fn npc(engine: &Engine, name: &str) -> (Nid, u16, u16) {
    npc_other(engine, name, None)
}

/// As `npc`, passing over one already used (a killed npc stays listed until it respawns).
fn npc_other(engine: &Engine, name: &str, skip: Option<Nid>) -> (Nid, u16, u16) {
    let want = *engine.cache.npcs.debugnames.get(name).unwrap();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            n.npc.uid.id() == want && n.npc.pathing.coord.y() == 0 && Some(n.npc.uid.nid()) != skip
        })
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

/// What an op shows: its boxes (taking `choices`) and chat lines.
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
    let mut t = Conversation::default();
    if !first.is_empty() {
        let more = converse(engine, client, choices, 300);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        chat.extend(more.messages);
    }
    t.texts = first;
    t.messages = chat;
    t
}

/// Turael's op (1 Talk-to, 3 Get-task).
fn turael(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    choices: &[&str],
) -> Conversation {
    let (nid, x, z) = npc(engine, "turael_8461");
    for at in beside(x, z) {
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        ticks(engine, client, 2);
        client.op_npc(op, nid);
        let t = shown(engine, client, choices);
        if !t.texts.is_empty() {
            return t;
        }
    }
    panic!("Turael was never reached");
}

#[test]
fn turael_gives_a_first_task_and_the_gem() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_first", 3222, 3218);
        let t = turael(engine, &mut client, 3, &["Okay, great!"]);
        let task = var(engine, &client, "slayer_target");
        let count = var(engine, &client, "slayer_count");
        // Slayer level 1: none of banshees, crawling hands, cave slimes, cave bugs, lizards.
        assert!(
            [1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 22, 57, 75, 76].contains(&task),
            "task {task}; {:?}",
            t.texts
        );
        let amounts = if task == 75 { 10..=19 } else { 15..=49 };
        assert!(amounts.contains(&count), "task {task} count {count}");
        assert_eq!(var(engine, &client, "slayer_last_target"), task);
        assert_eq!(gems(engine, &client).1, 1, "the gem is given");
        assert!(t.said("We'll start you off hunting"), "{:?}", t.texts);
        assert!(t.said("enchanted gem"), "{:?}", t.texts);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn turael_does_not_repeat_the_last_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_again", 3222, 3218);
        for _ in 0..6 {
            set_var(engine, &client, "slayer_last_target", GOBLINS);
            set_var(engine, &client, "slayer_target", 0);
            set_var(engine, &client, "slayer_count", 0);
            let t = turael(
                engine,
                &mut client,
                1,
                &["I need another assignment.", "Okay, great!"],
            );
            assert!(t.said("Your new task is to kill"), "{:?}", t.texts);
            let task = var(engine, &client, "slayer_target");
            assert!(task != 0 && task != GOBLINS, "task {task}");
        }
    });
}

fn boxes(t: &Conversation) -> usize {
    t.texts.iter().filter(|s| *s == "Select an Option").count()
}

#[test]
fn who_are_you_offers_each_question_in_a_box() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_who", 3222, 3218);
        let t = turael(
            engine,
            &mut client,
            1,
            &[
                "Who are you?",
                "What's a slayer?",
                "Wow, can you teach me?",
                "Okay, great!",
            ],
        );
        // The first menu, the two questions, then tips.
        assert_eq!(boxes(&t), 4, "{:?}", t.texts);
        assert!(t.said("We'll start you off hunting"), "{:?}", t.texts);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn second_options_end_the_conversation() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, choices, reply) in [
            (
                "slayer_never",
                &["Who are you?", "Never heard of you."][..],
                "We slayers are a dangerous bunch.",
            ),
            (
                "slayer_useless",
                &["Who are you?", "What's a slayer?", "Sounds useless to me."][..],
                "Suit yourself.",
            ),
        ] {
            let mut client = login(engine, name, 3222, 3218);
            let t = turael(engine, &mut client, 1, choices);
            assert!(t.said(reply), "{:?}", t.texts);
            assert_eq!(boxes(&t), choices.len(), "{:?}", t.texts);
            assert_eq!(var(engine, &client, "slayer_target"), 0, "no task");
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

/// Kills a goblin with fists.
fn kill_goblin(engine: &mut Engine, client: &mut HarnessClient, skip: Option<Nid>) -> Nid {
    kill(engine, client, "goblin_12353", skip)
}

/// Kills a `name` with fists.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str, skip: Option<Nid>) -> Nid {
    let (nid, x, z) = npc_other(engine, name, skip);
    let at = beside(x, z).next().expect("a tile beside the npc");
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [0, 1, 2] {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
    }
    life::set(player, 99 * life::SCALE);
    ticks(engine, client, 3);
    client.op_npc(2, nid);
    for tick in 0..120 {
        // One life point, so a hit kills.
        if let Some(n) = engine.get_npc_mut(nid) {
            n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 1;
        }
        if let Some(player) = engine.harness_player_mut(client.pid) {
            life::set(player, 99 * life::SCALE);
        }
        engine.tick();
        if tick % 20 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
    }
    client.packets();
    nid
}

#[test]
fn kills_on_task_count_down_and_pay_slayer_xp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_kill", 3222, 3218);
        set_var(engine, &client, "slayer_target", GOBLINS);
        set_var(engine, &client, "slayer_last_target", GOBLINS);
        set_var(engine, &client, "slayer_count", 2);
        let xp = |engine: &Engine, client: &HarnessClient| {
            engine.harness_player(client.pid).unwrap().stats.xp[SLAYER]
        };
        let before = xp(engine, &client);
        let first = kill_goblin(engine, &mut client, None);
        assert_eq!(var(engine, &client, "slayer_count"), 1);
        // A level 2 goblin's 50 life points are 5 xp.
        assert_eq!(xp(engine, &client) - before, 50);

        let slot = 0;
        let o = gem(engine);
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot, o, 1);
        // Kills-left, then Activate.
        client.if_button(2, BACKPACK, slot, o);
        let t = shown(engine, &mut client, &[]);
        assert!(
            t.messages
                .iter()
                .any(|m| m == "Your current assignment is: goblins; only 1 more to go."),
            "{:?}",
            t.messages
        );
        client.if_button(1, BACKPACK, slot, o);
        let t = shown(
            engine,
            &mut client,
            &["How am I doing so far?", "Who are you?"],
        );
        assert!(t.said("what can I help you with?"), "{:?}", t.texts);
        assert!(t.said("Where are you?"), "{:?}", t.texts);
        // The three questions, then the two left after the progress line.
        assert_eq!(boxes(&t), 2, "{:?}", t.texts);
        assert!(
            t.said("You're currently assigned to kill goblins; only 1 more to go."),
            "{:?}",
            t.texts
        );

        kill_goblin(engine, &mut client, Some(first));
        assert_eq!(var(engine, &client, "slayer_count"), 0);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "the task is done");
        assert_eq!(xp(engine, &client) - before, 100);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn angry_bears_give_experience_only_after_a_souls_bane() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_bane", 3222, 3218);
        // Bears are task 13.
        set_var(engine, &client, "slayer_target", 13);
        set_var(engine, &client, "slayer_count", 3);
        let xp = |engine: &Engine, client: &HarnessClient| {
            engine.harness_player(client.pid).unwrap().stats.xp[SLAYER]
        };
        let before = xp(engine, &client);
        let first = kill(engine, &mut client, "soulbane_bear", None);
        assert_eq!(var(engine, &client, "slayer_count"), 2, "the kill counts");
        assert_eq!(xp(engine, &client) - before, 0, "nothing before the quest");

        // ^souls_bane_complete
        set_varbit(engine, &client, "soulbane_prog", 13);
        kill(engine, &mut client, "soulbane_bear", Some(first));
        assert_eq!(var(engine, &client, "slayer_count"), 1);
        assert_eq!(xp(engine, &client) - before, 500);
    });
}
