//! The tools and the rock 2011 adds to 289's Mining and Woodcutting.
//!
//! - 2011's Al Kharid silver rock that gives its ore once to each player: the
//!   multiloc 2311 at (3292, 3299), on a varbit of the player's own (2011 wiki,
//!   Exhausted silver rock, rev 531296). Mining it counts toward Task 112, "Hi
//!   Ho, Silver".
//! - The dragon pickaxe, Mining 61 (2011 wiki, Pickaxe, rev 547123).
//! - The Inferno adze: Mining 41 and Firemaking 92 as a pickaxe, Woodcutting 61
//!   as a hatchet that burns three logs in ten from Firemaking 92 (2011 wiki,
//!   Inferno adze, rev 537911).
//!
//! Each case clicks as the 2011 client does (OPLOC1) beside the rock or tree
//! and cycles until it gives.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
const MINING: usize = 14;
/// 2011's xp counter (varp 1801).
const XP_COUNTER: u16 = 1801;
/// The varp that holds the Task System's bits and `mining_alkharid_silver_exhausted`
/// (bit 13): cache 786's varp 1258.
const TASK_BITS: u16 = 1258;
const EXHAUSTED_BIT: u32 = 13;

/// Al Kharid's silver rock that is spent for the player who mined it.
const SILVER_ROCK: (u16, u16, u16) = (2311, 3292, 3299);
/// A Lumbridge Swamp copper rock (rocks_3027, copper; mining.rs mines it too).
const COPPER_ROCK: (u16, u16, u16) = (3027, 3230, 3147);
/// A Lumbridge tree and its stump (woodcutting.rs chops it too).
const TREE: (&str, (u16, u16), &str) = ("tree", (3225, 3243), "treestump2");

/// The cases share one loaded engine and each starts with a reset, which
/// would log the others out: one at a time.
static TURN: Mutex<()> = Mutex::new(());

struct Player {
    mining: u16,
    woodcutting: u16,
    firemaking: u16,
    tool: &'static str,
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// Logs a player in beside `at` (a tile of the loc `width` x `length`) with
/// `tool` in the backpack at the given levels.
fn arrive(
    engine: &mut Engine,
    name: &str,
    at: (u16, u16),
    size: (i32, i32),
    p: &Player,
) -> HarnessClient {
    let tool = obj(engine, p.tool);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let (w, l) = size;
    let sides = (0..w)
        .map(|dx| (dx, l))
        .chain((0..l).map(|dz| (w, dz)))
        .chain((0..w).map(|dx| (dx, -1)))
        .chain((0..l).map(|dz| (-1, dz)));
    let (sx, sz) = sides
        .map(|(dx, dz)| {
            (
                at.0.wrapping_add_signed(dx as i16),
                at.1.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside it");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, tool, 1);
    for (stat, level) in [
        (MINING, p.mining),
        (WOODCUTTING, p.woodcutting),
        (FIREMAKING, p.firemaking),
    ] {
        player.stats.levels[stat] = level;
        player.stats.base_levels[stat] = level;
    }
    engine.cycle();
    client.packets();
    client
}

/// Cycles until `done` holds, up to `ticks` ticks, with the 2011 client's
/// keep-alive, and returns what the game said. A player who does nothing for
/// 500 ticks is logged out, so a case that expects nothing to happen waits
/// only a few.
fn run(
    engine: &mut Engine,
    client: &mut HarnessClient,
    ticks: usize,
    mut done: impl FnMut(&Engine, &HarnessClient) -> bool,
) -> Vec<String> {
    let mut said = Vec::new();
    for tick in 0..ticks {
        if tick % 20 == 19 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
        assert!(
            engine.harness_player(client.pid).is_some(),
            "the player is gone at tick {tick}; the game said {said:?}"
        );
        if done(engine, client) {
            break;
        }
    }
    said
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let item = obj(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(item) as i32
}

fn exhausted(engine: &Engine, client: &HarnessClient) -> bool {
    let bits = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(TASK_BITS)
        .as_int();
    bits >> EXHAUSTED_BIT & 1 == 1
}

#[test]
fn the_al_kharid_silver_rock_gives_one_ore_to_each_player() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (loc, x, z) = SILVER_ROCK;
        let loc = TypeId::from_int(loc as i32);
        let miner = Player {
            mining: 20,
            woodcutting: 1,
            firemaking: 1,
            tool: "bronze_pickaxe",
        };
        let mut client = arrive(engine, "silvermine", (x, z), (1, 1), &miner);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[MINING];
        let counter = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(XP_COUNTER)
            .as_int();
        assert!(!exhausted(engine, &client), "the rock starts silver");

        client.op_loc(1, x, z, loc);
        let said = run(engine, &mut client, 600, |e, c| {
            total(e, c, "silver_ore") > 0
        });
        assert_eq!(total(engine, &client, "silver_ore"), 1, "said {said:?}");
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.stats.xp[MINING] - xp, 400, "silver's 40 xp");
        assert_eq!(player.vars.get(XP_COUNTER).as_int() - counter, 4000);
        assert!(
            exhausted(engine, &client),
            "the rock is spent for this player"
        );
        assert_eq!(
            said.first().map(String::as_str),
            Some("You swing your pick at the rock.")
        );
        assert!(
            said.contains(&"You manage to mine some silver.".to_string()),
            "said {said:?}"
        );
        assert!(
            said.contains(&"You have completed the Task 'Hi Ho, Silver'!".to_string()),
            "mining it counts toward the Task; said {said:?}"
        );

        // The bare rock the player now sees has no Mine option, so a click on
        // it gives no second ore.
        client.op_loc(1, x, z, loc);
        let said = run(engine, &mut client, 20, |_, _| false);
        assert!(
            !said.contains(&"You manage to mine some silver.".to_string()),
            "said {said:?}"
        );
        assert_eq!(total(engine, &client, "silver_ore"), 1);

        // It is the player's own: another miner finds it silver.
        let other = arrive(engine, "silvermine2", (x, z), (1, 1), &miner);
        assert!(
            !exhausted(engine, &other),
            "another player's rock is silver"
        );
    });
}

#[test]
fn a_dragon_pickaxe_mines_at_mining_61() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (loc, x, z) = COPPER_ROCK;
        for (level, gets_ore) in [(60, false), (61, true)] {
            let miner = Player {
                mining: level,
                woodcutting: 1,
                firemaking: 1,
                tool: "dragon_pickaxe",
            };
            let mut client = arrive(engine, "dragonminer", (x, z), (1, 1), &miner);
            client.op_loc(1, x, z, TypeId::from_int(loc as i32));
            let ticks = if gets_ore { 600 } else { 30 };
            let said = run(engine, &mut client, ticks, |e, c| {
                total(e, c, "copper_ore") > 0
            });
            assert_eq!(
                total(engine, &client, "copper_ore"),
                i32::from(gets_ore),
                "Mining {level}; said {said:?}"
            );
        }
    });
}

#[test]
fn an_inferno_adze_mines_at_mining_41_and_firemaking_92() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (loc, x, z) = COPPER_ROCK;
        for (mining, firemaking, gets_ore) in [(41, 91, false), (40, 92, false), (41, 92, true)] {
            let miner = Player {
                mining,
                woodcutting: 1,
                firemaking,
                tool: "firedup_adze",
            };
            let mut client = arrive(engine, "adzeminer", (x, z), (1, 1), &miner);
            client.op_loc(1, x, z, TypeId::from_int(loc as i32));
            let ticks = if gets_ore { 600 } else { 30 };
            let said = run(engine, &mut client, ticks, |e, c| {
                total(e, c, "copper_ore") > 0
            });
            assert_eq!(
                total(engine, &client, "copper_ore"),
                i32::from(gets_ore),
                "Mining {mining}, Firemaking {firemaking}; said {said:?}"
            );
        }
    });
}

/// A tree that is cut falls and stays a stump for the rest of the run: each
/// chop is its own tree.
fn chop(
    engine: &mut Engine,
    name: &str,
    tree: (&str, (u16, u16)),
    levels: (u16, u16),
) -> (HarnessClient, Vec<String>) {
    let (tree_name, at) = tree;
    let tree = engine.cache.locs.get_by_debugname(tree_name).unwrap().id;
    let ty = engine.cache.locs.get_by_id(tree).expect("loc type");
    let size = (ty.width.max(1) as i32, ty.length.max(1) as i32);
    let chopper = Player {
        mining: 1,
        woodcutting: levels.0,
        firemaking: levels.1,
        tool: "firedup_adze",
    };
    let mut client = arrive(engine, name, at, size, &chopper);
    client.op_loc(1, at.0, at.1, tree);
    let said = run(engine, &mut client, 600, |e, c| {
        let player = e.harness_player(c.pid).unwrap();
        total(e, c, "logs") + total(e, c, "oak_logs") > 0 || player.stats.xp[FIREMAKING] > 0
    });
    (client, said)
}

#[test]
fn an_inferno_adze_chops_at_woodcutting_61() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (name, at, _stump) = TREE;
        let tree = engine.cache.locs.get_by_debugname(name).unwrap().id;
        let ty = engine.cache.locs.get_by_id(tree).expect("loc type");
        let size = (ty.width.max(1) as i32, ty.length.max(1) as i32);
        let chopper = Player {
            mining: 1,
            woodcutting: 60,
            firemaking: 99,
            tool: "firedup_adze",
        };
        let mut client = arrive(engine, "adzechop60", at, size, &chopper);
        client.op_loc(1, at.0, at.1, tree);
        let said = run(engine, &mut client, 30, |_, _| false);
        assert_eq!(total(engine, &client, "logs"), 0, "said {said:?}");
        assert!(
            said.contains(
                &"You do not have a hatchet which you have the woodcutting level to use."
                    .to_string()
            ),
            "Woodcutting 60 cannot use it; said {said:?}"
        );

        // At 61 with Firemaking 91 it only chops: the log, and no Firemaking xp.
        let (client, said) = chop(engine, "adzechop61", (name, at), (61, 91));
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(total(engine, &client, "logs"), 1, "said {said:?}");
        assert_eq!(player.stats.xp[FIREMAKING], 0, "no burning below 92");
        assert_eq!(player.stats.xp[WOODCUTTING], 250, "25 xp");
    });
}

/// From Firemaking 92 each log is either given or burnt, a burnt one paying
/// its Firemaking xp (60 for oak logs) and giving no log: the burn is 3 in 10,
/// so the outcome is the same sum either way; the rate is tested in
/// woodcut.rs2's labels over a thousand logs.
#[test]
fn an_inferno_adze_gives_or_burns_each_log_from_firemaking_92() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (client, said) = chop(engine, "adzechop92", ("oaktree", (3230, 3247)), (61, 92));
        let player = engine.harness_player(client.pid).unwrap();
        let logs = total(engine, &client, "oak_logs");
        assert_eq!(player.stats.xp[WOODCUTTING], 375, "37.5 xp; said {said:?}");
        if logs == 1 {
            assert_eq!(player.stats.xp[FIREMAKING], 0, "a log given; said {said:?}");
        } else {
            assert_eq!(logs, 0, "said {said:?}");
            assert_eq!(
                player.stats.xp[FIREMAKING], 600,
                "a log burnt; said {said:?}"
            );
        }
    });
}
