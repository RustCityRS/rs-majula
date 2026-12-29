//! Haunted Mine at 647 (`quests/quest_hauntedmine`): the mine's entrances and the quest's varp.
//! Entrance locs and their twins inside are the cache's (786) placements.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::settexts;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}
fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}
fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn op_loc1(engine: &mut Engine, client: &mut HarnessClient, loc: &str, (x, z): (u16, u16)) {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    settle(engine, client, 12);
}

fn enter(
    name: &'static str,
    outside: &'static str,
    inside: &'static str,
    out: (u16, u16),
    inn: (u16, u16),
) {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(move |engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning(name).expect("login");
        settle(engine, &mut client, 10);
        engine.harness_telejump(client.pid, out.0, 0, out.1);
        settle(engine, &mut client, 3);
        op_loc1(engine, &mut client, outside, out);
        assert_eq!(coord(engine, &client), inn, "{outside} takes you in");
        op_loc1(engine, &mut client, inside, inn);
        assert_eq!(coord(engine, &client), out, "{inside} takes you out");
    });
}

const MAIN_OUT: (u16, u16) = (53 * 64 + 60, 50 * 64 + 43);
const MAIN_IN: (u16, u16) = (43 * 64 + 38, 71 * 64 + 45);
const SECONDARY_OUT: (u16, u16) = (53 * 64 + 48, 50 * 64 + 32);
const SECONDARY_IN: (u16, u16) = (53 * 64 + 45, 150 * 64 + 37);
const BACK_OUT: (u16, u16) = (53 * 64 + 38, 50 * 64 + 33);
const BACK_IN: (u16, u16) = (53 * 64 + 12, 150 * 64 + 31);

#[test]
fn the_main_entrance_leads_in_and_out() {
    enter(
        "hm_main",
        "hauntedmine_main_entrance",
        "hauntedmine_main_entrance_inside",
        MAIN_OUT,
        MAIN_IN,
    );
}

#[test]
fn the_secondary_entrance_leads_in_and_out() {
    enter(
        "hm_second",
        "hauntedmine_secondary_entrance",
        "hauntedmine_secondary_entrance_inside",
        SECONDARY_OUT,
        SECONDARY_IN,
    );
}

#[test]
fn the_back_entrance_leads_in_and_out() {
    enter(
        "hm_back",
        "hauntedmine_back_entrance1",
        "hauntedmine_back_entrance1_inside",
        BACK_OUT,
        BACK_IN,
    );
}

fn npc(engine: &Engine, name: &str) -> Option<(Nid, u16, u16)> {
    let want = id(engine, "npc", name);
    let n = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)?;
    let c = n.npc.pathing.coord;
    Some((n.npc.uid.nid(), c.x(), c.z()))
}

/// The ghost of Treus Dayth dies as 289's does: the line in a box, the quest step, and he is
/// gone after his death anim.
#[test]
fn treus_dayth_dies_and_is_gone() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("hm_ghost").expect("login");
        settle(engine, &mut client, 10);
        let step = id(engine, "varp", "hauntedmine").g2();
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(step, VarValue::Int(1));
        // Attack, defence and strength, so that the blows land.
        for skill in 0..3 {
            player.stats.levels[skill] = 99;
            player.stats.base_levels[skill] = 99;
            player.stats.xp[skill] = 130_344_310;
        }
        let (key, x, z) = npc(engine, "hauntedmine_boss_key").expect("the key");
        engine.harness_telejump(client.pid, x, 0, z - 1);
        settle(engine, &mut client, 3);
        client.op_npc(1, key);
        settle(engine, &mut client, 4);
        let (ghost, ..) = npc(engine, "hauntedmine_boss_ghost").expect("the key wakes the ghost");

        let (mut box_shown, mut gone, mut seen) = (false, false, Vec::new());
        for tick in 0..400 {
            life::set(
                engine.harness_player_mut(client.pid).unwrap(),
                99 * life::SCALE,
            );
            if !box_shown && tick % 8 == 0 {
                let ghost = engine.get_npc_mut(ghost).expect("alive until it dies");
                ghost.npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
                ghost.npc.stats.levels[NpcStat::Defence as usize] = 1;
                client.op_npc(2, ghost.npc.uid.nid());
            }
            client.send(ClientProt::NoTimeout, &[]);
            engine.tick();
            let packets = client.packets();
            box_shown |= settexts(&packets)
                .iter()
                .any(|(_, t)| t.contains("the machinery within the room falls"));
            seen.extend(HarnessClient::game_messages(&packets));
            gone = npc(engine, "hauntedmine_boss_ghost").is_none();
            if gone {
                break;
            }
        }
        assert!(
            gone,
            "the ghost goes; its box shown: {box_shown}; you {:?}; messages {seen:?}",
            coord(engine, &client)
        );
        assert!(box_shown, "the line is in a box");
        let vars = &engine.harness_player(client.pid).unwrap().vars;
        assert_eq!(vars.get(step).as_int(), 10, "the boss is dead");
    });
}
