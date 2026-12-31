//! Managing Miscellania at 2011 (2011 wiki, Managing Miscellania, revid 542037): coins go into
//! the coffers, workers are set on a resource, a day passes and Advisor Ghrim hands the haul to
//! the bank. Set by hand: the finished quest, its approval of 96 and the day that passes.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .expect(name)
        .id
        .g2()
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let player = engine.harness_player(client.pid).unwrap();
    player.vars.get(varp(engine, name)).as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = varp(engine, name);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(id, VarValue::Int(value));
}

fn varbit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).expect(name);
    let player = engine.harness_player(client.pid).unwrap();
    let v = player.vars.get(bit.basevar).as_int();
    let mask = (1i64 << (bit.end_bit - bit.start_bit + 1)) - 1;
    ((v >> bit.start_bit) as i64 & mask) as i32
}

fn count(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> i32 {
    let o = TypeId::from(engine.cache.objs.get_by_debugname(name).expect(name).id);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).map_or(0, |i| i.total(o) as i32)
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

/// Asks the placed Advisor Ghrim how the kingdom is faring.
fn ask_ghrim(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("misc_advisor_ghrim")
        .unwrap()
        .id;
    let (nid, at) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .expect("Advisor Ghrim is spawned");
    for (dx, dz) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
        let x = (i32::from(at.x()) + dx) as u16;
        let z = (i32::from(at.z()) + dz) as u16;
        engine.harness_telejump(client.pid, x, at.y(), z);
        settle(engine, client, 3);
        talk_to(client, nid);
        let said = converse(engine, client, choices, 400).texts;
        settle(engine, client, 5);
        if !said.is_empty() {
            return;
        }
    }
    panic!("Advisor Ghrim said nothing");
}

/// Presses a button of the management interface and sees its boxes through.
fn press(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    let button = com(&format!("misc_both_manage:{name}"));
    client.if_button(1, button, 0xFFFF, TypeId::NULL);
    converse(engine, client, &[], 100);
    settle(engine, client, 3);
}

#[test]
fn the_coffers_and_workers_bring_resources_to_the_bank() {
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = engine
            .harness_login_returning("misc_kingdom")
            .expect("login");
        settle(engine, &mut client, 10);
        set_var(engine, &client, "misc_quest", 100);
        {
            let bit = engine
                .cache
                .varpbits
                .get_by_debugname("misc_approval")
                .unwrap();
            let (base, lsb) = (bit.basevar, bit.start_bit);
            let player = engine.harness_player_mut(client.pid).unwrap();
            let v = player.vars.get(base).as_int();
            player.vars.set(base, VarValue::Int(v | (96 << lsb)));
        }
        let coins = TypeId::from(engine.cache.objs.get_by_debugname("coins").unwrap().id);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&inv).unwrap().set(0, coins, 100_000);

        // Nothing is gathered yet, so he goes straight to the interface.
        ask_ghrim(engine, &mut client, &["How is the kingdom faring?"]);
        client.if_button(
            1,
            com("misc_both_manage:miscb_if_coffers_deposit"),
            0xFFFF,
            TypeId::NULL,
        );
        converse(engine, &mut client, &[], 100);
        client.resume_p_countdialog(100_000);
        converse(engine, &mut client, &[], 100);
        settle(engine, &mut client, 3);
        assert_eq!(varbit(engine, &client, "misc_coffers"), 100_000);
        assert_eq!(count(engine, &client, "inv", "coins"), 0);

        for _ in 0..10 {
            press(engine, &mut client, "miscb_if_wood_up");
        }
        press(engine, &mut client, "miscb_if_mining_up");
        press(engine, &mut client, "miscb_if_herbs_chooseflax");
        assert_eq!(varbit(engine, &client, "misc_points_wood"), 10);
        assert_eq!(
            varbit(engine, &client, "misc_points_mine"),
            0,
            "no one left"
        );
        press(engine, &mut client, "close_button");

        let mut client = engine
            .harness_relog(client.pid, "misc_kingdom")
            .expect("relog");
        settle(engine, &mut client, 10);
        assert_eq!(varbit(engine, &client, "misc_points_wood"), 10);
        assert_eq!(varbit(engine, &client, "misc_herbs_or_flax"), 1);

        // A day passes: a tenth of the coffers is paid out.
        let last = var(engine, &client, "misc_last_update");
        assert_ne!(last, 0);
        set_var(engine, &client, "misc_last_update", last - 1440);
        ask_ghrim(engine, &mut client, &["How is the kingdom faring?", "Yes"]);
        assert_eq!(varbit(engine, &client, "misc_coffers"), 90_000);
        assert_eq!(varbit(engine, &client, "misc_approval"), 93);
        // 10 000 paid is 115 points of effort, and 160 * 115 * 10 / 2048 logs.
        assert_eq!(count(engine, &client, "bank", "maple_logs"), 89);
        assert_eq!(varbit(engine, &client, "misc_restotal"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}
