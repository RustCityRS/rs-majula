//! The Great Orb Project's rewards: Elriss's token shop, the teleport tablets,
//! the omni talisman, and Korvak's omni tiara and staff. Sources are with the
//! content, `areas/area_rc_guild/scripts/rc_rewards.rs2`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const RUNECRAFT: usize = 20;
/// `interface_id << 16 | component` in `rcguild_rewards`.
const SHOP: i32 = 779 << 16;
const AIR_TABLET: i32 = SHOP | 72;
const MIND_TABLET: i32 = SHOP | 80;
const CONFIRM: i32 = SHOP | 163;
/// 2011's air ruins and air altar (loc id, x, z), as `runecraft.rs` has them.
const AIR_RUINS: (u16, u16, u16) = (2452, 3126, 3404);
const AIR_ALTAR: (u16, u16, u16) = (2478, 2843, 4833);
const AIR_INSIDE: (u16, u16) = (2841, 4830);
/// The air altar's way out, where the air tablet lands.
const AIR_OUTSIDE: (u16, u16) = (3129, 3406);
const TALISMANS: [&str; 12] = [
    "air_talisman",
    "mind_talisman",
    "water_talisman",
    "earth_talisman",
    "fire_talisman",
    "body_talisman",
    "cosmic_talisman",
    "chaos_talisman",
    "nature_talisman",
    "law_talisman",
    "death_talisman",
    "tiara_blood",
];

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn give(engine: &mut Engine, pid: Pid, inv: &str, slot: u16, name: &str, num: u32) {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, obj, num);
}

fn take(engine: &mut Engine, pid: Pid, inv: &str, slot: u16) {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&inv).unwrap().delete(slot);
}

fn count(engine: &Engine, pid: Pid, name: &str) -> u32 {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player(pid).unwrap().invs.get(&inv).unwrap().total(obj)
}

fn slot_of(engine: &Engine, pid: Pid, name: &str) -> u16 {
    let want = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let inv = engine.harness_player(pid).unwrap().invs.get(&inv).unwrap();
    (0..28)
        .find(|&slot| inv.get(slot).is_some_and(|item| item.obj == want))
        .unwrap_or_else(|| panic!("no {name} in the backpack"))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
    client.packets();
}

fn player_at(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    ticks(engine, &mut client, 3);
    engine.harness_telejump(client.pid, x, 0, z);
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.stats.base_levels[RUNECRAFT] = 50;
    p.stats.levels[RUNECRAFT] = 50;
    ticks(engine, &mut client, 3);
    client
}

fn beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let id = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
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
    ticks(engine, client, 3);
    nid
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    let nid = beside(engine, client, name);
    talk_to(client, nid);
    let talked = converse(engine, client, &["Never mind."], 100);
    assert!(talked.unanswered.is_none(), "{:?}", talked.unanswered);
}

fn coord(engine: &Engine, pid: Pid) -> (u16, u16) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn xp(engine: &Engine, pid: Pid) -> i32 {
    engine.harness_player(pid).unwrap().stats.xp[RUNECRAFT]
}

#[test]
fn elriss_sells_tablets_for_tokens() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "orb_shop", 3200, 3200);
        let pid = client.pid;
        give(engine, pid, "inv", 0, "rcguild_reward_token", 200);
        let nid = beside(engine, &mut client, "rcguild_wizard_elriss");
        client.op_npc(3, nid);
        ticks(engine, &mut client, 3);

        client.if_button(1, AIR_TABLET, u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 2);
        client.if_button(1, CONFIRM, u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 2);
        assert_eq!(count(engine, pid, "rcguild_tablet_air"), 1);
        assert_eq!(count(engine, pid, "rcguild_reward_token"), 170);

        client.if_button(2, MIND_TABLET, u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 2);
        client.resume_p_countdialog(3);
        ticks(engine, &mut client, 2);
        client.if_button(1, CONFIRM, u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 2);
        assert_eq!(count(engine, pid, "rcguild_tablet_mind"), 3);
        assert_eq!(count(engine, pid, "rcguild_reward_token"), 74);

        // 74 tokens do not buy three more.
        client.if_button(1, CONFIRM, u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 2);
        assert_eq!(count(engine, pid, "rcguild_tablet_mind"), 3);
        assert_eq!(count(engine, pid, "rcguild_reward_token"), 74);
    });
}

#[test]
fn an_air_tablet_breaks_to_the_air_ruins() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "orb_tablet", 3200, 3200);
        let pid = client.pid;
        give(engine, pid, "inv", 0, "rcguild_tablet_air", 2);
        let tablet = obj(engine, "rcguild_tablet_air");
        client.if_button(1, BACKPACK, 0, tablet);
        ticks(engine, &mut client, 8);
        assert_eq!(coord(engine, pid), AIR_OUTSIDE);
        assert_eq!(count(engine, pid, "rcguild_tablet_air"), 1);
    });
}

#[test]
fn twelve_talismans_shown_to_elriss_earn_the_omni_talisman() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "orb_omni", 3200, 3200);
        let pid = client.pid;
        for (slot, name) in TALISMANS[..11].iter().enumerate() {
            give(engine, pid, "inv", slot as u16, name, 1);
        }
        let before = xp(engine, pid);
        talk(engine, &mut client, "rcguild_wizard_elriss");
        assert_eq!(count(engine, pid, "omni_talisman"), 0, "eleven are not enough");

        // The first eleven are remembered once they leave the backpack.
        for slot in 0..11 {
            take(engine, pid, "inv", slot);
        }
        give(engine, pid, "inv", 0, TALISMANS[11], 1);
        talk(engine, &mut client, "rcguild_wizard_elriss");
        assert_eq!(count(engine, pid, "omni_talisman"), 1);
        assert_eq!(count(engine, pid, "tiara_blood"), 1, "she keeps none");
        assert_eq!(xp(engine, pid) - before, 136_050);

        take(engine, pid, "inv", slot_of(engine, pid, "omni_talisman"));
        talk(engine, &mut client, "rcguild_wizard_elriss");
        assert_eq!(count(engine, pid, "omni_talisman"), 1, "a free replacement");
        assert_eq!(xp(engine, pid) - before, 136_050, "the xp is paid once");
    });
}

#[test]
fn korvak_makes_the_omni_tiara_and_staff() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "orb_korvak", 3200, 3200);
        let pid = client.pid;
        give(engine, pid, "inv", 0, "omni_talisman", 1);
        give(engine, pid, "inv", 1, "tiara", 1);
        talk(engine, &mut client, "rcguild_wizard_korvac");
        assert_eq!(count(engine, pid, "tiara_omni"), 1);
        assert_eq!(count(engine, pid, "omni_talisman"), 0);

        give(engine, pid, "inv", 5, "omni_talisman", 1);
        give(engine, pid, "inv", 6, "rcguild_staff_blank", 1);
        talk(engine, &mut client, "rcguild_wizard_korvac");
        assert_eq!(count(engine, pid, "rcguild_staff_omni"), 1);
        assert_eq!(count(engine, pid, "omni_talisman"), 0);
    });
}

#[test]
fn a_talisman_binds_to_the_staff_and_the_staff_opens_the_ruins() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "orb_staff", AIR_INSIDE.0, AIR_INSIDE.1);
        let pid = client.pid;
        give(engine, pid, "inv", 0, "air_talisman", 1);
        give(engine, pid, "inv", 1, "rcguild_staff_blank", 1);
        let staff = obj(engine, "rcguild_staff_blank");
        client.op_loc_t(AIR_ALTAR.1, AIR_ALTAR.2, AIR_ALTAR.0, BACKPACK, 1, staff);
        ticks(engine, &mut client, 10);
        assert_eq!(count(engine, pid, "rcguild_staff_air"), 1);
        assert_eq!(count(engine, pid, "rcguild_staff_blank"), 0);
        assert_eq!(count(engine, pid, "air_talisman"), 0);

        let slot = slot_of(engine, pid, "rcguild_staff_air");
        let staff = obj(engine, "rcguild_staff_air");
        client.if_button(2, BACKPACK, slot, staff);
        ticks(engine, &mut client, 3);
        engine.harness_telejump(pid, AIR_RUINS.1 + 1, 0, AIR_RUINS.2 - 1);
        ticks(engine, &mut client, 3);
        client.op_loc(1, AIR_RUINS.1, AIR_RUINS.2, AIR_RUINS.0);
        ticks(engine, &mut client, 10);
        assert_eq!(coord(engine, pid), AIR_INSIDE);
    });
}

#[test]
fn the_omni_talisman_and_tiara_open_the_ruins() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player_at(engine, "orb_ruins", AIR_RUINS.1 + 1, AIR_RUINS.2 - 1);
        let pid = client.pid;
        give(engine, pid, "inv", 0, "omni_talisman", 1);
        let omni = obj(engine, "omni_talisman");
        client.op_loc_t(AIR_RUINS.1, AIR_RUINS.2, AIR_RUINS.0, BACKPACK, 0, omni);
        ticks(engine, &mut client, 10);
        assert_eq!(coord(engine, pid), AIR_INSIDE);

        give(engine, pid, "inv", 1, "tiara_omni", 1);
        let tiara = obj(engine, "tiara_omni");
        client.if_button(2, BACKPACK, 1, tiara);
        ticks(engine, &mut client, 3);
        engine.harness_telejump(pid, AIR_RUINS.1 + 1, 0, AIR_RUINS.2 - 1);
        ticks(engine, &mut client, 3);
        client.op_loc(1, AIR_RUINS.1, AIR_RUINS.2, AIR_RUINS.0);
        ticks(engine, &mut client, 10);
        assert_eq!(coord(engine, pid), AIR_INSIDE);
    });
}
