//! 2011's Shooting Star (2011 wiki, rev 553246): the crash, the first miner's tag, a layer's
//! stardust and xp, the 200 cap, and the crash sites' floor.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::COUNTERS;
use rs_engine::harness::HarnessClient;
use rs_entity::player::StaffModLevel;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;
use std::sync::atomic::Ordering;

const MINING: usize = 14;
/// Site 0 of shooting_star_sites.rs2 (the Crafting Guild).
const SITE: (u16, u16) = (2940, 3280);
/// Cases share one loaded engine and each starts with a reset: one at a time.
static TURN: Mutex<()> = Mutex::new(());

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn inv(engine: &Engine, name: &str) -> TypeId {
    engine.cache.invs.get_by_debugname(name).expect(name).id
}

fn has_loc(engine: &Engine, name: &str) -> bool {
    let id = engine.cache.locs.get_by_debugname(name).expect(name).id;
    engine
        .zones
        .zone(SITE.0, 0, SITE.1)
        .is_some_and(|zone| zone.get_loc(SITE.0, SITE.1, id).is_some())
}

fn shadows(engine: &Engine) -> usize {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("shooting_star_shadow")
        .expect("the shadow")
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .count()
}

fn login(engine: &mut Engine, name: &str, (x, z): (u16, u16)) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, x, 0, z);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[MINING] = 99;
    player.stats.base_levels[MINING] = 99;
    player.stats.xp[MINING] = 130_344_310;
    engine.tick();
    client.packets();
    client
}

/// Sends `text` as a developer. The level is put back at once: logging out an isolated level set
/// after login underflows the engine's count.
fn cheat(engine: &mut Engine, client: &mut HarnessClient, text: &str) {
    let pid = client.pid;
    let level = |engine: &mut Engine, level| {
        engine
            .harness_player_mut(pid)
            .unwrap()
            .staff_mod_level = level;
    };
    level(engine, StaffModLevel::Maintainer);
    client.client_cheat(text);
    engine.tick();
    level(engine, StaffModLevel::Normal);
}

/// Most runs here are short: a NoTimeout each tick keeps the idle logout away.
#[track_caller]
fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for tick in 0..ticks {
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        assert!(
            engine.harness_player(client.pid).is_some(),
            "player gone at tick {tick} of {ticks}"
        );
        client.packets();
    }
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[MINING]
}

fn held(engine: &Engine, client: &HarnessClient, inv: TypeId, obj: TypeId) -> u32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(obj))
}

fn click(engine: &Engine, client: &mut HarnessClient, name: &str) {
    let id = engine.cache.locs.get_by_debugname(name).expect(name).id;
    client.op_loc(1, SITE.0, SITE.1, id);
}

/// Mines until the player's mining xp moves. A failure says which wait, and what was heard.
fn until_paid(engine: &mut Engine, client: &mut HarnessClient, what: &str) {
    let before = xp(engine, client);
    let mut heard = Vec::new();
    for tick in 0..200 {
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        heard.extend(HarnessClient::game_messages(&client.packets()));
        let Some(player) = engine.harness_player(client.pid) else {
            panic!("{what}: player gone at tick {tick}, heard {heard:?}");
        };
        if player.stats.xp[MINING] != before {
            return;
        }
    }
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    let errors = COUNTERS.script_errors.load(Ordering::Relaxed);
    panic!(
        "{what}: no mining xp in 200 ticks at {},{}, {errors} script errors, heard {heard:?}",
        c.x(),
        c.z()
    );
}

#[test]
fn a_star_lands_is_tagged_and_gives_stardust() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "stargazer", (SITE.0 - 1, SITE.1));
        let (pack, bank) = (inv(engine, "inv"), inv(engine, "bank"));
        let dust = obj(engine, "star_dust");

        cheat(engine, &mut client, "~star_fall 0 9");
        run(engine, &mut client, 2);
        assert_eq!(shadows(engine), 1, "the shadow shows first");
        assert!(!has_loc(engine, "crashed_star"), "not down yet");
        run(engine, &mut client, 14);
        assert!(has_loc(engine, "crashed_star"), "the size 9 star lands");

        // The tag needs no pickaxe.
        let before = xp(engine, &client);
        click(engine, &mut client, "crashed_star");
        run(engine, &mut client, 6);
        assert_eq!(xp(engine, &client) - before, 99 * 750, "75 xp a level");
        click(engine, &mut client, "crashed_star");
        run(engine, &mut client, 6);
        assert_eq!(xp(engine, &client) - before, 99 * 750, "the tag is once");

        let pickaxe = obj(engine, "bronze_pickaxe");
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&pack).unwrap().set(0, pickaxe, 1);
        let before = xp(engine, &client);
        click(engine, &mut client, "crashed_star");
        until_paid(engine, &mut client, "size 9");
        assert_eq!(xp(engine, &client) - before, 2100, "size 9 gives 210 xp");
        assert_eq!(held(engine, &client, pack, dust), 1);

        // Size 9 holds 15 stardust.
        cheat(engine, &mut client, "~star_dust_mined 14");
        run(engine, &mut client, 1);
        click(engine, &mut client, "crashed_star");
        until_paid(engine, &mut client, "the fifteenth");
        run(engine, &mut client, 1);
        assert!(!has_loc(engine, "crashed_star"), "the layer sloughs off");
        assert!(has_loc(engine, "crashed_star_38661"), "size 8 is left");

        // 200 stardust, the bank counted; xp goes on.
        let player = engine.harness_player_mut(client.pid).unwrap();
        player
            .invs
            .get_mut(&bank)
            .expect("the bank")
            .set(0, dust, 198);
        let held_before = held(engine, &client, pack, dust);
        assert_eq!(held_before, 2);
        let before = xp(engine, &client);
        click(engine, &mut client, "crashed_star_38661");
        until_paid(engine, &mut client, "size 8");
        assert_eq!(xp(engine, &client) - before, 1450, "size 8 gives 145 xp");
        assert_eq!(held(engine, &client, pack, dust), held_before, "capped");

        // The last layer's last stardust takes the star away.
        cheat(engine, &mut client, "~star_fall 0 1");
        run(engine, &mut client, 16);
        assert!(has_loc(engine, "crashed_star_38668"), "a size 1 star");
        cheat(engine, &mut client, "~star_dust_mined 1249");
        run(engine, &mut client, 1);
        click(engine, &mut client, "crashed_star_38668");
        run(engine, &mut client, 1);
        click(engine, &mut client, "crashed_star_38668");
        for _ in 0..60 {
            run(engine, &mut client, 10);
            if !has_loc(engine, "crashed_star_38668") {
                break;
            }
        }
        assert!(!has_loc(engine, "crashed_star_38668"), "mined out");
    });
}

#[test]
fn a_player_under_the_landing_walks_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "starstruck", SITE);
        cheat(engine, &mut client, "~star_fall 0 3");
        run(engine, &mut client, 20);
        assert!(has_loc(engine, "crashed_star_38666"), "a size 3 star");
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(
            !((SITE.0..=SITE.0 + 1).contains(&c.x()) && (SITE.1..=SITE.1 + 1).contains(&c.z())),
            "still under the star at {},{}",
            c.x(),
            c.z()
        );
    });
}

#[test]
fn every_crash_site_is_clear_floor() {
    let _turn = runner::take_turn(&TURN);
    let sites: Vec<(u16, u16)> = include_str!(
        "../../../../../content/647/scripts/skill_mining/scripts/shooting_star_sites.rs2"
    )
    .lines()
    .filter_map(|line| line.split_once("return (")?.1.split_once(')'))
    .filter(|(coord, _)| *coord != "null")
    .map(|(coord, _)| {
        let n: Vec<u16> = coord.split('_').map(|p| p.parse().unwrap()).collect();
        (n[1] * 64 + n[3], n[2] * 64 + n[4])
    })
    .collect();
    assert_eq!(sites.len(), 44);
    runner::on_loaded_engine(move |_engine| {
        let blocked: Vec<_> = sites
            .iter()
            .enumerate()
            .filter(|(_, (x, z))| {
                [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .any(|(dx, dz)| rsmod::is_flagged(x + dx, z + dz, 0, 0x100 | 0x200000))
            })
            .collect();
        assert!(blocked.is_empty(), "blocked crash sites: {blocked:?}");
    });
}
