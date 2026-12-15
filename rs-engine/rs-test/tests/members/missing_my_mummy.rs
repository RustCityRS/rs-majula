//! Missing My Mummy at 2011 (`quests/quest_mom2`): quest config 77, `mom2_main` 10 to 60.
//!
//! Part 1: Leela's start (quest-start window, requirements) and the report back. Lines are the
//! runescape.wiki transcript's, the rewards the 2011 wiki's (rs-majula-spec 647/quests/missing_my_mummy.toml).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const PRAYER: usize = 5;
const MAGIC: usize = 6;
const COOKING: usize = 7;
const CRAFTING: usize = 12;
const CONSTITUTION: usize = 3;
const CONSTRUCTION: usize = 22;

const QUEST_INTRO: u16 = 178;

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn get_varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `mom2_main`: bits 0-5 of `mom2_base1`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    get_varp(engine, client, "mom2_base1") & 0x3F
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let old = get_varp(engine, client, "mom2_base1");
    set_varp(engine, client, "mom2_base1", (old & !0x3F) | stage);
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn coins(engine: &Engine, client: &HarnessClient) -> i32 {
    let o = engine.cache.objs.get_by_debugname("coins").unwrap().id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

/// A player with the requirements Leela asks for, beside Leela.
fn beside_leela(engine: &mut Engine, name: &str, ready: bool) -> (HarnessClient, u16) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    set_varp(engine, &client, "princequest", 110);
    set_varp(engine, &client, "prieststart", 5);
    if ready {
        let p = engine.harness_player_mut(client.pid).unwrap();
        for s in [PRAYER, MAGIC, COOKING, CRAFTING, CONSTRUCTION] {
            p.stats.levels[s] = 35;
            p.stats.base_levels[s] = 35;
            p.stats.xp[s] = 1_000_000;
        }
    }
    let id = engine.cache.npcs.get_by_debugname("leela_child").unwrap().id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .expect("Leela is spawned");
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a tile beside Leela");
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, nid: u16, choices: &[&str]) -> Conversation {
    talk_to(client, nid);
    let t = converse(engine, client, choices, 60);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

fn click(engine: &mut Engine, client: &mut HarnessClient, c: u16) -> Vec<(u16, Vec<u8>)> {
    client.if_button(1, (i32::from(QUEST_INTRO) << 16) | i32::from(c), 0xFFFF, TypeId::NULL);
    let mut packets = Vec::new();
    for _ in 0..2 {
        engine.cycle();
        packets.extend(client.packets());
    }
    packets
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "transcript has {line:?}; {:?}", t.texts);
    }
}

#[test]
fn leela_offers_the_quest_in_the_window_and_starts_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside_leela(engine, "mom2_start", true);
        assert_eq!(stage(engine, &client), 0);
        let more = talk(engine, &mut client, nid, &["Yes, I am glad"]);
        says(&more, &["Thank you. Al Kharid will forever owe you a debt for your help.", "Would you be interested in this quest?"]);
        let errs = engine.script_errors.take();
        assert!(errs.is_empty(), "script errors: {errs:?}");
        says(
            &more,
            &[
                "I want you to head off to an ancient pyramid and talk to the inhabitant.",
                "Worry about it not - trust me when I say it has been sorted out.",
            ],
        );
        assert_eq!(stage(engine, &client), 10, "Missing My Mummy started");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn leela_does_not_offer_the_quest_below_the_skill_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside_leela(engine, "mom2_weak", false);
        let t = talk(engine, &mut client, nid, &[]);
        assert!(!t.said("Would you be interested in this quest?"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn leela_rewards_the_restored_mummy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside_leela(engine, "mom2_done", true);
        set_stage(engine, &client, 50);
        let (con, gp) = (xp(engine, &client, CONSTITUTION), coins(engine, &client));
        let t = talk(engine, &mut client, nid, &[]);
        says(
            &t,
            &[
                "I have reconstructed the Pharaoh Queen; my task is done.",
                "As promised, there is a reward for you.",
            ],
        );
        for _ in 0..8 {
            engine.cycle();
        }
        assert_eq!(stage(engine, &client), 60, "Missing My Mummy complete");
        assert_eq!(xp(engine, &client, CONSTITUTION) - con, 70_000, "7,000 Constitution xp");
        assert_eq!(coins(engine, &client) - gp, 5000, "5,000 coins");
        assert_eq!(get_varp(engine, &client, "qp"), 6, "Unstable Foundations 1 + Prince Ali 3 + Restless Ghost 1 + 1 quest point");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

/// Part 2: the evidence from the mastaba, shown to Leela, moves the quest to stage 20.
#[test]
fn leela_reads_the_scroll_and_the_quest_moves_on() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside_leela(engine, "mom2_scroll", true);
        set_stage(engine, &client, 10);
        for (slot, name) in [(0, "mom2_mummy_hand"), (1, "mom2_canopic1"), (2, "mom2_looter_journal"), (3, "mom2_scroll_of_dead")] {
            give(engine, &client, slot, name);
        }
        let t = talk(engine, &mut client, nid, &["I think I can deal with this myself."]);
        says(
            &t,
            &[
                "I found a mummified hand, that must be something to do with this inhabitant.",
                "I also found a plain canopic jar.",
                "I found a journal too, which explains a few things.",
                "Finally, I found a translated text.",
                "Oh my, this does shed a whole new light on matters.",
                "Farewell and good luck then.",
            ],
        );
        assert_eq!(stage(engine, &client), 20, "the scroll moves the quest to stage 20");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}
