//! Travel networks: the Fremennik boat to Daemonheim, the Dorgesh-Kaan train, the eagle eyries'
//! cave mouths and the balloon transport system (2011 wiki pages of those names).

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_ver::TypeId;
use rs_engine::counters::{self, COUNTERS};

static TURN: Mutex<()> = Mutex::new(());

/// Button, log, how many, flight route, landing tile.
type Stop = (i32, &'static str, u32, &'static str, (u16, u16));

const FIREMAKING: usize = 11;

const CRAFT_ROUTE: &str = "RRRLLRRERRRRLERRTRLRRTRRLRRRTRRRLRRRRRRRRSRRRRRRERRRTRRRT";
const VARR_ROUTE: &str = "SRSRRTTRRTRTLRRTLLRRRRRRRRLLTTTTRRSRRRRRRRSRTTSRTTSRERERT";
const CAST_ROUTE: &str = "SSLRRRRRERLRRERRSRRRLRRETRRRRRRRSRRELTRSRRERRRLERRRRSERRT";
const GNO_ROUTE: &str = "RRRRRRRTRRRRRRRRRRRRLTLTLRRLTRRSRRERTRRLLLRRTLRRRRRERETRR";

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).expect(name).id
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, at_: (u16, u8, u16)) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    jump(engine, &mut client, at_);
    client
}

fn jump(engine: &mut Engine, client: &mut HarnessClient, at_: (u16, u8, u16)) {
    engine.harness_telejump(client.pid, at_.0, at_.1, at_.2);
    settle(engine, client, 3);
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = engine.cache.varps.get_by_debugname(name).expect(name).id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v.g2(), VarValue::Int(value));
}

/// Clicks `op` on the npc of that spawned type and waits.
fn op_npc(engine: &mut Engine, client: &mut HarnessClient, op: u8, name: &str) {
    let want = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    let (px, _, pz) = at(engine, client);
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let c = n.npc.pathing.coord;
            c.x().abs_diff(px) as u32 + c.z().abs_diff(pz) as u32
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"));
    client.op_npc(op, nid);
    settle(engine, client, 20);
}

fn op_loc(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16, name: &str) {
    let id = loc(engine, name);
    client.op_loc(1, x, z, id);
    settle(engine, client, 25);
}

fn near(engine: &Engine, client: &HarnessClient, x: u16, level: u8, z: u16, what: &str) {
    let p = at(engine, client);
    assert!(
        p.1 == level && p.0.abs_diff(x) <= 5 && p.2.abs_diff(z) <= 5,
        "{what}: at {p:?}, wanted near {x}, {level}, {z}"
    );
    assert!(
        !rsmod::is_flagged(p.0, p.2, p.1, 0x100 | 0x200000),
        "{what}: {p:?} is not a tile to stand on"
    );
    assert_eq!(counters::get(&COUNTERS.script_errors), 0, "{what}");
}

#[test]
fn the_shipmasters_sail_to_daemonheim_and_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut c = login(engine, "tr_ship", (3254, 0, 3169));
        op_npc(engine, &mut c, 3, "rand_ship_horn_man_kharid");
        near(engine, &c, 3513, 0, 3694, "to Daemonheim");
        op_npc(engine, &mut c, 3, "rand_ship_horn_man_daemonheim");
        near(engine, &c, 3254, 0, 3170, "back to Al Kharid");
    });
}

#[test]
fn the_train_runs_after_another_slice_of_ham() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut c = login(engine, "tr_train", (2696, 1, 5277));
        op_loc(engine, &mut c, 2695, 5277, "slice_goblin_station_entrance");
        near(engine, &c, 2696, 1, 5277, "no ride before the quest");
        set_varp(engine, &c, "slice_base", 11);
        op_loc(engine, &mut c, 2695, 5277, "slice_goblin_station_entrance");
        near(engine, &c, 2943, 0, 10179, "to Keldagrim");
        op_loc(engine, &mut c, 2942, 10179, "slice_dwarf_station_entrance");
        near(engine, &c, 2696, 1, 5277, "back to Dorgesh-Kaan");
    });
}

#[test]
fn the_eyries_can_be_left_and_entered_on_foot() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The flights' landings, then each mouth out and back in.
        let mut c = login(engine, "tr_eyrie", (3421, 0, 9569));
        op_loc(engine, &mut c, 3419, 9560, "eaglepeak_desert_cave_exit");
        near(engine, &c, 3405, 0, 3158, "out of Uzer");
        op_loc(engine, &mut c, 3405, 3159, "cave_19425");
        near(engine, &c, 3420, 0, 9562, "into Uzer");

        jump(engine, &mut c, (2515, 0, 9323));
        op_loc(engine, &mut c, 2527, 9324, "eaglepeak_jungle_cave_entrance");
        near(engine, &c, 2514, 0, 2927, "out of Feldip");
        op_loc(engine, &mut c, 2512, 2927, "eaglepeak_vines_patch");
        // The mouth is on a ledge the map blocks, so `near`'s standing check does not apply.
        assert_eq!(at(engine, &c), (2511, 0, 2927), "up the vine");
        op_loc(engine, &mut c, 2511, 2927, "eaglepeak_cavein_jungle");
        near(engine, &c, 2526, 0, 9325, "into Feldip");

        jump(engine, &mut c, (2726, 0, 10218));
        op_loc(engine, &mut c, 2705, 10204, "eaglepeak_ice_cave_entrance");
        near(engine, &c, 2744, 1, 3830, "out of Trollweiss");
        op_loc(engine, &mut c, 2745, 3830, "eaglepeak_cavein_ice");
        near(engine, &c, 2707, 0, 10205, "into Trollweiss");
    });
}

fn press(engine: &mut Engine, client: &mut HarnessClient, interface: i32, child: i32, ticks: usize) {
    client.if_button(1, (interface << 16) | child, u16::MAX, TypeId::NULL);
    settle(engine, client, ticks);
}

const ENT: i32 = 17;
const TAV: i32 = 18;
const CRAFT: i32 = 16;
const VARR: i32 = 19;
const CAST: i32 = 14;
const GNO: i32 = 15;

fn choose(engine: &mut Engine, client: &mut HarnessClient, button: i32) {
    press(engine, client, 469, button, 5);
}

fn fly(engine: &mut Engine, client: &mut HarnessClient, route: &str) {
    for act in route.chars() {
        let button = match act {
            'R' => 25,
            'L' => 5,
            'S' => 9,
            'T' => 27,
            _ => 19,
        };
        press(engine, client, 471, button, 1);
    }
    settle(engine, client, 6);
}

fn give(engine: &mut Engine, client: &HarnessClient, name: &str, count: u32) {
    let id = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for _ in 0..count {
        let slot = (0..28u16).find(|&s| backpack.get(s).is_none()).unwrap();
        backpack.set(slot, id, 1);
    }
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(o) as i32
}

#[test]
fn the_balloon_opens_each_stop_and_flies_between_them() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut c = login(engine, "tr_balloon", (2807, 0, 3355));
        // Enlightened Journey's end state: stage 200, the Entrana and Taverley baskets shown.
        set_varp(engine, &c, "zep_var", 200 | (2 << 8) | (2 << 10));
        let player = engine.harness_player_mut(c.pid).unwrap();
        player.stats.levels[FIREMAKING] = 60;
        player.stats.base_levels[FIREMAKING] = 60;
        player.stats.xp[FIREMAKING] = 2_800_000;

        // Without the logs, nothing.
        op_npc(engine, &mut c, 4, "zep_piccard");
        choose(engine, &mut c, CRAFT);
        near(engine, &c, 2807, 0, 3355, "no logs");

        let stops: [Stop; 4] = [
            (CRAFT, "oak_logs", 10, CRAFT_ROUTE, (2926, 3303)),
            (VARR, "willow_logs", 10, VARR_ROUTE, (3297, 3483)),
            (CAST, "yew_logs", 10, CAST_ROUTE, (2461, 3108)),
            (GNO, "magic_logs", 3, GNO_ROUTE, (2480, 3459)),
        ];
        for (button, log, count, route, (x, z)) in stops {
            jump(engine, &mut c, (2807, 0, 3355));
            give(engine, &c, log, count);
            let xp = engine.harness_player(c.pid).unwrap().stats.xp[FIREMAKING];
            op_npc(engine, &mut c, 4, "zep_piccard");
            choose(engine, &mut c, button);
            assert_eq!(held(engine, &c, log), 0, "{log} go into the balloon");
            fly(engine, &mut c, route);
            near(engine, &c, x, 0, z, log);
            let now = engine.harness_player(c.pid).unwrap().stats.xp[FIREMAKING];
            assert_eq!(now - xp, 20000, "{log}: 2,000 Firemaking experience");
        }

        // Between open stops one log burns: from each assistant and back to Entrana.
        give(engine, &c, "logs", 2);
        give(engine, &c, "oak_logs", 1);
        give(engine, &c, "willow_logs", 1);
        give(engine, &c, "yew_logs", 1);
        give(engine, &c, "magic_logs", 1);
        // Standing in the Grand Tree, at its assistant.
        op_npc(engine, &mut c, 4, "zep_multi_assistant_gno");
        choose(engine, &mut c, TAV);
        near(engine, &c, 2938, 0, 3422, "to Taverley");
        op_npc(engine, &mut c, 4, "zep_assist_tav");
        choose(engine, &mut c, CRAFT);
        near(engine, &c, 2926, 0, 3303, "to the Crafting Guild");
        op_npc(engine, &mut c, 4, "zep_multi_assistant_craft");
        choose(engine, &mut c, VARR);
        near(engine, &c, 3297, 0, 3483, "to Varrock");
        op_npc(engine, &mut c, 4, "zep_assist_varr");
        choose(engine, &mut c, CAST);
        near(engine, &c, 2461, 0, 3108, "to Castle Wars");
        op_npc(engine, &mut c, 4, "zep_multi_assistant_cast");
        choose(engine, &mut c, GNO);
        near(engine, &c, 2480, 0, 3459, "to the Grand Tree");
        // The basket's Fly opens the same map.
        op_loc(engine, &mut c, 2481, 3457, "zep_multi_basket_gno");
        choose(engine, &mut c, ENT);
        near(engine, &c, 2807, 0, 3355, "to Entrana");
        for log in ["oak_logs", "willow_logs", "yew_logs", "magic_logs"] {
            assert_eq!(held(engine, &c, log), 0, "{log} burnt");
        }
        assert_eq!(held(engine, &c, "logs"), 0);
    });
}
