//! The beginner's Tasks of Lumbridge and Draynor (`tasks/scripts/task_lumbridge.rs2`) done by how a
//! monster is killed (Come and Have a Go..., Three Rounds Rapid, Men, Am I a Blademaster Yet? and
//! Can't Touch This), and the one for Father Aereck's gravestones, A Grave Consideration (the texts are cache 786's, enum_3483's structs).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::talk::{converse, talk_to, task_done};
use rs_test::{life, runner, world};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const XP_99: i32 = 130_344_310;
/// `%damagestyle`, and what skill_combat/configs/combat_damagestyles.constant calls its values.
const DAMAGESTYLE: u16 = 37;
const ACCURATE: i32 = 0;
const AGGRESSIVE: i32 = 1;
const DEFENSIVE: i32 = 2;
const CONTROLLED: i32 = 3;
const RANGED_ACCURATE: i32 = 4;
const RANGED_RAPID: i32 = 5;
const RANGED_LONG: i32 = 6;
const FULL: i32 = 990;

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

/// A player past the tutorial with 99 in every combat skill.
fn fighter(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    tick_said(engine, &mut client, 10);
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in 0..7 {
        player.stats.levels[stat] = 99;
        player.stats.base_levels[stat] = 99;
        player.stats.xp[stat] = XP_99;
    }
    world::ready_to_fight(&mut client);
    client
}

/// Kills the `nth` npc `name` on the map in `style`, at `before` life points until the fight has
/// begun and `after` from then on. What was said meanwhile.
fn kill(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (name, nth): (&str, usize),
    style: i32,
    (before, after): (i32, i32),
) -> Vec<String> {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    // One may be respawning or still held in the last fight: wait a little (bounded) for it.
    let mut found = None;
    for _ in 0..20 {
        found = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == id && n.npc.active)
            .map(|n| (n.npc.uid, n.npc.pathing.coord))
            .nth(nth);
        if found.is_some() {
            break;
        }
        tick_said(engine, client, 5);
    }
    let (uid, c) = found.expect("one on the map");
    let nid = uid.nid();
    // Only the one fought: another that swings first leaves the player "already under attack".
    world::calm(engine, c.x(), c.z(), 16);
    engine.harness_telejump(client.pid, c.x(), c.y(), c.z());
    let player = engine.harness_player_mut(client.pid).unwrap();
    life::set(player, before);
    tick_said(engine, client, 3);
    let mut said = Vec::new();
    for tick in 0..180 {
        if tick % 8 == 0 {
            client.op_npc(2, nid);
        }
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(DAMAGESTYLE, VarValue::Int(style));
        // The first swing lands well before this.
        life::set(player, if tick > 12 { after } else { before });
        let dead = match engine.get_npc_mut(nid) {
            Some(n) if n.npc.active => {
                let hp = &mut n.npc.stats.levels[NpcStat::Hitpoints as usize];
                if *hp > 0 {
                    // Alive long enough for the life points to change mid-fight.
                    *hp = if tick > 16 { 1 } else { 200 };
                }
                false
            }
            _ => true,
        };
        said.extend(tick_said(engine, client, 1));
        if dead {
            // Until the player counts as out of this fight, so the next one can begin.
            said.extend(tick_said(engine, client, 12));
            return said;
        }
    }
    panic!("{name} never died: {said:?}");
}

fn done(said: &[String]) -> Vec<&str> {
    said.iter().filter_map(|m| task_done(m)).collect()
}

#[test]
fn a_warped_fly_killed_for_strength_completes_come_and_have_a_go() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let fly = "lumbcat_warped_insect";
        for style in [AGGRESSIVE, CONTROLLED] {
            let mut client = fighter(
                engine,
                if style == AGGRESSIVE {
                    "t7_fa"
                } else {
                    "t7_fc"
                },
            );
            for (nth, other) in [ACCURATE, DEFENSIVE, RANGED_RAPID].into_iter().enumerate() {
                let said = kill(engine, &mut client, (fly, nth), other, (FULL, FULL));
                assert!(done(&said).is_empty(), "style {other}: {said:?}");
            }
            let said = kill(engine, &mut client, (fly, 0), style, (FULL, FULL));
            assert_eq!(done(&said), ["Come and Have a Go..."], "style {style}");
        }
    });
}

#[test]
fn warped_bats_killed_in_three_styles_complete_three_rounds_rapid() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "t7_bats");
        let progress =
            "You have made progress towards completing the Task 'Three Rounds Rapid, Men'.";
        for (style, new) in [
            (RANGED_LONG, 1),
            (ACCURATE, 0),
            (RANGED_ACCURATE, 1),
            (RANGED_LONG, 0),
        ] {
            let said = kill(engine, &mut client, ("warped_bat", 0), style, (FULL, FULL));
            assert!(done(&said).is_empty(), "style {style}: {said:?}");
            let told = said.iter().filter(|m| *m == progress).count();
            assert_eq!(told, new, "style {style}: {said:?}");
        }
        let said = kill(
            engine,
            &mut client,
            ("warped_bat", 0),
            RANGED_RAPID,
            (FULL, FULL),
        );
        assert_eq!(done(&said), ["Three Rounds Rapid, Men"]);
        assert!(!said.iter().any(|m| m == progress), "{said:?}");
    });
}

#[test]
fn giant_rats_killed_in_four_stances_complete_am_i_a_blademaster() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "t7_rats");
        let rat = ("giant_rat_8828", 0);
        for style in [CONTROLLED, AGGRESSIVE, RANGED_RAPID, DEFENSIVE, AGGRESSIVE] {
            let said = kill(engine, &mut client, rat, style, (FULL, FULL));
            assert!(
                !done(&said).contains(&"Am I a Blademaster Yet?"),
                "{said:?}"
            );
        }
        let said = kill(engine, &mut client, rat, ACCURATE, (FULL, FULL));
        assert!(done(&said).contains(&"Am I a Blademaster Yet?"), "{said:?}");
    });
}

#[test]
fn a_catacombs_skeleton_killed_unhurt_completes_cant_touch_this() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let skeleton = ("lumbcat_tomb_wraith_skeleton", 0);
        let mut client = fighter(engine, "t7_bone");
        let said = kill(engine, &mut client, skeleton, AGGRESSIVE, (FULL, FULL - 10));
        assert!(done(&said).is_empty(), "{said:?}");
        // A fight begun hurt only has to end no worse.
        // A hit landing in the very tick it dies is a dice roll, not what is tested: go again
        // (bounded) until a kill ends no worse.
        let mut said = Vec::new();
        for _ in 0..12 {
            said = kill(engine, &mut client, skeleton, AGGRESSIVE, (500, 500));
            if !done(&said).is_empty() {
                break;
            }
        }
        assert_eq!(done(&said), ["Can't Touch This"], "{said:?}");
    });
}

#[test]
fn a_warped_rat_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "t7_wrat");
        let rat = ("lumbcat_warped_rat", 0);
        let said = kill(engine, &mut client, rat, AGGRESSIVE, (FULL, FULL));
        assert!(done(&said).is_empty(), "{said:?}");
    });
}

#[test]
fn father_aerecks_gravestones_complete_a_grave_consideration() {
    const PRIESTSTART: u16 = 107;
    const PRIEST_COMPLETE: i32 = 5;
    const GRAVESTONE_SHOP: u16 = 652;
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "t7_grave");
        let aereck = engine
            .cache
            .npcs
            .get_by_debugname("father_aereck")
            .unwrap()
            .id;
        let (nid, c) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == aereck)
            .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
            .expect("in the church");
        engine.harness_telejump(client.pid, c.x(), c.y(), c.z());
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(PRIESTSTART, VarValue::Int(PRIEST_COMPLETE));
        tick_said(engine, &mut client, 3);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Can you change my gravestone now?"],
            60,
        );
        let mut said = talk.messages.clone();
        said.extend(tick_said(engine, &mut client, 3));
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(GRAVESTONE_SHOP),
            "{talk:?}"
        );
        assert_eq!(done(&said), ["A Grave Consideration"]);
    });
}
