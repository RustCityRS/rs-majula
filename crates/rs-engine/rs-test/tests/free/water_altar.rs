//! The water altar on a free world.
//!
//! Runecrafting, 2011 wiki revid 4290034, 18 May 2011: rune essence binds "at altars available to
//! non-members - into Air, Mind, Water, Earth, Fire, or Body runes". The client's free2play.csv
//! has the temple where 289 had it (42_75); in 647 it is at 54_75, so the talisman's teleport was
//! refused with "Invalid teleport!".

use rs_util::Pid;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;

const RUNECRAFT: usize = 20;

/// The map's placements: l49_49 `watertemple_ruined`, l54_75 `water_altar` and
/// `watertemple_exit_portal`.
const RUINS: (u16, u16, u16) = (2454, 3184, 3164);
const ALTAR: (u16, u16, u16) = (2480, 3483, 4835);
const PORTAL: (u16, u16, u16) = (2467, 3495, 4832);
/// `runecraft_water`'s way in and way out.
const INSIDE: (u16, u16) = (3494, 4832);
const OUTSIDE: (u16, u16) = (3182, 3162);

#[test]
fn a_free_player_binds_water_runes() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let obj = |e: &rs_engine::Engine, n: &str| e.cache.objs.get_by_debugname(n).unwrap().id;
        let talisman = obj(engine, "water_talisman");
        let essence = obj(engine, "blankrune");
        let water = obj(engine, "waterrune");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine.harness_reset();
        let mut client = engine.harness_login_returning("wateraltar").expect("login");
        engine.tick();
        engine.harness_telejump(client.pid, RUINS.1 - 1, 0, RUINS.2 - 1);
        engine.tick();
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[RUNECRAFT] = 5;
        player.stats.base_levels[RUNECRAFT] = 5;
        let backpack = player.invs.get_mut(&inv).unwrap();
        backpack.set(0, talisman, 1);
        backpack.set(1, essence, 5);

        // Waits for `done` up to 30 ticks.
        let until = |engine: &mut rs_engine::Engine,
                     client: &mut rs_engine::harness::HarnessClient,
                     what: &str,
                     done: &dyn Fn(&rs_engine::Engine, Pid) -> bool| {
            let mut said = Vec::new();
            for _ in 0..30 {
                engine.tick();
                said.extend(
                    rs_engine::harness::HarnessClient::game_messages(&client.packets())
                        .into_iter()
                        .map(|(_, t)| t),
                );
                if done(engine, client.pid) {
                    return;
                }
            }
            panic!("{what}: the game said {said:?}");
        };
        let at = |want: (u16, u16)| {
            move |engine: &rs_engine::Engine, pid: Pid| {
                let c = engine.harness_player(pid).unwrap().pathing.coord;
                (c.x(), c.z()) == want
            }
        };
        let id = |loc: u16| TypeId::from_int(loc as i32);

        let (loc, x, z) = RUINS;
        client.op_loc_t(x, z, id(loc), BACKPACK, 0, talisman);
        until(engine, &mut client, "in at the ruins", &at(INSIDE));

        let (loc, x, z) = ALTAR;
        client.op_loc(1, x, z, id(loc));
        until(
            engine,
            &mut client,
            "binding water runes",
            &|engine, pid| {
                let p = engine.harness_player(pid).unwrap();
                p.invs.get(&inv).unwrap().total(water) == 5
            },
        );
        for _ in 0..4 {
            engine.tick();
        }

        let (loc, x, z) = PORTAL;
        client.op_loc(1, x, z, id(loc));
        until(engine, &mut client, "out at the portal", &at(OUTSIDE));
    });
}
