//! The Lumbridge and Draynor Tasks' rewards (content's `tasks/scripts/task_rewards.rs2` and
//! `explorers_ring.rs2`): the taskmasters, the coins, the lamps, and what the Explorer's rings do.

// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::{BACKPACK, com, iface};
use rs_util::Nid;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to, task_done};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        let messages = HarnessClient::game_messages(&client.packets());
        said.extend(messages.into_iter().map(|(_, t)| t));
    }
    said
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    let obj = engine.cache.objs.get_by_debugname(name);
    obj.unwrap_or_else(|| panic!("no obj {name}")).id
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv);
    inv.map_or(0, |inv| inv.total(obj_id(engine, name)))
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(id.g2(), VarValue::Int(value));
}

/// A player past the tutorial beside npc `npc`, with `items` in the backpack from slot 0; and the npc.
fn beside(
    engine: &mut Engine,
    name: &str,
    npc: &str,
    items: &[(&str, u32)],
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    tick_said(engine, &mut client, 10);
    let id = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let (nid, c) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .unwrap_or_else(|| panic!("{npc} is on the map"));
    engine.harness_telejump(client.pid, c.x(), c.y(), c.z());
    let ids: Vec<_> = items.iter().map(|&(n, c)| (obj_id(engine, n), c)).collect();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let inv = player.invs.get_mut(&inv).unwrap();
    for (slot, (id, count)) in (0u16..).zip(ids) {
        inv.set(slot, id, count);
    }
    tick_said(engine, &mut client, 3);
    (client, nid)
}

/// The rest of the conversation, and the Tasks it completed.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
) -> (Conversation, Vec<String>) {
    let talk = converse(engine, client, choices, 80);
    let mut said = talk.messages.clone();
    said.extend(tick_said(engine, client, 3));
    let done = said.iter().filter_map(|m| task_done(m));
    let done = done.map(str::to_owned).collect();
    (talk, done)
}

/// The Beginner, Easy and Medium sets' Tasks, every bit: varps 1256, 1257 and 1258.
const SETS: [(&str, i32); 3] = [
    ("varplayer_1256", 0x007f_ffff),
    ("varplayer_1257", 0x000f_ffff),
    ("varplayer_1258", 0x0000_0fff),
];
const CLAIMED: i32 = 1 << 30;
const MORGAN_THE_MERRIER: i32 = 1 << 17;
const MAGIC: usize = 6;
const RUNECRAFT: usize = 20;
const RING_SLOT: u16 = 12;
const LEAVE: &str = "Sorry, I was just leaving.";
const TASKS: &str = "About the Task System";

fn varbit(engine: &Engine, client: &HarnessClient, varp: &str, start: u32, bits: u32) -> i32 {
    let id = engine.cache.varps.get_by_debugname(varp).unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    (player.vars.get(id.g2()).as_int() >> start) & ((1 << bits) - 1)
}

/// The sets up to `sets` done, the rewards of those up to `claimed` had.
fn sets(engine: &mut Engine, client: &HarnessClient, sets: usize, claimed: usize) {
    for (i, (varp, done)) in SETS.into_iter().enumerate().take(sets) {
        let had = if i < claimed { CLAIMED } else { 0 };
        set_varp(engine, client, varp, done | had);
    }
}

/// `done` Tasks, of them `paid` paid for.
fn counts(engine: &mut Engine, client: &HarnessClient, done: i32, paid: i32) {
    set_varp(engine, client, "varplayer_1958", done | paid << 12);
}

fn wear(engine: &mut Engine, client: &HarnessClient, name: &str) {
    let id = obj_id(engine, name);
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&worn).unwrap().set(RING_SLOT, id, 1);
}

fn hold(engine: &mut Engine, client: &HarnessClient, items: &[(&str, u32)]) {
    let ids: Vec<_> = items.iter().map(|&(n, c)| (obj_id(engine, n), c)).collect();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let inv = player.invs.get_mut(&inv).unwrap();
    for (slot, (id, count)) in (0u16..).zip(ids) {
        inv.set(slot, id, count);
    }
}

fn lumbridge(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    tick_said(engine, &mut client, 10);
    client
}

fn magic(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[MAGIC] = level;
    player.stats.levels[MAGIC] = level;
}

#[test]
fn explorer_jack_rewards_the_beginner_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t10_jack", "atlum_explorer_jack", &[]);
        sets(engine, &client, 1, 0);
        counts(engine, &client, 1, 0);
        talk_to(&mut client, nid);
        let (talk, done) = talk(engine, &mut client, &[TASKS, "Inventory.", LEAVE]);
        assert!(talk.said("We'll make an explorer of you yet."), "{talk:?}");
        assert!(talk.said("I have Task rewards for you."), "{talk:?}");
        assert!(talk.said(LEAVE), "{talk:?}");
        for item in ["atlum_ring_easy", "atlum_easy_lamp"] {
            assert_eq!(total(engine, &client, "inv", item), 1, "{item}");
        }
        assert_eq!(total(engine, &client, "inv", "coins"), 10);
        assert!(
            talk.messages.iter().any(|m| m == "You receive 10 coins."),
            "{talk:?}"
        );
        assert_eq!(done, ["Must Be Funny in a Rich Man's World"], "{talk:?}");
        assert_eq!(varbit(engine, &client, "varplayer_1256", 30, 1), 1);
        assert_eq!(
            varbit(engine, &client, "emote_access", 12, 1),
            1,
            "the emote"
        );
    });
}

#[test]
fn explorer_jack_has_nothing_for_an_unfinished_set() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t10_jack_no", "atlum_explorer_jack", &[]);
        // All but Beginner Task bit 5.
        set_varp(engine, &client, "varplayer_1256", SETS[0].1 & !(1 << 5));
        client.op_npc(3, nid);
        let (talk, _) = talk(engine, &mut client, &[LEAVE]);
        assert!(talk.said(LEAVE), "{talk:?}");
        assert_eq!(total(engine, &client, "inv", "atlum_ring_easy"), 0);
    });
}

#[test]
fn a_reward_wants_space_for_ring_and_lamp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let full = [("bronze_dagger", 1); 27];
        let (mut client, nid) = beside(engine, "t10_full", "atlum_explorer_jack", &full);
        sets(engine, &client, 1, 0);
        client.op_npc(3, nid);
        let (talk, _) = talk(engine, &mut client, &[]);
        assert!(
            talk.messages
                .iter()
                .any(|m| m == "You don't have enough inventory space."),
            "{talk:?}"
        );
        assert_eq!(varbit(engine, &client, "varplayer_1256", 30, 1), 0);
        assert_eq!(total(engine, &client, "inv", "atlum_ring_easy"), 0);
    });
}

#[test]
fn explorer_jack_replaces_a_lost_ring_only() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t10_lost", "atlum_explorer_jack", &[]);
        sets(engine, &client, 1, 1);
        for _ in 0..2 {
            client.op_npc(3, nid);
            let (talk, _) = talk(engine, &mut client, &[LEAVE]);
            assert!(talk.said(LEAVE), "{talk:?}");
            assert_eq!(total(engine, &client, "inv", "atlum_ring_easy"), 1);
        }
        assert_eq!(total(engine, &client, "inv", "atlum_easy_lamp"), 0);
    });
}

/// _q9FB4kCloM (2011-03-23): 72 unpaid Tasks bring 18780 coins.
#[test]
fn bob_changes_the_ring_and_pays() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t10_bob", "bob", &[]);
        sets(engine, &client, 2, 1);
        counts(engine, &client, 72, 0);
        wear(engine, &client, "atlum_ring_easy");
        talk_to(&mut client, nid);
        let (talk, _) = talk(engine, &mut client, &[TASKS, "Bank.", LEAVE]);
        assert!(
            talk.said("Bob takes your ring and hands you another one in its stead."),
            "{talk:?}"
        );
        assert!(
            talk.messages
                .iter()
                .any(|m| m == "You receive 18780 coins."),
            "{talk:?}"
        );
        assert_eq!(total(engine, &client, "bank", "coins"), 18780);
        assert_eq!(total(engine, &client, "worn", "atlum_ring_easy"), 0);
        assert_eq!(total(engine, &client, "inv", "atlum_ring_med"), 1);
        assert_eq!(total(engine, &client, "inv", "atlum_med_lamp"), 1);
    });
}

#[test]
fn the_sets_rewards_come_in_order() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t10_order", "bob", &[]);
        sets(engine, &client, 2, 0);
        talk_to(&mut client, nid);
        let (talk, _) = talk(engine, &mut client, &[]);
        assert!(talk.said("Hello. How can I help you?"), "{talk:?}");
    });
}

#[test]
fn ned_keeps_his_own_talk_behind_the_topic() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t10_ned", "ned", &[("atlum_ring_med", 1)]);
        sets(engine, &client, 3, 2);
        talk_to(&mut client, nid);
        let (other, _) = talk(engine, &mut client, &["Talk about something else."]);
        assert!(!other.said("medium tasks"), "{other:?}");
        tick_said(engine, &mut client, 10);
        engine.harness_close_modal(client.pid);
        talk_to(&mut client, nid);
        let (talk, _) = talk(engine, &mut client, &[TASKS, LEAVE]);
        assert!(
            talk.said("Ned hands you a brighter, gold version of the Explorer's Ring."),
            "{talk:?}"
        );
        assert_eq!(total(engine, &client, "inv", "atlum_ring_med"), 0);
        assert_eq!(total(engine, &client, "inv", "atlum_ring_hard"), 1);
        assert_eq!(total(engine, &client, "inv", "atlum_hard_lamp"), 1);
    });
}

#[test]
fn a_sets_last_task_says_where_to_claim() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t10_last", "morgan", &[("clay_ring", 1)]);
        set_varp(engine, &client, SETS[1].0, SETS[1].1 & !MORGAN_THE_MERRIER);
        client.op_npc(3, nid);
        let (talk, _) = talk(engine, &mut client, &[]);
        assert!(
            talk.said("Speak to Bob in Bob's Axes in Lumbridge to claim your reward."),
            "{talk:?}"
        );
        let box_text = "Congratulations! You have completed all of the Easy Tasks in the Lumbridge and Draynor set. Speak to Bob in Bob's Axes in Lumbridge to claim your reward.";
        assert!(talk.messages.iter().any(|m| m == box_text), "{talk:?}");
    });
}

#[test]
fn the_lamps_give_500_to_1500_experience() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let lamps = ["atlum_easy_lamp", "atlum_med_lamp", "atlum_hard_lamp"];
        for (lamp, xp) in lamps.into_iter().zip([500, 1000, 1500]) {
            let mut client = lumbridge(engine, "t10_lamp");
            hold(engine, &client, &[(lamp, 1)]);
            client.if_button(1, BACKPACK, 0, obj_id(engine, lamp));
            tick_said(engine, &mut client, 2);
            let before = engine.harness_player(client.pid).unwrap().stats.xp[0];
            client.if_button(1, (134 << 16) | 30, 0xFFFF, TypeId::NULL);
            tick_said(engine, &mut client, 1);
            client.if_button(1, com("interface_134:confirm"), 0xFFFF, TypeId::NULL);
            tick_said(engine, &mut client, 2);
            let player = engine.harness_player(client.pid).unwrap();
            assert_eq!(player.stats.xp[0] - before, xp * 10, "{lamp}");
            assert_eq!(total(engine, &client, "inv", lamp), 0);
        }
    });
}

const FRESH: &str = "You feel refreshed as the ring revitalises you and a charge is used up.";

fn energy(engine: &mut Engine, client: &HarnessClient, to: u16) {
    engine.harness_player_mut(client.pid).unwrap().runenergy = to;
}

#[test]
fn the_rings_restore_half_the_run_energy_a_few_times_a_day() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let rings = ["atlum_ring_easy", "atlum_ring_med", "atlum_ring_hard"];
        for (i, ring) in rings.into_iter().enumerate() {
            for worn in [false, true] {
                let mut client = lumbridge(engine, "t10_run");
                let id = obj_id(engine, ring);
                let press = |engine: &mut Engine, client: &mut HarnessClient| {
                    if worn {
                        client.if_button(4, com("wornitems:ring"), 0xFFFF, TypeId::NULL);
                    } else {
                        client.if_button(3, BACKPACK, 0, id);
                    }
                    tick_said(engine, client, 1)
                };
                if worn {
                    wear(engine, &client, ring);
                } else {
                    hold(engine, &client, &[(ring, 1)]);
                }
                energy(engine, &client, 10000);
                let said = press(engine, &mut client);
                assert!(
                    said.iter().any(|m| m.starts_with("You are fully rested.")),
                    "{ring} {worn} {said:?}"
                );
                for _ in 0..=i {
                    energy(engine, &client, 0);
                    let said = press(engine, &mut client);
                    assert!(said.iter().any(|m| m == FRESH), "{ring} {worn} {said:?}");
                    let now = engine.harness_player(client.pid).unwrap().runenergy;
                    assert!((5000..5200).contains(&now), "{now}");
                }
                energy(engine, &client, 0);
                let said = press(engine, &mut client);
                assert!(!said.iter().any(|m| m == FRESH), "{ring} {worn} {said:?}");
                // The next day.
                set_varp(engine, &client, "varplayer_59", 1);
                let said = press(engine, &mut client);
                assert!(said.iter().any(|m| m == FRESH), "{ring} {worn} {said:?}");
            }
        }
    });
}

#[test]
fn the_rings_low_alchemy_needs_no_runes() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for worn in [false, true] {
            let mut client = lumbridge(engine, "t10_alch");
            let daggers = [
                ("atlum_ring_med", 1),
                ("rune_platebody", 1),
                ("naturerune", 3),
            ];
            hold(engine, &client, &daggers);
            if worn {
                wear(engine, &client, "atlum_ring_med");
                client.if_button(3, com("wornitems:ring"), 0xFFFF, TypeId::NULL);
            } else {
                client.if_button(1, BACKPACK, 0, obj_id(engine, "atlum_ring_med"));
            }
            tick_said(engine, &mut client, 2);
            let open = iface("atlum_lowalch");
            let player = engine.harness_player(client.pid).unwrap();
            assert!(player.is_interface_open(open), "worn {worn}");
            let layer = com("atlum_lowalch:inventory_layer");
            let cast = |engine: &mut Engine, client: &mut HarnessClient, slot, name: &str| {
                client.if_button(1, layer, slot, obj_id(engine, name));
                tick_said(engine, client, 6)
            };
            let said = cast(engine, &mut client, 1, "rune_platebody");
            assert!(
                said.iter()
                    .any(|m| m.starts_with("Your Magic level is not high enough")),
                "{said:?}"
            );
            magic(engine, &client, 21);
            let xp = |engine: &Engine, client: &HarnessClient| {
                engine.harness_player(client.pid).unwrap().stats.xp[MAGIC]
            };
            let before = xp(engine, &client);
            cast(engine, &mut client, 1, "rune_platebody");
            assert_eq!(total(engine, &client, "inv", "rune_platebody"), 0);
            assert_eq!(total(engine, &client, "inv", "coins"), 26000);
            assert_eq!(xp(engine, &client) - before, 310);
            // The ring itself, no.
            cast(engine, &mut client, 0, "atlum_ring_med");
            assert_eq!(total(engine, &client, "inv", "atlum_ring_med"), 1);
            // The experience put the level back at what it has earned.
            magic(engine, &client, 21);
            // The runes the spell would have cast with, yes; and the window is still open.
            cast(engine, &mut client, 2, "naturerune");
            assert_eq!(total(engine, &client, "inv", "naturerune"), 2);
            assert_eq!(varbit(engine, &client, "varplayer_1258", 23, 5), 2);
            // Thirty a day.
            set_varp(engine, &client, "varplayer_1258", 30 << 23);
            cast(engine, &mut client, 2, "naturerune");
            assert_eq!(total(engine, &client, "inv", "naturerune"), 2);
        }
    });
}

#[test]
fn ring_three_travels_to_the_cabbages() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for worn in [false, true] {
            let mut client = lumbridge(engine, "t10_cabbage");
            if worn {
                wear(engine, &client, "atlum_ring_hard");
                client.if_button(2, com("wornitems:ring"), 0xFFFF, TypeId::NULL);
            } else {
                hold(engine, &client, &[("atlum_ring_hard", 1)]);
                client.if_button(7, BACKPACK, 0, obj_id(engine, "atlum_ring_hard"));
            }
            tick_said(engine, &mut client, 10);
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert_eq!((c.x(), c.z()), (3054, 3289), "worn {worn}");
        }
    });
}

#[test]
fn a_lost_ring_is_destroyed_with_its_own_words() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = lumbridge(engine, "t10_destroy");
        hold(engine, &client, &[("atlum_ring_hard", 1)]);
        client.if_button(8, BACKPACK, 0, obj_id(engine, "atlum_ring_hard"));
        let mut packets = Vec::new();
        for _ in 0..2 {
            engine.tick();
            packets.extend(client.packets());
        }
        let texts = rs_test::talk::settexts(&packets);
        assert!(
            texts
                .iter()
                .any(|(_, t)| t.contains("from Ned in Draynor if you destroy this one.")),
            "{texts:?}"
        );
    });
}

/// 2011 wiki, "Explorer's ring 2": one in ten for each essence.
#[test]
fn ring_two_brings_extra_elemental_runes() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut extra = [0, 0];
        for (i, total_extra) in extra.iter_mut().enumerate() {
            engine.harness_reset();
            let mut client = engine.harness_login_returning("t10_runes").unwrap();
            tick_said(engine, &mut client, 3);
            engine.harness_telejump(client.pid, 2841, 0, 4830);
            tick_said(engine, &mut client, 3);
            for _ in 0..12 {
                let player = engine.harness_player_mut(client.pid).unwrap();
                player.stats.xp[RUNECRAFT] = 0;
                hold(engine, &client, &[("blankrune", 1); 28]);
                if i == 1 {
                    wear(engine, &client, "atlum_ring_med");
                }
                client.op_loc(1, 2843, 4833, TypeId::from_int(2478));
                tick_said(engine, &mut client, 14);
                let runes = total(engine, &client, "inv", "airrune") as i32;
                assert!(runes >= 28, "{runes} runes");
                let xp = engine.harness_player(client.pid).unwrap().stats.xp[RUNECRAFT];
                assert_eq!(xp, runes * 50, "5 xp a rune");
                *total_extra += runes - 28;
            }
        }
        assert_eq!(extra[0], 0, "no ring");
        // 336 essence: 33.6 expected, standard deviation 5.5.
        assert!((10..60).contains(&extra[1]), "{extra:?}");
    });
}

#[test]
fn the_explore_emote_waits_for_the_beginner_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for has in [false, true] {
            let mut client = lumbridge(engine, "t10_emote");
            set_varp(engine, &client, "emote_access", i32::from(has) << 12);
            client.if_button(1, com("emotes:com_43"), 0xFFFF, TypeId::NULL);
            // Seq 9990, as the player info's anim block writes it.
            let seq = 9990u16.to_be_bytes().repeat(4);
            let mut plays = false;
            for _ in 0..2 {
                engine.tick();
                plays |= client.packets().iter().any(|(op, body)| {
                    *op == ServerProt::PlayerInfo as u16 && body.windows(8).any(|w| w == seq)
                });
            }
            assert_eq!(plays, has);
        }
    });
}

#[test]
fn the_rings_lift_magic_and_prayer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for ring in ["atlum_ring_easy", "atlum_ring_med", "atlum_ring_hard"] {
            let mut client = lumbridge(engine, "t10_wear");
            hold(engine, &client, &[(ring, 1)]);
            client.if_button(2, BACKPACK, 0, obj_id(engine, ring));
            tick_said(engine, &mut client, 2);
            assert_eq!(total(engine, &client, "worn", ring), 1, "{ring}");
        }
    });
}
