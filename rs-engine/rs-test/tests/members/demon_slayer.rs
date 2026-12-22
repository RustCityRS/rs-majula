//! Demon Slayer at 647 (`quests/quest_demon`, `areas/area_varrock`,
//! `areas/area_draynor`): 289's quest as 2011's rework. Gypsy Aris starts it
//! for a coin and deals the player's own incantation; Captain Rovin, Traiborn
//! (25 bones) and the palace drain give the three keys; Sir Prysin opens
//! Silverlight's case; Delrith, summoned in the stone circle, is banished with
//! the incantation.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
#[cfg(since_647)]
use rs_test::talk::explore;
use rs_test::talk::{converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

/// Wally's story and Delrith's summoning are 2011's cutscenes where 647's content plays them
/// (gypsy.rs2, delrith.rs2); 742's port and 530 have main's plain versions.
const CUTSCENES: bool = cfg!(all(since_647, before_742));
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

/// The palace kitchen's drain (loc_31759) and the key's spot in the sewer
/// below (loc_17431), from 647's maps.
const DRAIN: (u16, u16, u16) = (31759, 3225, 3496);
const SEWER_KEY: (u16, u16, u16) = (17431, 3225, 9897);
/// Inside the stone circle, west of the stone table.
const CIRCLE: (u16, u16) = (3224, 3369);

/// Varp 222 (289's demonstart), as cache 786 splits it.
#[derive(Clone, Copy, Default)]
struct Demon {
    stage: i32,
    /// The places of Aber, Camerinthum, Carlem, Gabindo and Purchai.
    words: [i32; 5],
    silverlight: i32,
    drain: i32,
    summoned: i32,
    case: i32,
}

impl Demon {
    fn stage(stage: i32) -> Self {
        Demon {
            stage,
            ..Default::default()
        }
    }

    fn pack(self) -> i32 {
        let mut v = self.stage;
        for (i, w) in self.words.iter().enumerate() {
            v |= w << (5 + 3 * i);
        }
        v | self.silverlight << 20 | self.drain << 21 | self.summoned << 23 | self.case << 27
    }

    fn unpack(v: i32) -> Self {
        let mut words = [0; 5];
        for (i, w) in words.iter_mut().enumerate() {
            *w = (v >> (5 + 3 * i)) & 7;
        }
        Demon {
            stage: v & 0x1F,
            words,
            silverlight: (v >> 20) & 1,
            drain: (v >> 21) & 3,
            summoned: (v >> 23) & 1,
            case: (v >> 27) & 3,
        }
    }
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("obj.pack names {name}"))
        .id
}

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("varp.pack names {name}"))
        .id
        .g2()
}

fn npc_type(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id
}

/// A spawn of npc `name`: its nid, and a tile beside it that one step from
/// the npc reaches, so no wall stands between (npcs wander).
fn beside(engine: &Engine, name: &str) -> (Nid, u16, u8, u16) {
    let id = npc_type(engine, name);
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

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.cycle();
        client.packets();
    }
}

/// Logs in at (x, level, z) with Demon Slayer at `demon`, %demon_slayer_bones
/// at `bones` and `items` in the backpack.
fn login(
    engine: &mut Engine,
    name: &str,
    (x, level, z): (u16, u8, u16),
    demon: Demon,
    bones: i32,
    items: &[(&str, i32)],
) -> HarnessClient {
    let (quest, owed) = (
        varp(engine, "demonstart"),
        varp(engine, "demon_slayer_bones"),
    );
    let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let items: Vec<(TypeId, i32)> = items.iter().map(|&(n, c)| (obj(engine, n), c)).collect();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    engine.harness_telejump(client.pid, x, level, z);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(quest, VarValue::Int(demon.pack()));
    player.vars.set(owed, VarValue::Int(bones));
    let pack = player.invs.get_mut(&backpack).unwrap();
    for (slot, &(o, n)) in items.iter().enumerate() {
        pack.set(slot as u16, o, n as u32);
    }
    ticks(engine, &mut client, 3);
    client
}

/// Logs in beside `npc` and talks to it.
fn visit(
    engine: &mut Engine,
    npc: &str,
    demon: Demon,
    bones: i32,
    items: &[(&str, i32)],
) -> HarnessClient {
    let (nid, x, y, z) = beside(engine, npc);
    let mut client = login(engine, "demon_visitor", (x, y, z), demon, bones, items);
    talk_to(&mut client, nid);
    client
}

fn demon(engine: &Engine, client: &HarnessClient) -> Demon {
    let quest = varp(engine, "demonstart");
    Demon::unpack(
        engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(quest)
            .as_int(),
    )
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> i32 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let o = obj(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(o) as i32)
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

/// An npc, the quest's state, %demon_slayer_bones and the backpack.
#[cfg(since_647)]
type Case = (&'static str, Demon, i32, &'static [(&'static str, i32)]);

/// Each npc at each step of the quest says something down every branch, and
/// fails no script: case `nth` of `npc`'s `of`. One test per case, so the
/// cases run in parallel; `of` makes sure a new case gets its test.
#[cfg(since_647)]
fn answers_every_branch(only: &'static str, nth: usize, of: usize) {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(move |engine| {
        let with_words = |stage| Demon {
            stage,
            words: [1, 2, 3, 4, 5],
            ..Default::default()
        };
        let cases: &[Case] = &[
            ("gypsy_aris_9362", Demon::stage(0), 0, &[("coins", 10)]),
            ("gypsy_aris_9362", Demon::stage(0), 0, &[]),
            ("gypsy_aris_9362", with_words(1), 0, &[]),
            ("gypsy_aris_9362", with_words(3), 0, &[]),
            // 2011's palace Sir Prysin is the multi-npc 9359.
            ("npc_9359", Demon::stage(0), 0, &[]),
            ("npc_9359", Demon::stage(1), 0, &[]),
            ("npc_9359", Demon::stage(2), 0, &[]),
            ("npc_9359", Demon::stage(2), 0, &[("silverlight_key_2", 1)]),
            (
                "npc_9359",
                Demon {
                    silverlight: 1,
                    ..Demon::stage(2)
                },
                0,
                &[("silverlight", 1)],
            ),
            (
                "npc_9359",
                Demon {
                    silverlight: 1,
                    ..Demon::stage(2)
                },
                0,
                &[],
            ),
            ("npc_9359", Demon::stage(3), 0, &[]),
            ("captain_rovin", Demon::stage(0), 0, &[]),
            ("captain_rovin", Demon::stage(2), 0, &[]),
            (
                "captain_rovin",
                Demon::stage(2),
                0,
                &[("silverlight_key_2", 1)],
            ),
            ("captain_rovin", Demon::stage(3), 0, &[]),
            ("traiborn", Demon::stage(0), 0, &[]),
            ("traiborn", Demon::stage(2), 0, &[]),
            ("traiborn", Demon::stage(2), 25, &[]),
            ("traiborn", Demon::stage(2), 25, &[("bones", 3)]),
            ("traiborn", Demon::stage(2), -1, &[]),
            ("traiborn", Demon::stage(2), -1, &[("silverlight_key_1", 1)]),
        ];
        let mine: Vec<&Case> = cases.iter().filter(|case| case.0 == only).collect();
        assert_eq!(mine.len(), of, "{only}'s cases: give each its own test");
        {
            let &(npc, at, bones, items) = mine[nth];
            let _ = engine.script_errors.take();
            let branches = explore(engine, |engine| visit(engine, npc, at, bones, items), 40);
            no_script_errors(engine, &format!("{npc} at stage {}", at.stage));
            assert!(!branches.is_empty(), "{npc}");
            for branch in &branches {
                assert!(
                    !branch.conversation.texts.is_empty(),
                    "{npc} at stage {}, path {:?}: nothing said ({:?})",
                    at.stage,
                    branch.path,
                    branch.conversation.messages
                );
            }
        }
    });
}

/// One test per case of [`answers_every_branch`].
#[cfg(since_647)]
macro_rules! every_branch_tests {
    ($($name:ident => $npc:literal, $nth:literal of $of:literal;)*) => {$(
        #[cfg(since_647)]
        #[test]
        fn $name() {
            answers_every_branch($npc, $nth, $of);
        }
    )*};
}

#[cfg(since_647)]
every_branch_tests! {
    gypsy_aris_answers_every_branch_1 => "gypsy_aris_9362", 0 of 4;
    gypsy_aris_answers_every_branch_2 => "gypsy_aris_9362", 1 of 4;
    gypsy_aris_answers_every_branch_3 => "gypsy_aris_9362", 2 of 4;
    gypsy_aris_answers_every_branch_4 => "gypsy_aris_9362", 3 of 4;
    sir_prysin_answers_every_branch_1 => "npc_9359", 0 of 7;
    sir_prysin_answers_every_branch_2 => "npc_9359", 1 of 7;
    sir_prysin_answers_every_branch_3 => "npc_9359", 2 of 7;
    sir_prysin_answers_every_branch_4 => "npc_9359", 3 of 7;
    sir_prysin_answers_every_branch_5 => "npc_9359", 4 of 7;
    sir_prysin_answers_every_branch_6 => "npc_9359", 5 of 7;
    sir_prysin_answers_every_branch_7 => "npc_9359", 6 of 7;
    captain_rovin_answers_every_branch_1 => "captain_rovin", 0 of 4;
    captain_rovin_answers_every_branch_2 => "captain_rovin", 1 of 4;
    captain_rovin_answers_every_branch_3 => "captain_rovin", 2 of 4;
    captain_rovin_answers_every_branch_4 => "captain_rovin", 3 of 4;
    traiborn_answers_every_branch_1 => "traiborn", 0 of 6;
    traiborn_answers_every_branch_2 => "traiborn", 1 of 6;
    traiborn_answers_every_branch_3 => "traiborn", 2 of 6;
    traiborn_answers_every_branch_4 => "traiborn", 3 of 6;
    traiborn_answers_every_branch_5 => "traiborn", 4 of 6;
    traiborn_answers_every_branch_6 => "traiborn", 5 of 6;
}

/// For a coin the gypsy tells the fortune and Wally's story, which deals the
/// player's incantation (the five words, each in its own place) and starts the
/// quest; she then recites the same incantation.
#[cfg(since_647)]
#[test]
fn gypsy_aris_deals_the_incantation_and_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let mut client = visit(
            engine,
            "gypsy_aris_9362",
            Demon::stage(0),
            0,
            &[("coins", 10)],
        );
        // Wally's story is a cutscene only where 647's gypsy plays it (the 742 port is
        // still main's, and 530 has no 2011 content): there, main's plain talk.
        let talk = if CUTSCENES {
            let tent = engine.harness_player(client.pid).unwrap().pathing.coord;
            let mut talk = converse(
                engine,
                &mut client,
                &[
                    "Okay, here you go.",
                    "How am I meant to fight",
                    "So, how did Wally kill Delrith?",
                ],
                600,
            );
            // 2011 (2011-04-20 recording, bHxrbaUN3AI, 103s-135s): Wally's story is a cutscene in
            // a copy of the stone circle, with fades and a line under which he runs in: the talk
            // picks up again after each gap; her menu, when it is back, is answered in the round
            // that meets it (its options are read as the box opens).
            let after = ["What is the magical incantation?", "Okay, thanks."];
            let mut unanswered = None;
            let mut away = false;
            for round in 0..8 {
                let Some(player) = engine.harness_player(client.pid) else {
                    panic!(
                        "the player left the game in round {round}: {:?} {:?}",
                        &talk.texts[talk.texts.len().saturating_sub(10)..],
                        engine.script_errors.take()
                    );
                };
                let at = player.pathing.coord;
                away |= at.x().abs_diff(tent.x()) > 200 || at.z().abs_diff(tent.z()) > 200;
                let more = converse(engine, &mut client, &after, 40);
                unanswered = more.unanswered;
                talk.texts.extend(more.texts);
                if unanswered.is_some() || talk.said("Okay, thanks.") {
                    break;
                }
            }
            assert!(away, "the story is told in a copy of the circle");
            for line in [
                "Wally managed to arrive at the stone circle",
                "Die, foul demon!",
                "Now, what was that incantation again?",
                "I am the greatest demon slayer EVER!",
                "By reciting the correct magical incantation",
                "Delrith will come forth from the stone circle again.",
            ] {
                assert!(talk.said(line), "2011 has {line:?}; {:?}", talk.texts);
            }
            let back = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert_eq!(
                (back.x(), back.z()),
                (tent.x(), tent.z()),
                "back in the tent"
            );
            assert_eq!(unanswered, None, "{:?}", talk.texts);
            talk
        } else {
            let talk = converse(
                engine,
                &mut client,
                &[
                    "Okay, here you go.",
                    "How am I meant to fight",
                    "So, how did Wally kill Delrith?",
                    "What is the magical incantation?",
                    "Ok thanks.",
                ],
                600,
            );
            assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
            talk
        };
        no_script_errors(engine, "the gypsy");
        let at = demon(engine, &client);
        assert_eq!(at.stage, 1, "the quest is started");
        assert_eq!(
            total(engine, &client, "inv", "coins"),
            9,
            "one coin for the fortune"
        );
        let mut places = at.words;
        places.sort();
        assert_eq!(places, [1, 2, 3, 4, 5], "each word has its own place");
        let names = ["Aber", "Camerinthum", "Carlem", "Gabindo", "Purchai"];
        let mut order = [""; 5];
        for (i, &p) in at.words.iter().enumerate() {
            order[p as usize - 1] = names[i];
        }
        let recited = format!(
            "it goes... {}... {}... {}... {}... {}.",
            order[0], order[1], order[2], order[3], order[4]
        );
        assert!(talk.said(&recited), "{recited} in {:?}", talk.texts);
    });
}

/// Rovin gives his key once told Sir Prysin's key went down a drain.
#[test]
fn captain_rovin_gives_his_key() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let mut client = visit(engine, "captain_rovin", Demon::stage(2), 0, &[]);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Yes, I know, but this is important.",
                "There's a demon",
                "Yes, very.",
                "They're not going to fight",
                "Sir Prysin said",
                "Why did he give you",
            ],
            400,
        );
        assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
        no_script_errors(engine, "Rovin");
        assert_eq!(total(engine, &client, "inv", "silverlight_key_2"), 1);
    });
}

/// Traiborn wants 25 sets of bones, takes what the player has and opens his
/// closet once he has them all.
#[test]
fn traiborn_takes_25_bones_for_his_key() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let owed = varp(engine, "demon_slayer_bones");
        let _ = engine.script_errors.take();
        let mut client = visit(engine, "traiborn", Demon::stage(2), 0, &[]);
        let talk = converse(
            engine,
            &mut client,
            &[
                "I need to get a key",
                "Well, have you got any keys",
                "I'll help get the bones",
            ],
            400,
        );
        assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
        let bones = |engine: &Engine, client: &HarnessClient| {
            engine
                .harness_player(client.pid)
                .unwrap()
                .vars
                .get(owed)
                .as_int()
        };
        assert_eq!(bones(engine, &client), 25, "he wants 25");

        let mut client = visit(engine, "traiborn", Demon::stage(2), 25, &[("bones", 10)]);
        let talk = converse(engine, &mut client, &[], 400);
        assert!(
            talk.said("You give Traiborn 10 sets of bones."),
            "{:?}",
            talk.texts
        );
        assert!(talk.said("I still need 15 more."), "{:?}", talk.texts);
        assert_eq!(bones(engine, &client), 15);
        assert_eq!(total(engine, &client, "inv", "bones"), 0);

        let mut client = visit(engine, "traiborn", Demon::stage(2), 15, &[("bones", 20)]);
        let talk = converse(engine, &mut client, &[], 400);
        no_script_errors(engine, "Traiborn");
        assert!(
            talk.said("Hurrah! That's all 25 sets of bones."),
            "{:?}",
            talk.texts
        );
        assert_eq!(
            total(engine, &client, "inv", "bones"),
            5,
            "he takes only 15"
        );
        assert_eq!(total(engine, &client, "inv", "silverlight_key_1"), 1);
        assert_eq!(bones(engine, &client), -1, "all given");
    });
}

/// Water down the palace drain washes Sir Prysin's key into the sewer, where
/// it is taken; the drain is then empty.
#[test]
fn water_washes_the_drain_key_into_the_sewer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let bucket = obj(engine, "bucket_water");
        let mut client = login(
            engine,
            "drain_washer",
            (DRAIN.1 + 1, 0, DRAIN.2),
            Demon::stage(2),
            0,
            &[("bucket_water", 1)],
        );
        client.op_loc_t(
            DRAIN.1,
            DRAIN.2,
            TypeId::from_int(DRAIN.0 as i32),
            BACKPACK,
            0,
            bucket,
        );
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("washed the key down into the sewer"),
            "{:?}",
            talk.texts
        );
        assert_eq!(demon(engine, &client).drain, 1, "the key is in the sewer");
        assert_eq!(
            total(engine, &client, "inv", "bucket_empty"),
            1,
            "the bucket is emptied"
        );

        engine.harness_telejump(client.pid, SEWER_KEY.1 + 1, 0, SEWER_KEY.2);
        ticks(engine, &mut client, 3);
        client.op_loc(
            1,
            SEWER_KEY.1,
            SEWER_KEY.2,
            TypeId::from_int(SEWER_KEY.0 as i32),
        );
        let talk = converse(engine, &mut client, &[], 60);
        no_script_errors(engine, "the drain");
        assert!(
            talk.said("You pick up an old, rusty key."),
            "{:?}",
            talk.texts
        );
        assert_eq!(total(engine, &client, "inv", "silverlight_key_3"), 1);
        assert_eq!(demon(engine, &client).drain, 2, "mud where the key lay");
    });
}

/// With the three keys Sir Prysin opens the case and hands Silverlight over.
#[cfg(since_647)]
#[test]
fn sir_prysin_hands_over_silverlight_for_the_three_keys() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let keys = [
            "silverlight_key_1",
            "silverlight_key_2",
            "silverlight_key_3",
        ];
        let mut client = visit(
            engine,
            "npc_9359",
            Demon::stage(2),
            -1,
            &[(keys[0], 1), (keys[1], 1), (keys[2], 1)],
        );
        // The handover runs some 20 ticks between chat boxes: one converse per
        // stretch of talk.
        let mut talk = converse(engine, &mut client, &[], 400);
        talk.texts
            .extend(converse(engine, &mut client, &[], 400).texts);
        no_script_errors(engine, "Sir Prysin");
        assert!(
            // 647 follows the 2011 recordings (#206); 530 and the 742 port keep main's line.
            talk.said(if CUTSCENES {
                "Sir Prysin hands you a shiny sword."
            } else {
                "Sir Prysin hands you a very shiny sword."
            }),
            "{:?}",
            talk.texts
        );
        assert!(
            talk.texts.iter().any(|t| t == "Sir Prysin")
                && !talk.texts.iter().any(|t| t == "npc_9359"),
            "the multi-npc is named as the type it shows: {:?}",
            talk.texts
        );
        assert_eq!(total(engine, &client, "inv", "silverlight"), 1);
        for key in keys {
            assert_eq!(total(engine, &client, "inv", key), 0, "{key} is taken");
        }
        let at = demon(engine, &client);
        assert_eq!(
            (at.silverlight, at.case),
            (1, 2),
            "Silverlight had, its case empty"
        );
    });
}

/// Walking into the stone circle with Silverlight summons Delrith; beaten, he
/// is weakened; a wrong incantation revives him, and the player's own banishes
/// him and completes the quest.
#[test]
fn delrith_is_banished_with_the_player_s_incantation() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let silverlight = obj(engine, "silverlight");
        let (delrith, weakened) = (
            npc_type(engine, "delrith"),
            npc_type(engine, "weakened_delrith"),
        );
        // Aber Camerinthum Carlem Gabindo Purchai in places 2 5 1 4 3: Carlem
        // Aber Purchai Gabindo Camerinthum.
        let at = Demon {
            stage: 2,
            words: [2, 5, 1, 4, 3],
            silverlight: 1,
            ..Default::default()
        };
        let mut client = login(
            engine,
            "demon_slayer",
            (CIRCLE.0, 0, CIRCLE.1 + 20),
            at,
            -1,
            &[],
        );
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&worn).unwrap().set(3, silverlight, 1);
        for skill in [0, 1, 2, 3] {
            player.stats.levels[skill] = 99;
            player.stats.base_levels[skill] = 99;
            // Level 99's xp, in tenths.
            player.stats.xp[skill] = 130_344_310;
        }
        life::set(player, 99 * life::SCALE);
        // Past 289's "under attack" window.
        ticks(engine, &mut client, 12);

        let find = |engine: &Engine, ty: u16| {
            engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .find(|n| n.npc.uid.id() == TypeId::new(ty))
                .map(|n| n.npc.uid.nid())
        };
        assert_eq!(
            find(engine, delrith.g2()),
            None,
            "no Delrith before the circle"
        );
        engine.harness_telejump(client.pid, CIRCLE.0, 0, CIRCLE.1);
        // The summoning is a cutscene, with the wizards to fight first, only where 647's
        // delrith.rs2 plays it; elsewhere main's: Delrith rises in the world's circle.
        let copy = if CUTSCENES {
            // 2011 (2011-04-20 recording, bHxrbaUN3AI, 516s-536s): a fade, the player's own copy
            // of the circle, and the summoning played out before the fight.
            let mut cut = converse(engine, &mut client, &[], 150);
            // The spell's box has no continue and Delrith takes ten ticks to rise: the talk
            // picks up again after it.
            let rest = converse(engine, &mut client, &[], 60);
            cut.texts.extend(rest.texts);
            no_script_errors(engine, "the summoning");
            assert_eq!(cut.unanswered, None, "{:?}", cut.texts);
            for line in [
                "Arise, O Mighty Delrith! Bring destruction to this soft, weak city!",
                "Arise, Delrith!",
                "The wizards cast an evil spell.",
                "Ha ha ha! At last you are free, my demonic brother!",
                "Who's that?",
                "Noo! Not Silverlight! Delrith is not ready yet!",
                "I've got to get out of here.",
            ] {
                assert!(cut.said(line), "2011 has {line:?}; {:?}", cut.texts);
            }
            let copy = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert!(
                copy.x().abs_diff(CIRCLE.0) > 200 || copy.z().abs_diff(CIRCLE.1) > 200,
                "the player is in a copy of the circle, not at {},{}",
                copy.x(),
                copy.z()
            );
            for name in [
                "denath_4663",
                "dark_wizard_8871",
                "dark_wizard_8872",
                "dark_wizard_8873",
            ] {
                let ty = npc_type(engine, name);
                let near = engine.npc_list.npcs.iter().flatten().any(|n| {
                    let c = n.npc.pathing.coord;
                    n.npc.uid.id() == ty
                        && c.x().abs_diff(copy.x()) < 20
                        && c.z().abs_diff(copy.z()) < 20
                });
                assert!(near, "{name} stands in the copy");
            }
            Some(copy)
        } else {
            ticks(engine, &mut client, 6);
            None
        };
        let nid = find(engine, delrith.g2()).expect("Delrith rises");
        assert_eq!(demon(engine, &client).summoned, 1, "the table is shattered");
        if let Some(copy) = copy {
            // The wizards fight first (the recording, 537s on). This case is Delrith's: each
            // wizard falls to one swing (1 life point, defence 1).
            for name in ["dark_wizard_8871", "dark_wizard_8872", "dark_wizard_8873"] {
                let ty = npc_type(engine, name);
                let near = |engine: &Engine| {
                    engine.npc_list.npcs.iter().flatten().find_map(|n| {
                        let c = n.npc.pathing.coord;
                        (n.npc.uid.id() == ty
                            && c.x().abs_diff(copy.x()) < 20
                            && c.z().abs_diff(copy.z()) < 20)
                            .then(|| n.npc.uid.nid())
                    })
                };
                for tick in 0..120 {
                    let Some(wizard) = near(engine) else {
                        break;
                    };
                    let stats = &mut engine.get_npc_mut(wizard).unwrap().npc.stats.levels;
                    stats[NpcStat::Hitpoints as usize] = 1;
                    stats[NpcStat::Defence as usize] = 1;
                    if tick % 6 == 0 {
                        client.op_npc(2, wizard);
                    }
                    engine.cycle();
                    client.packets();
                }
                assert_eq!(near(engine), None, "{name} is beaten");
            }
            // Past the "under attack" window the wizards left.
            ticks(engine, &mut client, 12);
        }

        // 1 life point and defence 1, so the first swing that lands weakens him: the test is the
        // weakening's trigger, not the fight's dice (a full run once died to him first, "Oh
        // dear, you are dead!", with him on 23 life points).
        let stats = &mut engine.get_npc_mut(nid).unwrap().npc.stats.levels;
        stats[NpcStat::Hitpoints as usize] = 1;
        stats[NpcStat::Defence as usize] = 1;

        let fight = |engine: &mut Engine, client: &mut HarnessClient, nid: Nid, which: &str| {
            client.op_npc(2, nid);
            let mut said = Vec::new();
            for tick in 0..300 {
                // The engine drops a client silent for 100 ticks.
                if tick % 20 == 0 {
                    client.send(ClientProt::NoTimeout, &[]);
                }
                engine.cycle();
                said.extend(HarnessClient::game_messages(&client.packets()));
                if find(engine, weakened.g2()).is_some() {
                    return;
                }
            }
            let errors = engine.script_errors.take();
            let hp = engine
                .get_npc(nid)
                .map(|n| n.npc.stats.levels[NpcStat::Hitpoints as usize]);
            let at = engine.harness_player(client.pid).unwrap().pathing.coord;
            panic!(
                "{which}: Delrith is not weakened in 300 ticks (life points {hp:?}, player at {},{}): {said:?} {errors:?}",
                at.x(),
                at.z()
            );
        };
        fight(engine, &mut client, nid, "the first fight");
        no_script_errors(engine, "the fight");

        if CUTSCENES {
            // No 2011 source gives Weakened Delrith a time limit (289's 100 ticks is OSRS's, per
            // its script), and in the player's copy an npc added to it despawns when the
            // morph's time is up: a Banish dialogue running past it lost Delrith and the answer
            // (the play-test of 2026-12-03). He stays weakened until he is banished or revived.
            for tick in 0..130 {
                if tick % 20 == 0 {
                    client.send(ClientProt::NoTimeout, &[]);
                }
                engine.cycle();
                client.packets();
            }
            no_script_errors(engine, "waiting on Weakened Delrith");
            assert!(
                find(engine, weakened.g2()).is_some(),
                "Weakened Delrith is still there after 130 ticks"
            );
        }
        talk_to(&mut client, find(engine, weakened.g2()).unwrap());
        let wrong = ["Aber", "Carlem", "Purchai", "Gabindo", "Camerinthum"];
        let talk = converse(engine, &mut client, &wrong, 200);
        assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
        assert!(
            talk.said("That was the wrong incantation."),
            "{:?}",
            talk.texts
        );
        let nid = find(engine, delrith.g2()).expect("Delrith revives");
        assert_eq!(demon(engine, &client).stage, 2);

        // 1 life point and defence 1, so the first swing that lands weakens him: the test is the
        // weakening's trigger, not the fight's dice (as in the first fight).
        let stats = &mut engine.get_npc_mut(nid).unwrap().npc.stats.levels;
        stats[NpcStat::Hitpoints as usize] = 1;
        stats[NpcStat::Defence as usize] = 1;

        fight(
            engine,
            &mut client,
            nid,
            "the fight after the wrong incantation",
        );
        talk_to(&mut client, find(engine, weakened.g2()).unwrap());
        let right = ["Carlem", "Aber", "Purchai", "Gabindo", "Camerinthum"];
        let talk = converse(engine, &mut client, &right, 300);
        no_script_errors(engine, "the banishing");
        assert!(
            talk.said("Delrith is sucked into the vortex..."),
            "{:?}",
            talk.texts
        );
        if CUTSCENES {
            // The 2011-04-20 recording (bHxrbaUN3AI, 556s-585s; frames at 30 fps).
            let sets = settexts(&talk.packets);
            let on = |iface: u32, text: &str| {
                sets.iter()
                    .any(|(com, t)| com >> 16 == iface && t.as_str() == text)
            };
            // 556s: the question, with a comma, in a player's box with its continue (chat1: 64).
            assert!(
                on(64, "Now, what was that incantation again?"),
                "{:?}",
                talk.texts
            );
            // 559s: the list's header is "Select a word:", not "Select an Option" (multi5: 234).
            assert!(on(234, "Select a word:"), "{:?}", talk.texts);
            assert!(!on(234, "Select an Option"), "{:?}", talk.texts);
            // 569s-575s: each word is a player's box with no continue (chat_np1: 68) under the
            // list, which comes back by itself; none of them waits for a click (chat1: 64).
            for word in [
                "Carlem...",
                "Aber...",
                "Purchai...",
                "Gabindo...",
                "Camerinthum!",
            ] {
                assert!(
                    on(68, word),
                    "{word} is a timed player box: {:?}",
                    talk.texts
                );
                assert!(!on(64, word), "{word} has no continue: {:?}", talk.texts);
            }
            // 569s-575s: each word's box stays about two seconds (1.9 s measured at 10 fps over
            // "Aber...": 3 ticks), the vortex box through his banishing (9 s, seq 4624: 15 ticks).
            let words: Vec<usize> = talk
                .timed
                .iter()
                .filter(|(i, _)| *i == 68)
                .map(|&(_, n)| n)
                .collect();
            assert_eq!(words, [3; 5], "ticks each word's box stayed open");
            let vortex: Vec<usize> = talk
                .timed
                .iter()
                .filter(|(i, _)| *i == 215)
                .map(|&(_, n)| n)
                .collect();
            assert_eq!(vortex, [15], "ticks the vortex box stayed open");
            // 575s-585s: the vortex box has no continue either (message_np1: 215), over
            // Delrith's 9 s of banishing, and the second box is "whence", with "and back".
            assert!(
                on(215, "Delrith is sucked into the vortex..."),
                "{:?}",
                talk.texts
            );
            assert!(
                talk.said("...and back into the dark dimension from whence he came."),
                "{:?}",
                talk.texts
            );
        }
        let after = demon(engine, &client);
        assert_eq!(after.stage, 3, "the quest is complete");
        assert_eq!(after.words, [0; 5], "the incantation is forgotten");
        assert_eq!(find(engine, weakened.g2()), None, "Delrith is gone");
        let back = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(
            !CUTSCENES || (3221..=3234).contains(&back.x()) && (3363..=3376).contains(&back.z()),
            "banished, the player is back in the world's circle: {},{}",
            back.x(),
            back.z()
        );
        assert_eq!(
            total(engine, &client, "worn", "silverlight"),
            1,
            "Silverlight is kept"
        );
    });
}

/// Whether `(x, z)` is in the world's stone circle country, not in a copy of it.
#[cfg(all(since_647, before_742))]
fn in_world(x: u16, z: u16) -> bool {
    x.abs_diff(CIRCLE.0) < 100 && z.abs_diff(CIRCLE.1) < 100
}

/// Walks a player with Silverlight from the circle's west edge in at (to_x, to_z) and returns how
/// many times he crossed between the world and a copy in `ticks` ticks, the tick he first stood in
/// a copy, and where he ended.
#[cfg(all(since_647, before_742))]
fn walk_into_circle(
    engine: &mut Engine,
    client: &mut HarnessClient,
    to: (u16, u16),
    ticks: usize,
) -> (usize, Option<usize>, (u16, u16)) {
    client.move_gameclick(to.0, to.1);
    let mut crossings = 0;
    let mut first = None;
    let mut was = true;
    for tick in 0..ticks {
        if tick % 20 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.cycle();
        client.packets();
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        let world = in_world(at.x(), at.z());
        if world != was {
            crossings += 1;
            was = world;
            if !world && first.is_none() {
                first = Some(tick);
            }
        }
    }
    let at = engine.harness_player(client.pid).unwrap().pathing.coord;
    (crossings, first, (at.x(), at.z()))
}

/// 2011 builds the player's own copy of the circle once, when he walks in. A later visit (the
/// summoning already seen) built a new copy every 1.3 s and threw him back out, over and over
/// (the play-test of 2026-12-03): his walk's waypoints, the world tile he clicked, outlived the
/// teleport into the copy, so he walked on out of the ring, and the world's timer took him in
/// again.
#[cfg(all(since_647, before_742))]
#[test]
fn walking_into_the_circle_builds_one_copy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let silverlight = obj(engine, "silverlight");
        for (visit, seen) in [("first", 0), ("later", 1)] {
            let at = Demon {
                stage: 2,
                words: [2, 5, 1, 4, 3],
                silverlight: 1,
                summoned: seen,
                ..Default::default()
            };
            // The ring spans x 3221-3234, z 3363-3376; the walk starts 8 tiles west of it.
            let mut client = login(engine, "demon_slayer", (3213, 0, 3366), at, -1, &[]);
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&worn).unwrap().set(3, silverlight, 1);
            for skill in [0, 1, 2, 3] {
                player.stats.levels[skill] = 99;
                player.stats.base_levels[skill] = 99;
                player.stats.xp[skill] = 130_344_310;
            }
            life::set(player, 99 * life::SCALE);
            ticks(engine, &mut client, 12);
            let (crossings, first, end) = walk_into_circle(engine, &mut client, (3228, 3368), 90);
            no_script_errors(engine, &format!("the {visit} visit"));
            assert_eq!(
                crossings, 1,
                "the {visit} visit crosses into the copy once and stays (ended at {end:?})"
            );
            let first = first.expect("he reaches the copy");
            // The 2011 recording has the fade 2-3 s after he steps in (8:32-8:36): the ring is 8
            // tiles on, so about 4 ticks of walking and the timer's next tick.
            assert!(
                first <= 12,
                "the {visit} visit reaches the copy in {first} ticks"
            );
            assert!(
                !in_world(end.0, end.1),
                "the {visit} visit ends in the copy, at {end:?}"
            );
        }
    });
}
