//! Fairy Tale II - Cure a Queen at 647 (`quests/quest_fairytale2`): Martin's second talk, the
//! Fairy Godfather's leave, Fairy Nuff in the hideout, the pickpocket, the potion of magic essence
//! and the Queen's waking (rs-majula-spec 647/quests/fairytale_part2.toml; the wiki's transcript,
//! oldid 8647872).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const HERBLORE: usize = 15;
const THIEVING: usize = 17;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// queencure_multi's bits 0-6: the quest's stage.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "queencure_multi");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 0x7f
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with Part 1 finished (`fairytale_multi` 90) and Part 2 at `stage`, the Godfather's npc at `check`.
fn login(engine: &mut Engine, name: &str, stage: i32, check: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let one = id(engine, "varp", "fairytale_multi");
    let two = id(engine, "varp", "queencure_multi");
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(one.g2(), VarValue::Int(90 | (check << 24))); // fairy_godfather_check: bits 24-25
    player.vars.set(two.g2(), VarValue::Int(stage));
    for skill in [HERBLORE, THIEVING, 19] {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
    }
    client
}

fn spawn_of(engine: &Engine, name: &str) -> (Nid, u8, u16, u16) {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn go_beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let (nid, level, x, z) = spawn_of(engine, name);
    let (sx, sz) = beside(x, level, z);
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    nid
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let nid = go_beside(engine, client, name);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

/// Uses the item in backpack slot `from` on the one in slot `to`.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (from, a): (u16, &str),
    (to, b): (u16, &str),
) {
    let a = id(engine, "obj", a);
    let b = id(engine, "obj", b);
    client.if_button_t(BACKPACK, from, a, BACKPACK, to, b);
    settle(engine, client, 4);
}

#[test]
fn martin_makes_the_hero_wait_for_the_crops() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 0, 3);
        // T: the first talk only promises the reward once the crops have grown.
        let t = talk(engine, &mut client, "martin_the_master_farmer", &[]);
        says(&t, &["I'll see you soon then."]);
        assert_eq!(stage(engine, &client), 0);
        // T: the second, too soon.
        let t = talk(engine, &mut client, "martin_the_master_farmer", &[]);
        says(&t, &["So have your vegetables grown yet?"]);
        assert_eq!(stage(engine, &client), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_godfather_gives_leave_to_use_the_fairy_rings() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 20, 1);
        let t = talk(
            engine,
            &mut client,
            "fairy_godfather_multi",
            &[
                "Where is the Fairy Queen?",
                "Where could she have been taken to?",
                "Yes, okay.",
            ],
        );
        says(&t, &["Good. Now-a yous talk-a to da co-ordinator."]);
        assert_eq!(stage(engine, &client), 30);
    });
}

#[test]
fn nuff_explains_and_sends_the_hero_for_the_secateurs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 40, 3);
        let t = talk(engine, &mut client, "fairy_nuff_multi2", &[]);
        says(&t, &["I'll just pickpocket them off of him"]);
        assert_eq!(stage(engine, &client), 50);
    });
}

#[test]
fn nuff_takes_the_secateurs_and_explains_the_potion() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 50, 3);
        give(engine, &client, 0, "fairy_queen_secateurs2");
        let t = talk(engine, &mut client, "fairy_nuff_multi2", &[]);
        says(&t, &["It didn't work!", "a powdered Gorak's claw"]);
        assert_eq!(stage(engine, &client), 60);
        assert_eq!(held(engine, &client, "fairy_queen_secateurs2"), 0);
    });
}

#[test]
fn the_pickpocket_gives_the_secateurs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // Thieving 99 against random(99): tried until it lands. A failure throws the hero out.
        let mut client = login(engine, "fairy2_helper", 50, 2);
        for _ in 0..10 {
            let nid = go_beside(engine, &mut client, "fairy_godfather_multi");
            client.op_npc(3, nid);
            settle(engine, &mut client, 20);
            converse(engine, &mut client, &[], 60);
            if held(engine, &client, "fairy_queen_secateurs2") > 0 {
                break;
            }
        }
        assert_eq!(held(engine, &client, "fairy_queen_secateurs2"), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn a_failed_pickpocket_throws_the_hero_out_of_zanaris() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 50, 2);
        engine.harness_player_mut(client.pid).unwrap().stats.levels[THIEVING] = 0;
        let nid = go_beside(engine, &mut client, "fairy_godfather_multi");
        client.op_npc(3, nid);
        let t = converse(engine, &mut client, &[], 80);
        settle(engine, &mut client, 20);
        let t2 = converse(engine, &mut client, &[], 60);
        assert!(
            t.said("You slowly wake up in an unknown place.")
                || t2.said("You slowly wake up in an unknown place."),
            "{:?} {:?}",
            t.texts,
            t2.texts
        );
        // ^fairytale2_thrown_out_coord: level 0, 50 * 64 + 1, 49 * 64 + 33.
        let coord = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((coord.x(), coord.z()), (3201, 3169));
        assert_eq!(held(engine, &client, "fairy_queen_secateurs2"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_potion_is_made_from_a_star_flower_and_a_ground_claw() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 60, 3);
        give(engine, &client, 0, "fairytale2_flower_herbs");
        give(engine, &client, 1, "vial_water");
        use_on(
            engine,
            &mut client,
            (0, "fairytale2_flower_herbs"),
            (1, "vial_water"),
        );
        assert_eq!(held(engine, &client, "fairytale2_starflowervial"), 1);
        give(engine, &client, 2, "fairytale2_gorak_claws");
        give(engine, &client, 3, "pestle_and_mortar");
        use_on(
            engine,
            &mut client,
            (3, "pestle_and_mortar"),
            (2, "fairytale2_gorak_claws"),
        );
        assert_eq!(held(engine, &client, "fairytale2_ground_gorak_claws"), 1);
        use_on(
            engine,
            &mut client,
            (0, "fairytale2_starflowervial"),
            (1, "fairytale2_ground_gorak_claws"),
        );
        assert_eq!(held(engine, &client, "3dosemagicess"), 1);
        assert_eq!(xp(engine, &client, HERBLORE), 1300);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_queen_wakes_and_the_quest_pays() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 70, 3);
        give(engine, &client, 0, "3dosemagicess");
        // The sleeping Queen's loc in the hideout (l35_69 0 37 41).
        let (x, z) = (35 * 64 + 37, 69 * 64 + 41);
        let loc = id(engine, "loc", "fairy_queen_sleeping_multi2");
        let (sx, sz) = beside(x, 0, z);
        engine.harness_telejump(client.pid, sx, 0, sz);
        settle(engine, &mut client, 3);
        let potion = id(engine, "obj", "3dosemagicess");
        client.op_loc_t(x, z, loc, BACKPACK, 0, potion);
        let t = converse(engine, &mut client, &[], 600);
        says(&t, &["please accept this magic lamp"]);
        settle(engine, &mut client, 6);
        assert_eq!(stage(engine, &client), 90);
        assert_eq!(xp(engine, &client, HERBLORE), 35000);
        assert_eq!(xp(engine, &client, THIEVING), 25000);
        assert_eq!(held(engine, &client, "thosf_reward_lamp"), 1);
        // One dose went to the Queen.
        assert_eq!(held(engine, &client, "2dosemagicess"), 1);
        assert_eq!(held(engine, &client, "3dosemagicess"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_queen_has_no_plan_yet_after_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 90, 3);
        let t = talk(engine, &mut client, "fairy_queen_multi2", &[]);
        says(
            &t,
            &[
                "Have you managed to work out a plan yet?",
                "making our battle plans.",
            ],
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn nuffs_certificate_is_read_and_shown_to_the_chef() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 50, 3);
        let certificate = id(engine, "obj", "fairytale2_nuffs_certificate");
        // Read and Study open the cache's interfaces, 423 and 424.
        for (op, iface) in [(1, 423), (2, 424)] {
            give(engine, &client, 0, "fairytale2_nuffs_certificate");
            client.if_button(op, BACKPACK, 0, certificate);
            settle(engine, &mut client, 3);
            assert!(
                engine
                    .harness_player(client.pid)
                    .unwrap()
                    .is_interface_open(iface),
                "op {op} opens {iface}"
            );
        }
        let nid = go_beside(engine, &mut client, "fairy_chef");
        client.op_npc_t(nid, BACKPACK, 0, certificate);
        let t = converse(engine, &mut client, &[], 300);
        says(&t, &["near the mysterious ruins"]);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn a_gorak_drops_its_claw_after_the_quest_too() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy2_helper", 90, 3);
        let player = engine.harness_player_mut(client.pid).unwrap();
        for skill in [0, 2, 3] {
            player.stats.levels[skill] = 99;
            player.stats.base_levels[skill] = 99;
        }
        // Full life points before the walk up: its first kick kills a new account, before the loop below.
        life::set(player, 99 * life::SCALE);
        let nid = go_beside(engine, &mut client, "fairytale2_gorak");
        let (_, _, mut x, mut z) = spawn_of(engine, "fairytale2_gorak");
        let claws = id(engine, "obj", "fairytale2_gorak_claws");
        let mut dropped = false;
        world::calm(engine, x, z, 20);
        for tick in 0..300 {
            // A level 145 kicks hard: the player is kept alive.
            life::set(engine.harness_player_mut(client.pid).unwrap(), 99 * life::SCALE);
            if let Some(gorak) = engine.get_npc_mut(nid) {
                let at = gorak.npc.pathing.coord;
                let stats = &mut gorak.npc.stats.levels;
                if stats[NpcStat::Hitpoints as usize] > 0 {
                    // 1 life point, and defence 1 so a swing lands: the test is the death's drop.
                    (x, z) = (at.x(), at.z());
                    stats[NpcStat::Hitpoints as usize] = 1;
                    stats[NpcStat::Defence as usize] = 1;
                    if tick % 8 == 0 {
                        client.op_npc(2, nid);
                    }
                }
            }
            engine.tick();
            client.packets();
            // The claw lands where the Gorak fell.
            dropped = (x - 3..=x + 3).any(|tx| {
                (z - 3..=z + 3).any(|tz| {
                    engine.zones.zone(tx, 0, tz).is_some_and(|zone| {
                        zone.objs.iter().any(|o| o.is_at(tx, tz) && o.id() == claws)
                    })
                })
            });
            if dropped {
                break;
            }
        }
        assert!(dropped, "the Gorak leaves its claw");
        assert!(engine.script_errors.take().is_empty());
    });
}
