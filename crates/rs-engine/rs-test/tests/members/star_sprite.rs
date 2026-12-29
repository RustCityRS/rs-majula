//! 2011's star sprite and noticeboard: the sprite out of a mined-out star, the daily stardust
//! exchange (2011 wiki, Stardust rev 555210), the extra-ore boost (Mining rev 543218) and the
//! last five discovered stars (Shooting Star rev 553246).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::COUNTERS;
use rs_engine::harness::HarnessClient;
use rs_entity::player::StaffModLevel;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;
use std::sync::atomic::Ordering;

const MINING: usize = 14;
/// Site 0 of shooting_star_sites.rs2 (the Crafting Guild).
const SITE: (u16, u16) = (2940, 3280);
/// Cases share one loaded engine and each starts with a reset: one at a time.
static TURN: Mutex<()> = Mutex::new(());
/// The Lumbridge Swamp south-east mine's copper rock (free's and members' mining suites).
const COPPER: (u16, u16) = (3230, 3147);
const COPPER_ROCK: &str = "rocks_3027";

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn inv(engine: &Engine, name: &str) -> TypeId {
    engine.cache.invs.get_by_debugname(name).expect(name).id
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

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = engine.cache.varps.get_by_debugname(name).expect(name).id;
    let player = engine.harness_player(client.pid).unwrap();
    player.vars.get(v.g2()).as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = engine.cache.varps.get_by_debugname(name).expect(name).id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let (pack, o) = (inv(engine, "inv"), obj(engine, name));
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&pack).unwrap().set(slot, o, count);
}

fn carried(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    held(engine, client, inv(engine, "inv"), obj(engine, name))
}

fn sprites(engine: &Engine) -> Vec<Nid> {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("star_sprite")
        .expect("the sprite")
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .collect()
}

/// Mines out a size 1 star at [`SITE`] and returns the sprite that comes out.
fn mine_out(engine: &mut Engine, client: &mut HarnessClient) -> Nid {
    give(engine, client, 27, "bronze_pickaxe", 1);
    cheat(engine, client, "~star_fall 0 1");
    run(engine, client, 16);
    cheat(engine, client, "~star_dust_mined 1249");
    let before = sprites(engine);
    // The first click takes the discoverer's tag, the second mines.
    click(engine, client, "crashed_star_38668");
    run(engine, client, 4);
    click(engine, client, "crashed_star_38668");
    for _ in 0..600 {
        run(engine, client, 1);
        if let Some(&nid) = sprites(engine).iter().find(|n| !before.contains(n)) {
            // Only the dust the test gives counts from here.
            let pack = inv(engine, "inv");
            let player = engine.harness_player_mut(client.pid).unwrap();
            for slot in 0..28 {
                player.invs.get_mut(&pack).unwrap().remove(slot, u32::MAX);
            }
            return nid;
        }
    }
    let errors = COUNTERS.script_errors.load(Ordering::Relaxed);
    panic!("no sprite out of the mined star, {errors} script errors");
}

#[track_caller]
fn talk(engine: &mut Engine, client: &mut HarnessClient, sprite: Nid) -> rs_test::talk::Conversation {
    talk_to(client, sprite);
    let said = converse(engine, client, &[], 60);
    assert!(
        said.said("Thank you for helping me out of here."),
        "{:?}",
        said.texts
    );
    said
}

#[test]
fn the_sprite_comes_out_of_the_mined_star_and_leaves() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "spritesee", (SITE.0 - 1, SITE.1));
        let sprite = mine_out(engine, &mut client);
        run(engine, &mut client, 900);
        assert!(sprites(engine).contains(&sprite), "stays ten minutes");
        run(engine, &mut client, 110);
        assert!(!sprites(engine).contains(&sprite), "then goes");
    });
}

#[test]
fn the_sprite_takes_stardust_once_a_day() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "starpaid", (SITE.0 - 1, SITE.1));
        let sprite = mine_out(engine, &mut client);

        // At most 200 are taken.
        give(engine, &client, 0, "star_dust", 250);
        let said = talk(engine, &mut client, sprite);
        assert!(
            said.said(
                "I have rewarded you by making it so you can mine extra ore for the next 15 \
                 minutes. Also, have 152 cosmic runes, 52 astral runes, 20 gold ore and 50002 \
                 coins."
            ),
            "{:?}",
            said.texts
        );
        assert_eq!(carried(engine, &client, "star_dust"), 50);
        assert_eq!(carried(engine, &client, "cosmicrune"), 152);
        assert_eq!(carried(engine, &client, "astralrune"), 52);
        assert_eq!(carried(engine, &client, "cert_gold_ore"), 20);
        assert_eq!(carried(engine, &client, "coins"), 50002);
        let left = var(engine, &client, "star_ore_buff");
        assert!((1400..=1500).contains(&left), "15 minutes, {left} left");
        run(engine, &mut client, 100);
        assert_eq!(var(engine, &client, "star_ore_buff"), left - 100);

        talk(engine, &mut client, sprite);
        assert_eq!(carried(engine, &client, "star_dust"), 50, "once a day");
        assert_eq!(carried(engine, &client, "coins"), 50002);

        // The next day, with a quarter of the full load: a quarter of each.
        let day = var(engine, &client, "star_reward_day");
        set_var(engine, &client, "star_reward_day", day - 1);
        set_var(engine, &client, "star_ore_buff", 0);
        talk(engine, &mut client, sprite);
        assert_eq!(carried(engine, &client, "star_dust"), 0);
        assert_eq!(carried(engine, &client, "cosmicrune"), 152 + 38);
        assert_eq!(carried(engine, &client, "astralrune"), 52 + 13);
        assert_eq!(carried(engine, &client, "cert_gold_ore"), 20 + 5);
        assert_eq!(carried(engine, &client, "coins"), 50002 + 12502);
        let left = var(engine, &client, "star_ore_buff");
        assert!((200..=300).contains(&left), "3 minutes, {left} left");
    });
}

/// Mines the swamp's south-east copper rock once: how much ore one rock gave.
fn one_rock(engine: &mut Engine, client: &mut HarnessClient) -> u32 {
    let rock = engine.cache.locs.get_by_debugname(COPPER_ROCK).unwrap().id;
    let before = carried(engine, client, "copper_ore");
    for tick in 0..600 {
        if tick % 10 == 0 {
            client.op_loc(1, COPPER.0, COPPER.1, rock);
        }
        run(engine, client, 1);
        let got = carried(engine, client, "copper_ore") - before;
        if got > 0 {
            return got;
        }
    }
    panic!("no copper in 600 ticks");
}

#[test]
fn the_boost_gives_a_second_ore_sometimes() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (x, z) = [(0, 1), (1, 0), (0, -1), (-1, 0)]
            .into_iter()
            .map(|(dx, dz)| {
                (
                    COPPER.0.wrapping_add_signed(dx),
                    COPPER.1.wrapping_add_signed(dz),
                )
            })
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a walkable tile beside the rock");
        let mut client = login(engine, "starboost", (x, z));
        give(engine, &client, 27, "bronze_pickaxe", 1);
        for _ in 0..8 {
            assert_eq!(one_rock(engine, &mut client), 1, "no boost, one ore");
        }
        set_var(engine, &client, "star_ore_buff", 100_000);
        let got: Vec<u32> = (0..19).map(|_| one_rock(engine, &mut client)).collect();
        assert!(got.iter().all(|&n| n == 1 || n == 2), "{got:?}");
        assert!(got.contains(&2), "a quarter give two: {got:?}");
    });
}

/// The noticeboard in the Observatory professor's house (maps/l38_49.jm2).
const BOARD: (u16, u16) = (2442, 3191);

fn line(engine: &Engine, texts: &[(u32, String)], name: &str) -> String {
    let want = *engine.cache.interfaces.names.get(name).expect(name) as u32;
    texts
        .iter()
        .rev()
        .find(|(com, _)| *com == want)
        .map(|(_, t)| t.clone())
        .unwrap_or_else(|| panic!("{name} not set: {texts:?}"))
}

#[test]
fn the_noticeboard_lists_the_last_five_discoveries() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "starfinder", (SITE.0 - 1, SITE.1));
        // Six stars, so the list holds only these: the oldest of them drops off.
        for _ in 0..6 {
            cheat(engine, &mut client, "~star_fall 0 9");
            run(engine, &mut client, 16);
            click(engine, &mut client, "crashed_star");
            run(engine, &mut client, 200);
        }
        let (x, z) = [(0, -1), (0, 1), (-1, 0), (1, 0)]
            .into_iter()
            .map(|(dx, dz)| {
                (
                    BOARD.0.wrapping_add_signed(dx),
                    BOARD.1.wrapping_add_signed(dz),
                )
            })
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a walkable tile beside the board");
        engine.harness_telejump(client.pid, x, 0, z);
        engine.tick();
        client.packets();
        let board = engine
            .cache
            .locs
            .get_by_debugname("star_notice_board")
            .expect("the board")
            .id;
        client.op_loc(1, BOARD.0, BOARD.1, board);
        let mut texts = Vec::new();
        for _ in 0..8 {
            engine.tick();
            texts.extend(settexts(&client.packets()));
        }
        let mut ages = Vec::new();
        for row in 1..=5 {
            let finder = line(engine, &texts, &format!("star_noticeboard:star_finder_{row}"));
            assert!(finder.eq_ignore_ascii_case("starfinder"), "{finder:?}");
            let time = line(engine, &texts, &format!("star_noticeboard:star_time_{row}"));
            let minutes = time.strip_suffix(" minutes ago").expect(&time);
            ages.push(minutes.parse::<i32>().expect(&time));
        }
        // The oldest at the top, the newest, two minutes old, at the bottom.
        assert!(ages.windows(2).all(|w| w[0] > w[1]), "{ages:?}");
        assert_eq!(ages[4], 2, "{ages:?}");
        assert!(ages[0] <= 12, "five stars only: {ages:?}");
    });
}
