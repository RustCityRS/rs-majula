//! The fourth batch of Lumbridge and Draynor Tasks (`tasks/scripts/task_lumbridge.rs2`): In the
//! Countyard (75), Wait, That's Not a Sheep (78), Nowt Tool Look At (92), You Doity Rat (93), It Was
//! Dead Already! (94), Camping Trip (95) and Ratatouille (96). All are free players' tasks.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::world;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COOKING: usize = 7;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    client.packets();
    client
}

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for tick in 0..n {
        if tick % 20 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn completed(said: &[String], task: &str) -> bool {
    rs_test::talk::completed(said, task)
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn give(engine: &mut Engine, client: &HarnessClient, inv: &str, items: &[(u16, &str)]) {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let ids: Vec<_> = items
        .iter()
        .map(|&(slot, n)| (slot, obj_id(engine, n)))
        .collect();
    let inv = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, id) in ids {
        inv.set(slot, id, 1);
    }
}

fn level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u16) {
    let stats = &mut engine.harness_player_mut(client.pid).unwrap().stats;
    stats.levels[stat] = level;
    stats.base_levels[stat] = level;
    stats.xp[stat] = 130_344_310;
}

/// Lights normal logs (or `log`) where the player logs in, and gives what the game said.
fn burn(
    engine: &mut Engine,
    name: &str,
    (x, z): (u16, u16),
    log: &str,
) -> (HarnessClient, Vec<String>) {
    // The last fire lit there goes out.
    for _ in 0..300 {
        engine.tick();
    }
    let mut client = login(engine, name, x, z);
    give(engine, &client, "inv", &[(0, "tinderbox"), (1, log)]);
    level(engine, &client, FIREMAKING, 99);
    let (tinderbox, logs) = (obj_id(engine, "tinderbox"), obj_id(engine, log));
    client.if_button_t(BACKPACK, 0, tinderbox, BACKPACK, 1, logs);
    let said = tick_said(engine, &mut client, 12);
    assert!(said.iter().any(|m| m.contains("fire catches")), "{said:?}");
    (client, said)
}

/// An open spot by the dead trees in the swamp, and one outside it, east of Lumbridge Castle.
const SWAMP: (u16, u16) = (3160, 3168);
const LUMBRIDGE: (u16, u16) = (3240, 3225);

#[test]
fn a_log_fire_in_the_swamp_completes_camping_trip() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, said) = burn(engine, "t4_camp", SWAMP, "logs");
        assert!(completed(&said, "Camping Trip"), "{said:?}");
    });
}

#[test]
fn a_log_fire_outside_the_swamp_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, said) = burn(engine, "t4_camp_out", LUMBRIDGE, "logs");
        assert!(!completed(&said, "Camping Trip"), "{said:?}");
    });
}

#[test]
fn an_oak_fire_in_the_swamp_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, said) = burn(engine, "t4_camp_oak", SWAMP, "oak_logs");
        assert!(!completed(&said, "Camping Trip"), "{said:?}");
    });
}

/// Cooks `meat` on a fire lit at `place`, at Cooking `cooking`.
fn cook(
    engine: &mut Engine,
    name: &str,
    place: (u16, u16),
    meat: &str,
    cooking: u16,
) -> Vec<String> {
    let (mut client, _) = burn(engine, name, place, "logs");
    give(engine, &client, "inv", &[(2, meat)]);
    level(engine, &client, COOKING, cooking);
    let (fire, id) = (loc_id(engine, "fire"), obj_id(engine, meat));
    client.op_loc_t(place.0, place.1, fire, BACKPACK, 2, id);
    let said = tick_said(engine, &mut client, 10);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let left = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id);
    assert_eq!(left, 0, "the meat is on the fire: {said:?}");
    said
}

/// W, 2011-05-15: "The task is completed even if the meat is burnt."
#[test]
fn rat_meat_on_a_swamp_fire_completes_ratatouille_cooked_or_burnt() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut burnt = 0;
        for i in 0..8 {
            let said = cook(engine, &format!("t4_rat_{i}"), SWAMP, "raw_rat_meat", 1);
            assert!(completed(&said, "Ratatouille"), "{said:?}");
            burnt += said.iter().any(|m| m.contains("burn")) as u32;
        }
        assert!(burnt > 0, "eight at Cooking 1, and none burnt");
        let said = cook(engine, "t4_rat_99", SWAMP, "raw_rat_meat", 99);
        assert!(completed(&said, "Ratatouille"), "{said:?}");
    });
}

#[test]
fn rat_meat_elsewhere_and_other_meat_complete_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = cook(engine, "t4_rat_out", LUMBRIDGE, "raw_rat_meat", 99);
        assert!(!completed(&said, "Ratatouille"), "{said:?}");
        let said = cook(engine, "t4_beef", SWAMP, "raw_beef", 99);
        assert!(!completed(&said, "Ratatouille"), "{said:?}");
    });
}

/// Cuts the tree at (x, z) until it has given logs.
fn chop(engine: &mut Engine, name: &str, tree: &str, (x, z): (u16, u16)) -> Vec<String> {
    let mut client = login(engine, name, 3222, 3218);
    let (sx, sz) = [(0, -1), (-1, 0), (0, 1), (1, 0), (0, 2), (2, 0)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the tree");
    engine.harness_telejump(client.pid, sx, 0, sz);
    give(engine, &client, "inv", &[(0, "bronze_axe")]);
    level(engine, &client, WOODCUTTING, 99);
    tick_said(engine, &mut client, 3);
    let id = loc_id(engine, tree);
    client.op_loc(1, x, z, id);
    let said = tick_said(engine, &mut client, 60);
    assert!(said.iter().any(|m| m == "You get some logs."), "{said:?}");
    said
}

#[test]
fn a_dead_tree_in_the_swamp_completes_it_was_dead_already() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = chop(engine, "t4_dead", "swamp_lumb_deadtree_small", (3154, 3179));
        let lines = [
            "You have completed the Task 'Adventurer's Log'!",
            "You have now completed 2 Tasks in total.",
            "You have completed the Task 'It Was Dead Already!' in the Easy Lumbridge/Draynor set!",
            "You have now completed 2 Tasks in total.",
        ];
        assert!(said.windows(4).any(|w| w == lines), "{said:?}");
    });
}

#[test]
fn a_live_swamp_tree_or_a_dead_one_elsewhere_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = chop(engine, "t4_live", "swamp_lumb_treesmall3_v2", (3162, 3179));
        assert!(!completed(&said, "It Was Dead Already!"), "{said:?}");
        let said = chop(engine, "t4_dead_out", "deadtree1", (3074, 3357));
        assert!(!completed(&said, "It Was Dead Already!"), "{said:?}");
    });
}

/// Kills the first giant rat whose tile satisfies `there`.
fn kill_rat(name: &'static str, there: fn(u16, u16) -> bool, expect: bool) {
    runner::on_loaded_engine(move |engine| {
        let ids: Vec<TypeId> = [
            "giantrat",
            "giant_rat_8828",
            "giant_rat_8829",
            "giant_rat_12348",
        ]
        .iter()
        .map(|n| engine.cache.npcs.get_by_debugname(n).unwrap().id)
        .collect();
        let mut client = login(engine, name, 3222, 3218);
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .map(|n| (n.npc.uid, n.npc.pathing.coord))
            .find(|(uid, c)| ids.contains(&uid.id()) && there(c.x(), c.z()))
            .map(|(uid, c)| (uid.nid(), c.x(), c.z()))
            .expect("a giant rat there");
        engine.harness_telejump(client.pid, x, 0, z);
        for stat in 0..4 {
            level(engine, &client, stat, 99);
        }
        world::ready_to_fight(&mut client);
        tick_said(engine, &mut client, 3);
        client.op_npc(2, nid);
        let mut said = Vec::new();
        for _ in 0..60 {
            if let Some(n) = engine.get_npc_mut(nid) {
                n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 1;
            }
            if let Some(player) = engine.harness_player_mut(client.pid) {
                life::set(player, 99 * life::SCALE);
            }
            said.extend(tick_said(engine, &mut client, 1));
        }
        let dead = engine.get_npc_mut(nid).is_none_or(|n| !n.npc.active);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[..4]
            .iter()
            .any(|&x| x != 130_344_310);
        assert!(dead || xp, "the rat was fought: {said:?}");
        assert_eq!(completed(&said, "You Doity Rat"), expect, "{said:?}");
    });
}

#[test]
fn a_swamp_giant_rat_killed_completes_you_doity_rat() {
    let _turn = runner::take_turn(&TURN);
    kill_rat(
        "t4_kill",
        |x, z| (3136..3244).contains(&x) && (3136..3198).contains(&z),
        true,
    );
}

#[test]
fn a_giant_rat_killed_elsewhere_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    kill_rat(
        "t4_kill_out",
        |x, z| !((3136..3244).contains(&x) && (3136..3198).contains(&z)),
        false,
    );
}

const SHED_DOOR: (u16, u16) = (3201, 3169);

/// W, 2011-05-15: "Members should not equip the Lunar staff or Dramen staff."
#[test]
fn going_into_the_swamp_shed_completes_nowt_tool_look_at() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let door = loc_id(engine, "zanarisdoor");
        let mut client = login(engine, "t4_shed", SHED_DOOR.0, SHED_DOOR.1);
        client.op_loc(1, SHED_DOOR.0, SHED_DOOR.1, door);
        let said = tick_said(engine, &mut client, 8);
        assert_eq!(at(engine, &client), (SHED_DOOR.0 + 1, SHED_DOOR.1));
        assert!(completed(&said, "Nowt Tool Look At"), "{said:?}");

        // Out of it, for one who was never in, and to Zanaris: nothing.
        let mut client = login(engine, "t4_shed_out", SHED_DOOR.0 + 1, SHED_DOOR.1);
        client.op_loc(1, SHED_DOOR.0, SHED_DOOR.1, door);
        let said = tick_said(engine, &mut client, 8);
        assert_eq!(at(engine, &client), SHED_DOOR);
        assert!(!completed(&said, "Nowt Tool Look At"), "{said:?}");
        give(engine, &client, "worn", &[(3, "dramen_staff")]);
        client.op_loc(1, SHED_DOOR.0, SHED_DOOR.1, door);
        let said = tick_said(engine, &mut client, 12);
        assert!(
            said.iter().any(|m| m == "The world starts to shimmer..."),
            "{said:?}"
        );
        assert!(!completed(&said, "Nowt Tool Look At"), "{said:?}");
    });
}

/// Walks from `from` to `to`, a tile at a time, and gives what the game said.
fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) -> Vec<String> {
    client.move_gameclick(to.0, to.1);
    tick_said(engine, client, 12)
}

const SHEEP: &str = "Wait, That's Not a Sheep";
const YARD: &str = "In the Countyard";

#[test]
fn going_into_freds_house_completes_wait_thats_not_a_sheep() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t4_fred", 3189, 3278);
        // To his doorstep, and round the house: not in it.
        let mut said = walk(engine, &mut client, (3189, 3276));
        assert_eq!(at(engine, &client), (3189, 3276), "the doorstep");
        said.extend(tick_said(engine, &mut client, 5));
        assert!(!completed(&said, SHEEP), "{said:?}");
        client.op_loc(1, 3189, 3276, loc_id(engine, "door_45476"));
        tick_said(engine, &mut client, 4);
        let said = walk(engine, &mut client, (3189, 3274));
        assert_eq!(at(engine, &client), (3189, 3274), "inside");
        assert_eq!(
            said.iter().filter(|m| m.contains(SHEEP)).count(),
            1,
            "{said:?}"
        );
    });
}

#[test]
fn going_through_the_manors_gates_completes_in_the_countyard() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t4_yard", 3109, 3326);
        // Veronica's side of the fence.
        let mut said = walk(engine, &mut client, (3109, 3330));
        assert_eq!(at(engine, &client), (3109, 3330), "the gateway");
        said.extend(tick_said(engine, &mut client, 5));
        assert!(!completed(&said, YARD), "{said:?}");
        let said = walk(engine, &mut client, (3109, 3335));
        assert_eq!(at(engine, &client), (3109, 3335), "inside");
        assert_eq!(
            said.iter().filter(|m| m.contains(YARD)).count(),
            1,
            "{said:?}"
        );
    });
}

/// The timer stops when its player walks off, and starts again when they come back.
#[test]
fn leaving_the_gateway_and_coming_back_still_completes_in_the_countyard() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "t4_yard_back", 3109, 3326);
        walk(engine, &mut client, (3109, 3330));
        walk(engine, &mut client, (3109, 3322));
        walk(engine, &mut client, (3109, 3330));
        let said = walk(engine, &mut client, (3109, 3333));
        assert!(completed(&said, YARD), "{said:?}");
    });
}
