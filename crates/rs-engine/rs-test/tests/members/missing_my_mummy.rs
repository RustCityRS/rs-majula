//! Missing My Mummy at 2011 (`quests/quest_mom2`): quest config 77, `mom2_main` 10 to 60.
//!
//! Part 1: Leela's start (quest-start window, requirements) and the report back. Lines are the
//! runescape.wiki transcript's, the rewards the 2011 wiki's (rs-majula-spec 647/quests/missing_my_mummy.toml).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::world;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::names::BACKPACK;
use rs_util::Nid;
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
fn beside_leela(engine: &mut Engine, name: &str, ready: bool) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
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
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, nid: Nid, choices: &[&str]) -> Conversation {
    talk_to(client, nid);
    let t = converse(engine, client, choices, 60);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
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
            engine.tick();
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

const LIFE: u16 = 1240;

fn life_points(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().vars.get(LIFE).as_int() >> 1
}

fn set_life_points(engine: &mut Engine, client: &HarnessClient, points: i32) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((points << 1) | bit0));
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).unwrap_or_else(|| panic!("no obj {name}")).id
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let o = obj_id(engine, name);
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o)
}

/// Part 3: the mummy's hand and the mummy with no hand join into Senliten's mummy.
#[test]
fn the_hand_and_the_handless_mummy_combine() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("mom2_combine").expect("login");
        for _ in 0..5 {
            engine.tick();
        }
        give(engine, &client, 0, "mom2_mummy_hand");
        give(engine, &client, 1, "mom2_mummy_no_hand");
        let hand = obj_id(engine, "mom2_mummy_hand");
        let body = obj_id(engine, "mom2_mummy_no_hand");
        client.packets();
        client.if_button_t(BACKPACK, 0, hand, BACKPACK, 1, body);
        let mut packets = Vec::new();
        for _ in 0..4 {
            engine.tick();
            packets.extend(client.packets());
        }
        assert_eq!(held(engine, &client, "mom2_mummy_complete"), 1);
        assert_eq!(held(engine, &client, "mom2_mummy_hand"), 0);
        assert_eq!(held(engine, &client, "mom2_mummy_no_hand"), 0);
        let said: Vec<String> = HarnessClient::game_messages(&packets).into_iter().map(|m| m.1).collect();
        assert!(
            said.iter().any(|m| m == "You reattach the hand to the mummy, which is aided by some sort of magical grafting effect."),
            "{said:?}"
        );
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 3: the floor puzzle. Green to red springs a trap; a step onto a matching colour does not.
#[test]
fn the_floor_puzzle_traps_a_green_to_red_step() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let client = engine.harness_login_returning("mom2_floor").expect("login");
        for _ in 0..5 {
            engine.tick();
        }
        // Region 0_23_75: green stone (16,26), red stone (15,26).
        let (gx, rx, z) = (23 * 64 + 16, 23 * 64 + 15, 75 * 64 + 26);
        engine.harness_telejump(client.pid, gx, 0, z);
        for _ in 0..4 {
            engine.tick();
        }
        set_life_points(engine, &client, 1000);
        engine.harness_telejump(client.pid, rx, 0, z);
        for _ in 0..6 {
            engine.tick();
        }
        let lost = 1000 - life_points(engine, &client);
        assert!((150..=250).contains(&lost), "trap cost {lost} life points");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 3: red to red is no trap.
#[test]
fn the_floor_puzzle_spares_a_matching_step() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let client = engine.harness_login_returning("mom2_floor2").expect("login");
        for _ in 0..5 {
            engine.tick();
        }
        // Blue (14,26) then blue (17,26).
        let z = 75 * 64 + 26;
        engine.harness_telejump(client.pid, 23 * 64 + 14, 0, z);
        for _ in 0..4 {
            engine.tick();
        }
        set_life_points(engine, &client, 1000);
        engine.harness_telejump(client.pid, 23 * 64 + 17, 0, z);
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(life_points(engine, &client), 1000);
    });
}

/// Part 4: a bare player at stage 20 with the given items, in Senliten's chamber.
fn restorer(engine: &mut Engine, name: &str, items: &[&str]) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let client = engine.harness_login_returning(name).expect("login");
    for _ in 0..5 {
        engine.tick();
    }
    set_varp(engine, &client, "mom2_base1", 20);
    for (slot, item) in items.iter().enumerate() {
        give(engine, &client, slot as u16, item);
    }
    client
}

/// Clicks a chamber loc (region 0_23_75) from the first neighbouring tile that satisfies `done`.
fn click_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (lx, lz): (u16, u16),
    loc: &str,
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) -> Vec<String> {
    let id = engine.cache.locs.get_by_debugname(loc).unwrap_or_else(|| panic!("no loc {loc}")).id;
    let (x, z) = (23 * 64 + lx, 75 * 64 + lz);
    for (dx, dz) in [(-1i16, 0i16), (1, 0), (0, -1), (0, 1), (2, 0), (0, 2)] {
        engine.harness_telejump(client.pid, x.wrapping_add_signed(dx), 0, z.wrapping_add_signed(dz));
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        client.op_loc(1, x, z, id);
        let mut packets = Vec::new();
        for _ in 0..5 {
            engine.tick();
            packets.extend(client.packets());
        }
        let said: Vec<String> = HarnessClient::game_messages(&packets).into_iter().map(|m| m.1).collect();
        if done(engine, client) && !said.iter().any(|m| m == "I can't reach that!") {
            return said;
        }
    }
    panic!("{loc}: the click did nothing");
}

fn combine(engine: &mut Engine, client: &mut HarnessClient, a: (u16, &str), b: (u16, &str)) {
    let (ia, ib) = (obj_id(engine, a.1), obj_id(engine, b.1));
    client.if_button_t(BACKPACK, a.0, ia, BACKPACK, b.0, ib);
    for _ in 0..3 {
        engine.tick();
    }
}

fn body_line(percent: u32) -> String {
    format!("Your actions have restored part of the mummy's body. She is now {percent}% complete.")
}

fn double_line(percent: u32) -> String {
    format!("Your actions have restored part of the mummy's body double. She is now {percent}% complete.")
}

fn heard(said: &[String], line: &str) {
    assert!(said.iter().any(|m| m.contains(line)), "missing {line:?} in {said:?}");
}

/// Part 4: Senliten's mummy goes back in the sarcophagus and a jar onto the shelf.
#[test]
fn the_mummy_and_a_jar_restore_the_body() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_body", &["mom2_mummy_complete", "mom2_canopic1"]);
        let said = click_loc(engine, &mut client, (18, 12), "mom2_sarcophagus", |e, c| held(e, c, "mom2_mummy_complete") == 0);
        heard(&said, "You place the full corpse in the sarcophagus.");
        heard(&said, &body_line(8));
        let said = click_loc(engine, &mut client, (12, 13), "mom2_canopic_holder", |e, c| held(e, c, "mom2_canopic1") == 0);
        heard(&said, "You place a jar on the shelf.");
        heard(&said, &body_line(12));
        assert_eq!(stage(engine, &client), 20);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 4: the grave goods and the statue make the body double, with their XP.
#[test]
fn the_grave_goods_and_statue_restore_the_body_double() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(
            engine,
            "mom2_double",
            &["hammer", "poh_saw", "jug_wine", "spicespot", "grain", "pot_empty", "knife", "willow_logs"],
        );
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.stats.levels[CRAFTING] = 35;
        p.stats.base_levels[CRAFTING] = 35;
        combine(engine, &mut client, (3, "spicespot"), (2, "jug_wine"));
        assert_eq!(held(engine, &client, "mom2_grave_goods_wine"), 1, "spiced wine");
        combine(engine, &mut client, (4, "grain"), (5, "pot_empty"));
        assert_eq!(held(engine, &client, "mom2_grave_goods_grain"), 1, "pot of grain");

        let furniture = |e: &Engine, c: &HarnessClient| (get_varp(e, c, "mom2_base1") >> 22) & 3;
        click_loc(engine, &mut client, (17, 14), "mom2_grave_goods_chair_broken", |e, c| furniture(e, c) != 0);
        let before = xp(engine, &client, CONSTRUCTION);
        let said = click_loc(engine, &mut client, (17, 12), "mom2_grave_goods_table_broken", |e, c| furniture(e, c) == 3);
        heard(&said, &double_line(4));
        assert_eq!(xp(engine, &client, CONSTRUCTION) - before, 21_000);

        let said = click_loc(engine, &mut client, (23, 13), "mom2_grave_goods_wine_broken", |e, c| held(e, c, "mom2_grave_goods_wine") == 0);
        heard(&said, &double_line(8));

        let before = xp(engine, &client, COOKING);
        let said = click_loc(engine, &mut client, (23, 14), "mom2_grave_goods_grain_broken", |e, c| held(e, c, "mom2_grave_goods_grain") == 0);
        heard(&said, &double_line(12));
        assert_eq!(xp(engine, &client, COOKING) - before, 21_000);

        // Tumeken's shadow killed once (part 5): (1 + 1) / 2 is one more unit, 4%.
        let base = get_varp(engine, &client, "mom2_base1");
        set_varp(engine, &client, "mom2_base1", base | (1 << 8));
        for (i, gain) in [4_500, 9_000, 20_000].into_iter().enumerate() {
            let before = xp(engine, &client, CRAFTING);
            let want = i as i32 + 1;
            let said = click_loc(engine, &mut client, (23, 12), "mom2_grave_goods_statue_base", |e, c| {
                (get_varp(e, c, "mom2_base1") >> 20) & 3 == want
            });
            heard(&said, &double_line(20 + 4 * i as u32));
            assert_eq!(xp(engine, &client, CRAFTING) - before, gain);
        }
        assert_eq!(held(engine, &client, "willow_logs"), 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 4: more than 75% restored moves the quest to stage 50.
#[test]
fn restoring_past_75_percent_moves_the_quest_on() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_percent", &["mom2_canopic1"]);
        // 18 of 25 units: name 1, shadow 9 (5), body, hand, jars 2-4 (3), ushabti 3, furniture,
        // wine, grain, personality.
        let base = 20 | (1 << 6) | (9 << 8) | (2 << 12) | (2 << 14) | (7 << 17) | (3 << 20) | (3 << 22)
            | (2 << 24) | (2 << 27) | (2 << 29);
        set_varp(engine, &client, "mom2_base1", base);
        let said = click_loc(engine, &mut client, (12, 13), "mom2_canopic_holder", |e, c| held(e, c, "mom2_canopic1") == 0);
        heard(&said, &body_line(76));
        assert_eq!(stage(engine, &client), 50);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

fn shadow_line(percent: u32, tail: &str) -> String {
    format!("Your actions have restored part of the mummy's shadow. She is now {percent}% complete. {tail}")
}

/// `mom2_shadow_progress`: bits 8-11 of `mom2_base1`.
fn shadow_progress(engine: &Engine, client: &HarnessClient) -> i32 {
    (get_varp(engine, client, "mom2_base1") >> 8) & 15
}

fn npc_of(engine: &Engine, name: &str) -> Option<Nid> {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.id() == id).map(|n| n.npc.uid.nid())
}

/// Part 5: the eastern chamber has the level 41 shadow; killing it gives 300 Magic XP.
#[test]
fn the_first_shadow_is_in_the_chamber_and_its_kill_counts() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_shadow", &[]);
        let p = engine.harness_player_mut(client.pid).unwrap();
        for s in [0, 1, 2] {
            p.stats.levels[s] = 99;
            p.stats.base_levels[s] = 99;
        }
        world::ready_to_fight(&mut client);
        engine.harness_telejump(client.pid, 23 * 64 + 41, 0, 75 * 64 + 11);
        for _ in 0..3 {
            engine.tick();
        }
        let nid = npc_of(engine, "mom2_tumeken_none").expect("the shadow is in the chamber");
        client.packets();
        let before = xp(engine, &client, MAGIC);
        let mut packets = Vec::new();
        for i in 0..600 {
            if shadow_progress(engine, &client) != 0 {
                break;
            }
            if i % 10 == 0 {
                set_life_points(engine, &client, 990);
                client.op_npc(2, nid);
            }
            engine.tick();
            packets.extend(client.packets());
        }
        for _ in 0..3 {
            engine.tick();
            packets.extend(client.packets());
        }
        assert_eq!(shadow_progress(engine, &client), 1, "the kill");
        let said: Vec<String> = HarnessClient::game_messages(&packets).into_iter().map(|m| m.1).collect();
        heard(&said, &shadow_line(4, "You gain 300 Magic experience and feel a presence appear in the direction of the sarcophagus."));
        assert!(xp(engine, &client, MAGIC) - before >= 3_000);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 5: the sconces light in the order south, north, west, east, each with five fire runes.
#[test]
fn the_sconces_light_in_order_and_call_the_next_shadow() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_sconce", &[]);
        let rune = obj_id(engine, "firerune");
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap().add(rune, 10, true);
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.stats.levels[MAGIC] = 35;
        p.stats.base_levels[MAGIC] = 35;
        let base = get_varp(engine, &client, "mom2_base1");
        set_varp(engine, &client, "mom2_base1", base | (1 << 8));

        let said = click_loc(engine, &mut client, (43, 16), "mom2_dungeon_brasier_unlit", |_, _| true);
        heard(&said, "This brazier remains resolutely unlit. Perhaps another needs to be enchanted first?");
        assert_eq!(shadow_progress(engine, &client), 1);
        assert_eq!(held(engine, &client, "firerune"), 10);

        let said = click_loc(engine, &mut client, (43, 8), "mom2_dungeon_brasier_unlit", |e, c| shadow_progress(e, c) == 2);
        heard(&said, "You concentrate the power of five fire runes into the brazier, igniting it using your Magic skill.");
        assert_eq!(held(engine, &client, "firerune"), 5);
        assert!(npc_of(engine, "mom2_tumeken_south").is_some(), "the level 50 shadow");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 5: praying at the five broken statues restores the spirit.
#[test]
fn praying_at_the_broken_statues_restores_the_spirit() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_spirit", &[]);
        let gains = [200, 300, 1000, 2000, 3000];
        for (i, (at, name)) in [((15, 9), "apmeken"), ((18, 9), "crondis"), ((24, 9), "het"), ((21, 9), "scabaras"), ((23, 17), "icthlarin")]
            .into_iter()
            .enumerate()
        {
            let loc = format!("mom2_statue_god_{name}_broken");
            let before = xp(engine, &client, PRAYER);
            let said = click_loc(engine, &mut client, at, &loc, |e, c| xp(e, c, PRAYER) > before);
            let gain = gains[i];
            heard(&said, &format!(
                "Your actions have restored part of the mummy's spirit. She is now {}% complete. You gain {gain} Prayer experience.",
                4 * (i + 1)
            ));
            assert_eq!(xp(engine, &client, PRAYER) - before, gain * 10);
        }
        // All five: a statue now recharges Prayer like an altar.
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.stats.levels[PRAYER] = 1;
        p.stats.base_levels[PRAYER] = 30;
        let said = click_loc(engine, &mut client, (15, 9), "mom2_statue_god_apmeken_broken", |e, c| {
            e.harness_player(c.pid).unwrap().stats.levels[PRAYER] == 30
        });
        heard(&said, "You recharge your Prayer points.");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 6: the quest's state is kept over a log out.
#[test]
fn the_quest_varps_are_saved() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for name in ["mom2_base1", "mom2_base2", "varplayer_1417"] {
            let v = engine.cache.varps.get_by_debugname(name).unwrap_or_else(|| panic!("no varp {name}"));
            assert!(matches!(v.scope, rs_pack::cache::varp::VarPlayerScope::Perm), "{name} is not saved");
        }
    });
}

/// Stands the player on a free tile beside the named npc.
fn beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let nid = npc_of(engine, name).unwrap_or_else(|| panic!("{name} is not spawned"));
    let (x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.nid() == nid)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (c.x(), c.y(), c.z())
        })
        .unwrap();
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .unwrap_or((x + 1, z));
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..4 {
        engine.tick();
    }
    client.packets();
    nid
}

fn varbit(engine: &Engine, client: &HarnessClient, varp: &str, lsb: u32, bits: u32) -> i32 {
    (get_varp(engine, client, varp) >> lsb) & ((1 << bits) - 1)
}

/// Part 6: a sq'irk juice buys the copied name from Ali; the Ring of Charos gets the original.
#[test]
fn ali_trades_the_name_papyrus_for_juice_and_the_ring() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_ali", &["osman_squirk_j_winter"]);
        let nid = beside(engine, &mut client, "feud_ali_m");
        let choices = [
            "I have some questions about a tomb.",
            "I'm after ways to reunite",
            "I can't think of anything sensible",
        ];
        let before = xp(engine, &client, 17);
        let t = talk(engine, &mut client, nid, &choices);
        says(&t, &["There you go, may it profit us both."]);
        assert_eq!(held(engine, &client, "osman_squirk_j_winter"), 0);
        assert_eq!(held(engine, &client, "mom2_document_copy"), 1);
        assert_eq!(xp(engine, &client, 17) - before, 3500);

        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let ring = obj_id(engine, "ring_of_charos_unlocked");
        engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&worn).unwrap().set(12, ring, 1);
        let t = talk(engine, &mut client, nid, &choices);
        says(&t, &["You are right. Take the old thing away."]);
        assert_eq!(held(engine, &client, "mom2_document_original"), 1);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 6: a flyer from the leaflet dropper gets Reldo's scroll of praise.
#[test]
fn reldo_trades_a_flyer_for_the_scroll_of_praise() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_reldo", &[]);
        let dropper = beside(engine, &mut client, "ali_the_leaflet_dropper");
        // He wanders: the walk to him can take a while.
        for tick in 0..30 {
            if tick % 10 == 0 {
                client.op_npc(3, dropper);
            }
            engine.tick();
            if held(engine, &client, "leaflet_dropper_flyer") == 1 {
                break;
            }
        }
        assert_eq!(held(engine, &client, "leaflet_dropper_flyer"), 1);
        let nid = beside(engine, &mut client, "reldo_normal");
        let t = talk(engine, &mut client, nid, &["I'd like to talk about a pyramid."]);
        says(&t, &["palimpsest"]);
        assert_eq!(held(engine, &client, "leaflet_dropper_flyer"), 0);
        assert_eq!(held(engine, &client, "mom2_scroll_of_praises"), 1);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 6: the Pharaoh Queen takes both papyri and the scroll: name and personality.
#[test]
fn the_pharaoh_queen_takes_the_name_and_the_personality() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let items = ["mom2_document_copy", "mom2_document_original", "mom2_scroll_of_praises"];
        let mut client = restorer(engine, "mom2_queen", &items);
        // Her shadow is begun, so her multi npc shows.
        let base = get_varp(engine, &client, "mom2_base1");
        set_varp(engine, &client, "mom2_base1", base | (1 << 8));
        let nid = beside(engine, &mut client, "mom2_pharaohess_multi");
        let t = talk(engine, &mut client, nid, &["I have nothing more to say."]);
        for line in [
            "You hand over the papyrus. Your actions have partially restored the mummy's name. She is now 8% complete.",
            "You hand over the papyrus. Your actions have restored the mummy's name. She is now 12% complete.",
            "You hand over the papyrus. Your actions have restored the mummy's personality. She is now 16% complete.",
        ] {
            heard(&t.messages, line);
        }
        says(&t, &["Tread softly in the land of the living."]);
        for item in items {
            assert_eq!(held(engine, &client, item), 0, "{item}");
        }
        assert_eq!(varbit(engine, &client, "mom2_base1", 6, 2), 2, "name");
        assert_eq!(varbit(engine, &client, "mom2_base1", 29, 2), 2, "personality");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Part 6: with her spirit restored, Amascut's altar boosts Prayer for life points.
#[test]
fn amascuts_altar_boosts_prayer_for_life_points() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = restorer(engine, "mom2_amascut", &[]);
        set_varp(engine, &client, "varplayer_1417", 0b11_1110);
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.stats.levels[PRAYER] = 30;
        p.stats.base_levels[PRAYER] = 30;
        p.stats.levels[CONSTITUTION] = 99;
        p.stats.base_levels[CONSTITUTION] = 99;
        set_life_points(engine, &client, 990);
        let before = life_points(engine, &client);
        click_loc(engine, &mut client, (16, 17), "mom2_statue_god_amascut_broken", |e, c| {
            e.harness_player(c.pid).unwrap().stats.levels[PRAYER] == 34
        });
        // Regeneration can give back a point within the click's ticks.
        let spent = before - life_points(engine, &client);
        assert!((118..=120).contains(&spent), "30 life points a point: {spent}");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}
