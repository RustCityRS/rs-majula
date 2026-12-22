//! 289's Port Sarim and Karamja at 647 (`areas/area_port_sarim`,
//! `areas/area_karamja`): every way through their npcs' Talk-to says something
//! and fails no script. Brian, Betty and the dock's three monks of Entrana are
//! spawned where void-634 has them (647's spawns had none), and 2011's Jenkins
//! is the multi-npc 748.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
#[cfg(since_647)]
use rs_test::talk::converse;
use rs_test::talk::{explore, talk_to};
use rs_util::Nid;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

/// A spawn of npc `name`: its nid, and a tile beside it that one step from
/// the npc reaches (npcs wander).
fn beside(engine: &Engine, name: &str) -> (Nid, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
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
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, nx, nz, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    nx.wrapping_add_signed(dx as i16),
                    nz.wrapping_add_signed(dz as i16),
                    y,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                nx.wrapping_add_signed(dx as i16),
                nz.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a tile beside {name} at {nx},{nz}"));
    (nid, sx, y, sz)
}

#[test]
fn port_sarim_and_karamja_npcs_answer_every_branch() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for npc in [
            "betty",
            "brian",
            "grum",
            "shipmonk",
            "shipmonk1_b",
            "shipmonk1_c",
            "cabin_boy_jenkins",
            "captain_shanks",
            "customs_officer",
            "jiminua",
        ] {
            let _ = engine.script_errors.take();
            let branches = explore(
                engine,
                |engine| {
                    engine.harness_reset();
                    let mut client: HarnessClient = engine
                        .harness_login_returning("port_sarim_visitor")
                        .expect("login");
                    for _ in 0..10 {
                        engine.cycle();
                    }
                    let (nid, x, y, z) = beside(engine, npc);
                    engine.harness_telejump(client.pid, x, y, z);
                    for _ in 0..3 {
                        engine.cycle();
                    }
                    client.packets();
                    talk_to(&mut client, nid);
                    client
                },
                24,
            );
            let errors: Vec<String> = engine
                .script_errors
                .take()
                .into_iter()
                .map(|e| format!("{e:?}"))
                .collect();
            assert!(errors.is_empty(), "{npc}: {errors:?}");
            assert!(!branches.is_empty(), "{npc}");
            for branch in &branches {
                // A box, or a game message (a members' refusal).
                assert!(
                    !branch.conversation.texts.is_empty()
                        || !branch.conversation.messages.is_empty(),
                    "{npc}, path {:?}: nothing said ({:?})",
                    branch.path,
                    branch.conversation.messages
                );
            }
        }
    });
}

/// 289's Gerrant (on 2011's npc 12261, Port Sarim), Rommik (Rimmington) and Peksa (Barbarian
/// Village) at 647: every branch of their Talk-to says something, fails no script, and one opens
/// their shop under 289's title.
#[cfg(before_742)]
#[cfg(since_647)]
#[test]
fn gerrant_rommik_and_peksa_open_their_shops() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (npc, title) in [
            ("gerrant_npc", "Gerrant's Fishy Business."),
            ("rommik", "Rommiks Crafty Supplies."),
            ("peksa", "Helmet Shop."),
        ] {
            let _ = engine.script_errors.take();
            let branches = explore(
                engine,
                |engine| {
                    engine.harness_reset();
                    let mut client: HarnessClient = engine
                        .harness_login_returning("shop_visitor")
                        .expect("login");
                    for _ in 0..10 {
                        engine.cycle();
                    }
                    let (nid, x, y, z) = beside(engine, npc);
                    engine.harness_telejump(client.pid, x, y, z);
                    for _ in 0..3 {
                        engine.cycle();
                    }
                    client.packets();
                    talk_to(&mut client, nid);
                    client
                },
                24,
            );
            let errors: Vec<String> = engine
                .script_errors
                .take()
                .into_iter()
                .map(|e| format!("{e:?}"))
                .collect();
            assert!(errors.is_empty(), "{npc}: {errors:?}");
            assert!(branches.len() >= 2, "{npc}: {} branches", branches.len());
            assert!(
                branches
                    .iter()
                    .any(|b| b.conversation.texts.iter().any(|t| t == title)),
                "{npc}: no branch opens {title:?}: {:?}",
                branches
                    .iter()
                    .map(|b| &b.conversation.texts)
                    .collect::<Vec<_>>()
            );
        }
    });
}

/// Port Sarim's three sailors take a free player to Karamja for 30 coins (2011 wiki, Musa Point
/// rev 544526, 2011-04-29: "look for the three sailors, Seaman Lorris, Seaman Thresnor, and Captain
/// Tobias. They will ask if the player wants to go to Karamja. However, it costs 30 coins to
/// sail"). Cache 786's map spawns the healthy sailors, 11703-11705 (n47_50), and the trip lands on
/// 289's tile at Musa Point.
#[cfg(since_647)]
#[test]
fn port_sarim_s_sailors_take_the_player_to_karamja() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let coins = engine.cache.objs.get_by_debugname("coins").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for npc in [
            "captain_tobias_11703",
            "seaman_lorris_11704",
            "seaman_thresnor_11705",
        ] {
            engine.harness_reset();
            let mut client: HarnessClient = engine
                .harness_login_returning("sailor_passenger")
                .expect("login");
            for _ in 0..10 {
                engine.cycle();
            }
            let purse = |engine: &mut Engine, client: &HarnessClient| {
                engine
                    .harness_player_mut(client.pid)
                    .unwrap()
                    .invs
                    .get_mut(&inv)
                    .unwrap()
                    .total(coins)
            };
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&inv)
                .unwrap()
                .set(0, coins, 30);
            let (nid, x, y, z) = beside(engine, npc);
            engine.harness_telejump(client.pid, x, y, z);
            for _ in 0..3 {
                engine.cycle();
            }
            client.packets();
            let _ = engine.script_errors.take();

            talk_to(&mut client, nid);
            let talk = converse(engine, &mut client, &["Yes please."], 40);
            assert!(
                talk.texts
                    .iter()
                    .any(|t| t == "Do you want to go on a trip to Karamja?"),
                "{npc}: {:?}",
                talk.texts
            );
            // Talk-to in 2011-02-27's recording (YouTube wRuNyfSJLG0, 0:54-0:58) asks, shows the
            // fare in a box of its own, and then says the one chat line "You pay 30 coins and
            // board the ship." (the same line in GTgKzVezVDo, 2011-04-26, and s5Bgc0pKRDc,
            // 2011-05-16).
            assert!(
                talk.texts
                    .iter()
                    .any(|t| t == "The trip will cost you 30 coins."),
                "{npc}: {:?}",
                talk.texts
            );
            assert!(
                talk.messages
                    .iter()
                    .any(|m| m == "You pay 30 coins and board the ship."),
                "{npc}: {:?}",
                talk.messages
            );
            assert!(
                !talk
                    .messages
                    .iter()
                    .any(|m| m == "You pay the 30 coins..." || m == "and board the ship."),
                "{npc}: 289's two-line message: {:?}",
                talk.messages
            );
            // The voyage: 289's set_sail waits 7 ticks before the landing.
            for _ in 0..12 {
                engine.cycle();
                client.packets();
            }
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert_eq!((c.x(), c.z()), (2956, 3143), "{npc}: at Musa Point");
            assert_eq!(purse(engine, &client), 0, "{npc}: the 30-coin fare");
            let errors = engine.script_errors.take();
            assert!(errors.is_empty(), "{npc}: {errors:?}");
        }
    });
}

/// Pay-fare (op3) on the three sailors. After Pirate's Treasure it takes the 30 coins at once
/// ("Ability to use the payfare option to go to and from Karamja", 2011 wiki, Pirate's Treasure
/// rev 547320, 2011-04-17; "travel without any additional dialogue", Port Sarim rev 547782,
/// 2011-05-21). Before it, the recordings show one box, "The trip to Karamja will cost you 30
/// coins.", then "Yes please." / "No, thank you." (YouTube s5Bgc0pKRDc 2011-05-16 1:22, and
/// GTgKzVezVDo 2011-04-26 1:49). A purse under 30 coins keeps the player on the dock.
#[cfg(since_647)]
#[test]
fn pay_fare_asks_before_pirate_s_treasure_and_skips_it_after() {
    use rs_pack::cache::VarValue;
    const FARE_BOX: &str = "The trip to Karamja will cost you 30 coins.";
    const SHORT: &str = "Oh dear, I don't actually seem to have enough money.";
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let coins = engine.cache.objs.get_by_debugname("coins").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let hunt = engine.cache.varps.get_by_debugname("hunt").unwrap().id;
        // (quest state, coins held, options clicked, whether the fare box shows, whether the boat sails)
        let cases: [(i32, u32, &[&str], bool, bool); 6] = [
            (4, 30, &[], false, true),
            (3, 30, &["Yes please."], true, true),
            (0, 30, &["Yes please."], true, true),
            (3, 30, &["No, thank you."], true, false),
            (3, 29, &["Yes please."], true, false),
            (4, 29, &[], false, false),
        ];
        for (quest, purse, choices, boxed, sails) in cases {
            for npc in [
                "captain_tobias_11703",
                "seaman_lorris_11704",
                "seaman_thresnor_11705",
            ] {
                engine.harness_reset();
                let mut client: HarnessClient = engine
                    .harness_login_returning("sailor_fare_payer")
                    .expect("login");
                for _ in 0..10 {
                    engine.cycle();
                }
                let player = engine.harness_player_mut(client.pid).unwrap();
                player.vars.set(hunt.g2(), VarValue::Int(quest));
                player.invs.get_mut(&inv).unwrap().set(0, coins, purse);
                let (nid, x, y, z) = beside(engine, npc);
                engine.harness_telejump(client.pid, x, y, z);
                for _ in 0..3 {
                    engine.cycle();
                }
                client.packets();
                let _ = engine.script_errors.take();

                client.op_npc(3, nid);
                let talk = converse(engine, &mut client, choices, 40);
                let label = format!("{npc} (quest {quest}, {purse} coins, {choices:?})");
                assert!(
                    !talk.said("Do you want to go on a trip"),
                    "{label}: Pay-fare never asks the Talk-to question: {:?}",
                    talk.texts
                );
                assert_eq!(talk.said(FARE_BOX), boxed, "{label}: {:?}", talk.texts);
                assert!(
                    !talk
                        .messages
                        .iter()
                        .any(|m| m == "Nothing interesting happens."),
                    "{label}: Pay-fare has a script: {:?}",
                    talk.messages
                );
                for _ in 0..12 {
                    engine.cycle();
                    client.packets();
                }
                let player = engine.harness_player(client.pid).unwrap();
                let c = player.pathing.coord;
                let left = player.invs.get(&inv).unwrap().total(coins);
                if sails {
                    assert_eq!((c.x(), c.z()), (2956, 3143), "{label}: at Musa Point");
                    assert_eq!(left, 0, "{label}: the 30-coin fare");
                    assert!(
                        talk.messages
                            .iter()
                            .any(|m| m == "You pay 30 coins and board the ship."),
                        "{label}: {:?}",
                        talk.messages
                    );
                } else {
                    // The player may follow a wandering sailor along the dock while the
                    // dialogue runs, so the check is the side of the sea, not the tile.
                    assert!(
                        c.x() >= 3000 && c.x().abs_diff(x) <= 8 && c.z().abs_diff(z) <= 8,
                        "{label}: stays on the dock, at {},{}",
                        c.x(),
                        c.z()
                    );
                    assert_eq!(left, purse, "{label}: keeps the coins");
                    assert_eq!(talk.said(SHORT), purse < 30, "{label}: {:?}", talk.texts);
                }
                let errors = engine.script_errors.take();
                assert!(errors.is_empty(), "{label}: {errors:?}");
            }
        }
    });
}

/// The customs officer at Musa Point can be reached from the ship and sails the player back to
/// Port Sarim. Cache 786's npc spawn (n46_49, "1 9 11: customs_officer") is at level 1 on a tile
/// whose level-1 flag is the bridge flag (m46_49, "1 9 11: ... f10"), which is the pier at level
/// 0, (2953,3147), where 289's own spawn stands too (0 9 11). The s5Bgc0pKRDc recording
/// (2011-05-16, 1:49-1:58) shows the player cross the gangplank to the pier with the officer
/// standing on it. The player lands on the ship's deck (2956,3143, level 1) and crosses the
/// gangplank down to level 0.
#[cfg(since_647)]
#[test]
fn the_customs_officer_at_musa_point_sails_the_player_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let coins = engine.cache.objs.get_by_debugname("coins").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let plank = engine
            .cache
            .locs
            .get_by_debugname("sarimshipplank_off")
            .expect("loc.pack names sarimshipplank_off")
            .id;
        engine.harness_reset();
        let mut client: HarnessClient = engine
            .harness_login_returning("customs_passenger")
            .expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, coins, 30);
        let (nid, _, level, _) = beside(engine, "customs_officer");
        assert_eq!(level, 0, "the officer stands on the pier, not above it");

        // Where the Port Sarim sailors' trip lands the player: the ship's deck, level 1.
        engine.harness_telejump(client.pid, 2956, 1, 3143);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        let _ = engine.script_errors.take();

        client.op_loc(1, 2956, 3144, plank);
        for _ in 0..8 {
            engine.cycle();
            client.packets();
        }
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.y(), c.z()), (2956, 0, 3146), "down the gangplank");

        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Can I journey on this ship?",
                "Search away, I have nothing to hide.",
                "Ok.",
            ],
            80,
        );
        assert!(talk.said("Can I help you?"), "{:?}", talk.texts);
        assert!(
            talk.messages
                .iter()
                .any(|m| m == "You pay 30 coins and board the ship."),
            "{:?} {:?}",
            talk.texts,
            talk.messages
        );
        for _ in 0..12 {
            engine.cycle();
            client.packets();
        }
        let player = engine.harness_player(client.pid).unwrap();
        let c = player.pathing.coord;
        assert_eq!((c.x(), c.z()), (3032, 3217), "back in Port Sarim");
        assert_eq!(player.invs.get(&inv).unwrap().total(coins), 0, "the fare");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}
