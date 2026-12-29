//! The Observatory Quest, talked through as the client does. Spec:
//! rs-majula-spec 647/quests/observatory_quest.toml. Rewards (2011 wiki,
//! revision of 2011-03-13): 2 quest points, 2,250 Crafting xp (the crafting
//! lamp is post-2011, so the xp is paid directly), an uncut sapphire and a
//! reward for the constellation seen.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use rs_util::{Nid, Pid};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;

/// A player beside the named npc, with the quest at `stage`, `lock` as the
/// itkeepgatelock varp and `objs` (name, count) carried.
fn visitor(
    engine: &mut Engine,
    npc: &str,
    stage: i32,
    lock: i32,
    objs: &[(&str, u32)],
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("observatory_helper")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let id = engine.cache.npcs.get_by_debugname(npc).expect("npc").id;
    let (nid, x, z, level) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
                n.npc.pathing.coord.y(),
            )
        })
        .expect("npc is spawned");
    engine.harness_telejump(client.pid, x + 1, level, z);
    let quest = engine.cache.varps.get_by_debugname("itgronigen").unwrap().id;
    let gate = engine
        .cache
        .varps
        .get_by_debugname("itkeepgatelock")
        .unwrap()
        .id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u32)> = objs
        .iter()
        .map(|(o, n)| (engine.cache.objs.get_by_debugname(o).unwrap().id, *n))
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(quest.g2(), VarValue::Int(stage));
    player.vars.set(gate.g2(), VarValue::Int(lock));
    let backpack = player.invs.get_mut(&inv).unwrap();
    let mut slot = 0u16;
    for (id, n) in ids {
        for _ in 0..n {
            backpack.set(slot, id, 1);
            slot += 1;
        }
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("itgronigen").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

fn carried(engine: &Engine, client: &HarnessClient, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id) as i64
}

#[test]
fn observatory_quest_professor_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "observatory_professor_multi", 0, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Talk about the Observatory Quest.",
                "An Observatory?",
                "Sounds interesting. How can I help?",
            ],
            90,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(stage(engine, &client), 1, "quest started: {:?}", talk.texts);
    });
}

#[test]
fn observatory_quest_professor_takes_three_planks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) =
            visitor(engine, "observatory_professor_multi", 1, 0, &[("woodplank", 3)]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Talk about the Observatory Quest."], 60);
        assert_eq!(stage(engine, &client), 2, "{:?}", talk.texts);
        assert_eq!(carried(engine, &client, "woodplank"), 0, "planks handed over");
    });
}

#[test]
fn observatory_quest_professor_takes_the_lens_and_the_mould() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "observatory_professor_multi",
            5,
            0,
            &[("lens", 1), ("lens_mould", 1)],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Talk about the Observatory Quest."], 60);
        assert_eq!(stage(engine, &client), 6, "{:?}", talk.texts);
        assert_eq!(carried(engine, &client, "lens"), 0);
        assert_eq!(carried(engine, &client, "lens_mould"), 0);
    });
}

#[test]
fn observatory_quest_correct_constellation_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // itkeepgatelock: scopelooked (bit 14) and starsign 3 (bits 3-6).
        let lock = (1 << 14) | (3 << 3);
        let (mut client, nid) = visitor(engine, "observatory_professor_multi2", 6, lock, &[]);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Talk about the Observatory Quest.", "Aquarius"],
            120,
        );
        assert!(talk.said("That's exactly it!"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 7, "quest complete");
        assert_eq!(carried(engine, &client, "uncut_sapphire"), 1);
        assert_eq!(carried(engine, &client, "waterrune"), 30);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp;
        assert_eq!(gained, 22500, "2,250 Crafting xp (tenths)");
    });
}

#[test]
fn observatory_quest_wrong_constellation_does_not_complete() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let lock = (1 << 14) | (3 << 3);
        let (mut client, nid) = visitor(engine, "observatory_professor_multi2", 6, lock, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Talk about the Observatory Quest.", "Capricorn"],
            120,
        );
        assert!(
            talk.said("I'm afraid not. Have another look. Remember, you can check the star charts on the walls for reference."),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 6);
    });
}

/// A player standing at (`x`, `z`) with the quest at `stage` and `lock` as the itkeepgatelock varp.
fn stood_at(engine: &mut Engine, x: u16, z: u16, stage: i32, lock: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("observatory_walker")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    engine.harness_telejump(client.pid, x, 0, z);
    let quest = engine.cache.varps.get_by_debugname("itgronigen").unwrap().id;
    let gate = engine
        .cache
        .varps
        .get_by_debugname("itkeepgatelock")
        .unwrap()
        .id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(quest.g2(), VarValue::Int(stage));
    player.vars.set(gate.g2(), VarValue::Int(lock));
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

fn position(engine: &Engine, pid: Pid) -> (u16, u16) {
    let coord = engine.harness_player(pid).unwrap().pathing.coord;
    (coord.x(), coord.z())
}

/// Op 1 on the loc at (`x`, `z`), then a few ticks: the game messages and the texts set.
fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
) -> (Vec<String>, Vec<String>) {
    let id = engine.cache.locs.get_by_debugname(loc).expect("loc").id;
    client.op_loc(1, x, z, id);
    let (mut messages, mut texts) = (Vec::new(), Vec::new());
    for _ in 0..6 {
        engine.tick();
        let packets = client.packets();
        texts.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    (messages, texts)
}

#[test]
fn observatory_quest_menu_is_offered_in_the_middle_of_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "observatory_professor_multi", 2, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Talk about the Observatory Quest."],
            60,
        );
        assert!(talk.said("Talk about Treasure Trails."), "{:?}", talk.texts);
        assert!(talk.said("Not yet."), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 2);
    });
}

#[test]
fn observatory_quest_sagittarius_is_on_the_first_page() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // itkeepgatelock: scopelooked (bit 14) and starsign 7 (bits 3-6).
        let lock = (1 << 14) | (7 << 3);
        let (mut client, nid) = visitor(engine, "observatory_professor_multi2", 6, lock, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Talk about the Observatory Quest.", "Sagittarius"],
            120,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(stage(engine, &client), 7, "{:?}", talk.texts);
        assert_eq!(carried(engine, &client, "maple_longbow"), 1);
    });
}

#[test]
fn observatory_quest_sleeping_guard_holds_the_gate_until_prodded() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The gate (0_36_146_23_49), from the north, already unlocked (bit 0).
        let mut client = stood_at(engine, 2327, 9394, 2, 1);
        let (messages, _) = use_loc(engine, &mut client, "keepgate_closed", (2327, 9393));
        assert!(
            messages.iter().any(|m| m.contains("the guard will hear you")),
            "{messages:?}"
        );
        assert_eq!(position(engine, client.pid), (2327, 9394));

        let id = engine
            .cache
            .npcs
            .get_by_debugname("qip_obs_goblin_guard")
            .expect("npc")
            .id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == id)
            .map(|n| n.npc.uid.nid())
            .expect("guard is spawned");
        talk_to(&mut client, nid);
        for _ in 0..8 {
            engine.tick();
        }
        client.packets();
        assert!(
            !engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .any(|n| n.npc.uid.id() == id),
            "the guard woke"
        );
    });
}

#[test]
fn observatory_quest_ladder_warns_before_the_dungeon() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // qip_obs_vstairs2 at 0_38_49_26_50.
        let mut client = stood_at(engine, 2457, 3186, 1, 0);
        let start = position(engine, client.pid);
        use_loc(engine, &mut client, "qip_obs_vstairs2", (2458, 3186));
        client.if_button(1, com("cws_warning_9:warn2"), 0xFFFF, TypeId::NULL);
        for _ in 0..4 {
            engine.tick();
        }
        let stayed = position(engine, client.pid);
        assert!(stayed.1 < 9000, "stayed out: {stayed:?} from {start:?}");
        use_loc(engine, &mut client, "qip_obs_vstairs2", (2458, 3186));
        client.if_button(1, com("cws_warning_9:warn1"), 0xFFFF, TypeId::NULL);
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(position(engine, client.pid), (2355, 9394), "went down");
    });
}

#[test]
fn observatory_quest_star_chart_names_the_sign_viewed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // qip_obs_star_chart1 at 0_38_49_9_31.
        let mut client = stood_at(engine, 2441, 3167, 6, 0);
        use_loc(engine, &mut client, "qip_obs_star_chart1", (2441, 3167));
        client.if_button(1, com("qip_obs_starchart:leo"), 0xFFFF, TypeId::NULL);
        let mut texts = Vec::new();
        for _ in 0..4 {
            engine.tick();
            texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(texts.iter().any(|t| t == "Leo"), "{texts:?}");
    });
}

#[test]
fn observatory_quest_dome_scene_plays_on_the_stairs_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // qip_obs_stairs1_dungeon at 0_36_146_31_7.
        let mut client = stood_at(engine, 2335, 9350, 6, 0);
        let id = engine
            .cache
            .locs
            .get_by_debugname("qip_obs_stairs1_dungeon")
            .expect("loc")
            .id;
        client.op_loc(1, 2335, 9351, id);
        let mut texts = Vec::new();
        // The scene's overhead lines leave gaps with no box, so the talk is followed in stretches.
        for _ in 0..4 {
            texts.extend(converse(engine, &mut client, &[], 60).texts);
            // Stop at the last box: a client that sends nothing for long is logged out.
            if texts.join(" ").contains("Looking good.") {
                break;
            }
        }
        let shown = texts.join(" ").replace("<br>", " ");
        assert!(shown.contains("adding the finishing touches"), "{texts:?}");
        assert!(shown.contains("Looking good."), "{texts:?}");
        let coord = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((coord.x(), coord.y(), coord.z()), (2442, 1, 3156));
    });
}

/// Ticks, resuming every chat box, until the talk or the walk to it is over.
fn act(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let talk = converse(engine, client, choices, 90);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// Clicks the npc the map spawns: the server walks the player to it.
fn talk_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let id = engine.cache.npcs.get_by_debugname(npc).expect("npc").id;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.uid.nid())
        .expect("npc is spawned");
    talk_to(client, nid);
    act(engine, client, choices)
}

/// Op 1 on the loc placed at (`x`, `z`): the server walks the player to it.
fn click_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let id = engine.cache.locs.get_by_debugname(loc).expect("loc").id;
    client.op_loc(1, x, z, id);
    // Healed every few ticks, as a player eats: spiders and goblins attack on the way.
    heal(engine, client);
    let mut talk = converse(engine, client, &[], 10);
    for _ in 0..8 {
        heal(engine, client);
        let more = converse(engine, client, &[], 10);
        talk.messages.extend(more.messages);
        talk.texts.extend(more.texts);
    }
    talk
}

/// Full %life_points (bits 1-15 of varp 1240) for hitpoints level 99.
fn heal(engine: &mut Engine, client: &HarnessClient) {
    let player = engine
        .harness_player_mut(client.pid)
        .expect("still logged in (heal)");
    player.vars.set(1240, VarValue::Int(990 << 1));
}

fn level_position(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).expect("still logged in (position)").pathing.coord;
    (c.x(), c.y(), c.z())
}

fn gate_varp(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine
        .cache
        .varps
        .get_by_debugname("itkeepgatelock")
        .unwrap()
        .id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

fn slot_of(engine: &Engine, client: &HarnessClient, obj: &str) -> (u16, TypeId) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    let slot = (0..28u16)
        .find(|s| backpack.get(*s).is_some_and(|item| item.obj == id))
        .expect("item is carried");
    (slot, id)
}

/// Through the reception's door, which shuts itself again behind the player.
fn pass_door(engine: &mut Engine, client: &mut HarnessClient) {
    click_loc(engine, client, "qip_obs_reception_door", (2442, 3183));
}

/// Down the ladder by the reception, through its warning.
fn climb_down(engine: &mut Engine, client: &mut HarnessClient) {
    click_loc(engine, client, "qip_obs_vstairs2", (2458, 3186));
    client.if_button(1, com("cws_warning_9:warn1"), 0xFFFF, TypeId::NULL);
    for _ in 0..8 {
        engine.tick();
    }
    client.packets();
    assert_eq!(level_position(engine, client), (2355, 0, 9394), "went down");
}

#[test]
fn observatory_quest_dome_telescope_can_be_looked_through() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = stood_at(engine, 2335, 9350, 6, 1 << 16);
        engine.harness_telejump(client.pid, 2443, 1, 3160);
        engine.tick();
        let talk = click_loc(
            engine,
            &mut client,
            "qip_obs_tele_gear_upper_multi",
            (2440, 3159),
        );
        assert!(
            talk.messages
                .iter()
                .any(|m| m.contains("You look through the telescope.")),
            "{:?}",
            talk.messages
        );
        assert_ne!(gate_varp(engine, &client) & (1 << 14), 0, "looked");
    });
}

/// From the first talk to the reward: every stage is earned through the spawned npcs and placed locs.
/// The planks, bronze bar and molten glass come from other skills and are handed over in the backpack.
#[test]
fn observatory_quest_plays_from_the_first_talk_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "observatory_professor_multi",
            0,
            0,
            &[("woodplank", 3), ("bronze_bar", 1), ("molten_glass", 1)],
        );
        {
            // A strong account, so the dungeon's goblins leave it alone on the way through.
            let player = engine.harness_player_mut(client.pid).unwrap();
            for stat in 0..7 {
                player.stats.levels[stat] = 99;
                player.stats.base_levels[stat] = 99;
            }
            player.combat_level = player.get_combat_level();
        }
        let talk = talk_npc(
            engine,
            &mut client,
            "observatory_professor_multi",
            &[
                "Talk about the Observatory Quest.",
                "An Observatory?",
                "Sounds interesting. How can I help?",
            ],
        );
        assert_eq!(stage(engine, &client), 1, "{:?}", talk.texts);
        for next in [2, 3, 4] {
            let talk = talk_npc(
                engine,
                &mut client,
                "observatory_professor_multi",
                &["Talk about the Observatory Quest."],
            );
            assert_eq!(stage(engine, &client), next, "{:?}", talk.texts);
        }

        // The kitchen key is in one of the seven keep chests.
        pass_door(engine, &mut client);
        climb_down(engine, &mut client);
        let chests = [
            (2333, 9405),
            (2312, 9400),
            (2356, 9380),
            (2348, 9383),
            (2335, 9374),
            (2310, 9374),
            (2326, 9360),
        ];
        // A far chest may take more than one click to reach.
        let mut trace = Vec::new();
        let mut reached = 0;
        for (i, (x, z)) in chests.into_iter().enumerate() {
            reached = i;
            for loc in ["qip_obs_keep_chest_closed", "qip_obs_keep_chest_open"] {
                for _ in 0..4 {
                    // The spiders bite and poison: heal up, as a player eats.
                    heal(engine, &client);
                    let talk = click_loc(engine, &mut client, loc, (x, z));
                    let at = level_position(engine, &client);
                    trace.push(format!("{loc} {x},{z} at {at:?} {:?}", talk.messages));
                    if at.0.abs_diff(x) <= 2 && at.2.abs_diff(z) <= 2 {
                        break;
                    }
                }
            }
            if carried(engine, &client, "keep_key") > 0 {
                break;
            }
        }
        assert_eq!(
            carried(engine, &client, "keep_key"),
            1,
            "found the key: {}",
            trace.join("; ")
        );

        // The key is used from the north of the gate: walk back the way the search came.
        for (x, z) in chests[..=reached].iter().rev().copied() {
            for _ in 0..4 {
                let at = level_position(engine, &client);
                if at.0.abs_diff(x) <= 2 && at.2.abs_diff(z) <= 2 {
                    break;
                }
                heal(engine, &client);
                for loc in ["qip_obs_keep_chest_closed", "qip_obs_keep_chest_open"] {
                    click_loc(engine, &mut client, loc, (x, z));
                }
            }
        }
        // He dozes off again after a while: prod him on arriving.
        heal(engine, &client);
        let asleep = engine
            .cache
            .npcs
            .get_by_debugname("qip_obs_goblin_guard")
            .unwrap()
            .id;
        for _ in 0..4 {
            let still = engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .any(|n| n.npc.uid.id() == asleep);
            if !still {
                break;
            }
            talk_npc(engine, &mut client, "qip_obs_goblin_guard", &[]);
        }
        let (slot, key) = slot_of(engine, &client, "keep_key");
        let gate = engine
            .cache
            .locs
            .get_by_debugname("keepgate_closed")
            .unwrap()
            .id;
        let mut trace = Vec::new();
        for _ in 0..6 {
            heal(engine, &client);
            client.op_loc_t(2327, 9393, gate, rs_test::names::BACKPACK, slot, key);
            let talk = act(engine, &mut client, &[]);
            let at = level_position(engine, &client);
            trace.push(format!("at {at:?} {:?} {:?}", talk.messages, talk.texts));
            if carried(engine, &client, "keep_key") == 0 {
                break;
            }
        }
        assert_eq!(
            carried(engine, &client, "keep_key"),
            0,
            "gate unlocked: {}",
            trace.join("; ")
        );

        for _ in 0..4 {
            click_loc(
                engine,
                &mut client,
                "qip_obs_dungeon_stove_top_multi",
                (2326, 9389),
            );
            if carried(engine, &client, "lens_mould") > 0 {
                break;
            }
        }
        assert_eq!(carried(engine, &client, "lens_mould"), 1);

        // Back up by the stairs the player came down.
        for _ in 0..4 {
            heal(engine, &client);
            click_loc(engine, &mut client, "keepgate_closed", (2327, 9393));
            if level_position(engine, &client).2 > 9393 {
                break;
            }
        }
        for _ in 0..4 {
            click_loc(engine, &mut client, "qip_obs_stairs1_dungeon", (2355, 9395));
            if level_position(engine, &client).2 < 6400 {
                break;
            }
        }
        assert!(level_position(engine, &client).2 < 6400, "back up");
        pass_door(engine, &mut client);
        let talk = talk_npc(
            engine,
            &mut client,
            "observatory_professor_multi",
            &["Talk about the Observatory Quest."],
        );
        assert_eq!(stage(engine, &client), 5, "{:?}", talk.texts);

        let (from, glass) = slot_of(engine, &client, "molten_glass");
        let (to, mould) = slot_of(engine, &client, "lens_mould");
        let backpack = rs_test::names::BACKPACK;
        client.if_button_t(backpack, from, glass, backpack, to, mould);
        act(engine, &mut client, &[]);
        assert_eq!(carried(engine, &client, "lens"), 1);
        let talk = talk_npc(
            engine,
            &mut client,
            "observatory_professor_multi",
            &["Talk about the Observatory Quest."],
        );
        assert_eq!(stage(engine, &client), 6, "{:?}", talk.texts);

        // Through the dungeon to the dome.
        pass_door(engine, &mut client);
        climb_down(engine, &mut client);
        for _ in 0..4 {
            heal(engine, &client);
            click_loc(engine, &mut client, "keepgate_closed", (2327, 9393));
            if level_position(engine, &client).2 < 9393 {
                break;
            }
        }
        let id = engine
            .cache
            .locs
            .get_by_debugname("qip_obs_stairs1_dungeon")
            .unwrap()
            .id;
        let mut scene = Vec::new();
        for _ in 0..4 {
            // A goblin's attack may cut the walk short: click the stairs again.
            heal(engine, &client);
            client.op_loc(1, 2335, 9351, id);
            for _ in 0..6 {
                let more = converse(engine, &mut client, &[], 60).texts;
                // Click again after a quiet stretch: a client that sends nothing is logged out.
                let quiet = more.is_empty();
                scene.extend(more);
                if quiet || scene.join(" ").contains("Looking good.") {
                    break;
                }
            }
            if level_position(engine, &client).1 == 1 {
                break;
            }
        }
        for _ in 0..10 {
            engine.tick();
        }
        client.packets();
        assert_eq!(level_position(engine, &client).1, 1, "in the dome");

        click_loc(
            engine,
            &mut client,
            "qip_obs_tele_gear_upper_multi",
            (2440, 3159),
        );
        let lock = gate_varp(engine, &client);
        assert_ne!(lock & (1 << 14), 0, "looked through the telescope");
        // By starsign value: the name and the menu page it is on.
        const SIGNS: [(&str, usize); 12] = [
            ("Capricorn", 0),
            ("Virgo", 1),
            ("Libra", 1),
            ("Aquarius", 0),
            ("Scorpio", 0),
            ("Leo", 1),
            ("Aries", 3),
            ("Sagittarius", 0),
            ("Gemini", 2),
            ("Pisces", 3),
            ("Taurus", 2),
            ("Cancer", 2),
        ];
        let (sign, page) = SIGNS[((lock >> 3) & 15) as usize];
        let mut choices = vec!["Talk about the Observatory Quest."];
        choices.extend(std::iter::repeat_n("~ next ~", page));
        choices.push(sign);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
        let talk = talk_npc(
            engine,
            &mut client,
            "observatory_professor_multi2",
            &choices,
        );
        assert_eq!(stage(engine, &client), 7, "{:?}", talk.texts);
        assert_eq!(carried(engine, &client, "uncut_sapphire"), 1);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp;
        assert_eq!(gained, 22500);
    });
}
