//! Tears of Guthix at 647 (`quests/quest_tog`, Juna in the chasm at 50_148). Sources are listed
//! in the quest's script: 2008-2011 recordings, the 2011 wiki, cache 786, and the runescape.wiki
//! transcript (oldid 10124374) for the lines no recording changes.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::names::com;
use rs_test::runner;
use rs_test::server::settexts;
use rs_test::talk::{Conversation, converse};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
const FIREMAKING: usize = 11;
const MINING: usize = 14;
/// Tears of Guthix's row on the quest list (struct_616's param_847).
const ROW: u16 = 105;
/// Juna's loc and the chasm's floor (maps/l50_148.jm2: `2 52 44: tog_juna`).
const JUNA: (u16, u16) = (3252, 9516);
/// A stone rock (l50_148.jm2: 2 15 17).
const ROCK: (u16, u16) = (3215, 9489);

fn tid(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// tog_juna_bowl: bits 0-1 of varp tog_minigame.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = tid(engine, "varp", "tog_minigame");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 3
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = tid(engine, "varp", "tog_minigame");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = tid(engine, "obj", name);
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
    let o = tid(engine, "obj", name);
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

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    let mut around: Vec<(i16, i16)> = (-12i16..=12).flat_map(|dx| (-12i16..=12).map(move |dz| (dx, dz))).collect();
    around.sort_by_key(|&(dx, dz)| dx.abs().max(dz.abs()));
    around
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| walkable(x, level, z))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    // The start requirements: 20 Crafting, 49 Firemaking, 20 Mining, 44 Quest Points.
    set_level(engine, &client, CRAFTING, 20);
    set_level(engine, &client, FIREMAKING, 49);
    set_level(engine, &client, MINING, 20);
    set_qp(engine, &client, 44);
    client
}

fn set_level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[stat] = level;
    player.stats.base_levels[stat] = level;
}

fn set_qp(engine: &mut Engine, client: &HarnessClient, qp: i32) {
    let v = tid(engine, "varp", "qp");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(qp));
}

/// Every text sent when the quest list's row is clicked, joined, colour tags taken off.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    let list = com("questlist_v4:quests");
    client.if_button(1, list, ROW, TypeId::NULL);
    let mut plain = String::new();
    let mut tag = false;
    for _ in 0..3 {
        engine.tick();
        for (_, text) in settexts(&client.packets()) {
            for ch in text.chars() {
                match ch {
                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => plain.push(ch),
                    _ => {}
                }
            }
            plain.push('\n');
        }
    }
    plain
}

/// Stands beside Juna and clicks her (op 1), answering `choices`.
fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let (sx, sz) = beside(JUNA.0, 2, JUNA.1);
    engine.harness_telejump(client.pid, sx, 2, sz);
    settle(engine, client, 3);
    let juna = tid(engine, "loc", "tog_juna");
    client.op_loc(1, JUNA.0, JUNA.1, juna);
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "transcript has {line:?}; {:?} (chat {:?})", t.texts, t.messages);
    }
}

fn mine(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let (sx, sz) = beside(ROCK.0, 2, ROCK.1);
    engine.harness_telejump(client.pid, sx, 2, sz);
    settle(engine, client, 3);
    let rock = tid(engine, "loc", "tog_blue_stone_rocks1");
    client.op_loc(1, ROCK.0, ROCK.1, rock);
    let mut said = Vec::new();
    for _ in 0..12 {
        engine.tick();
        said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
    }
    said
}

fn item_on_item(engine: &mut Engine, client: &mut HarnessClient, a: (u16, &str), b: (u16, &str)) -> Vec<String> {
    let oa = tid(engine, "obj", a.1);
    let ob = tid(engine, "obj", b.1);
    client.if_button_t(BACKPACK, a.0, oa, BACKPACK, b.0, ob);
    let mut said = Vec::new();
    for _ in 0..6 {
        engine.tick();
        said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
    }
    said
}

#[test]
fn juna_starts_the_quest_after_a_story() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_starter", 0);
        let t = talk(engine, &mut client, &["Okay..."]);
        says(
            &t,
            &[
                "Tell me... a story...",
                "A story?",
                "I have been waiting here three thousand years, guarding the Tears of Guthix.",
                "You tell Juna some stories of your adventures.",
                "Your stories have entertained me. I will let you into the cave for a short time.",
            ],
        );
        says(
            &t,
            &[
                "But first you will need to make a bowl in which to collect the tears.",
                "Mine some stone from that cave, make it into a bowl, and bring it to me, and then I will let you catch the Tears.",
            ],
        );
        assert!(!t.said("Start the Tears of Guthix quest?"));
        assert_eq!(stage(engine, &client), 1, "tog_juna_bowl is 1 once started");
    });
}

#[test]
fn juna_does_not_start_the_quest_below_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_unready", 0);
        for (stat, level) in [(CRAFTING, 19), (FIREMAKING, 48), (MINING, 19)] {
            set_level(engine, &client, CRAFTING, 20);
            set_level(engine, &client, FIREMAKING, 49);
            set_level(engine, &client, MINING, 20);
            set_level(engine, &client, stat, level);
            let t = talk(engine, &mut client, &["Okay..."]);
            assert!(!t.said("You tell Juna some stories of your adventures."), "{:?}", t.texts);
            assert_eq!(stage(engine, &client), 0);
        }
        set_level(engine, &client, MINING, 20);
        set_qp(engine, &client, 43);
        talk(engine, &mut client, &["Okay..."]);
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn the_journal_is_the_recorded_text() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_reader", 0);
        let text = journal(engine, &mut client);
        for line in [
            "I can start this quest by speaking to Juna the serpent who",
            "lives deep in the Lumbridge Swamp Caves.",
            "Level 49 Firemaking",
            "Level 49 Smithing would be an advantage",
        ] {
            assert!(text.contains(line), "{line:?} in {text:?}");
        }
        set_stage(engine, &client, 2);
        let text = journal(engine, &mut client);
        for line in [
            "I met Juna the serpent in a deep chasm beneath the",
            "QUEST COMPLETE!",
            "can visit Juna again now.",
        ] {
            assert!(text.contains(line), "{line:?} in {text:?}");
        }
    });
}

#[test]
fn after_the_quest_juna_tells_the_story_of_the_tears() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_again", 2);
        let t = talk(engine, &mut client, &["You tell me a story."]);
        says(
            &t,
            &[
                "The colossal Wyrms, of whom today's dragons are a pale reflection",
                "armies of foot soldiers, goblins and trolls and humans, filled",
                "the mighty Guthix -- for His power",
            ],
        );
        assert!(!t.said("I have already told you my story"), "{:?}", t.texts);
    });
}

#[test]
fn juna_tells_the_story_of_the_tears_and_of_the_light_creatures() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_listener", 0);
        let t = talk(engine, &mut client, &["What are the Tears of Guthix?"]);
        says(
            &t,
            &["So He set me, His servant, to guard the cave, and He entrusted to me the task of judging who was and was not worthy to access the tears."],
        );
        assert_eq!(stage(engine, &client), 0);

        set_stage(engine, &client, 1);
        let t = talk(engine, &mut client, &["But I don't know how to reach the cave!"]);
        says(
            &t,
            &[
                "Before you can collect the Tears of Guthix you must make a bowl out of the stone in the cave on the south of the chasm.",
                "I will tell you the story of the light creatures.",
                "The creatures you see floating in this chasm are the last sorry remnants of that age.",
            ],
        );
    });
}

#[test]
fn the_stone_is_mined_once_and_chiselled_into_a_bowl() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_miner", 1);
        let said = mine(engine, &mut client);
        assert!(said.iter().any(|m| m.contains("You swing your pick at the rock.")), "{said:?}");
        assert!(said.iter().any(|m| m.contains("You manage to mine some stone.")), "{said:?}");
        assert_eq!(held(engine, &client, "tog_stone"), 1);

        let said = mine(engine, &mut client);
        assert!(!said.iter().any(|m| m.contains("mine")), "{said:?}");
        assert_eq!(held(engine, &client, "tog_stone"), 1);

        give(engine, &client, 1, "chisel");
        let slot = 0;
        let said = item_on_item(engine, &mut client, (1, "chisel"), (slot, "tog_stone"));
        assert!(said.iter().any(|m| m.contains("You make a stone bowl.")), "{said:?}");
        assert_eq!(held(engine, &client, "tog_stone"), 0);
        assert_eq!(held(engine, &client, "tog_bowl"), 1);
    });
}

#[test]
fn a_full_backpack_cannot_hold_the_stone() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_full", 1);
        for slot in 0..28 {
            give(engine, &client, slot, "bronze_pickaxe");
        }
        let said = mine(engine, &mut client);
        assert!(!said.iter().any(|m| m.contains("stone")), "{said:?}");
        assert_eq!(held(engine, &client, "tog_stone"), 0);
    });
}

#[test]
fn a_sapphire_swaps_the_bullseye_lanterns_lens() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_lens", 1);
        give(engine, &client, 0, "bullseye_lantern_unlit");
        give(engine, &client, 1, "sapphire");
        let said = item_on_item(engine, &mut client, (1, "sapphire"), (0, "bullseye_lantern_unlit"));
        assert!(said.iter().any(|m| m.contains("You swap the lantern's lens for a sapphire.")), "{said:?}");
        assert_eq!(held(engine, &client, "tog_sapphire_lantern_unlit"), 1);
        assert_eq!(held(engine, &client, "bullseye_lantern_unlit"), 0);
        assert_eq!(held(engine, &client, "sapphire"), 0);
        assert_eq!(held(engine, &client, "bullseye_lantern_lens"), 1);

        set_stage(engine, &client, 2);
        let o = |name: &str, engine: &Engine| {
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let id = tid(engine, "obj", name);
            (0..28u16)
                .find(|&s| {
                    engine
                        .harness_player(client.pid)
                        .unwrap()
                        .invs
                        .get(&inv)
                        .unwrap()
                        .get(s)
                        .is_some_and(|i| i.obj == id)
                })
                .unwrap_or_else(|| panic!("{name} is held"))
        };
        let lens = o("bullseye_lantern_lens", engine);
        let lantern = o("tog_sapphire_lantern_unlit", engine);
        item_on_item(
            engine,
            &mut client,
            (lantern, "tog_sapphire_lantern_unlit"),
            (lens, "bullseye_lantern_lens"),
        );
        assert_eq!(held(engine, &client, "bullseye_lantern_unlit"), 1);
        assert_eq!(held(engine, &client, "sapphire"), 1);
        assert_eq!(held(engine, &client, "bullseye_lantern_lens"), 0);
    });
}

const TOO_FAR: &str = "That light-creature is too far away to see you clearly.";

/// Stands at the south or north edge of the chasm.
fn stand_at_edge(engine: &mut Engine, client: &mut HarnessClient, south: bool) {
    let (x, z) = if south { (3224, 9505) } else { (3226, 9526) };
    assert!(walkable(x, 2, z), "the edge tile {x},{z} can be stood on");
    engine.harness_telejump(client.pid, x, 2, z);
    settle(engine, client, 3);
    client.packets();
}

/// Waits, at most two minutes (200 ticks), for a creature to drift `from..=to` tiles from the
/// player.
fn creature_within(engine: &mut Engine, client: &mut HarnessClient, from: u16, to: u16) -> Nid {
    let want = tid(engine, "npc", "light_creature");
    for _ in 0..200 {
        let me = coord(engine, client);
        let found = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == want)
            .find(|n| {
                let c = n.npc.pathing.coord;
                (from..=to).contains(&c.x().abs_diff(me.0).max(c.z().abs_diff(me.1)))
            })
            .map(|n| n.npc.uid.nid());
        if let Some(nid) = found {
            return nid;
        }
        engine.tick();
        client.packets();
    }
    panic!("no light creature drifts {from}-{to} tiles from {:?}", coord(engine, client));
}

/// Stands at the edge opposite the way of travel (`south` is that way), uses a lit sapphire
/// lantern on a creature and follows the ride. Returns the ticks from the attraction line to the
/// landing.
fn ride(engine: &mut Engine, client: &mut HarnessClient, south: bool) -> usize {
    stand_at_edge(engine, client, !south);
    give(engine, client, 0, "tog_sapphire_lantern_lit");
    board(engine, client, south)
}

/// [`ride`] from where the player stands, with the lit lantern in slot 0.
fn board(engine: &mut Engine, client: &mut HarnessClient, south: bool) -> usize {
    let mut nid = creature_within(engine, client, 0, 7);
    client.op_npc_t(nid, BACKPACK, 0, tid(engine, "obj", "tog_sapphire_lantern_lit"));
    let carrier = tid(engine, "npc", "tog_light_creature_carrying");
    let landing: &[u16] = if south { &[9504, 9505] } else { &[9528, 9529] };
    let mut started = None;
    let mut before = coord(engine, client);
    let mut moves = 0;
    let mut carried = false;
    for tick in 0..400 {
        engine.tick();
        let said = HarnessClient::game_messages(&client.packets());
        if said.iter().any(|(_, m)| m.contains(TOO_FAR)) {
            nid = creature_within(engine, client, 0, 7);
            client.op_npc_t(nid, BACKPACK, 0, tid(engine, "obj", "tog_sapphire_lantern_lit"));
        }
        if said.iter().any(|(_, m)| m.contains("The light-creature is attracted to your beam and comes towards you...")) {
            started = Some(tick);
        }
        let now = coord(engine, client);
        if started.is_some() && now != before {
            assert!(now.1.abs_diff(before.1) <= 8, "carried, not teleported: {before:?} to {now:?}");
            moves += 1;
            before = now;
        }
        carried |= engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .any(|n| n.npc.uid.id() == carrier);
        let there = now.0 == 3224 && landing.contains(&now.1);
        if let Some(start) = started
            && there
        {
            // The last leg is still being drawn: wait for the script to end.
            let mut end = tick;
            while engine.harness_player(client.pid).unwrap().state.active_script.is_some() {
                engine.tick();
                end += 1;
                assert!(end < tick + 100, "the ride ends");
            }
            assert!(moves >= 3, "carried across in steps: {moves}");
            assert!(carried, "a light creature carries the player");
            assert_eq!(coord(engine, client), now);
            return end - start;
        }
    }
    panic!("never landed (south: {south}): at {:?}, started {started:?}", coord(engine, client));
}

#[test]
fn a_light_creature_ignores_anything_but_the_lit_sapphire_lantern() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_unlit", 1);
        stand_at_edge(engine, &mut client, false);
        let nid = creature_within(engine, &mut client, 0, 9);
        give(engine, &client, 0, "tog_sapphire_lantern_unlit");
        client.op_npc_t(nid, BACKPACK, 0, tid(engine, "obj", "tog_sapphire_lantern_unlit"));
        let mut said = Vec::new();
        for _ in 0..8 {
            engine.tick();
            said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(said.iter().any(|m| m.contains("Nothing interesting happens.")), "{said:?}");
        assert!(coord(engine, &client).1 >= 9525, "{:?}", coord(engine, &client));
    });
}

#[test]
fn a_creature_out_of_range_is_too_far_away_to_see_the_lantern() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_far", 1);
        stand_at_edge(engine, &mut client, false);
        give(engine, &client, 0, "tog_sapphire_lantern_lit");
        let lantern = tid(engine, "obj", "tog_sapphire_lantern_lit");
        let mut said = Vec::new();
        // The creature may drift a step before the lantern is seen: try again if it came near.
        for _ in 0..10 {
            stand_at_edge(engine, &mut client, false);
            let nid = creature_within(engine, &mut client, 9, 10);
            client.op_npc_t(nid, BACKPACK, 0, lantern);
            for _ in 0..3 {
                engine.tick();
                said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
            }
            if said.iter().any(|m| m.contains(TOO_FAR)) {
                assert_eq!(coord(engine, &client), (3226, 9526), "nobody is carried");
                return;
            }
        }
        panic!("never said too far: {said:?}");
    });
}

#[test]
fn a_light_creature_carries_the_player_south_and_back_north() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_rider", 1);
        for south in [true, false] {
            let ticks = ride(engine, &mut client, south);
            // mIlC: 19-24 s from the line to the landing.
            assert!((32..=40).contains(&ticks), "ride south {south}: {ticks} ticks");
        }
    });
}

#[test]
fn after_the_quest_okay_tells_juna_a_story() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_teller", 2);
        let t = talk(engine, &mut client, &["Okay..."]);
        says(
            &t,
            &[
                "You tell Juna some stories of your adventures.",
                "Your stories have entertained me.",
            ],
        );
        assert!(!t.said("both hands free"), "{:?}", t.texts);

        let sword = tid(engine, "obj", "bronze_sword");
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
            .unwrap()
            .set(3, sword, 1);
        let t = talk(engine, &mut client, &["Okay..."]);
        says(
            &t,
            &["But you must have both hands free to carry the bowl. Speak to me again when your hands are free."],
        );
    });
}

#[test]
fn the_south_climbing_rocks_lead_down_towards_juna() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_climber", 1);
        let rocks = tid(engine, "loc", "tog_climbing_rocks_down");
        engine.harness_telejump(client.pid, 3238, 2, 9498);
        settle(engine, &mut client, 3);
        client.op_loc(1, 3239, 9498, rocks);
        settle(engine, &mut client, 8);
        assert_eq!(coord(engine, &client), (3240, 9498));
    });
}

#[test]
fn the_bowl_completes_the_quest_for_a_quest_point_and_crafting_xp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tog_finisher", 1);
        give(engine, &client, 0, "tog_bowl");
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "I have a bowl.",
                "I will keep your bowl for you, so that you may collect the tears many times in the future.",
                "Now... tell me another story, and I will let you collect the tears for the first time.",
            ],
        );
        for _ in 0..10 {
            engine.tick();
        }
        assert!(!t.said("I suggest you keep the lantern"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 2, "tog_juna_bowl is 2 when complete");
        assert_eq!(held(engine, &client, "tog_bowl"), 0);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp;
        assert_eq!(gained, 10000, "1,000 Crafting xp (tenths)");
    });
}

/// Ticks until the player is on `to` at `level`, at most `limit`.
fn arrive(engine: &mut Engine, client: &mut HarnessClient, level: u8, to: (u16, u16), limit: usize) {
    for _ in 0..limit {
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        if (c.x(), c.z()) == to && c.y() == level {
            settle(engine, client, 2);
            return;
        }
        engine.tick();
        client.packets();
    }
    panic!("never at {to:?},{level}: at {:?}", engine.harness_player(client.pid).unwrap().pathing.coord);
}

/// Clicks the floor and walks there: never more than two tiles in a tick.
fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) {
    client.move_gameclick(to.0, to.1);
    let mut before = coord(engine, client);
    for tick in 0..100 {
        engine.tick();
        client.packets();
        let now = coord(engine, client);
        assert!(now.0.abs_diff(before.0).max(now.1.abs_diff(before.1)) <= 2, "walked: {before:?} to {now:?}");
        if now == to {
            settle(engine, client, 2);
            return;
        }
        // A click in the tick the last action ends may be lost: click again.
        if now == before && tick % 5 == 4 {
            client.move_gameclick(to.0, to.1);
        }
        before = now;
    }
    panic!("never walked to {to:?}: at {:?}", coord(engine, client));
}

fn click_loc(engine: &mut Engine, client: &mut HarnessClient, name: &str, at: (u16, u16)) {
    let id = tid(engine, "loc", name);
    client.op_loc(1, at.0, at.1, id);
}

/// The surface tunnel's entrance and the tile in front of it.
const ENTRANCE: (u16, u16) = (3225, 9540);
const SURFACE: (u16, u16) = (3226, 9542);
/// Juna's cave: the tunnel back and the tile below it.
const CAVE_TUNNEL: (u16, u16) = (3218, 9533);
const CAVE: (u16, u16) = (3219, 9532);

fn enter_from_surface(engine: &mut Engine, client: &mut HarnessClient) {
    click_loc(engine, client, "di2_goblin_cave_wall_cave_down_entrance", ENTRANCE);
    arrive(engine, client, 2, CAVE, 20);
}

/// From west of the rocks to Juna's side, or back.
fn climb_north_rocks(engine: &mut Engine, client: &mut HarnessClient, east: bool) {
    walk(engine, client, if east { (3239, 9524) } else { (3241, 9524) });
    click_loc(engine, client, "tog_climbing_rocks_up", (3240, 9524));
    arrive(engine, client, 2, if east { (3241, 9524) } else { (3239, 9524) }, 20);
}

fn walk_to_juna_and_talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    walk(engine, client, (3250, 9516));
    click_loc(engine, client, "tog_juna", JUNA);
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    settle(engine, client, 10);
    t
}

fn surface_login(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = login(engine, name, 0);
    engine.harness_telejump(client.pid, SURFACE.0, 0, SURFACE.1);
    settle(engine, &mut client, 3);
    client
}

#[test]
fn the_tunnels_lead_into_junas_cave_and_back_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = surface_login(engine, "tog_tunneller");
        enter_from_surface(engine, &mut client);
        click_loc(engine, &mut client, "tog_cave_up", CAVE_TUNNEL);
        arrive(engine, &mut client, 0, SURFACE, 20);
    });
}

#[test]
fn the_north_climbing_rocks_go_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = surface_login(engine, "tog_scrambler");
        enter_from_surface(engine, &mut client);
        climb_north_rocks(engine, &mut client, true);
        climb_north_rocks(engine, &mut client, false);
    });
}

#[test]
fn the_quest_plays_through_on_foot_from_the_surface_tunnel_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = surface_login(engine, "tog_walker");
        for (slot, name) in ["bullseye_lantern_unlit", "tinderbox", "sapphire", "chisel", "bronze_pickaxe"]
            .iter()
            .enumerate()
        {
            give(engine, &client, slot as u16, name);
        }
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
        item_on_item(engine, &mut client, (2, "sapphire"), (0, "bullseye_lantern_unlit"));
        item_on_item(engine, &mut client, (1, "tinderbox"), (0, "tog_sapphire_lantern_unlit"));
        assert_eq!(held(engine, &client, "tog_sapphire_lantern_lit"), 1, "lantern lit");

        enter_from_surface(engine, &mut client);
        climb_north_rocks(engine, &mut client, true);
        walk_to_juna_and_talk(engine, &mut client, &["Okay..."]);
        assert_eq!(stage(engine, &client), 1, "started");

        climb_north_rocks(engine, &mut client, false);
        walk(engine, &mut client, (3226, 9526));
        board(engine, &mut client, true);

        walk(engine, &mut client, (3222, 9499));
        click_loc(engine, &mut client, "tog_blue_stone_rocks1", (3221, 9499));
        settle(engine, &mut client, 12);
        assert_eq!(held(engine, &client, "tog_stone"), 1, "stone mined");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let stone = tid(engine, "obj", "tog_stone");
        let slot = (0..28u16)
            .find(|&s| {
                engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().get(s).is_some_and(|o| o.obj == stone)
            })
            .expect("the stone's slot");
        item_on_item(engine, &mut client, (3, "chisel"), (slot, "tog_stone"));
        assert_eq!(held(engine, &client, "tog_bowl"), 1, "bowl made");

        walk(engine, &mut client, (3224, 9505));
        board(engine, &mut client, false);

        climb_north_rocks(engine, &mut client, true);
        walk_to_juna_and_talk(engine, &mut client, &[]);
        assert_eq!(stage(engine, &client), 2, "complete");
        assert_eq!(held(engine, &client, "tog_bowl"), 0);
        assert_eq!(engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp, 10000);
    });
}
