//! The Golem at 647 (`quests/quest_golem`): the statuette puzzle in the temple basement, which
//! opens the demon's portal once the two west statuettes face left and the two east ones right
//! (spec 647/quests/thegolem_quest.toml; cache 786's varbits on varp golem_quest), and Elissa's
//! answer about the letter (2013 Transcript, the wiki's revision 8971026).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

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
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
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
        engine.tick();
    }
    client.packets();
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Every walkable tile within two of (x, z) on `level`, nearest first.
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

#[test]
fn the_last_statuette_turned_opens_the_portal() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "golem_turner");
        set_bit(engine, &client, "golem_a", 4);
        set_bit(engine, &client, "golem_statuettestatusa", 1);
        set_bit(engine, &client, "golem_statuettestatusb", 1);
        set_bit(engine, &client, "golem_statuettestatusc", 0);
        set_bit(engine, &client, "golem_statuettestatusd", 1);
        // Alcove d at l42_76 (37, 32); the east statuette is turned to face right.
        let (x, z) = (42 * 64 + 37, 76 * 64 + 32);
        let loc = engine
            .cache
            .locs
            .get_by_debugname("golem_statuetted")
            .expect("loc")
            .id;
        for (sx, sz) in around(x, 0, z) {
            engine.harness_telejump(client.pid, sx, 0, sz);
            settle(engine, &mut client, 3);
            client.op_loc(1, x, z, loc);
            settle(engine, &mut client, 6);
            if get_bit(engine, &client, "golem_statuettestatusd") == 2 {
                break;
            }
        }
        assert_eq!(get_bit(engine, &client, "golem_statuettestatusd"), 2);
        assert_eq!(get_bit(engine, &client, "golem_a"), 5);
    });
}

#[test]
fn elissa_answers_about_the_letter() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "golem_reader");
        let want = engine
            .cache
            .npcs
            .get_by_debugname("golem_elissa")
            .expect("npc")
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
            .expect("Elissa is spawned");
        let mut t = None;
        for (sx, sz) in around(x, level, z) {
            engine.harness_telejump(client.pid, sx, level, sz);
            settle(engine, &mut client, 3);
            talk_to(&mut client, nid);
            let got = converse(
                engine,
                &mut client,
                &["I found a letter in the desert with your name on."],
                60,
            );
            let said = got.said("Ah, so you");
            t = Some(got);
            if said {
                break;
            }
        }
        let t = t.expect("a tile beside Elissa");
        assert!(t.said("Ah, so you"), "{:?} {:?}", t.texts, t.messages);
    });
}
