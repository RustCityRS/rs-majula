//! The Feud at 647 (`quests/quest_feud`): Ali Morrisane's offer in Al Kharid and the
//! quest's end, talked through as the client does. The lines are the transcript's
//! (runescape.wiki Transcript:The Feud, rev 9602129); the reward is the wiki's
//! (rev 557266, 2011-05-18): 1 quest point, 500 coins, 15,000 Thieving xp.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const THIEVING: usize = 17;

fn visitor(engine: &mut Engine, stage: i32) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("feud_helper")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let ali = engine
        .cache
        .npcs
        .get_by_debugname("feud_ali_m")
        .expect("npc")
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == ali)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("Ali M is spawned");
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a walkable tile beside Ali M");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let varp = main_var(engine);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(stage));
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn main_var(engine: &Engine) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname("main_feud_var")
        .unwrap()
        .id
}

/// `feud_var`, bits 0-5 of `main_feud_var`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(main_var(engine).g2())
        .as_int();
    v & 0x3f
}

fn carried(engine: &Engine, client: &HarnessClient, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id) as i64
}

#[test]
fn ali_m_offers_the_quest_and_it_starts() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["I'd like to help you but......", "I'll find you your help."],
            90,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("Good day and welcome back to Al Kharid."),
            "{:?}",
            talk.texts
        );
        assert!(
            talk.said("My name is Ali Morrisane - the greatest salesman in the world."),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 1, "The Feud started");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn ali_m_declined_leaves_the_quest_unstarted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["I'd like to help you but......", "No, I'm really too busy."],
            90,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn the_realisation_pays_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 21);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[THIEVING];
        talk_to(&mut client, nid);
        let _ = converse(engine, &mut client, &[], 120);
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(stage(engine, &client), 28, "The Feud complete");
        assert_eq!(carried(engine, &client, "coins"), 500);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[THIEVING] - xp;
        assert_eq!(gained, 150000, "15,000 Thieving xp (tenths)");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// A local tile of Pollnivneach (map square 52_46).
fn town(lx: u16, lz: u16) -> (u16, u16) {
    (52 * 64 + lx, 46 * 64 + lz)
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn slot_of(engine: &Engine, client: &HarnessClient, obj: &str) -> (u16, TypeId) {
    let o = obj_id(engine, obj);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let invs = &engine.harness_player(client.pid).unwrap().invs;
    let slot = (0..28)
        .find(|&s| invs.get(&inv).unwrap().get(s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("{obj} is held"));
    (slot, o)
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str, n: u32) {
    let o = obj_id(engine, obj);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, n);
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        // The client's keepalive: a silent client is logged out after 100 cycles.
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
    }
    client.packets();
}

/// The level and tile the player stands on.
fn at(engine: &Engine, client: &HarnessClient) -> (u8, u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.y(), c.x(), c.z())
}

fn walkable(level: u8, x: u16, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// The spawned npc `name` (Pollnivneach's, where there is one) and where it stands.
fn npc_at(engine: &Engine, name: &str) -> Option<(Nid, u8, u16, u16)> {
    let id = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    let mut all: Vec<_> = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.y(), c.x(), c.z())
        })
        .collect();
    all.sort_by_key(|&(_, _, x, z)| (x >> 6 != 52) || (z >> 6 != 46));
    all.first().copied()
}

/// Puts the player on a free tile beside `name`: the walking between places is not under test.
fn go_to(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let (nid, level, x, z) = npc_at(engine, name).unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a free tile beside {name} at {x},{z}"));
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 1);
    nid
}

/// What the last click brought, for the message of a failed stage check.
static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

#[track_caller]
fn expect_stage(engine: &Engine, client: &HarnessClient, want: i32) {
    let last = LAST.lock().map(|l| l.clone()).unwrap_or_default();
    assert_eq!(stage(engine, client), want, "{last}");
}

/// Answers the boxes now open with `choices`, and expects no script error.
fn answer(engine: &mut Engine, client: &mut HarnessClient, what: &str, choices: &[&str]) {
    println!("step: {what}");
    let errors = counters::get(&COUNTERS.script_errors);
    // Many clicks here only print messages: the talk then waits out `max` without a packet
    // from the client, so `max` stays below the 100 cycles that log a silent client out.
    let talk = converse(engine, client, choices, 60);
    assert!(talk.unanswered.is_none(), "{what}: {:?}", talk.unanswered);
    settle(engine, client, 5);
    if let Ok(mut last) = LAST.lock() {
        *last = format!(
            "after {what} at {:?}: messages {:?}, said {:?}",
            at(engine, client),
            talk.messages,
            talk.texts
        );
    }
    assert_eq!(counters::get(&COUNTERS.script_errors), errors, "{what}");
}

fn chat(engine: &mut Engine, client: &mut HarnessClient, name: &str, op: u8, choices: &[&str]) {
    let nid = go_to(engine, client, name);
    client.op_npc(op, nid);
    answer(engine, client, name, choices);
}

fn use_on_npc(engine: &mut Engine, client: &mut HarnessClient, obj: &str, name: &str) {
    let nid = go_to(engine, client, name);
    let (slot, o) = slot_of(engine, client, obj);
    client.op_npc_t(nid, BACKPACK, slot, o);
    answer(engine, client, name, &[]);
}

/// Clicks `loc` at `tile` from where the player stands, using `item` on it if given.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    item: Option<&str>,
) {
    let id = engine.cache.locs.get_by_debugname(loc).expect(loc).id;
    match item {
        Some(item) => {
            let (slot, obj) = slot_of(engine, client, item);
            client.op_loc_t(x, z, id, BACKPACK, slot, obj);
        }
        None => client.op_loc(1, x, z, id),
    }
    answer(engine, client, loc, &[]);
}

fn stand(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

fn press(engine: &mut Engine, client: &mut HarnessClient, button: &str) {
    client.if_button(
        1,
        com(&format!("the_feud_safe:{button}")),
        u16::MAX,
        TypeId::NULL,
    );
    settle(engine, client, 2);
}

/// Attacks the spawned champion until the stage reaches `until`.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str, until: i32) {
    let errors = counters::get(&COUNTERS.script_errors);
    for tick in 0..1000 {
        if stage(engine, client) >= until {
            break;
        }
        if tick % 20 == 0
            && let Some((nid, ..)) = npc_at(engine, name)
        {
            client.op_npc(2, nid);
        }
        settle(engine, client, 1);
    }
    assert_eq!(stage(engine, client), until, "{name} is dead");
    assert_eq!(counters::get(&COUNTERS.script_errors), errors, "{name}");
}

/// From Ali Morrisane's offer to the reward, no stage set by hand.
#[test]
fn the_quest_plays_from_start_to_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, 0);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for skill in 0..player.stats.levels.len() {
                player.stats.levels[skill] = 99;
                player.stats.base_levels[skill] = 99;
                player.stats.xp[skill] = 130_344_310;
            }
            // %life_points (bits 1-15 of varp 1240): 99 Constitution is 990.
            let bit0 = player.vars.get(1240).as_int() & 1;
            player.vars.set(1240, VarValue::Int((990 << 1) | bit0));
        }
        give(engine, &client, 0, "coins", 3000);
        give(engine, &client, 1, "bucket_empty", 1);
        give(engine, &client, 2, "rune_scimitar", 1);
        let c = &mut client;

        chat(
            engine,
            c,
            "feud_ali_m",
            1,
            &["I'd like to help you but......", "I'll find you your help."],
        );
        expect_stage(engine, c, 1); // started

        for _ in 0..3 {
            chat(engine, c, "ali_the_barman", 1, &[]);
            use_on_npc(engine, c, "beer", "drunken_ali");
        }
        expect_stage(engine, c, 2); // Drunken Ali has had his beers

        chat(
            engine,
            c,
            "ali_the_camel_man",
            1,
            &[
                "Are those camels around the side for sale?",
                "What price do you want for both of them?",
                "Would 1000 gold coins for the pair of them do?",
            ],
        );
        assert_eq!(carried(engine, c, "feud_camel_receipt"), 2);
        use_on_npc(
            engine,
            c,
            "feud_camel_receipt",
            "feud_egyptian_doorman_multi",
        );
        use_on_npc(engine, c, "feud_camel_receipt", "feud_arabian_guard_multi");
        expect_stage(engine, c, 3); // both gangs refused

        chat(
            engine,
            c,
            "feud_egyptian_minder",
            1,
            &["Yes, of course, those bandits should be taught a lesson."],
        );
        expect_stage(engine, c, 4);
        chat(engine, c, "feud_villager_multi_1", 3, &[]);
        expect_stage(engine, c, 5); // first pocket
        chat(engine, c, "feud_street_urchin", 1, &[]);
        chat(engine, c, "feud_villager_multi_1", 3, &[]);
        expect_stage(engine, c, 6); // second pocket
        chat(
            engine,
            c,
            "feud_egyptian_minder",
            1,
            &["Yeah, I could do with a bit of advice."],
        );
        let (slot, oak) = slot_of(engine, c, "blackjack_oak");
        c.if_button(2, BACKPACK, slot, oak);
        settle(engine, c, 2);
        chat(engine, c, "feud_villager_multi_1", 5, &[]);
        expect_stage(engine, c, 7); // knocked out
        chat(engine, c, "feud_egyptian_minder", 1, &[]);
        expect_stage(engine, c, 8); // the villa job

        // The villa: stake it out, then walk through the door, up the stairs and back out.
        stand(engine, c, town(35, 22), 0);
        click(engine, c, "feud_cactus_row", town(35, 23), None);
        stand(engine, c, town(41, 26), 0);
        click(engine, c, "feud_closed_door_right", town(42, 26), None);
        assert_eq!(
            at(engine, c),
            (0, town(43, 26).0, town(43, 26).1),
            "inside the villa"
        );
        click(engine, c, "feud_mayors_desk", town(39, 22), None);
        assert_eq!(carried(engine, c, "feud_fib_hint"), 1);
        click(engine, c, "feud_insidestairs_base", town(45, 34), None);
        assert_eq!(at(engine, c).0, 1, "upstairs");
        click(engine, c, "feud_mayors_bed", town(44, 28), None);
        assert_eq!(carried(engine, c, "feud_nos_note"), 1);
        click(engine, c, "feud_mayors_picture", town(46, 30), None);
        press(engine, c, "feud_over_model1");
        press(engine, c, "feud_over_model1");
        for button in [
            "feud_overstate_model2",
            "feud_overstate_model3",
            "feud_overstate_model5",
            "feud_overstate_model8",
        ] {
            press(engine, c, button);
        }
        assert_eq!(
            carried(engine, c, "feud_mayors_jewels"),
            1,
            "the safe is open"
        );
        click(engine, c, "feud_insidestairs_top", town(45, 34), None);
        assert_eq!(at(engine, c).0, 0, "downstairs");
        click(engine, c, "feud_closed_door_right", town(42, 26), None);
        assert_eq!(
            at(engine, c),
            (0, town(42, 26).0, town(42, 26).1),
            "out of the villa"
        );

        chat(engine, c, "feud_egyptian_minder", 1, &[]);
        expect_stage(engine, c, 9); // find the traitor
        chat(engine, c, "feud_egyptian_doorman_multi", 1, &[]);
        expect_stage(engine, c, 10);
        chat(engine, c, "feud_egyptian_minder", 1, &[]);
        expect_stage(engine, c, 11);
        chat(engine, c, "ali_the_hag", 1, &[]);
        expect_stage(engine, c, 12); // the hag wants a snake

        stand(engine, c, town(26, 8), 0);
        click(engine, c, "feud_money_bowl", town(27, 9), Some("coins"));
        use_on_npc(engine, c, "snake_flute", "feud_desert_snake");
        assert_eq!(carried(engine, c, "basket_with_snake"), 1);
        chat(engine, c, "ali_the_hag", 1, &[]);
        expect_stage(engine, c, 13);
        chat(
            engine,
            c,
            "feud_kebabman",
            1,
            &["Would you sell me that bottle of special kebab sauce?"],
        );
        stand(engine, c, town(10, 18), 0);
        click(
            engine,
            c,
            "feud_foodtrough",
            town(11, 18),
            Some("superhot_kebab_sauce"),
        );
        click(
            engine,
            c,
            "feud_ugthanki_pooh_poisoned",
            town(11, 19),
            Some("bucket_empty"),
        );
        assert_eq!(carried(engine, c, "feud_camel_poison_pooh_bucket"), 1);
        chat(engine, c, "ali_the_hag", 1, &[]);
        expect_stage(engine, c, 14); // poison
        stand(engine, c, town(28, 12), 0);
        click(
            engine,
            c,
            "feud_poison_beer_table",
            town(28, 13),
            Some("poison_from_hag"),
        );
        expect_stage(engine, c, 15);
        chat(engine, c, "feud_egyptian_minder", 1, &[]);
        expect_stage(engine, c, 16); // meet the leader

        let (slot, scimitar) = slot_of(engine, c, "rune_scimitar");
        c.if_button(2, BACKPACK, slot, scimitar);
        settle(engine, c, 2);
        chat(engine, c, "feud_menap_boss", 1, &[]);
        kill(engine, c, "feud_menap_toughguy", 17);
        chat(
            engine,
            c,
            "feud_villager_multi_1",
            1,
            &["Ok I'll get to it."],
        );
        expect_stage(engine, c, 18);
        chat(engine, c, "feud_bandit_boss", 1, &[]);
        kill(engine, c, "feud_bandit_toughguy", 19);
        chat(engine, c, "feud_villager_multi_1", 1, &[]);
        expect_stage(engine, c, 20);
        chat(engine, c, "feud_mayor", 1, &[]);
        expect_stage(engine, c, 21); // the mayor has been told

        let xp = engine.harness_player(c.pid).unwrap().stats.xp[THIEVING];
        let coins = carried(engine, c, "coins");
        chat(engine, c, "feud_ali_m", 1, &[]);
        settle(engine, c, 10);
        expect_stage(engine, c, 28); // The Feud complete
        assert_eq!(carried(engine, c, "coins") - coins, 500);
        assert_eq!(
            engine.harness_player(c.pid).unwrap().stats.xp[THIEVING] - xp,
            150000
        );
    });
}

/// The stairs and ladders of the town's other houses.
#[test]
fn the_town_stairs_and_ladders_climb_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, 0);
        let c = &mut client;
        let flights: [(&str, &str, (u16, u16), u8); 5] = [
            (
                "feud_outsidestairs_base",
                "feud_outsidestairs_top",
                town(25, 14),
                0,
            ),
            ("feud_ladder", "feud_laddertop_norim", town(22, 19), 0),
            ("feud_ladder", "feud_laddertop_norim", town(36, 59), 0),
            ("feud_ladder", "feud_laddertop_norim", town(41, 47), 0),
            ("feud_ladder", "feud_laddertop_norim", town(28, 37), 1),
        ];
        for (up, down, tile, level) in flights {
            for (name, from, to) in [(up, level, level + 1), (down, level + 1, level)] {
                let id = engine.cache.locs.get_by_debugname(name).expect(name).id;
                let near = [
                    (-1i16, 0i16),
                    (0, -1),
                    (1, 0),
                    (0, 1),
                    (-2, 0),
                    (0, -2),
                    (2, 0),
                    (0, 2),
                ];
                let climbed = near.into_iter().any(|(dx, dz)| {
                    let (x, z) = (
                        tile.0.wrapping_add_signed(dx),
                        tile.1.wrapping_add_signed(dz),
                    );
                    if !walkable(from, x, z) {
                        return false;
                    }
                    stand(engine, c, (x, z), from);
                    c.op_loc(1, tile.0, tile.1, id);
                    settle(engine, c, 8);
                    at(engine, c).0 == to
                });
                assert!(climbed, "{name} at {tile:?} from level {from}");
                let (l, x, z) = at(engine, c);
                assert!(
                    walkable(l, x, z),
                    "{name} lands on a free tile, {l} {x},{z}"
                );
            }
        }
    });
}
