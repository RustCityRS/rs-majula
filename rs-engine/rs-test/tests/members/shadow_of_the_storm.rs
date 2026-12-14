//! Shadow of the Storm at 647 (`quests/quest_agrith`): Father Reen in Al Kharid starts it
//! (stage 10) for a player with 30 Crafting who has finished Demon Slayer and The Golem, and
//! Father Badden in Uzer takes it to stage 20 (2013 wiki Transcript, revision 9602138; the
//! requirements are the 2011 wiki's, revision 553061).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;

fn set_bit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let bit = engine
        .cache
        .varpbits
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varbit {name}"));
    let (base, start, end) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let p = engine.harness_player_mut(client.pid).unwrap();
    let cur = p.vars.get(base).as_int() as u32;
    let mask = (u32::MAX >> (31 - (end - start))) << start;
    let next = (cur & !mask) | (((value as u32) << start) & mask);
    p.vars.set(base, VarValue::Int(next as i32));
}

fn get_bit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine
        .cache
        .varpbits
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varbit {name}"));
    let cur = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int() as u32;
    let mask = u32::MAX >> (31 - (bit.end_bit as u32 - bit.start_bit as u32));
    ((cur >> bit.start_bit) & mask) as i32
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

fn around(x: u16, level: u8, z: u16) -> Vec<(u16, u16)> {
    let mut tiles = Vec::new();
    for r in 1i16..=2 {
        for dx in -r..=r {
            for dz in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                let (tx, tz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if walkable(tx, level, tz) {
                    tiles.push((tx, tz));
                }
            }
        }
    }
    tiles
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    client
}

/// Talks to the spawned npc `name`, answering with `choices`, from each tile beside it in turn
/// until `done` holds. Returns whether it did.
fn talk_until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) -> bool {
    let want = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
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
        .unwrap_or_else(|| panic!("{name} is spawned"));
    for (sx, sz) in around(x, level, z) {
        engine.harness_telejump(client.pid, sx, level, sz);
        settle(engine, client, 3);
        talk_to(client, nid);
        let c = converse(engine, client, choices, 40);
        eprintln!("DBG {name} at ({sx},{sz}) npc ({x},{z}) texts={} msgs={:?}", c.texts.len(), c.messages);
        settle(engine, client, 1);
        if engine.harness_player(client.pid).is_none() {
            panic!("player logged out");
        }
        if done(engine, client) {
            return true;
        }
    }
    false
}

fn qualify(engine: &mut Engine, client: &HarnessClient) {
    engine.harness_add_xp(client.pid, CRAFTING, 50_000_000);
    set_bit(engine, client, "demonslayer_main", 3);
    set_bit(engine, client, "golem_a", 10);
}

#[test]
fn reen_starts_and_badden_takes_it_to_stage_20() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_starter");
        qualify(engine, &client);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 0);
        let started = talk_until(engine, &mut client, "agrith_reen_alkharid", &[], |e, c| {
            get_bit(e, c, "agrith_quest") == 10
        });
        assert!(started, "Reen should start the quest at stage 10");
        // Badden stands at Uzer once the quest is begun.
        assert_eq!(get_bit(engine, &client, "agrith_badden_uzer"), 1);
        let talked = talk_until(
            engine,
            &mut client,
            "agrith_badden_uzer",
            &["So what do you want me to do?"],
            |e, c| get_bit(e, c, "agrith_quest") == 20,
        );
        assert!(talked, "Badden should take the quest to stage 20");
    });
}

#[test]
fn reen_does_not_start_it_without_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_unready");
        // 1 Crafting, Demon Slayer and The Golem unfinished.
        let started = talk_until(engine, &mut client, "agrith_reen_alkharid", &[], |e, c| {
            get_bit(e, c, "agrith_quest") == 10
        });
        assert!(!started);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 0);
    });
}
