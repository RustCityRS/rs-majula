//! 2011's Abyss, part three of Runecrafting: the Wilderness Mage's teleport,
//! the outer ring's obstacles, a rift to an altar, and the creatures.
//! Sources are with the content, `skill_runecraft/scripts/abyss.rs2`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::life;
use rs_test::runner;
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const PRAYER: usize = 5;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
const MINING: usize = 14;
const AGILITY: usize = 16;
const THIEVING: usize = 17;
const RUNECRAFT: usize = 20;
const WEAR_HANDS: u16 = 9;

/// The south-west corner of the map square 47_75.
const BASE: (u16, u16) = (3008, 4800);
const AIR_RIFT: (&str, u16, u16) = ("air_rift", 3047, 4825);
const LAW_RIFT: (&str, u16, u16) = ("law_rift", 3049, 4839);
const AIR_ALTAR: (u16, u16, u16) = (2478, 2843, 4833);

/// Outer multiloc number, its corner, the tile inside the ring and the tile
/// outside it, all local to the square.
type Barrier = (u8, (u16, u16), (u16, u16), (u16, u16));

fn npc_type(engine: &Engine, name: &str) -> TypeId {
    engine.cache.npcs.get_by_debugname(name).expect(name).id
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).expect(name).id
}

fn varp(engine: &Engine, pid: Pid, name: &str) -> i32 {
    let id = engine.cache.varps.get_by_debugname(name).expect(name).id;
    engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, pid: Pid, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).expect(name).id;
    engine
        .harness_player_mut(pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, pid: Pid, inv: &str, slot: u16, name: &str, num: u32) {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, obj, num);
}

fn count(engine: &Engine, pid: Pid, inv: &str, name: &str) -> u32 {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj)
}

fn coord(engine: &Engine, pid: Pid) -> (u16, u16) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn player(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: u32) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// Stands the player beside the first spawned `name`.
fn beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let id = npc_type(engine, name);
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        // Leeches also spawn in square 47_76, which is not the Abyss.
        .filter(|n| n.npc.uid.id() == id)
        .filter(|n| name != "abyssal_leech" || n.npc.pathing.coord.z() / 64 == 75)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .map(|(nid, c)| (nid, c.x(), c.y(), c.z()))
        .next()
        .unwrap_or_else(|| panic!("{name} is spawned"));
    world::calm(engine, x, z, 16);
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    nid
}

fn take_the_teleport(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let nid = beside(engine, client, "npc_2257");
    world::calm(engine, BASE.0 + 32, BASE.1 + 32, 64);
    client.op_npc(4, nid);
    ticks(engine, client, 8)
}

#[test]
fn the_wilderness_mage_teleports_a_skulled_player_into_the_abyss() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // Before the miniquest is done the Mage takes nobody anywhere.
        let mut client = player(engine, "abyss_early");
        take_the_teleport(engine, &mut client);
        assert_ne!(coord(engine, client.pid).1 / 64, 75);

        let mut client = player(engine, "abyss_traveller");
        let pid = client.pid;
        set_varp(engine, pid, "varplayer_492", 4);
        engine.harness_player_mut(pid).unwrap().stats.levels[PRAYER] = 43;
        take_the_teleport(engine, &mut client);
        let (x, z) = coord(engine, pid);
        assert_eq!((x / 64, z / 64), (47, 75));
        assert_eq!(engine.harness_player(pid).unwrap().stats.levels[PRAYER], 0);
        assert!(varp(engine, pid, "pk_skull") > 0, "skulled");

        // A Forinthry brace spends a charge instead.
        let mut client = player(engine, "abyss_braced");
        let pid = client.pid;
        set_varp(engine, pid, "varplayer_492", 4);
        give(
            engine,
            pid,
            "worn",
            WEAR_HANDS,
            "jewl_runerunning_bracelet_5",
            1,
        );
        take_the_teleport(engine, &mut client);
        assert_eq!(coord(engine, pid).1 / 64, 75);
        assert_eq!(varp(engine, pid, "pk_skull"), 0, "not skulled");
        assert_eq!(count(engine, pid, "worn", "jewl_runerunning_bracelet_4"), 1);
    });
}

#[test]
fn each_skill_opens_a_way_through_and_a_rift_leads_to_its_altar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "abyss_runner");
        let pid = client.pid;
        set_varp(engine, pid, "varplayer_492", 4);
        for stat in [WOODCUTTING, FIREMAKING, MINING, AGILITY, THIEVING] {
            engine.harness_player_mut(pid).unwrap().stats.levels[stat] = 99;
        }
        give(engine, pid, "inv", 0, "bronze_pickaxe", 1);
        give(engine, pid, "inv", 1, "bronze_axe", 1);
        give(engine, pid, "inv", 2, "tinderbox", 1);
        take_the_teleport(engine, &mut client);

        // Layout 0: rock, tendrils, boil, eyes and gap at multilocs 2 to 6.
        let barriers: [(usize, Barrier); 5] = [
            (MINING, (2, (18, 13), (22, 21), (19, 12))),
            (WOODCUTTING, (3, (10, 21), (19, 26), (9, 22))),
            (FIREMAKING, (4, (10, 33), (16, 33), (9, 34))),
            (THIEVING, (5, (13, 42), (19, 39), (12, 43))),
            (AGILITY, (6, (20, 49), (23, 43), (21, 51))),
        ];
        for (stat, (multi, at, inside, outside)) in barriers {
            let local = |(x, z): (u16, u16)| (BASE.0 + x, BASE.1 + z);
            let id = loc(engine, &format!("rcu_outer_multi{multi}"));
            let xp = engine.harness_player(pid).unwrap().stats.xp[stat];
            let mut said = Vec::new();
            let mut through = false;
            for _ in 0..5 {
                let (x, z) = local(outside);
                engine.harness_telejump(pid, x, 0, z);
                set_varp(engine, pid, "abyssal_warp", 0);
                life::set(engine.harness_player_mut(pid).unwrap(), 99 * life::SCALE);
                said.extend(ticks(engine, &mut client, 2));
                assert!(!rsmod::is_flagged(x, z, 0, 0x100 | 0x200000), "{multi} out");
                let (x, z) = local(at);
                client.op_loc(1, x, z, id);
                said.extend(ticks(engine, &mut client, 14));
                if coord(engine, pid) == local(inside) {
                    through = true;
                    break;
                }
            }
            assert!(
                through,
                "multi {multi}: at {:?}, {said:?}",
                coord(engine, pid)
            );
            let (x, z) = local(inside);
            assert!(!rsmod::is_flagged(x, z, 0, 0x100 | 0x200000), "{multi} in");
            assert_eq!(
                engine.harness_player(pid).unwrap().stats.xp[stat] - xp,
                250,
                "multi {multi}: {said:?}"
            );
            if stat == MINING {
                assert!(
                    said.iter()
                        .any(|m| m == "...and manage to break through the rock."),
                    "{said:?}"
                );
            }
        }

        // The law rift turns away an armed player; the air rift does not.
        give(engine, pid, "inv", 3, "air_talisman", 1);
        give(engine, pid, "inv", 4, "blankrune", 1);
        give(engine, pid, "inv", 5, "bronze_full_helm", 1);
        let rift = loc(engine, LAW_RIFT.0);
        engine.harness_telejump(pid, BASE.0 + 43, 0, BASE.1 + 39);
        ticks(engine, &mut client, 2);
        client.op_loc(1, LAW_RIFT.1, LAW_RIFT.2, rift);
        ticks(engine, &mut client, 25);
        assert_eq!(coord(engine, pid).1 / 64, 75, "law refused");

        engine.harness_telejump(pid, BASE.0 + 40, 0, BASE.1 + 25);
        ticks(engine, &mut client, 2);
        let rift = loc(engine, AIR_RIFT.0);
        client.op_loc(1, AIR_RIFT.1, AIR_RIFT.2, rift);
        ticks(engine, &mut client, 30);
        let (x, z) = coord(engine, pid);
        assert_eq!((x / 64, z / 64), (44, 75), "air altar");

        let (altar, x, z) = AIR_ALTAR;
        client.op_loc(1, x, z, TypeId::from_int(altar as i32));
        ticks(engine, &mut client, 25);
        assert_eq!(count(engine, pid, "inv", "airrune"), 1);
        assert!(engine.harness_player(pid).unwrap().stats.xp[RUNECRAFT] > 0);
    });
}

#[test]
fn a_leech_pays_half_experience_in_the_abyss_and_leaves_ashes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "abyss_fighter");
        let pid = client.pid;
        engine.harness_player_mut(pid).unwrap().stats.levels[ATTACK] = 99;
        engine.harness_player_mut(pid).unwrap().stats.levels[2] = 99;
        world::ready_to_fight(&mut client);
        let xp = engine.harness_player(pid).unwrap().stats.xp[ATTACK];
        let nid = beside(engine, &mut client, "abyssal_leech");
        let id = npc_type(engine, "abyssal_leech");
        let alive = |engine: &Engine| {
            engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                // A dead leech keeps its slot until it is back: one kill is what counts here.
                .filter(|n| n.npc.uid.id() == id && n.npc.uid.nid() == nid && n.npc.active)
                .map(|n| (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
                .next()
        };
        let (mut x, mut z) = alive(engine).expect("a leech");
        // 2011's single-combat check counts eight ticks from a new player's
        // clock of 0, so wait those out first.
        let mut said = ticks(engine, &mut client, 10);
        for tick in 0..120 {
            let Some(at) = alive(engine) else {
                break;
            };
            (x, z) = at;
            life::set(engine.harness_player_mut(pid).unwrap(), 99 * life::SCALE);
            if tick % 20 == 0 {
                client.op_npc(2, nid);
            }
            said.extend(ticks(engine, &mut client, 1));
        }
        ticks(engine, &mut client, 6);
        // 100 life points at four tenths of attack xp each, halved: 400 is 200.
        // An odd hit loses half a life point to the rounding.
        let gained = engine.harness_player(pid).unwrap().stats.xp[ATTACK] - xp;
        assert!((150..=200).contains(&gained), "{gained} xp: {said:?}");
        let ashes = obj(engine, "ashes");
        for _ in 0..3 {
            client.op_obj(3, x, z, ashes);
            ticks(engine, &mut client, 6);
        }
        assert!(count(engine, pid, "inv", "ashes") >= 1, "ashes at {x}, {z}");
    });
}
