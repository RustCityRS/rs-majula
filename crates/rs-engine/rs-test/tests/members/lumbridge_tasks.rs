//! 2011's Lumbridge and Draynor Tasks (`tasks/scripts/task_lumbridge.rs2`): each task is completed
//! by the action its text names, once, with 2011's messages ("You have completed the Task 'Take
//! Your Pick'!"; the 2011-05-23 recording A-JAsglDtjE's chat). The texts and the vars are cache
//! 786's (enum_3483's structs, task_get_progress).

// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

const MINING: usize = 14;

static TURN: Mutex<()> = Mutex::new(());

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

/// Whether the task whose var is bit `bit` of varp `id` is done.
fn done(engine: &Engine, client: &HarnessClient, id: u16, bit: u32) -> bool {
    (varp(engine, client, id) as u32 >> bit) & 1 == 1
}

/// task_progress_overall (varpbit 8601: varp 1958 bits 0-11).
fn overall(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, 1958) & 0xFFF
}

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    client.packets();
    client
}

/// The xp a player at `level` holds (10x real xp, rs-stat's curve). A level set without its xp
/// drops back to the xp's level on the next xp drop: a fly-fisher's first trout put Fishing 99
/// back to 1, and the next cast stopped at a "you need a Fishing level" box.
fn xp_for(level: u16) -> i32 {
    let mut acc = 0i32;
    for l in 1..level as i32 {
        acc += (l as f64 + 2f64.powf(l as f64 / 7.0) * 300.0).floor() as i32;
    }
    (acc / 4) * 10
}

fn completed(messages: &[String], task: &str) -> bool {
    rs_test::talk::completed(messages, task)
}

/// The spawned npc `name` nearest the origin of the list: its nid, level and a walkable tile beside
/// it.
fn beside(engine: &Engine, name: &str) -> (Nid, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
    let (nid, x, y, z) = engine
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
    // A walkable tile can still be across a wall from the npc (Father Urhney's at 3210,3149 has
    // one east of him), so the step from the npc to the tile must be open too.
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {name}"));
    (nid, sx, y, sz)
}

/// Stands a new player beside npc `name`, talks to it, answers the dialogue with `choices`, and
/// gives the game messages said.
fn talk(
    engine: &mut Engine,
    name: &str,
    player: &str,
    setup: impl Fn(&mut Engine, &HarnessClient),
    choices: &[&str],
) -> (HarnessClient, Vec<String>) {
    let mut client = login(engine, player, 3222, 3218);
    let (nid, x, y, z) = beside(engine, name);
    engine.harness_telejump(client.pid, x, y, z);
    setup(engine, &client);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    talk_to(&mut client, nid);
    let talk = converse(engine, &mut client, choices, 400);
    let mut messages = talk.messages;
    for _ in 0..4 {
        engine.tick();
        messages.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    (client, messages)
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

/// "Hail to the Duke, Baby" (task 66, bit 5 of varp 1256): "Speak to Horacio, the Duke of
/// Lumbridge."
#[test]
fn speaking_to_the_duke_completes_hail_to_the_duke() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(engine, "duke_of_lumbridge", "task_duke", |_, _| {}, &[]);
        assert!(
            completed(&messages, "Hail to the Duke, Baby"),
            "{messages:?}"
        );
        assert!(done(engine, &client, 1256, 5));
        assert_eq!(overall(engine, &client), 1, "one task in total");

        // Once: the second talk repeats nothing.
        let mut client = client;
        let (nid, _, _, _) = beside(engine, "duke_of_lumbridge");
        client.packets();
        talk_to(&mut client, nid);
        let again = converse(engine, &mut client, &[], 400);
        assert!(
            !completed(&again.messages, "Hail to the Duke, Baby"),
            "{:?}",
            again.messages
        );
        assert_eq!(overall(engine, &client), 1, "still one task");
    });
}

/// "Passing Out" (task 71, bit 10 of varp 1256): "Ask about the toll at the Al Kharid gate."
#[test]
fn asking_the_gate_guard_about_the_toll_completes_passing_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(
            engine,
            "borderguard1",
            "task_toll",
            |_, _| {},
            &["No thank you, I'll walk around."],
        );
        assert!(completed(&messages, "Passing Out"), "{messages:?}");
        assert!(done(engine, &client, 1256, 10));
    });
}

/// "I Can't Hear Dead People" (task 91, bit 7 of varp 1257): "Get a replacement amulet of
/// ghostspeak from Father Urhney." Only the replacement does: asking him to repossess his house
/// does not.
#[test]
fn father_urhneys_replacement_amulet_completes_i_cant_hear_dead_people() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(
            engine,
            "father_urhney",
            "task_amulet",
            |engine, client| set_varp(engine, client, "prieststart", 2),
            &["I've lost that ghostspeak amulet you gave me."],
        );
        assert!(
            completed(&messages, "I Can't Hear Dead People"),
            "{messages:?}"
        );
        assert!(done(engine, &client, 1257, 7));

        let (client, messages) = talk(
            engine,
            "father_urhney",
            "task_urhney_no",
            |engine, client| set_varp(engine, client, "prieststart", 2),
            &["Well, that's friendly."],
        );
        assert!(
            !completed(&messages, "I Can't Hear Dead People"),
            "{messages:?}"
        );
        assert!(!done(engine, &client, 1257, 7));
    });
}

/// "What Is This Place?" (task 97, bit 13 of varp 1257): "Have Sedridor teleport you to the Rune
/// Essence Mine." Aubury's teleport is not Sedridor's.
#[test]
fn sedridors_teleport_completes_what_is_this_place() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "task_sedridor", 3222, 3218);
        let (nid, x, y, z) = beside(engine, "sedridor");
        engine.harness_telejump(client.pid, x, y, z);
        set_varp(engine, &client, "runemysteries", 6);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        client.op_npc(3, nid);
        let mut messages = Vec::new();
        for _ in 0..16 {
            engine.tick();
            messages.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(completed(&messages, "What Is This Place?"), "{messages:?}");
        assert!(done(engine, &client, 1257, 13));

        // Aubury's Teleport (op 5) is another teleporter's.
        let mut client = login(engine, "task_aubury", 3222, 3218);
        let (nid, x, y, z) = beside(engine, "varrock_rune_seller");
        engine.harness_telejump(client.pid, x, y, z);
        set_varp(engine, &client, "runemysteries", 6);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        client.op_npc(5, nid);
        let mut messages = Vec::new();
        for _ in 0..16 {
            engine.tick();
            messages.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(!completed(&messages, "What Is This Place?"), "{messages:?}");
        assert!(!done(engine, &client, 1257, 13));
    });
}

/// Mines `rock` (loc id, x, z) at `level` with a bronze pickaxe until it gives one `ore`, and
/// gives the game messages said and the player's task vars `(varp, bit)`'s state.
fn mine(
    engine: &mut Engine,
    rock: (u16, u16, u16),
    ore: &str,
    level: u16,
    task: (u16, u32),
) -> (HarnessClient, Vec<String>) {
    let pickaxe = engine
        .cache
        .objs
        .get_by_debugname("bronze_pickaxe")
        .unwrap()
        .id;
    let ore = engine.cache.objs.get_by_debugname(ore).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let mut client = login(engine, &format!("task_miner{}", rock.0), 3222, 3218);
    // Beside the rock, on a tile with no loc or blocked floor.
    let (sx, sz) = [(0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (-1, -1)]
        .into_iter()
        .map(|(dx, dz)| {
            (
                rock.1.wrapping_add_signed(dx),
                rock.2.wrapping_add_signed(dz),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the rock");
    engine.harness_telejump(client.pid, sx, 0, sz);
    // Al Kharid's scorpions hunt a low-level miner, and can kill them before the ore comes.
    world::calm(engine, sx, sz, 16);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, pickaxe, 1);
    player.stats.levels[MINING] = level;
    player.stats.base_levels[MINING] = level;
    player.stats.xp[MINING] = xp_for(level);
    engine.tick();
    client.packets();
    client.op_loc(1, rock.1, rock.2, TypeId::from_int(rock.0 as i32));
    let mut said = Vec::new();
    for tick in 0..600 {
        // The client's keep-alive: a rock that takes over 100 ticks to give would log a silent
        // miner out (TIMEOUT_NO_RESPONSE, phases/logout.rs).
        if tick % 20 == 19 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
        let player = engine
            .harness_player(client.pid)
            .unwrap_or_else(|| panic!("the miner at {} is gone; said {said:?}", rock.0));
        if player.invs.get(&inv).unwrap().total(ore) > 0 {
            break;
        }
    }
    // The task's lines come in the ticks after the ore.
    for _ in 0..4 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    let _ = task;
    (client, said)
}

/// The rocks each mining task's text names, from cache 786's map (maps/l*_*.jm2): the loc, its
/// tile, the ore and the Mining level it takes.
#[test]
fn mining_the_named_rocks_completes_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (rock, ore, level, name, task) in [
            // "Mine some copper in the mining spot to the south-east of Lumbridge Swamp."
            (
                (3027, 3230, 3147),
                "copper_ore",
                1,
                "Take Your Pick",
                (1256, 12),
            ),
            // "Mine some clay in the mining spot north of the Champions' Guild."
            (
                (15503, 3180, 3372),
                "clay",
                1,
                "Clay of Champions",
                (1256, 19),
            ),
            // "Mine some iron ore from the Al Kharid mining spot."
            ((37307, 3302, 3302), "iron_ore", 15, "Iron On", (1257, 19)),
            // "Mine some silver from the mining spot north of Al Kharid."
            (
                (37304, 3294, 3301),
                "silver_ore",
                20,
                "Hi Ho, Silver",
                (1258, 9),
            ),
            // "Mine some coal in the mining spot south-west of Lumbridge Swamp."
            (
                (3233, 3144, 3148),
                "coal",
                30,
                "Everybody Loves Coal!",
                (1258, 0),
            ),
        ] {
            let (client, said) = mine(engine, rock, ore, level, task);
            assert!(
                completed(&said, name),
                "{name} from the rock at {rock:?}: {said:?}"
            );
            assert!(done(engine, &client, task.0, task.1), "{name}'s var");
            assert_eq!(overall(engine, &client), 1, "{name}: one task in total");
            let line = said
                .iter()
                .position(|m| m.starts_with("You manage to mine some"))
                .expect("the ore's message");
            let task_line = said
                .iter()
                .position(|m| m.starts_with("You have completed the Task"))
                .unwrap();
            assert!(line < task_line, "the ore, then the Task: {said:?}");
        }
    });
}

/// Rimmington's copper rock (cache 786's loc 9708, 2977,3247) is not the swamp's.
#[test]
fn copper_from_another_mine_does_not_complete_take_your_pick() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, said) = mine(engine, (9708, 2977, 3247), "copper_ore", 1, (1256, 12));
        assert!(!completed(&said, "Take Your Pick"), "{said:?}");
        assert!(!done(engine, &client, 1256, 12));
        assert_eq!(overall(engine, &client), 0);
    });
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// A new player beside the loc at (x, z) on `level`, holding `items` (obj, count) with the stats
/// `stats` (stat, level) set.
fn at_loc(
    engine: &mut Engine,
    name: &str,
    (x, level, z): (u16, u8, u16),
    items: &[(&str, u16)],
    stats: &[(usize, u16)],
) -> HarnessClient {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u16)> = items.iter().map(|&(n, c)| (obj_id(engine, n), c)).collect();
    let mut client = login(engine, name, 3222, 3218);
    let (sx, sz) = [
        (0, -1),
        (-1, 0),
        (0, 1),
        (1, 0),
        (-1, -1),
        (1, 1),
        (0, -2),
        (-2, 0),
        (0, 2),
        (2, 0),
    ]
    .into_iter()
    .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
    .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
    .expect("a walkable tile beside the loc");
    engine.harness_telejump(client.pid, sx, level, sz);
    let player = engine.harness_player_mut(client.pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, (id, count)) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, count as u32);
    }
    for &(stat, lvl) in stats {
        player.stats.levels[stat] = lvl;
        player.stats.base_levels[stat] = lvl;
        player.stats.xp[stat] = xp_for(lvl);
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

/// Smelts a bar at Lumbridge's furnace: the make-X dialogue's bar component `bar`, amount one.
fn smelt_at_lumbridge(
    engine: &mut Engine,
    name: &str,
    at: (u16, u8, u16),
    items: &[(&str, u16)],
    bar: &str,
) -> (HarnessClient, Vec<String>) {
    let mut client = at_loc(engine, name, at, items, &[(SMITHING, 40)]);
    client.op_loc(2, 3226, 3256, TypeId::from_int(45310));
    tick_said(engine, &mut client, 6);
    client.if_button(1, com("skillmulti2010_numbers:com_5"), 0xFFFF, TypeId::NULL);
    tick_said(engine, &mut client, 1);
    client.resume_pausebutton(com(bar), 0xFFFF);
    let said = tick_said(engine, &mut client, 20);
    (client, said)
}

const SMITHING: usize = 13;

/// "Belter of a Smelter" (task 86) and "One Day, You Shall Be a Fork" (task 113): a steel bar and
/// a silver bar smelted "in the Lumbridge furnace".
#[test]
fn smelting_steel_and_silver_at_lumbridge_completes_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, said) = smelt_at_lumbridge(
            engine,
            "task_steel",
            (3226, 0, 3256),
            &[("iron_ore", 1), ("coal", 2)],
            "skillmulti2010:d",
        );
        assert!(completed(&said, "Belter of a Smelter"), "{said:?}");
        assert!(
            !completed(&said, "One Day, You Shall Be a Fork"),
            "{said:?}"
        );
        let _ = client;
        let (client, said) = smelt_at_lumbridge(
            engine,
            "task_silver",
            (3226, 0, 3256),
            &[("silver_ore", 1)],
            "skillmulti2010:c",
        );
        assert!(completed(&said, "One Day, You Shall Be a Fork"), "{said:?}");
        let _ = client;
    });
}

/// "Just Add Water" (81), "Very Potter" (82) and "Hotpot" (83), in the Draynor Village potter's
/// house: a bucket of water on clay, soft clay on the wheel, a pot in the oven.
#[test]
fn the_draynor_potter_s_house_completes_just_add_water_very_potter_and_hotpot() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_loc(
            engine,
            "task_potter",
            (3089, 0, 3282),
            &[("clay", 1), ("bucket_water", 1)],
            &[(CRAFTING, 40)],
        );
        // The wheel and the oven are forceapproach=east: the player stands on their east side.
        engine.harness_telejump(client.pid, 3090, 0, 3282);
        tick_said(engine, &mut client, 2);
        client.if_button_t(
            BACKPACK,
            1,
            obj_id(engine, "bucket_water"),
            BACKPACK,
            0,
            obj_id(engine, "clay"),
        );
        let said = tick_said(engine, &mut client, 6);
        assert!(completed(&said, "Just Add Water"), "{said:?}");
        assert!(!completed(&said, "Very Potter"), "{said:?}");

        // The soft clay on the wheel.
        let slot = slot_of(engine, &client, "softclay");
        client.op_loc_t(
            3089,
            3282,
            TypeId::from_int(2642),
            BACKPACK,
            slot,
            obj_id(engine, "softclay"),
        );
        let said = tick_said(engine, &mut client, 6);
        let pl = engine.harness_player(client.pid).unwrap();
        assert!(pl.is_interface_open(905), "{said:?} at {:?}", pl.pathing.coord);
        client.resume_pausebutton(com("skillmulti2010:b"), 0xFFFF);
        let said = tick_said(engine, &mut client, 10);
        assert!(completed(&said, "Very Potter"), "{said:?}");
        assert!(!completed(&said, "Hotpot"), "{said:?}");

        // The unfired pot, slot 0, in the oven, approached from the west (see the clay ring's
        // firing).
        engine.harness_telejump(client.pid, 3093, 0, 3283);
        tick_said(engine, &mut client, 2);
        let slot = slot_of(engine, &client, "pot_unfired");
        client.op_loc_t(
            3094,
            3283,
            TypeId::from_int(11601),
            BACKPACK,
            slot,
            obj_id(engine, "pot_unfired"),
        );
        let mut said = Vec::new();
        for _ in 0..8 {
            said.extend(tick_said(engine, &mut client, 3));
            if completed(&said, "Hotpot") {
                break;
            }
        }
        // The pot can crack (stat_random); the task is for the fired one.
        let fired = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&engine.cache.invs.get_by_debugname("inv").unwrap().id)
            .unwrap()
            .total(obj_id(engine, "pot_empty"));
        assert_eq!(completed(&said, "Hotpot"), fired > 0, "{said:?}");
    });
}

const CRAFTING: usize = 12;

/// The backpack slot holding `name`.
fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let id = obj_id(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28)
        .find(|&s| backpack.get(s).is_some_and(|o| o.obj == id))
        .unwrap_or_else(|| panic!("{name} in the backpack"))
}

/// "Steel Justice" (108) and "A Body in the Sewers" (351): a steel longsword and a mithril
/// platebody smithed on the Draynor Sewers' anvil.
#[test]
fn the_draynor_sewers_anvil_completes_steel_justice_and_a_body_in_the_sewers() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (bar, bars, button, name) in [
            (
                "steel_bar",
                2,
                "smithing_new:smith_longsword_1",
                "Steel Justice",
            ),
            (
                "mithril_bar",
                5,
                "smithing_new:smith_platebody_1",
                "A Body in the Sewers",
            ),
        ] {
            let mut client = at_loc(
                engine,
                &format!("task_anvil_{bar}"),
                (3112, 0, 9689),
                &[("hammer", 1), (bar, bars)],
                &[(SMITHING, 80)],
            );
            client.op_loc_t(
                3112,
                9689,
                TypeId::from_int(2783),
                BACKPACK,
                1,
                obj_id(engine, bar),
            );
            tick_said(engine, &mut client, 6);
            client.if_button(1, com(button), 0xFFFF, TypeId::NULL);
            let said = tick_said(engine, &mut client, 8);
            assert!(completed(&said, name), "{name}: {said:?}");
        }
    });
}

const WOODCUTTING: usize = 8;
const FISHING: usize = 10;

/// Works the fishing spot `spot` with `op` until `said` holds the task line, or 600 ticks pass.
fn fish(
    engine: &mut Engine,
    player: &str,
    spot: &str,
    op: u8,
    items: &[(&str, u16)],
    task: &str,
) -> Vec<String> {
    let mut client = login(engine, player, 3222, 3218);
    let (nid, x, y, z) = beside(engine, spot);
    engine.harness_telejump(client.pid, x, y, z);
    world::calm(engine, x, z, 16);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u16)> = items.iter().map(|&(n, c)| (obj_id(engine, n), c)).collect();
    let p = engine.harness_player_mut(client.pid).unwrap();
    let backpack = p.invs.get_mut(&inv).unwrap();
    for (slot, (id, count)) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, count as u32);
    }
    p.stats.levels[FISHING] = 99;
    p.stats.base_levels[FISHING] = 99;
    p.stats.xp[FISHING] = xp_for(99);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client.op_npc(op, nid);
    let mut said = Vec::new();
    // A fishing spot moves on its ai_timer (fishing_movement.rs2) and the player stops fishing;
    // a player fishing again follows it, so the test does too when no fish has come for a while.
    let mut last_catch = 0;
    for tick in 0..600 {
        if tick % 20 == 19 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        let got = tick_said(engine, &mut client, 1);
        if got.iter().any(|line| line.starts_with("You catch")) {
            last_catch = tick;
        }
        said.extend(got);
        if completed(&said, task) {
            break;
        }
        if tick - last_catch >= 30 {
            let (nid, x, y, z) = beside(engine, spot);
            engine.harness_telejump(client.pid, x, y, z);
            client.op_npc(op, nid);
            last_catch = tick;
        }
    }
    said
}

/// "Shrimpin' Ain't Easy" (63): shrimp from the net spot east of Lumbridge Swamp (npc 4908).
#[test]
fn netting_shrimp_east_of_the_swamp_completes_shrimpin_aint_easy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = fish(
            engine,
            "task_shrimp",
            "0_50_49_saltfish",
            1,
            &[("net", 1)],
            "Shrimpin' Ain't Easy",
        );
        assert!(completed(&said, "Shrimpin' Ain't Easy"), "{said:?}");
    });
}

/// "And It Was THIS Big!" (84): a pike, baited, from the river east of Lumbridge Castle (npc 329).
#[test]
fn baiting_a_pike_in_the_river_completes_and_it_was_this_big() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = fish(
            engine,
            "task_pike",
            "0_50_50_freshfish",
            3,
            &[("fishing_rod", 1), ("fishing_bait", 200)],
            "And It Was THIS Big!",
        );
        assert!(completed(&said, "And It Was THIS Big!"), "{said:?}");
    });
}

/// "Lovely With a Squeeze of Lemon" (105): a salmon, fly-fished, from the same river.
#[test]
fn fly_fishing_a_salmon_in_the_river_completes_lovely_with_a_squeeze_of_lemon() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = fish(
            engine,
            "task_salmon",
            "0_50_50_freshfish",
            1,
            &[("fly_fishing_rod", 1), ("feather", 400)],
            "Lovely With a Squeeze of Lemon",
        );
        assert!(
            completed(&said, "Lovely With a Squeeze of Lemon"),
            "{said:?}"
        );
    });
}

/// "Weeping Willow" (106): willow logs from the willow east of Lumbridge Castle (loc 2372).
#[test]
fn cutting_the_willow_by_the_doomsayer_completes_weeping_willow() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_loc(
            engine,
            "task_willow",
            (3234, 0, 3230),
            &[("bronze_axe", 1)],
            &[(WOODCUTTING, 60)],
        );
        client.op_loc(1, 3234, 3230, TypeId::from_int(2372));
        let mut said = Vec::new();
        for tick in 0..600 {
            if tick % 20 == 19 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            said.extend(tick_said(engine, &mut client, 1));
            if completed(&said, "Weeping Willow") {
                break;
            }
        }
        assert!(completed(&said, "Weeping Willow"), "{said:?}");
    });
}

const COOKING: usize = 7;
const MAGIC: usize = 6;

/// "A Meal Fit For a Duke" (104): a lobster cooked on the range of Lumbridge Castle's kitchen.
#[test]
fn cooking_a_lobster_on_the_castle_range_completes_a_meal_fit_for_a_duke() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let range = engine
            .cache
            .locs
            .get_by_debugname("cooksquestrange")
            .unwrap()
            .id;
        let mut client = at_loc(
            engine,
            "task_duke_meal",
            (3212, 0, 3215),
            &[("raw_lobster", 1)],
            &[(COOKING, 99)],
        );
        set_varp(engine, &client, "cookquest", 2);
        client.op_loc_t(
            3212,
            3215,
            range,
            BACKPACK,
            0,
            obj_id(engine, "raw_lobster"),
        );
        let said = tick_said(engine, &mut client, 20);
        assert!(completed(&said, "A Meal Fit For a Duke"), "{said:?}");
    });
}

/// "Ease of Access" (109): the Lumbridge Teleport spell (magic:sb15).
#[test]
fn casting_lumbridge_teleport_completes_ease_of_access() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_loc(
            engine,
            "task_ease_access",
            (3222, 0, 3218),
            &[("lawrune", 1), ("airrune", 3), ("earthrune", 1)],
            &[(MAGIC, 31)],
        );
        client.if_button(1, com("magic:sb15"), 0xFFFF, TypeId::NULL);
        let said = tick_said(engine, &mut client, 20);
        assert!(completed(&said, "Ease of Access"), "{said:?}");
    });
}

const FIREMAKING: usize = 11;

/// Burns `log` with a tinderbox at `at`, in a client of Firemaking 99.
fn burn_at(engine: &mut Engine, name: &str, at: (u16, u8, u16), log: &str) -> Vec<String> {
    let mut client = at_loc(
        engine,
        name,
        at,
        &[("tinderbox", 1), (log, 1)],
        &[(FIREMAKING, 99)],
    );
    client.if_button_t(
        BACKPACK,
        0,
        obj_id(engine, "tinderbox"),
        BACKPACK,
        1,
        obj_id(engine, log),
    );
    tick_said(engine, &mut client, 20)
}

/// "Willow the Wisp of Smoke" (110): "Light a willow log fire on top of the Lumbridge Castle gatehouse."
#[test]
fn burning_willow_on_the_gatehouse_top_completes_willow_the_wisp_of_smoke() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = burn_at(engine, "task_willow_wisp", (3228, 2, 3214), "willow_logs");
        assert!(completed(&said, "Willow the Wisp of Smoke"), "{said:?}");
    });
}

/// "Are Yew As Fired Up As I Am?" (357): "Burn some yew logs atop the east gatehouse of Lumbridge Castle."
#[test]
fn burning_yew_on_the_gatehouse_top_completes_are_yew_as_fired_up() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = burn_at(engine, "task_yew_fired", (3228, 2, 3222), "yew_logs");
        assert!(completed(&said, "Are Yew As Fired Up As I Am?"), "{said:?}");
    });
}

/// The same logs burnt on the ground beside the castle count for neither task.
#[test]
fn burning_logs_below_the_gatehouse_completes_neither_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = burn_at(engine, "task_wrong_floor", (3240, 0, 3226), "yew_logs");
        assert!(said.iter().any(|m| m.contains("fire catches")), "{said:?}");
        assert!(
            !completed(&said, "Are Yew As Fired Up As I Am?"),
            "{said:?}"
        );
    });
}

/// Kills the first sewer zombie whose tile satisfies `at(x, z)` with a player's fists: gives the
/// game messages said.
fn kill_zombie(name: &'static str, at: impl Fn(u16, u16) -> bool + Send + 'static, expect: bool) {
    runner::on_loaded_engine(move |engine| {
        let ids: Vec<TypeId> = [
            "zombie_unarmed_sewer1",
            "zombie_unarmed_sewer2",
            "zombie_unarmed_sewer3",
            "zombie_unarmed_sewer4",
            "zombie_armed_sewer1",
            "zombie_armed_sewer2",
            "zombie_armed_sewer3",
            "zombie_armed_sewer4",
        ]
        .iter()
        .map(|n| engine.cache.npcs.get_by_debugname(n).unwrap().id)
        .collect();
        let mut client = login(engine, name, 3222, 3218);
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| {
                let c = n.npc.pathing.coord;
                ids.contains(&n.npc.uid.id()) && at(c.x(), c.z())
            })
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("a sewer zombie there");
        let (sx, sz) = [(0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (-1, -1)]
            .into_iter()
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a walkable tile beside the zombie");
        engine.harness_telejump(client.pid, sx, 0, sz);
        let player = engine.harness_player_mut(client.pid).unwrap();
        for skill in [0, 1, 2, 3] {
            player.stats.levels[skill] = 99;
            player.stats.base_levels[skill] = 99;
            player.stats.xp[skill] = xp_for(99);
        }
        // The stats alone leave the default life points; a sewer zombie's hits can kill that.
        life::set(player, 99 * life::SCALE);
        world::ready_to_fight(&mut client);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        client.op_npc(2, nid);
        let mut said = Vec::new();
        for tick in 0..120 {
            // One life point, so a hit kills; kept so a bite does not heal it back.
            if let Some(n) = engine.get_npc_mut(nid) {
                n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 1;
            }
            // Kept full, so the player outlives any run of the zombie's hits.
            if let Some(player) = engine.harness_player_mut(client.pid) {
                life::set(player, 99 * life::SCALE);
            }
            engine.tick();
            said.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert_eq!(completed(&said, "Draaaaaiiiiiins..."), expect, "{said:?}");
    });
}

/// A zombie killed in the walled chamber under the Draynor jail completes Draaaaaiiiiiins.
#[test]
fn killing_a_zombie_under_the_jail_completes_draaaaaiiiiiins() {
    let _turn = runner::take_turn(&TURN);
    kill_zombie(
        "task_zombie_jail",
        |x, z| (3115..=3126).contains(&x) && (9643..=9663).contains(&z),
        true,
    );
}

/// The same zombies elsewhere in the sewers complete nothing.
#[test]
fn killing_a_zombie_elsewhere_in_the_sewers_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    kill_zombie(
        "task_zombie_away",
        |x, z| !((3115..=3126).contains(&x) && (9643..=9663).contains(&z)),
        false,
    );
}

/// Mixes an uncooked cake at `mix_at`, bakes it on the castle range and adds the chocolate bar,
/// and says whether "Have your Cake and Eat It" (353) was completed.
fn cake_from_scratch(engine: &mut Engine, name: &str, mix_at: (u16, u16)) -> bool {
    let range = engine
        .cache
        .locs
        .get_by_debugname("cooksquestrange")
        .unwrap()
        .id;
    let mut client = at_loc(
        engine,
        name,
        (3212, 0, 3215),
        &[
            ("cake_tin", 1),
            ("pot_flour", 1),
            ("egg", 1),
            ("bucket_milk", 1),
            ("chocolate_bar", 1),
        ],
        &[(COOKING, 99)],
    );
    // Level 50 Cooking is needed for the chocolate cake; xp keeps the level when the
    // oven pays out.
    engine.harness_player_mut(client.pid).unwrap().stats.xp[COOKING] = 13_034_431;
    set_varp(engine, &client, "cookquest", 2);
    let back = engine.harness_player(client.pid).unwrap().pathing.coord;
    engine.harness_telejump(client.pid, mix_at.0, 0, mix_at.1);
    tick_said(engine, &mut client, 3);
    client.if_button_t(
        BACKPACK,
        0,
        obj_id(engine, "cake_tin"),
        BACKPACK,
        2,
        obj_id(engine, "egg"),
    );
    let mut said = tick_said(engine, &mut client, 4);
    engine.harness_telejump(client.pid, back.x(), 0, back.z());
    said.extend(tick_said(engine, &mut client, 3));
    let raw = slot_of(engine, &client, "uncooked_cake");
    client.op_loc_t(
        3212,
        3215,
        range,
        BACKPACK,
        raw,
        obj_id(engine, "uncooked_cake"),
    );
    said.extend(tick_said(engine, &mut client, 20));
    said.extend(tick_said(engine, &mut client, 10));
    let cake = slot_of(engine, &client, "cake");
    let choc = slot_of(engine, &client, "chocolate_bar");
    client.if_button_t(
        BACKPACK,
        cake,
        obj_id(engine, "cake"),
        BACKPACK,
        choc,
        obj_id(engine, "chocolate_bar"),
    );
    said.extend(tick_said(engine, &mut client, 12));
    completed(&said, "Have Your Cake and Eat It")
}

/// "Have your Cake and Eat It" (353): the cake mixed, baked and finished with chocolate in
/// Lumbridge Castle's kitchen.
#[test]
fn a_chocolate_cake_made_in_the_castle_kitchen_completes_have_your_cake_and_eat_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(cake_from_scratch(engine, "task_cake_kitchen", (3212, 3214)));
    });
}

/// The uncooked cake mixed outside the kitchen is not "from scratch in Lumbridge Castle's kitchen".
#[test]
fn a_cake_mixed_outside_the_kitchen_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(!cake_from_scratch(
            engine,
            "task_cake_outside",
            (3222, 3218)
        ));
    });
}

/// Opens the booth loc `booth` at (x, z) with Use-quickly and says whether "Money Down the Drayn" completed.
fn bank_booth_opened(engine: &mut Engine, name: &str, (x, z): (u16, u16), booth: i32) -> bool {
    let mut client = at_loc(engine, name, (x, 0, z), &[], &[]);
    client.op_loc(2, x, z, TypeId::from_int(booth));
    let said = tick_said(engine, &mut client, 8);
    completed(&said, "Money Down the Drayn")
}

/// "Money Down the Drayn" (98): the bank in Draynor Village (map square l48_50, booths at local
/// x=19 and x=24) opened.
#[test]
fn opening_the_draynor_bank_completes_money_down_the_drayn() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(bank_booth_opened(
            engine,
            "task_bank_draynor",
            (3091, 3243),
            2213
        ));
    });
}

/// The same booth loc in another map (l33_76.jm2, local 19,41) is not Draynor's bank.
#[test]
fn a_bank_booth_outside_draynor_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(!bank_booth_opened(
            engine,
            "task_bank_elsewhere",
            (2131, 4905),
            2214
        ));
    });
}

/// Climbs the loc `loc` at (x, z) on `level` with `op` and says whether `task` completed.
fn climbed(
    engine: &mut Engine,
    name: &str,
    (x, level, z): (u16, u8, u16),
    from: (u16, u16),
    op: u8,
    loc: i32,
    task: &str,
) -> bool {
    let mut client = at_loc(engine, name, (x, level, z), &[], &[]);
    engine.harness_telejump(client.pid, from.0, level, from.1);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client.op_loc(op, x, z, TypeId::from_int(loc));
    let said = tick_said(engine, &mut client, 20);
    completed(&said, task)
}

/// "Master of All I Survey" (64): the castle's ladder (loc 36771, l50_50 local 7,23 on level 2)
/// up onto the roof ramparts (level 3, local x 6-10, z 14-23).
#[test]
fn climbing_to_the_castle_roof_completes_master_of_all_i_survey() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(climbed(
            engine,
            "task_roof",
            (3207, 2, 3223),
            (3208, 3223),
            1,
            36771,
            "Master of All I Survey"
        ));
    });
}

/// Another ladder (36768, level 0 to 1) lands outside the roof.
#[test]
fn climbing_a_ladder_that_does_not_reach_the_roof_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(!climbed(
            engine,
            "task_roof_not",
            (3229, 0, 3213),
            (3229, 3212),
            1,
            36768,
            "Master of All I Survey"
        ));
    });
}

/// "Tower Power" (76): the Wizards' Tower spiral stairs up to the top floor (level 2).
#[test]
fn climbing_the_wizards_tower_to_the_top_completes_tower_power() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(climbed(
            engine,
            "task_tower",
            (3103, 1, 3159),
            (3105, 3159),
            2,
            12537,
            "Tower Power"
        ));
    });
}

/// The tower's ground floor stairs (loc 12536) reach the first floor, not the top.
#[test]
fn climbing_the_wizards_tower_ground_floor_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(!climbed(
            engine,
            "task_tower_low",
            (3103, 0, 3159),
            (3105, 3159),
            1,
            12536,
            "Tower Power"
        ));
    });
}

/// A free tile the keeper at (x, z) could step to, for a player to trade from (behind a counter
/// the keeper's own tile is not reachable).
fn beside_npc(x: u16, y: u8, z: u16) -> (u16, u16) {
    [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    y,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a tile beside the shopkeeper")
}

/// Trades with the nearest `npc` (op 3, Trade) and returns the messages.
fn trade_with(engine: &mut Engine, name: &str, npc: &str) -> (HarnessClient, Vec<String>) {
    let (nid, x, y, z) = beside(engine, npc);
    let mut client = login(engine, name, 3222, 3218);
    let (sx, sz) = beside_npc(x, y, z);
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client.op_npc(3, nid);
    let said = tick_said(engine, &mut client, 8);
    (client, said)
}

/// "Window Shopping" (67): the general store (shop generalshop1) opened.
#[test]
fn opening_the_lumbridge_general_store_completes_window_shopping() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_c, said) = trade_with(engine, "task_window", "generalshopkeeper1");
        assert!(completed(&said, "Window Shopping"), "{said:?}");
    });
}

/// Hank's shop is not the general store.
#[test]
fn opening_hank_s_shop_does_not_complete_window_shopping() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_c, said) = trade_with(engine, "task_window_not", "lum_fish_shopkeeper");
        assert!(!completed(&said, "Window Shopping"), "{said:?}");
    });
}

/// Sells `item` to `shop_npc` (Sell 1 from the backpack) and says whether "The Fruit of the Sea" completed.
fn sold_to(engine: &mut Engine, name: &str, shop_npc: &str, item: &str) -> bool {
    let (nid, x, y, z) = beside(engine, shop_npc);
    let mut client = login(engine, name, 3222, 3218);
    let (sx, sz) = beside_npc(x, y, z);
    engine.harness_telejump(client.pid, sx, y, sz);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = obj_id(engine, item);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(0, obj, 1);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client.op_npc(3, nid);
    let mut said = Vec::new();
    for _ in 0..10 {
        said.extend(tick_said(engine, &mut client, 1));
        if engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(620)
        {
            break;
        }
    }
    client.if_button(2, com("shop_template_side:inventory_layer"), 0, obj);
    said.extend(tick_said(engine, &mut client, 4));
    completed(&said, "The Fruit of the Sea")
}

/// "The Fruit of the Sea" (79): a raw shrimp sold to Hank's fishing shop.
#[test]
fn selling_raw_shrimp_to_hank_completes_the_fruit_of_the_sea() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(sold_to(
            engine,
            "task_fruit",
            "lum_fish_shopkeeper",
            "raw_shrimp"
        ));
    });
}

/// Another item to Hank, or the shrimp to the general store, completes nothing.
#[test]
fn selling_something_else_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(!sold_to(
            engine,
            "task_fruit_item",
            "lum_fish_shopkeeper",
            "raw_herring"
        ));
        assert!(!sold_to(
            engine,
            "task_fruit_shop",
            "generalshopkeeper1",
            "raw_shrimp"
        ));
    });
}

/// Casts Fire Blast (magic:sb32) at the first goblin standing where `at` holds, and says whether
/// "Blast and Hellfire" was completed.
fn fire_blast_goblin(engine: &mut Engine, name: &str, at: impl Fn(u16, u16) -> bool) -> bool {
    let ids: Vec<TypeId> = (12353..=12361)
        .map(|n| {
            engine
                .cache
                .npcs
                .get_by_debugname(&format!("goblin_{n}"))
                .unwrap()
                .id
        })
        .collect();
    let mut client = login(engine, name, 3222, 3218);
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let c = n.npc.pathing.coord;
            ids.contains(&n.npc.uid.id()) && c.y() == 0 && at(c.x(), c.z())
        })
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("a goblin there");
    // The spell is for this goblin where it stands: one that wanders off can leave the town, or put
    // a wall between.
    world::hold(engine, nid);
    world::calm(engine, x, z, 16);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    // Combat 99s, so no goblin or spider is aggressive and nothing else holds the player in combat.
    for stat in 0..=6 {
        player.stats.base_levels[stat] = 99;
        player.stats.levels[stat] = 99;
    }
    player.combat_level = 126;
    let backpack = player.invs.get_mut(&inv).expect("backpack");
    // Death 1, fire 5, air 4.
    for (slot, (obj, count)) in [(560u16, 10), (554, 50), (556, 40)].into_iter().enumerate() {
        backpack.set(slot as u16, TypeId::new(obj), count);
    }
    // 289's single-combat check counts a fight as eight ticks from %lastcombat.
    for _ in 0..10 {
        engine.tick();
    }
    let (sx, sz) = [(2i16, 0i16), (-2, 0), (0, 2), (0, -2)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(sx, sz)| {
            !rsmod::is_flagged(sx, sz, 0, 0x100 | 0x200000)
                && rsmod::has_line_of_sight(0, sx, sz, x, z, 1, 1, 1, 1, 0)
        })
        .expect("a walkable tile in sight of the goblin");
    engine.harness_telejump(client.pid, sx, 0, sz);
    engine.tick();
    client.packets();
    client.op_npc_t(nid, com("magic:sb32"), 0xFFFF, TypeId::NULL);
    let mut said = Vec::new();
    for tick in 0..20 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
        if tick % 4 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
    }
    let player = engine.harness_player(client.pid).unwrap();
    let deaths = player.invs.get(&inv).unwrap().total(TypeId::new(560));
    assert_eq!(deaths, 9, "one Fire Blast was cast: {said:?}");
    completed(&said, "Blast and Hellfire")
}

/// "Blast and Hellfire" (task 354): "Cast Fire Blast at a Lumbridge tutor's training dummy, or a
/// goblin or spider in Lumbridge." A goblin east of the castle completes it.
#[test]
fn fire_blast_at_a_lumbridge_goblin_completes_blast_and_hellfire() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(fire_blast_goblin(engine, "task_blast_lumb", |x, z| {
            (3230..=3263).contains(&x) && (3218..=3262).contains(&z)
        }));
    });
}

/// A goblin outside Lumbridge (by Draynor Manor, x 3141-3146) completes nothing.
#[test]
fn fire_blast_at_a_goblin_outside_lumbridge_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert!(!fire_blast_goblin(engine, "task_blast_away", |x, z| x
            < 3150
            && z < 4000));
    });
}

/// The water altar inside the Water Temple (loc 2480, l54_75 at 27,35: 3483,4835).
const WATER_ALTAR: (u16, u8, u16) = (3483, 0, 4835);
const RUNECRAFT: usize = 20;

/// Binds `essence` pure essence at the water altar at Runecrafting `level`, and gives what was said.
fn bind_water_runes(engine: &mut Engine, name: &str, level: u16, essence: u16) -> Vec<String> {
    let mut client = at_loc(
        engine,
        name,
        WATER_ALTAR,
        &[("blankrune", essence)],
        &[(RUNECRAFT, level)],
    );
    let slot = slot_of(engine, &client, "blankrune");
    client.op_loc_t(
        WATER_ALTAR.0,
        WATER_ALTAR.2,
        TypeId::from_int(2480),
        BACKPACK,
        slot,
        obj_id(engine, "blankrune"),
    );
    tick_said(engine, &mut client, 12)
}

/// "Slippery When Wet" (task 88): "Craft a water rune at the Water Altar." One essence at level
/// 5 binds one water rune: 88, not 356.
#[test]
fn a_water_rune_at_the_water_altar_completes_slippery_when_wet() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = bind_water_runes(engine, "task_water1", 5, 1);
        assert!(completed(&said, "Slippery When Wet"), "{said:?}");
        assert!(!completed(&said, "Not Waving But Drowning"), "{said:?}");
    });
}

/// "Not Waving But Drowning" (task 356): "Craft at least 100 water runes simultaneously". At
/// level 99 each essence binds six (99 / 19 + 1): 17 essence make 102 in one bind.
#[test]
fn a_hundred_water_runes_in_one_bind_completes_not_waving_but_drowning() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let said = bind_water_runes(engine, "task_water100", 99, 17);
        assert!(completed(&said, "Not Waving But Drowning"), "{said:?}");
    });
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj_id(engine, name))
}

/// Uses held obj `used` on held obj `on` (IF_BUTTONT).
fn use_held(engine: &Engine, client: &mut HarnessClient, used: &str, on: &str) {
    let (us, os) = (slot_of(engine, client, used), slot_of(engine, client, on));
    client.if_button_t(
        BACKPACK,
        us,
        obj_id(engine, used),
        BACKPACK,
        os,
        obj_id(engine, on),
    );
}

/// Casts Lvl-3 Enchant (magic:sb24) on the held strung ruby amulet.
fn enchant_ruby_amulet(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let slot = slot_of(engine, client, "strung_ruby_amulet");
    client.if_button_t(
        com("magic:sb24"),
        0xFFFF,
        TypeId::NULL,
        BACKPACK,
        slot,
        obj_id(engine, "strung_ruby_amulet"),
    );
    tick_said(engine, client, 6)
}

/// "Building Up Strength" (task 352): "Create an amulet of strength, performing each step in
/// Lumbridge." Gold smelted at Lumbridge's furnace, a ruby cut, the amulet cast there, wool sheared
/// in the pen north of the castle and spun on the castle's wheel, the amulet strung, then
/// enchanted: the enchant completes it.
#[test]
fn every_step_of_an_amulet_of_strength_in_lumbridge_completes_building_up_strength() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, said) = smelt_at_lumbridge(
            engine,
            "task_strength",
            (3226, 0, 3256),
            &[
                ("gold_ore", 1),
                ("uncut_ruby", 1),
                ("chisel", 1),
                ("amulet_mould", 1),
                ("shears", 1),
                ("cosmicrune", 1),
                ("firerune", 5),
            ],
            "skillmulti2010:e",
        );
        assert_eq!(held(engine, &client, "gold_bar"), 1, "{said:?}");
        let player = engine.harness_player_mut(client.pid).unwrap();
        // Level 99 with its xp (in tenths), or the levels fall back to the xp's.
        for (stat, lvl) in [(CRAFTING, 99), (MAGIC, 99)] {
            player.stats.levels[stat] = lvl;
            player.stats.base_levels[stat] = lvl;
            player.stats.xp[stat] = 130_344_310;
        }
        let mut all = said;

        use_held(engine, &mut client, "chisel", "uncut_ruby");
        all.extend(tick_said(engine, &mut client, 4));
        assert_eq!(held(engine, &client, "ruby"), 1, "{all:?}");

        let slot = slot_of(engine, &client, "gold_bar");
        client.op_loc_t(
            3226,
            3256,
            TypeId::from_int(45310),
            BACKPACK,
            slot,
            obj_id(engine, "gold_bar"),
        );
        all.extend(tick_said(engine, &mut client, 6));
        client.if_button(1, com("crafting_gold:ruby_amulet"), 0xFFFF, TypeId::NULL);
        all.extend(tick_said(engine, &mut client, 6));
        assert_eq!(held(engine, &client, "unstrung_ruby_amulet"), 1, "{all:?}");

        // A sheep of the pen (289's sheep get away one time in four).
        let unshorn = engine
            .cache
            .npcs
            .get_by_debugname("sheepunsheered")
            .unwrap()
            .id;
        for _ in 0..12 {
            let (nid, x, z) = engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .filter(|n| n.npc.base_type == unshorn)
                .map(|n| {
                    let c = n.npc.pathing.coord;
                    (n.npc.uid.nid(), c.x(), c.z())
                })
                .find(|&(_, x, z)| (3194..=3211).contains(&x) && (3254..=3274).contains(&z))
                .expect("an unshorn sheep in the pen");
            engine.harness_telejump(client.pid, x, 0, z + 1);
            tick_said(engine, &mut client, 3);
            client.op_npc(1, nid);
            all.extend(tick_said(engine, &mut client, 15));
            if held(engine, &client, "wool") > 0 {
                break;
            }
        }
        assert_eq!(held(engine, &client, "wool"), 1, "{all:?}");

        engine.harness_telejump(client.pid, 3209, 1, 3213);
        tick_said(engine, &mut client, 2);
        let slot = slot_of(engine, &client, "wool");
        client.op_loc_t(
            3209,
            3212,
            TypeId::from_int(36970),
            BACKPACK,
            slot,
            obj_id(engine, "wool"),
        );
        all.extend(tick_said(engine, &mut client, 8));
        assert_eq!(held(engine, &client, "ball_of_wool"), 1, "{all:?}");

        use_held(engine, &mut client, "ball_of_wool", "unstrung_ruby_amulet");
        all.extend(tick_said(engine, &mut client, 4));
        assert_eq!(held(engine, &client, "strung_ruby_amulet"), 1, "{all:?}");
        assert!(!completed(&all, "Building Up Strength"), "{all:?}");

        let said = enchant_ruby_amulet(engine, &mut client);
        assert_eq!(held(engine, &client, "amulet_of_strength"), 1, "{said:?}");
        assert!(completed(&said, "Building Up Strength"), "{said:?}");
    });
}

/// An amulet of strength enchanted in Lumbridge from a strung amulet made elsewhere completes
/// nothing.
#[test]
fn enchanting_a_strung_ruby_amulet_alone_completes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_loc(
            engine,
            "task_strength_none",
            (3226, 0, 3256),
            &[
                ("strung_ruby_amulet", 1),
                ("cosmicrune", 1),
                ("firerune", 5),
            ],
            &[(MAGIC, 99)],
        );
        let said = enchant_ruby_amulet(engine, &mut client);
        assert_eq!(held(engine, &client, "amulet_of_strength"), 1, "{said:?}");
        assert!(!completed(&said, "Building Up Strength"), "{said:?}");
    });
}

/// Soft clay on a ring mould makes an unfired clay ring at Crafting 4, for 11.5 xp; at 3 it does
/// not.
#[test]
fn soft_clay_on_a_ring_mould_makes_an_unfired_clay_ring() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (level, made) in [(4u16, 1u32), (3, 0)] {
            let mut client = at_loc(
                engine,
                &format!("task_ring_mould_{level}"),
                (3222, 0, 3218),
                &[("softclay", 1), ("ring_mould", 1)],
                &[(CRAFTING, level)],
            );
            let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
            use_held(engine, &mut client, "softclay", "ring_mould");
            let said = tick_said(engine, &mut client, 4);
            assert_eq!(
                held(engine, &client, "clay_ring_unfired"),
                made,
                "{level}: {said:?}"
            );
            assert_eq!(held(engine, &client, "softclay"), 1 - made, "{level}");
            let gained = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp;
            assert_eq!(gained, if made == 1 { 115 } else { 0 }, "{level}");
        }
    });
}

/// "Artisan Crafting" (task 99): "Create a clay ring." The unfired ring in the Draynor potter's
/// oven (at Crafting 99 nothing cracks) makes one, for 8.5 xp.
#[test]
fn firing_a_clay_ring_completes_artisan_crafting() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_loc(
            engine,
            "task_clay_ring",
            (3094, 0, 3283),
            &[("clay_ring_unfired", 1)],
            &[(CRAFTING, 99)],
        );
        // The oven (l48_51, 22 19, rotation 2) is approached from the west: its forceapproach=east
        // turns with it.
        engine.harness_telejump(client.pid, 3093, 0, 3283);
        tick_said(engine, &mut client, 2);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
        client.op_loc_t(
            3094,
            3283,
            TypeId::from_int(11601),
            BACKPACK,
            0,
            obj_id(engine, "clay_ring_unfired"),
        );
        let said = tick_said(engine, &mut client, 12);
        assert_eq!(held(engine, &client, "clay_ring"), 1, "{said:?}");
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp,
            85
        );
        assert!(completed(&said, "Artisan Crafting"), "{said:?}");
    });
}
