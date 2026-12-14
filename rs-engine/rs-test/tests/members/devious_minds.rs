//! Devious Minds at 647 (`quests/quest_devious_minds`): a 2011-only quest (289 has none). Lines
//! and rewards are the 2011 wiki's (Devious Minds, 2011-05-20) and its transcript's; the stage
//! values between 10 and 80 are content's own. Reads the spec rs-majula-spec
//! 647/quests/devious_minds.toml.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// interface 178, quest_intro, and its Yes button (startyes_layer).
const QUEST_INTRO: u16 = 178;
const START_YES: i32 = (178 << 16) | 73;
const FLETCHING: usize = 9;
const SMITHING: usize = 13;
const RUNECRAFT: usize = 20;
/// The whetstone, the altar, the High Priest and Sir Tiffy (cache 786's maps).
const WHETSTONE: (u16, u16) = (2953, 3451);
const ALTAR: (u16, u16) = (2853, 3348);
const PRIEST: (u16, u16) = (2851, 3349);
const MONK: (u16, u16) = (3402, 3492);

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

fn base(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "devious_base");
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int()
}

/// `devious_main`, bits 0-7 of `devious_base`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    base(engine, client) & 0xFF
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

/// A player on a walkable tile beside (x, z), with the quest at `stage` and `objs` carried.
fn visitor(engine: &mut Engine, at: (u16, u16), stage: i32, objs: &[&str]) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning("devious_dm").expect("login");
    settle(engine, &mut client, 10);
    let (x, z) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile");
    engine.harness_telejump(client.pid, x, 0, z);
    let v = id(engine, "varp", "devious_base");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<TypeId> = objs.iter().map(|o| id(engine, "obj", o)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v.g2(), VarValue::Int(stage));
    player.stats.levels[SMITHING] = 70;
    let pack = player.invs.get_mut(&inv).unwrap();
    for (slot, o) in ids.into_iter().enumerate() {
        pack.set(slot as u16, o, 1);
    }
    settle(engine, &mut client, 3);
    client
}

/// The nearest npc of one of `names`: its nid.
fn npc(engine: &Engine, at: (u16, u16), names: &[&str]) -> u16 {
    let want: Vec<TypeId> = names.iter().map(|n| id(engine, "npc", n)).collect();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| want.contains(&n.npc.uid.id()))
        .min_by_key(|n| {
            let c = n.npc.pathing.coord;
            c.x().abs_diff(at.0) as u32 + c.z().abs_diff(at.1) as u32
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("no npc of {names:?}"))
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, nid: u16, choices: &[&str]) -> rs_test::talk::Conversation {
    talk_to(client, nid);
    let t = converse(engine, client, choices, 120);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

fn said(t: &rs_test::talk::Conversation, lines: &[&str]) {
    for l in lines {
        assert!(t.said(l), "shows {l:?}; {:?} (chat {:?})", t.texts, t.messages);
    }
}

fn no_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

#[test]
fn the_monk_gives_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, MONK, 0, &[]);
        let nid = npc(engine, MONK, &["devious_monk_hooded", "devious_monk_hooded_visable"]);
        talk_to(&mut client, nid);
        let opening = converse(engine, &mut client, &[], 120);
        said(&opening, &["Good day to you, adventurer. Could you spare the time to help me?"]);
        assert!(
            engine.harness_player(client.pid).unwrap().is_interface_open(QUEST_INTRO),
            "the quest-start window opens"
        );
        assert_eq!(stage(engine, &client), 0, "not started before Yes");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "the window: {errors:?}");
        {
            let p = engine.harness_player(client.pid).unwrap();
            assert!(
                p.resume_buttons.is_some(),
                "the window waits on its buttons; script {:?}, texts {:?}",
                p.state.active_script.as_ref().map(|s| format!("{:?}", s.execution)),
                opening.texts
            );
        }
        client.if_button(1, START_YES, 0xFFFF, TypeId::NULL);
        let t = converse(engine, &mut client, &[], 120);
        said(&t, &["Our warriors are facing new and dangerous threats, we need a specially designed weapon to be victorious. If you could help by building one of these weapons you will help to ensure victory is ours."]);
        assert_eq!(stage(engine, &client), 10, "Devious Minds started");
        no_errors(engine, "the start");
    });
}

#[test]
fn the_bow_sword_is_handed_in_for_the_orb() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, MONK, 10, &["devious_bowsword"]);
        let nid = npc(engine, MONK, &["devious_monk_hooded", "devious_monk_hooded_visable"]);
        let t = talk(engine, &mut client, nid, &["Yep, got it right here for you."]);
        said(&t, &["Have you brought the weapon for me?"]);
        assert_eq!(stage(engine, &client), 20);
        assert_eq!(held(engine, &client, "devious_bowsword"), 0);
        assert_eq!(held(engine, &client, "devious_glowingorb"), 1);
        no_errors(engine, "the hand-in");
    });
}

#[test]
fn the_orb_goes_in_a_pouch_and_the_pouch_is_checked() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, MONK, 20, &["devious_glowingorb", "rcu_pouch_large"]);
        let orb = id(engine, "obj", "devious_glowingorb");
        let pouch = id(engine, "obj", "rcu_pouch_large");
        client.if_button_t(BACKPACK, 0, orb, BACKPACK, 1, pouch);
        settle(engine, &mut client, 4);
        assert_eq!(held(engine, &client, "devious_glowingpouch"), 1);
        assert_eq!(held(engine, &client, "devious_glowingorb"), 0);
        no_errors(engine, "the pouch");
    });
}

#[test]
fn the_dead_monk_is_searched() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, MONK, 30 | (1 << 27), &[]);
        let nid = npc(engine, MONK, &["devious_monk_dead", "devious_monk_dead_visable"]);
        let t = talk(engine, &mut client, nid, &[]);
        said(&t, &["The poor guy appears to have been killed by powerful magic!"]);
        assert_eq!(stage(engine, &client), 40);
        no_errors(engine, "the search");
    });
}

#[test]
fn the_high_priest_sends_the_player_to_sir_tiffy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, PRIEST, 40, &[]);
        let nid = npc(engine, PRIEST, &["high_priest_of_entrana"]);
        let t = talk(engine, &mut client, nid, &[]);
        said(&t, &["Have you found our relic yet?"]);
        assert_eq!(stage(engine, &client), 50);
        no_errors(engine, "the priest");
    });
}

#[test]
fn sir_tiffy_completes_the_quest_with_the_2011_rewards() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, (2997, 3373), 50, &[]);
        let nid = npc(engine, (2997, 3373), &["rd_teleporter_guy"]);
        let before: Vec<_> = {
            let x = &engine.harness_player(client.pid).unwrap().stats.xp;
            vec![x[FLETCHING], x[RUNECRAFT], x[SMITHING]]
        };
        talk_to(&mut client, nid);
        let mut t = converse(engine, &mut client, &[], 120);
        for _ in 0..3 {
            let more = converse(engine, &mut client, &[], 25);
            t.texts.extend(more.texts);
        }
        for _ in 0..20 {
            engine.cycle();
            let packets = client.packets();
            t.texts.extend(settexts(&packets).into_iter().map(|(_, s)| s));
        }
        assert!(
            t.texts.iter().any(|s| s == "You have completed the Devious Minds Quest!"),
            "the scroll; {:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 80);
        let x = &engine.harness_player(client.pid).unwrap().stats.xp;
        assert_eq!(x[FLETCHING] - before[0], 50000, "5,000 Fletching xp, in tenths");
        assert_eq!(x[RUNECRAFT] - before[1], 50000, "5,000 Runecrafting xp");
        assert_eq!(x[SMITHING] - before[2], 65000, "6,500 Smithing xp");
        no_errors(engine, "the end");
    });
}

#[test]
fn the_whetstone_grinds_a_mithril_two_hander() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, WHETSTONE, 10, &["mithril_2h_sword"]);
        // forceapproach=south: the stone is used from the tile below it.
        engine.harness_telejump(client.pid, WHETSTONE.0, 0, WHETSTONE.1 - 1);
        settle(engine, &mut client, 2);
        let sword = id(engine, "obj", "mithril_2h_sword");
        let stone = id(engine, "loc", "devious_whetstone");
        client.op_loc_t(WHETSTONE.0, WHETSTONE.1, stone, BACKPACK, 0, sword);
        settle(engine, &mut client, 14);
        assert_eq!(held(engine, &client, "devious_slenderblade"), 1);
        assert_eq!(held(engine, &client, "mithril_2h_sword"), 0);
        no_errors(engine, "the whetstone");
    });
}

#[test]
fn the_altar_cutscene_scorches_the_altar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, ALTAR, 20, &["devious_glowingpouch"]);
        let pouch = id(engine, "obj", "devious_glowingpouch");
        let altar = id(engine, "loc", "devious_altar");
        client.op_loc_t(ALTAR.0, ALTAR.1, altar, BACKPACK, 0, pouch);
        for _ in 0..40 {
            engine.cycle();
            client.packets();
        }
        let mut t = converse(engine, &mut client, &[], 200);
        for _ in 0..10 {
            engine.cycle();
            let p = client.packets();
            t.texts.extend(settexts(&p).into_iter().map(|(_, s)| s));
        }
        assert_eq!(stage(engine, &client), 30, "the cutscene seen; {:?}", t.texts);
        assert_eq!((base(engine, &client) >> 22) & 3, 2, "the altar is scorched");
        assert_eq!((base(engine, &client) >> 27) & 3, 1, "the monk is dead");
        no_errors(engine, "the cutscene");
    });
}
