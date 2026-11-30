//! Draynor Village (map square 48_50) as build 647 had it.
//!
//! Cache 786 holds 647's l48_50 (version 59) encrypted, and no key for it is
//! public. `content/647/maps/l48_50.jm2` is build 645's version 58 (OpenRS2
//! cache 273, 2011-05-02, its public key) with the one change 647's own world
//! map shows: a tree one tile west (3129,3258 to 3128,3258). `m48_50.jm2` is
//! 647's own terrain (cache 274 group 616, version 30). The square had been
//! filled from the later Draynor rework (build 648 onwards), which the client
//! of 2011-05 could not draw: its new bank, jail doors and lamp posts exist
//! only in donor configs.
//!
//! - Prince Ali's cell door is 289's `alidoor` (loc 2881) again, so the
//!   quest's 289 rules open it.
//! - The jail's entrance is `elfdoor` (loc 1536), a working door.
//! - The Wise Old Man's staircase (`narrowstairs_wooden_bottom`) stands where
//!   2011's stair table expects it.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::converse;
use rs_test::world;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::fs;
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

/// Prince Ali's cell door: on the north edge of 3123,3243 (build 645's map,
/// local 51,43, angle 1), the corridor north of it and the cell south.
const ALI_DOOR: (u16, u16) = (3123, 3243);
const ALI_CORRIDOR: (u16, u16) = (3123, 3244);
const ALI_CELL: (u16, u16) = (3123, 3243);

/// The jail's entrance door, on the north edge of 3128,3246 (local 56,46,
/// angle 1), and the road tile north of it.
const JAIL_DOOR: (u16, u16) = (3128, 3246);
const JAIL_ROAD: (u16, u16) = (3128, 3247);

/// The Wise Old Man's staircase at 3090,3251 (local 18,51, angle 3, three
/// tiles long, approached from the north), and a tile north of it.
const WOM_STAIRS: (u16, u16) = (3090, 3251);
const WOM_FLOOR: (u16, u16) = (3091, 3252);

/// A loc's id by its name in the rev's `pack/loc.pack`, if 647 has it. The
/// rework's donor-only locs (`cell_door`, `door_3434`, `deposit_box`,
/// `lamp_post`) go from 647 once no map uses them.
fn find_loc(name: &str) -> Option<u16> {
    let pack = &format!(
        "{}/../../{}/pack/loc.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    fs::read_to_string(pack)
        .expect("loc.pack")
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
}

fn loc_id(name: &str) -> u16 {
    find_loc(name).unwrap_or_else(|| panic!("647 has no loc {name}"))
}

/// The angle of the loc `name` at `x`,`z` on level 0, if it is there.
fn loc_at(engine: &Engine, name: &str, x: u16, z: u16) -> Option<u8> {
    let zone = engine.zones.zone(x, 0, z)?;
    let idx = zone.get_loc(x, z, TypeId::from(find_loc(name)?))?;
    Some(zone.locs[idx].angle() as u8)
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// A logged-in player standing at `x`,`z` on level 0, the npcs near it calm.
fn visitor(engine: &mut Engine, name: &str, (x, z): (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    // Draynor jail's guards hunt every player.
    world::calm(engine, x, z, 14);
    engine.harness_telejump(client.pid, x, 0, z);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    client
}

/// Cycles `ticks` times: the game messages said.
fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// Uses the bronze key (`Some(slot)`) or Opens (`None`) Prince Ali's door.
fn ali_door(engine: &mut Engine, client: &mut HarnessClient, key: Option<u16>) -> Vec<String> {
    let loc = TypeId::from(loc_id("alidoor"));
    match key {
        Some(slot) => client.op_loc_t(
            ALI_DOOR.0,
            ALI_DOOR.1,
            loc,
            rs_test::names::BACKPACK,
            slot,
            obj(engine, "princeskey"),
        ),
        None => client.op_loc(1, ALI_DOOR.0, ALI_DOOR.1, loc),
    }
    run(engine, client, 8)
}

/// Lady Keli's nid and a free tile beside her.
fn beside_keli(engine: &Engine) -> (u16, u16, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname("lady_keli")
        .expect("npc.pack names lady_keli")
        .id;
    let (nid, nx, y, nz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .expect("Lady Keli is spawned");
    let (dx, dz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, nx, nz, dx as i8, dz as i8, 1, 0, CollisionType::Normal)
        })
        .expect("a tile beside Lady Keli");
    (nid, nx.wrapping_add_signed(dx), nz.wrapping_add_signed(dz))
}

#[test]
fn the_jail_and_bank_are_build_645s_not_the_later_rework() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(loc_at(engine, "alidoor", ALI_DOOR.0, ALI_DOOR.1), Some(1));
        assert_eq!(loc_at(engine, "cell_door", ALI_DOOR.0, ALI_DOOR.1), None);
        assert_eq!(loc_at(engine, "elfdoor", JAIL_DOOR.0, JAIL_DOOR.1), Some(1));
        assert_eq!(loc_at(engine, "door_3434", 3128, 3247), None);
        // The bank's deposit box is cache 786's, on the bank's south wall.
        assert_eq!(loc_at(engine, "bank_deposit_box", 3094, 3240), Some(2));
        assert_eq!(loc_at(engine, "deposit_box", 3094, 3246), None);
        // The rework's lamp posts (donor configs only) are not in 647.
        assert_eq!(loc_at(engine, "lamp_post", 3106, 3253), None);
        // 647's world map: the tree north-east of the jail stands on 3128,3258.
        assert_eq!(loc_at(engine, "tree", 3128, 3258), Some(3));
        assert_eq!(loc_at(engine, "tree", 3129, 3258), None);
    });
}

/// 289's alidoor rules (quests/quest_prince): locked from the corridor; the
/// bronze key opens it only once Lady Keli is tied up; from inside it opens
/// without a key. 2011 wiki, Prince Ali Rescue, rev 548192 (2011-05-22): "Use
/// the key on the cell door".
#[test]
fn prince_alis_cell_door_opens_with_the_key_once_keli_is_gone() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let quest = varp(engine, "princequest");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let key = obj(engine, "princeskey");
        let rope = obj(engine, "rope");
        let mut client = visitor(engine, "ali_door", ALI_CORRIDOR);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(quest, VarValue::Int(40));
        let pack = player.invs.get_mut(&inv).unwrap();
        pack.set(0, key, 1);
        pack.set(1, rope, 1);

        let said = ali_door(engine, &mut client, None);
        assert!(said.iter().any(|m| m == "The door is locked."), "{said:?}");
        assert_eq!(coord(engine, &client), (ALI_CORRIDOR.0, 0, ALI_CORRIDOR.1));

        // Joe is drunk but Keli still stands guard.
        let said = ali_door(engine, &mut client, Some(0));
        assert!(
            said.iter().any(
                |m| m == "You'd better get rid of Lady Keli before trying to go through there."
            ),
            "{said:?}"
        );
        assert_eq!(coord(engine, &client), (ALI_CORRIDOR.0, 0, ALI_CORRIDOR.1));

        // Keli tied up with the rope.
        let (nid, x, z) = beside_keli(engine);
        engine.harness_telejump(client.pid, x, 0, z);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        client.op_npc_t(nid, rs_test::names::BACKPACK, 1, rope);
        let t = converse(engine, &mut client, &[], 60);
        assert!(
            t.said("You overpower Keli, tie her up, and put her in a cupboard."),
            "{:?}",
            t.texts
        );

        engine.harness_telejump(client.pid, ALI_CORRIDOR.0, 0, ALI_CORRIDOR.1);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        let said = ali_door(engine, &mut client, Some(0));
        assert!(said.iter().any(|m| m == "You unlock the door."), "{said:?}");
        assert_eq!(
            coord(engine, &client),
            (ALI_CELL.0, 0, ALI_CELL.1),
            "into the cell"
        );

        // Out again needs no key.
        run(engine, &mut client, 4);
        ali_door(engine, &mut client, None);
        assert_eq!(
            coord(engine, &client),
            (ALI_CORRIDOR.0, 0, ALI_CORRIDOR.1),
            "back out"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The bank's booths are 786's `bankbooth` (category bank_booth, 3091,3242,
/// 3091,3243 and 3091,3245), so Use-quickly opens the bank. The rework's
/// counters there (donor `counter_2012`/`_2015`/`_2019`) had no script.
#[test]
fn a_draynor_bank_booth_opens_the_bank() {
    const BANK: u16 = 762;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let booth = TypeId::from(loc_id("bankbooth"));
        let mut client = visitor(engine, "draynor_bank", (3092, 3243));
        let mut said = Vec::new();
        // The booth's open side: try the hall (east) first, then the others.
        for (x, z) in [(3092, 3243), (3090, 3243), (3091, 3244), (3091, 3242)] {
            engine.harness_telejump(client.pid, x, 0, z);
            run(engine, &mut client, 2);
            client.op_loc(2, 3091, 3243, booth);
            said.extend(run(engine, &mut client, 4));
            if engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(BANK)
            {
                break;
            }
        }
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(BANK),
            "Use-quickly opens the bank: {said:?}"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The jail's entrance (`elfdoor`, category door_closed) opens from the road.
#[test]
fn the_jail_door_opens_from_the_road() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, "jail_door", JAIL_ROAD);
        client.op_loc(1, JAIL_DOOR.0, JAIL_DOOR.1, TypeId::from(loc_id("elfdoor")));
        let said = run(engine, &mut client, 6);
        assert_eq!(
            loc_at(engine, "elfdoor", JAIL_DOOR.0, JAIL_DOOR.1),
            None,
            "{said:?}"
        );
        let open = [(0i16, 0i16), (1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(|(dx, dz)| {
                loc_at(
                    engine,
                    "elfdooropen",
                    JAIL_DOOR.0.wrapping_add_signed(dx),
                    JAIL_DOOR.1.wrapping_add_signed(dz),
                )
                .is_some()
            });
        assert!(open, "the open door is beside its frame");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The Wise Old Man's staircase climbs to his upper floor (2011's stair table,
/// ladders+stairs/configs/loc_tele_2011.dbrow, row 801).
#[test]
fn the_wise_old_mans_stairs_climb_to_his_upper_floor() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = visitor(engine, "wom_stairs", WOM_FLOOR);
        client.op_loc(
            1,
            WOM_STAIRS.0,
            WOM_STAIRS.1,
            TypeId::from(loc_id("narrowstairs_wooden_bottom")),
        );
        let said = run(engine, &mut client, 8);
        let (x, level, z) = coord(engine, &client);
        assert_eq!(level, 1, "upstairs at {x},{z}: {said:?}");
        assert!(engine.script_errors.take().is_empty());
    });
}
