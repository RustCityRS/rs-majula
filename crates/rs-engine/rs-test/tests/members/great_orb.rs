//! The Great Orb Project: joining a team, the portal, orbs moved to the altar,
//! essence, double experience, barriers, the activity bar and reward tokens.
//! Sources are with the content, `minigames/game_great_orb/scripts/great_orb_game.rs2`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;

const RUNECRAFT: usize = 20;
const GUILD: u8 = 2;
/// Varp 1276 `rcguild_temp`: the varbit `rcguild_team` is bits 7-9.
const TEMP: &str = "rcguild_temp";
/// The south-west tile of the air altar (maps/l44_75), 3x3.
const AIR: (u16, u16) = (2843, 4833);

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn count(engine: &Engine, pid: Pid, inv: &str, name: &str) -> u32 {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player(pid).unwrap();
    player.invs.get(&inv).map_or(0, |i| i.total(obj))
}

fn varp_id(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .expect(name)
        .id
        .g2()
}

fn set_varp(engine: &mut Engine, pid: Pid, name: &str, value: i32) {
    let id = varp_id(engine, name);
    let player = engine.harness_player_mut(pid).unwrap();
    player.vars.set(id, VarValue::Int(value));
}

fn team(engine: &Engine, pid: Pid) -> i32 {
    let id = varp_id(engine, TEMP);
    (engine.harness_player(pid).unwrap().vars.get(id).as_int() >> 7) & 7
}

fn coord(engine: &Engine, pid: Pid) -> (u16, u16, u8) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16)> {
    let id = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .collect()
}

/// The game controller's phase, ticks left, round and team sizes, by Elriss.
fn controller(engine: &Engine) -> String {
    let coord = rs_grid::CoordGrid::new(26 * 64 + 28, GUILD, 85 * 64 + 25);
    let Some(c) = engine.controllers.first_at(coord) else {
        return "none".to_owned();
    };
    let vars: Vec<i32> = (100u16..105).map(|id| c.vars.get(id).as_int()).collect();
    format!("{vars:?} timer {:?}", c.timer_interval)
}

/// Ticks `n` times. `busy` players have their activity bar kept full.
fn ticks(engine: &mut Engine, clients: &mut [HarnessClient], busy: &[usize], n: usize) {
    for _ in 0..n {
        for &i in busy {
            set_varp(engine, clients[i].pid, "rcguild_activity_base", 1000);
        }
        engine.tick();
        for c in clients.iter_mut() {
            c.packets();
        }
    }
}

fn walkable(x: u16, z: u16, level: u8) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Puts a player west or south of an npc (Acantha is 2x2) and clicks `op`.
fn click(engine: &mut Engine, clients: &mut [HarnessClient], who: usize, name: &str, op: u8) {
    let (nid, x, z) = *npcs(engine, name)
        .first()
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let level = if z > 5000 { GUILD } else { 0 };
    let (sx, sz) = [(x - 1, z), (x, z - 1), (x + 1, z), (x, z + 1)]
        .into_iter()
        .find(|&(x, z)| walkable(x, z, level))
        .expect("a tile beside the npc");
    engine.harness_telejump(clients[who].pid, sx, level, sz);
    ticks(engine, clients, &[], 2);
    clients[who].op_npc(op, nid);
    ticks(engine, clients, &[], 4);
}

#[test]
fn a_game_of_the_great_orb_project() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut clients: Vec<HarnessClient> = ["orb_ya", "orb_yb", "orb_ga", "orb_gb"]
            .iter()
            .map(|n| engine.harness_login_returning(n).expect("login"))
            .collect();
        let pids: Vec<Pid> = clients.iter().map(|c| c.pid).collect();
        for &pid in &pids {
            let p = engine.harness_player_mut(pid).unwrap();
            p.stats.base_levels[RUNECRAFT] = 50;
            p.stats.levels[RUNECRAFT] = 50;
            set_varp(engine, pid, "runemysteries", 6);
        }
        ticks(engine, &mut clients, &[], 3);

        for (who, wizard) in [
            (0, "rcguild_wizard_vief"),
            (1, "rcguild_wizard_vief"),
            (2, "rcguild_wizard_acantha"),
            (3, "rcguild_wizard_acantha"),
        ] {
            click(engine, &mut clients, who, wizard, 3);
        }
        assert_eq!(
            pids.iter().map(|&p| team(engine, p)).collect::<Vec<_>>(),
            [1, 1, 2, 2]
        );
        let [ya, yb, ga, gb] = [pids[0], pids[1], pids[2], pids[3]];
        assert_eq!(count(engine, ya, "worn", "rcguild_hat_yellow_ingame"), 1);
        assert_eq!(count(engine, ya, "worn", "rcguild_attracter_yellow"), 1);
        assert_eq!(count(engine, ya, "inv", "rcguild_repeller_yellow"), 1);
        assert_eq!(count(engine, ga, "inv", "rcguild_barrier_green"), 1);

        // The lobby counts down, then the portal opens by Elriss.
        let mut seen = String::new();
        for i in 0..150 {
            if !npcs(engine, "rcguild_portal_teleporter").is_empty() {
                break;
            }
            ticks(engine, &mut clients, &[], 1);
            if i % 25 == 0 {
                seen += &format!(" [{i}: {}]", controller(engine));
            }
        }
        assert!(
            !npcs(engine, "rcguild_portal_teleporter").is_empty(),
            "no portal; controller{seen}; errors {:?}",
            engine.script_errors.take()
        );
        click(engine, &mut clients, 0, "rcguild_portal_teleporter", 1);
        let at = coord(engine, ya);
        assert!(
            at.0 / 64 == 44 && at.1 / 64 == 75,
            "in the air temple: {at:?}"
        );
        // Those still in the guild are brought in when the round starts.
        ticks(engine, &mut clients, &[], 55);
        for &pid in &pids {
            let at = coord(engine, pid);
            assert!(at.0 / 64 == 44 && at.1 / 64 == 75, "{at:?}");
        }
        let yellow = npcs(engine, "rcguild_orb_yellow");
        assert_eq!(yellow.len(), 3);
        assert_eq!(npcs(engine, "rcguild_orb_green").len(), 3);

        // Stand on the altar's ring, on the orb's side, and attract it.
        let (nid, ox, oz) = yellow[0];
        let sx = ox.clamp(AIR.0 - 1, AIR.0 + 3);
        let mut sz = oz.clamp(AIR.1 - 1, AIR.1 + 3);
        if (AIR.0..AIR.0 + 3).contains(&sx) && (AIR.1..AIR.1 + 3).contains(&sz) {
            sz = AIR.1 - 1;
        }
        engine.harness_telejump(ya, sx, 0, sz);
        ticks(engine, &mut clients, &[0, 1, 2], 2);
        clients[0].op_npc(1, nid);
        ticks(engine, &mut clients, &[0, 1, 2], 25);

        // A green barrier, which a yellow player can tear down.
        let (bx, bz) = (AIR.0 - 6..AIR.0 + 9)
            .flat_map(|x| (AIR.1 - 8..AIR.1 - 4).map(move |z| (x, z)))
            .find(|&(x, z)| walkable(x, z, 0) && walkable(x, z - 1, 0))
            .expect("open ground away from the altar");
        engine.harness_telejump(ga, bx, 0, bz);
        ticks(engine, &mut clients, &[0, 1, 2], 2);
        let barrier = obj(engine, "rcguild_barrier_green");
        let loc = engine
            .cache
            .locs
            .get_by_debugname("rcguild_magic_barrier_green")
            .expect("barrier")
            .id;
        let slot = {
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let held = &engine.harness_player(ga).unwrap().invs[&inv];
            (0..28)
                .find(|&s| held.get(s).is_some_and(|i| i.obj == barrier))
                .unwrap()
        };
        clients[2].if_button(1, BACKPACK, slot, barrier);
        ticks(engine, &mut clients, &[0, 1, 2], 4);
        let zone = engine.zones.zone(bx, 0, bz);
        assert!(
            zone.is_some_and(|zone| zone.get_loc(bx, bz, loc).is_some()),
            "a barrier stands"
        );

        // The idle green player is taken out of the game.
        ticks(engine, &mut clients, &[0, 1, 2], 140);
        assert_eq!(team(engine, gb), 0, "an empty activity bar removes");
        assert_eq!(coord(engine, gb).2, GUILD);
        assert_eq!(count(engine, gb, "worn", "rcguild_hat_green_ingame"), 0);

        // The round ends: essence for the orbs scored.
        for _ in 0..80 {
            if count(engine, ya, "inv", "blankrune_high") > 0 {
                break;
            }
            ticks(engine, &mut clients, &[0, 1, 2], 1);
        }
        assert_eq!(count(engine, ya, "inv", "blankrune_high"), 1);

        // Crafted here it pays twice.
        let xp = engine.harness_player(ya).unwrap().stats.xp[RUNECRAFT];
        let altar = engine
            .cache
            .locs
            .get_by_debugname("air_altar")
            .expect("altar")
            .id;
        engine.harness_telejump(ya, AIR.0 + 1, 0, AIR.1 - 1);
        ticks(engine, &mut clients, &[0, 1, 2], 2);
        clients[0].op_loc(1, AIR.0, AIR.1, altar);
        ticks(engine, &mut clients, &[0, 1, 2], 6);
        assert_eq!(count(engine, ya, "inv", "airrune"), 1);
        assert_eq!(
            engine.harness_player(ya).unwrap().stats.xp[RUNECRAFT] - xp,
            100,
            "5 experience, doubled"
        );

        // Seven more altars, then back to the guild with tokens.
        for _ in 0..2200 {
            if team(engine, ya) == 0 {
                break;
            }
            ticks(engine, &mut clients, &[0, 1, 2], 1);
        }
        assert_eq!(coord(engine, ya).2, GUILD);
        assert_eq!(team(engine, ya), 0);
        assert_eq!(count(engine, ya, "worn", "rcguild_hat_yellow_ingame"), 0);
        assert_eq!(count(engine, ya, "inv", "rcguild_repeller_yellow"), 0);
        // 100 for the altar he helped win, 200 for winning the most altars.
        assert_eq!(count(engine, ya, "inv", "rcguild_reward_token"), 300);
        assert_eq!(count(engine, yb, "inv", "rcguild_reward_token"), 200);
        assert_eq!(count(engine, ga, "inv", "rcguild_reward_token"), 0);
    });
}
