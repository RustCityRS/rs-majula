//! Living rock remains (2011 wiki, "Living rock remains", rev 540910): a defeated
//! Living Rock Caverns creature leaves remains, mined at 73 Mining for 5 to 24
//! living minerals and 25 xp; anyone else waits a minute.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const HITPOINTS: usize = 3;
const MINING: usize = 14;
/// 2011's xp counter (varp 1801), in tenths of xp.
const XP_COUNTER: u16 = 1801;
/// %life_points: bits 1-15 of varp 1240.
const LIFE: u16 = 1240;
const WAIT_LINE: &str = "You must wait at least one minute before you can mine a living rock creature that someone else defeated.";

static TURN: Mutex<()> = Mutex::new(());

fn npc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id
}

fn minerals(engine: &Engine, client: &HarnessClient) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = engine
        .cache
        .objs
        .get_by_debugname("lrc_living_minerals")
        .unwrap()
        .id;
    let player = engine
        .harness_player(client.pid)
        .expect("the player is gone");
    player.invs.get(&inv).unwrap().total(obj)
}

/// The nearest npc of `name` to `from`, if any stands.
fn find(engine: &Engine, name: &str, from: (u16, u16)) -> Option<(Nid, u16, u16)> {
    let want = npc_id(engine, name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .min_by_key(|&(_, x, z)| x.abs_diff(from.0).max(z.abs_diff(from.1)))
}

/// Ticks `n` times with the client's keep-alive and full life points.
fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize, said: &mut Vec<String>) {
    for tick in 0..n {
        if tick % 5 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        let clock = engine.clock;
        if let Some(player) = engine.harness_player_mut(client.pid) {
            player.last_active = clock;
            let bit = player.vars.get(LIFE).as_int() & 1;
            player.vars.set(LIFE, VarValue::Int((990 << 1) | bit));
        }
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let pickaxe = engine
        .cache
        .objs
        .get_by_debugname("bronze_pickaxe")
        .unwrap()
        .id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, pickaxe, 1);
    for stat in [ATTACK, DEFENCE, STRENGTH, HITPOINTS, MINING] {
        player.stats.levels[stat] = 99;
        player.stats.base_levels[stat] = 99;
        player.stats.xp[stat] = 130_344_320;
    }
    client
}

/// The open tiles round an npc of at most 3x3 whose south-west tile is (x, z).
fn around((x, z): (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    (-1i32..=3)
        .flat_map(move |dx| (-1i32..=3).map(move |dz| (dx, dz)))
        .map(move |(dx, dz)| ((x as i32 + dx) as u16, (z as i32 + dz) as u16))
        .filter(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
}

/// Attacks the nearest `name` with one life point left until it falls, and
/// returns the remains it leaves and the tile the player fought from.
fn defeat(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    remains: &str,
) -> (Nid, (u16, u16)) {
    let (nid, x, z) =
        find(engine, name, (57 * 64, 79 * 64 + 32)).unwrap_or_else(|| panic!("{name} is spawned"));
    let spot = (x, z);
    for _ in 0..40 {
        let Some(n) = engine.get_npc_mut(nid) else {
            break;
        };
        let at = (n.npc.pathing.coord.x(), n.npc.pathing.coord.z());
        let levels = &mut n.npc.stats.levels;
        levels[rs_pack::types::NpcStat::Hitpoints as usize] =
            levels[rs_pack::types::NpcStat::Hitpoints as usize].min(1);
        levels[rs_pack::types::NpcStat::Defence as usize] = 1;
        let tile = around(at)
            .find(|&(x, _)| x + 1 == at.0)
            .or_else(|| around(at).next())
            .expect("an open tile");
        engine.harness_telejump(client.pid, tile.0, 0, tile.1);
        ticks(engine, client, 1, &mut Vec::new());
        client.op_npc(2, nid);
        ticks(engine, client, 10, &mut Vec::new());
        if let Some((left, rx, rz)) = find(engine, remains, spot) {
            if rx.abs_diff(at.0) <= 2 && rz.abs_diff(at.1) <= 2 {
                return (left, (rx, rz));
            }
        }
    }
    panic!("{name} left no {remains}");
}

/// Stands on `tile`, clicks Mine and returns the messages of the next 20 ticks.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    remains: Nid,
    tile: (u16, u16),
) -> Vec<String> {
    let mut said = Vec::new();
    engine.harness_telejump(client.pid, tile.0, 0, tile.1);
    ticks(engine, client, 2, &mut said);
    client.op_npc(1, remains);
    ticks(engine, client, 20, &mut said);
    said
}

/// Clicks Mine from the tiles beside the remains until one of them is answered,
/// returning the messages and that tile.
fn mine(
    engine: &mut Engine,
    client: &mut HarnessClient,
    remains: Nid,
    at: (u16, u16),
) -> (Vec<String>, (u16, u16)) {
    for tile in around(at) {
        if engine.get_npc_mut(remains).is_none() {
            break;
        }
        let said = click(engine, client, remains, tile);
        if !said.is_empty() {
            return (said, tile);
        }
    }
    (Vec::new(), at)
}

fn leaves_remains_that_give_minerals(name: &str, remains: &str, who: &str) {
    let _turn = runner::take_turn(&TURN);
    let (name, remains, who) = (name.to_string(), remains.to_string(), who.to_string());
    runner::on_loaded_engine(move |engine| {
        engine.harness_reset();
        let mut client = login(engine, &who);
        let (left, at) = defeat(engine, &mut client, &name, &remains);
        let counter = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(XP_COUNTER)
            .as_int();
        let (said, _) = mine(engine, &mut client, left, at);
        assert!(
            said.iter()
                .any(|m| m == "You manage to mine some living minerals."),
            "{said:?}"
        );
        let got = minerals(engine, &client);
        assert!((5..=24).contains(&got), "{got} minerals");
        let now = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(XP_COUNTER)
            .as_int();
        assert_eq!(now - counter, 250);
        assert!(engine.get_npc_mut(left).is_none(), "the remains are spent");
    });
}

#[test]
fn a_protector_leaves_remains() {
    leaves_remains_that_give_minerals("lrc_rock_creature_melee", "living_rock_remains", "remprot");
}

#[test]
fn a_striker_leaves_remains() {
    leaves_remains_that_give_minerals(
        "lrc_rock_creature_ranged",
        "living_rock_remains_8838",
        "remstrike",
    );
}

#[test]
fn another_player_waits_a_minute_and_72_mining_is_refused() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut killer = login(engine, "remkiller");
        let mut other = login(engine, "remother");
        let (left, at) = defeat(
            engine,
            &mut killer,
            "lrc_rock_creature_melee",
            "living_rock_remains",
        );
        engine.harness_telejump(killer.pid, at.0, 0, at.1 - 20);
        let (said, tile) = mine(engine, &mut other, left, at);
        assert!(said.iter().any(|m| m == WAIT_LINE), "{said:?}");
        assert_eq!(minerals(engine, &other), 0);

        ticks(engine, &mut other, 100, &mut Vec::new());
        let player = engine.harness_player_mut(other.pid).unwrap();
        player.stats.levels[MINING] = 72;
        player.stats.base_levels[MINING] = 72;
        // The refusal is a dialogue box, not a message: one click, so the remains
        // do not time out while every other tile is tried.
        click(engine, &mut other, left, tile);
        assert!(
            engine.get_npc_mut(left).is_some(),
            "the remains are still there"
        );
        assert_eq!(minerals(engine, &other), 0, "72 Mining mined them");
        let player = engine.harness_player_mut(other.pid).unwrap();
        player.stats.levels[MINING] = 73;
        player.stats.base_levels[MINING] = 73;
        let said = click(engine, &mut other, left, tile);
        assert!(minerals(engine, &other) >= 5, "{said:?}");
    });
}

#[test]
fn the_creatures_have_2011_s_life_points() {
    runner::on_loaded_engine(|engine| {
        for (name, life_points) in [
            ("lrc_rock_creature_melee", 2000),
            ("lrc_rock_creature_ranged", 2750),
            ("lrc_rock_creature_rare", 4000),
        ] {
            let t = engine.cache.npcs.get_by_debugname(name).unwrap();
            assert_eq!(t.hitpoints, life_points, "{name}");
        }
    });
}
