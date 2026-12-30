//! Slayer reward points, the task streak and the Rewards windows (`skill_slayer`),
//! runescape.wiki "Slayer reward point" (revision 4311212).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::life;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;
const MASTER: &str = "slayer_master_3";
const HILL_GIANTS: i32 = 14;

const ASSIGNMENT: i32 = 161 << 16;
const BUY: i32 = 164 << 16;
const LEARN: i32 = 378 << 16;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.debugnames.get(name).unwrap().g2()
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    player.vars.get(v).as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v, VarValue::Int(value));
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut chat = Vec::new();
    for _ in 0..n {
        engine.tick();
        let packets = client.packets();
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    chat
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    ticks(engine, &mut client, 10);
    client
}

fn count(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let o = *engine.cache.objs.debugnames.get(obj).unwrap();
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(o)
}

/// Clicks a window's button.
fn click(engine: &mut Engine, client: &mut HarnessClient, com: i32) {
    client.if_button(1, com, u16::MAX, TypeId::NULL);
    ticks(engine, client, 2);
}

/// Picks "Rewards" (op 5) on Vannaka.
fn rewards(engine: &mut Engine, client: &mut HarnessClient) {
    let want = *engine.cache.npcs.debugnames.get(MASTER).unwrap();
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .expect("spawned");
    for (dx, dz) in [(0i16, 1i16), (1, 0), (0, -1), (-1, 0)] {
        let (x, z) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(x, z, 0, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, x, 0, z);
        ticks(engine, client, 2);
        client.op_npc(5, nid);
        ticks(engine, client, 3);
        return;
    }
    panic!("no tile beside {MASTER}");
}

/// Kills a hill giant that is the last monster of a task from `master`; returns the chat lines.
fn finish_task(engine: &mut Engine, client: &mut HarnessClient, master: i32) -> Vec<String> {
    set_var(engine, client, "slayer_master", master);
    set_var(engine, client, "slayer_target", HILL_GIANTS);
    set_var(engine, client, "slayer_count", 1);
    let want = *engine.cache.npcs.debugnames.get("giant").unwrap();
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.y() == 0)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .expect("a hill giant is spawned");
    engine.harness_telejump(client.pid, x, 0, z.wrapping_sub(1));
    let mut chat = ticks(engine, client, 2);
    client.op_npc(2, nid);
    for _ in 0..300 {
        life::set(
            engine.harness_player_mut(client.pid).unwrap(),
            99 * life::SCALE,
        );
        chat.extend(ticks(engine, client, 1));
        if var(engine, client, "slayer_count") == 0 {
            break;
        }
    }
    assert_eq!(var(engine, client, "slayer_count"), 0, "task finished");
    chat
}

fn strong(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [0, 1, 2] {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
    }
}

#[test]
fn tasks_in_a_row_pay_points_after_the_fourth() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_points");
        strong(engine, &client);
        set_var(engine, &client, "smki", 250);

        set_var(engine, &client, "slayer_streak", 3);
        let chat = finish_task(engine, &mut client, 2);
        let line = "You've completed 4 tasks in a row and gain 0 points. Return to a Slayer Master.";
        assert!(chat.iter().any(|m| m == line), "{chat:?}");

        // the respawned giant is not needed: later tasks take another one
        ticks(engine, &mut client, 100);
        let chat = finish_task(engine, &mut client, 2);
        let line = "You've completed 5 tasks in a row and gain 4 points. Return to a Slayer Master.";
        assert!(chat.iter().any(|m| m == line), "{chat:?}");
        assert_eq!(var(engine, &client, "slayer_points"), 4);

        set_var(engine, &client, "slayer_streak", 9);
        ticks(engine, &mut client, 100);
        finish_task(engine, &mut client, 2);
        assert_eq!(var(engine, &client, "slayer_points"), 24, "tenth: x5");

        set_var(engine, &client, "slayer_streak", 49);
        ticks(engine, &mut client, 100);
        finish_task(engine, &mut client, 1);
        assert_eq!(var(engine, &client, "slayer_points"), 39, "fiftieth: x15");

        ticks(engine, &mut client, 100);
        let chat = finish_task(engine, &mut client, 0);
        assert!(!chat.iter().any(|m| m.contains("in a row")), "{chat:?}");
        assert_eq!(var(engine, &client, "slayer_streak"), 50, "Turael");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn rewards_cancels_and_blocks_a_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_block");
        set_var(engine, &client, "slayer_points", 131);
        set_var(engine, &client, "slayer_target", HILL_GIANTS);
        set_var(engine, &client, "slayer_count", 7);
        set_var(engine, &client, "qp", 50);
        rewards(engine, &mut client);

        click(engine, &mut client, ASSIGNMENT | 23);
        assert_eq!(var(engine, &client, "slayer_points"), 101);
        assert_eq!(var(engine, &client, "slayer_count"), 0);

        set_var(engine, &client, "slayer_target", HILL_GIANTS);
        set_var(engine, &client, "slayer_count", 7);
        click(engine, &mut client, ASSIGNMENT | 24);
        assert_eq!(var(engine, &client, "slayer_blocked1"), HILL_GIANTS);
        assert_eq!(var(engine, &client, "slayer_points"), 1);
        assert_eq!(var(engine, &client, "slayer_target"), 0);

        click(engine, &mut client, ASSIGNMENT | 37);
        assert_eq!(var(engine, &client, "slayer_blocked1"), 0);
        assert_eq!(var(engine, &client, "slayer_points"), 1, "no refund");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn rewards_sells_and_teaches() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_buy");
        set_var(engine, &client, "slayer_points", 885);
        rewards(engine, &mut client);
        click(engine, &mut client, ASSIGNMENT | 15);

        let before = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
        click(engine, &mut client, BUY | 24);
        let after = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
        assert_eq!(after - before, 100_000);
        click(engine, &mut client, BUY | 26);
        click(engine, &mut client, BUY | 28);
        click(engine, &mut client, BUY | 37);
        click(engine, &mut client, BUY | 39);
        assert_eq!(count(engine, &client, "smki_ring_of_slaying_8"), 1);
        assert_eq!(count(engine, &client, "deathrune"), 250);
        assert_eq!(count(engine, &client, "mindrune"), 1000);
        assert_eq!(count(engine, &client, "xbows_slayer_bolts"), 250);
        assert_eq!(count(engine, &client, "slayer_broad_arrows"), 250);
        assert_eq!(var(engine, &client, "slayer_points"), 305);

        click(engine, &mut client, BUY | 16);
        click(engine, &mut client, LEARN | 76);
        assert_eq!(var(engine, &client, "slayer_points"), 5);
        assert_eq!(var(engine, &client, "smki_1"), 1 << 18);
        click(engine, &mut client, LEARN | 77);
        assert_eq!(var(engine, &client, "smki_1"), 1 << 18, "too few points");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}
