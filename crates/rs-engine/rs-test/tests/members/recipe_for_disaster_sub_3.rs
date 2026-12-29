//! Recipe for Disaster: Freeing Pirate Pete (quest 164), the end of it: the
//! cooked fishcake used on Pirate Pete finishes the quest.
//!
//! Sources: rs-majula-spec 647/quests/recipe_for_disaster_sub_3.toml (the
//! quest's varpbit 1895, values 10 and 110, from cache quest 164's
//! masterquestvarpbit); the wiki's quest page and transcript give the rewards
//! (1000 xp each in Cooking, Crafting, Fishing and Smithing).

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, converse_until, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::subject::ScriptSubject;

/// Pirate Pete's loc (`hundred_pirate_base`), map l29_83 tile 6,11.
const PETE: (u16, u16) = (1862, 5323);
const COOKING: usize = 7;
const CRAFTING: usize = 12;
const FISHING: usize = 10;
const SMITHING: usize = 13;

fn varpbit_named(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let value = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int() as u32;
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32
}

fn set_varpbit(engine: &mut Engine, client: &HarnessClient, name: &str, value: u32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (basevar, start) = (bit.basevar, u32::from(bit.start_bit));
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    let mask = (((1u64 << width) - 1) as u32) << start;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let old = player.vars.get(basevar).as_int() as u32;
    player.vars.set(
        basevar,
        VarValue::Int(((old & !mask) | (value << start)) as i32),
    );
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn login(engine: &mut Engine, name: &str, stage: u32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    set_varpbit(engine, &client, "hundred_pirate_quest_var", stage);
    engine.harness_telejump(client.pid, PETE.0 + 1, 0, PETE.1);
    engine.tick();
    engine.tick();
    client.packets();
    client
}

/// The cooked fishcake (slot 0) used on Pete, then the tick wait.
fn feed_pete(engine: &mut Engine, client: &mut HarnessClient) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let cake = obj(engine, "hundred_pirate_fishcake");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(0, cake, 1);
    let pete = engine
        .cache
        .locs
        .get_by_debugname("hundred_pirate_base")
        .unwrap()
        .id;
    client.op_loc_t(PETE.0, PETE.1, pete, BACKPACK, 0, cake);
    for _ in 0..10 {
        engine.tick();
        client.packets();
    }
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

/// With the cook's recipe learnt (stage 60) the fishcake frees Pete: the
/// quest is complete (110).
#[test]
fn fishcake_on_pete_completes_the_quest() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_done", 60);
        feed_pete(engine, &mut client);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            110
        );
    });
}

/// The reward is 1000 xp each in Cooking, Crafting, Fishing and Smithing.
#[test]
fn completion_pays_a_thousand_xp_in_four_skills() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_xp", 60);
        let before: Vec<i32> = [COOKING, CRAFTING, FISHING, SMITHING]
            .iter()
            .map(|&s| xp(engine, &client, s))
            .collect();
        feed_pete(engine, &mut client);
        for (i, s) in [COOKING, CRAFTING, FISHING, SMITHING].iter().enumerate() {
            // The engine counts xp in tenths.
            assert_eq!(xp(engine, &client, *s) - before[i], 10_000, "skill {s}");
        }
    });
}

/// A player who has not started the quest is not freed by the fishcake.
#[test]
fn fishcake_before_the_quest_does_nothing() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_early", 0);
        feed_pete(engine, &mut client);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            0
        );
    });
}

fn qp(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine.cache.varps.get_by_debugname("qp").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// Inspecting Pete at the start (0) has Aris explain the fishcakes and starts
/// the quest (10).
#[test]
fn inspecting_pete_starts_the_quest() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_start", 0);
        let pete = engine
            .cache
            .locs
            .get_by_debugname("hundred_pirate_base")
            .unwrap()
            .id;
        client.op_loc(1, PETE.0, PETE.1, pete);
        converse(engine, &mut client, &[], 80);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            10
        );
    });
}

/// Finishing the quest pays its one quest point.
#[test]
fn completion_pays_one_quest_point() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_qp", 60);
        let before = qp(engine, &client);
        feed_pete(engine, &mut client);
        assert_eq!(qp(engine, &client) - before, 1);
    });
}

/// The quest list's row 164 (View) opens the quest's journal, started and
/// complete.
#[test]
fn the_quest_list_row_opens_the_journal() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_journal", 110);
        client.if_button(1, com("questlist_v4:quests"), 164, rs_ver::TypeId::NULL);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.tick();
            texts.extend(server::settexts(&client.packets()));
        }
        let all: String = texts
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            all.contains("Recipe for Disaster: Freeing Pirate Pete"),
            "{all:?}"
        );
        assert!(all.contains("QUEST COMPLETE"), "{all:?}");
    });
}

// ---- Part 2: the cook, the ingredients and the fishcake ----

/// Lumbridge castle's cook-o-matic (`cooksquestrange`, loc 114), 1x2.
const RANGE: (u16, u16, u16) = (114, 3212, 3215);

fn set_varp_named(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// Backpack contents from slot 0 on.
fn hold(engine: &mut Engine, client: &HarnessClient, items: &[&str]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<TypeId> = items.iter().map(|n| obj(engine, n)).collect();
    let pack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        pack.set(slot as u16, id, 1);
    }
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id)
}

/// Item `from` (slot) used on item `to` (slot).
fn use_item(engine: &mut Engine, client: &mut HarnessClient, from: (u16, &str), to: (u16, &str)) {
    let (a, b) = (obj(engine, from.1), obj(engine, to.1));
    client.if_button_t(BACKPACK, from.0, a, BACKPACK, to.0, b);
    for _ in 0..4 {
        engine.tick();
        client.packets();
    }
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let pack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28).find(|&s| pack.has_at(s, id)).expect("item held")
}

fn at_cook(engine: &mut Engine, name: &str, stage: u32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    set_varp_named(engine, &client, "cookquest", 2);
    set_varpbit(engine, &client, "hundred_pirate_quest_var", stage);
    let cook = engine.cache.npcs.get_by_debugname("cook").unwrap().id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == cook)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .expect("the Cook is spawned");
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a tile beside the Cook");
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

/// At stage 10 the Cook reads out the recipe (stage 15); each topic asked
/// unlocks its ingredient step.
#[test]
fn the_cook_teaches_the_recipe() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_cook(engine, "rfd_cook_menu", 10);
        talk_to(&mut client, nid);
        let said = converse(
            engine,
            &mut client,
            &[
                "Where do I get Ground Cod?",
                "Where do I get Ground Kelp?",
                "Where do I get Ground Giant",
                "Where do I get Breadcrumbs?",
                "Thanks!",
            ],
            400,
        );
        assert!(
            said.said("Ground Giant Crab Meat and Breadcrumbs"),
            "{said:?}"
        );
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            15
        );
        for bit in [
            "hundred_pirate_cod_intro",
            "hundred_pirate_kelp_intro",
            "hundred_pirate_meat_intro",
            "hundred_pirate_crumb_intro",
        ] {
            assert_eq!(varpbit_named(engine, &client, bit), 1, "{bit}");
        }
    });
}

/// With all four ground ingredients in the pack, the Cook says it is easy
/// and the quest reaches the cook-ready stage (60).
#[test]
fn the_cook_with_all_ingredients() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_cook(engine, "rfd_cook_all", 15);
        hold(
            engine,
            &client,
            &[
                "hundred_pirate_ground_cod",
                "hundred_pirate_ground_kelp",
                "hundred_pirate_ground_giant_crab_meat",
                "hundred_pirate_breadcrumbs",
            ],
        );
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[], 400);
        assert!(said.said("really IS that easy"), "{said:?}");
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            60
        );
    });
}

/// Grind, slice, combine, then cook the raw fishcake on the range.
#[test]
fn from_the_cook_to_a_cooked_fishcake() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_cook(engine, "rfd_fishcake", 10);
        talk_to(&mut client, nid);
        converse(
            engine,
            &mut client,
            &[
                "Where do I get Ground Cod?",
                "Where do I get Ground Kelp?",
                "Where do I get Ground Giant",
                "Where do I get Breadcrumbs?",
                "Thanks!",
            ],
            400,
        );
        hold(
            engine,
            &client,
            &[
                "pestle_and_mortar",
                "knife",
                "raw_cod",
                "hundred_pirate_kelp",
                "hundred_pirate_giant_crab_meat",
                "bread",
            ],
        );
        use_item(
            engine,
            &mut client,
            (0, "pestle_and_mortar"),
            (2, "raw_cod"),
        );
        assert_eq!(total(engine, &client, "hundred_pirate_ground_cod"), 1);
        use_item(
            engine,
            &mut client,
            (0, "pestle_and_mortar"),
            (3, "hundred_pirate_kelp"),
        );
        assert_eq!(total(engine, &client, "hundred_pirate_ground_kelp"), 1);
        use_item(
            engine,
            &mut client,
            (0, "pestle_and_mortar"),
            (4, "hundred_pirate_giant_crab_meat"),
        );
        assert_eq!(
            total(engine, &client, "hundred_pirate_ground_giant_crab_meat"),
            1
        );
        use_item(engine, &mut client, (1, "knife"), (5, "bread"));
        assert_eq!(total(engine, &client, "hundred_pirate_breadcrumbs"), 1);
        let a = slot_of(engine, &client, "hundred_pirate_ground_cod");
        let b = slot_of(engine, &client, "hundred_pirate_ground_kelp");
        use_item(
            engine,
            &mut client,
            (a, "hundred_pirate_ground_cod"),
            (b, "hundred_pirate_ground_kelp"),
        );
        assert_eq!(total(engine, &client, "hundred_pirate_raw_fishcake"), 1);
        assert_eq!(total(engine, &client, "hundred_pirate_ground_cod"), 0);

        let raw = obj(engine, "hundred_pirate_raw_fishcake");
        let slot = slot_of(engine, &client, "hundred_pirate_raw_fishcake");
        engine.harness_telejump(client.pid, 3211, 0, 3214);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        set_cooking(engine, &client, 99);
        client.op_loc_t(RANGE.1, RANGE.2, TypeId::from(RANGE.0), BACKPACK, slot, raw);
        for _ in 0..20 {
            engine.tick();
            client.packets();
        }
        assert_eq!(total(engine, &client, "hundred_pirate_raw_fishcake"), 0);
        assert_eq!(total(engine, &client, "hundred_pirate_fishcake"), 1);
    });
}

// ---- Part 3: Murphy, the dive and the Mogres ----

/// The first spawned npc named `debugname`, with a free tile beside it: the
/// player stands there at quest stage `stage`.
fn at_npc(engine: &mut Engine, name: &str, debugname: &str, stage: u32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    set_varpbit(engine, &client, "hundred_pirate_quest_var", stage);
    let id = engine.cache.npcs.get_by_debugname(debugname).unwrap().id;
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
        .unwrap_or_else(|| panic!("{debugname} is spawned"));
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn wear(engine: &mut Engine, client: &HarnessClient, items: &[&str]) {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let ids: Vec<TypeId> = items.iter().map(|n| obj(engine, n)).collect();
    let inv = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&worn)
        .unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        inv.set(slot as u16, id, 1);
    }
}

/// Murphy at stage 15 tells of the breathing gear; the quest reaches the
/// Murphy stage (20).
#[test]
fn murphy_tells_of_the_diving_gear() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_murphy_a", "murphy", 15);
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[TOPIC], 400);
        assert!(said.said("fishbowl"), "{said:?}");
        assert!(said.said("how to rig up"), "{said:?}");
        assert!(said.said("any other way to check. If you"), "{said:?}");
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            20
        );
    });
}

/// Murphy trades a fishbowl for the diving gear on the first dive.
#[test]
fn murphy_makes_the_diving_gear_from_a_fishbowl() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_murphy_b", "murphy", 20);
        hold(engine, &client, &["fishbowl_empty"]);
        talk_to(&mut client, nid);
        converse(
            engine,
            &mut client,
            &[TOPIC, "I certainly am", "Not just yet"],
            400,
        );
        assert_eq!(total(engine, &client, "hundred_pirate_diving_backpack"), 1);
        assert_eq!(total(engine, &client, "hundred_pirate_diving_helmet"), 1);
        assert_eq!(total(engine, &client, "fishbowl_empty"), 0);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_first_dive"),
            1
        );
    });
}

/// Geared up, Murphy takes the player under the sea (level 1 of region 46,148).
#[test]
fn murphy_takes_a_geared_player_diving() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_murphy_c", "murphy", 20);
        set_varpbit(engine, &client, "hundred_pirate_first_dive", 1);
        wear(
            engine,
            &client,
            &[
                "hundred_pirate_diving_helmet",
                "hundred_pirate_diving_backpack",
            ],
        );
        talk_to(&mut client, nid);
        dive(engine, &mut client);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x() >> 6, c.z() >> 6, c.y()), (46, 148, 1), "{c:?}");
    });
}

/// Without the gear worn Murphy refuses to dive.
#[test]
fn murphy_will_not_dive_without_gear_worn() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_murphy_d", "murphy", 20);
        set_varpbit(engine, &client, "hundred_pirate_first_dive", 1);
        hold(
            engine,
            &client,
            &[
                "hundred_pirate_diving_helmet",
                "hundred_pirate_diving_backpack",
            ],
        );
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, DIVE, 400);
        assert!(said.said("properly geared up"), "{said:?}");
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_ne!(c.x() >> 6, 46);
    });
}

/// Nung asks for five mudskipper hides (stage 20 -> 30), takes them
/// (-> 40), then takes a needle and three bronze wire (-> 50).
#[test]
fn nung_asks_for_hides_then_wire() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_nung", "100_pirate_mogre_nung", 20);
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[], 400);
        assert!(said.said("5 big skippy skins"), "{said:?}");
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            30
        );

        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let hide = obj(engine, "hundred_pirate_mudskipper_hide");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, hide, 5);
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[], 400);
        assert!(said.said("needle"), "{said:?}");
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            40
        );
        assert_eq!(total(engine, &client, "hundred_pirate_mudskipper_hide"), 0);

        let needle = obj(engine, "needle");
        let wire = obj(engine, "bronzecraftwire");
        let pack = engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap();
        pack.set(0, needle, 1);
        pack.set(1, wire, 3);
        talk_to(&mut client, nid);
        converse(engine, &mut client, &[], 400);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_quest_var"),
            50
        );
        assert_eq!(total(engine, &client, "needle"), 0);
        assert_eq!(total(engine, &client, "bronzecraftwire"), 0);
    });
}

/// A Mogre guard talks in the fishy tongue at any stage.
#[test]
fn the_mogre_guard_talks() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_guard", "100_pirate_mogre_guard", 20);
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[], 400);
        assert!(said.said("big skippies"), "{said:?}");
    });
}

/// `OPLOC1` on a loc at `(x, z)`, then `ticks` cycles; the chat lines told.
fn op_loc1(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    ticks: usize,
) -> Vec<String> {
    let loc = engine.cache.locs.get_by_debugname(loc).unwrap().id;
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// The chain's loc (`anchor_middle`), level 1 of region 46,148 tile 19,5.
const ANCHOR: (u16, u16) = (2963, 9477);
/// A kelp picking point, tile 5,8.
const KELP: (u16, u16) = (2949, 9480);

/// Murphy dives a geared player; down there the kelp is picked, the chain
/// is refused with rocks in the pack and climbed once they are dropped, and
/// Murphy refuses a heavy diver.
#[test]
fn the_dive_kelp_and_the_chain_back_to_port() {
    runner::on_loaded_engine(|engine| {
        // Too heavy: refused, still on the surface.
        let (mut client, nid) = at_npc(engine, "rfd_dive_a", "murphy", 20);
        set_varpbit(engine, &client, "hundred_pirate_first_dive", 1);
        wear(
            engine,
            &client,
            &[
                "hundred_pirate_diving_helmet",
                "hundred_pirate_diving_backpack",
            ],
        );
        hold(
            engine,
            &client,
            &["rune_platebody", "rune_platebody", "rune_platebody"],
        );
        engine.tick();
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, DIVE, 400);
        assert!(said.said("too heavy"), "{said:?}");
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_ne!(c.x() >> 6, 46);

        // Light: down they go.
        hold(
            engine,
            &client,
            &["cooked_meat", "cooked_meat", "cooked_meat"],
        );
        for _ in 0..2 {
            engine.tick();
        }
        talk_to(&mut client, nid);
        dive(engine, &mut client);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x() >> 6, c.z() >> 6, c.y()), (46, 148, 1), "{c:?}");
        client.packets();

        // Kelp.
        let mut kelp = 0;
        for _ in 0..4 {
            op_loc1(engine, &mut client, "kelp_pickingpoint", KELP, 20);
            kelp = total(engine, &client, "hundred_pirate_kelp");
            if kelp > 0 {
                break;
            }
        }
        assert!(kelp > 0, "kelp picked");

        // The chain with a rock in the pack: refused.
        hold(engine, &client, &["hundred_pirate_rock"]);
        let said = op_loc1(engine, &mut client, "anchor_middle", ANCHOR, 30);
        assert!(
            said.iter().any(|m| m.contains("drop all of your rocks")),
            "{said:?}"
        );
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(c.x() >> 6, 46);

        // Rocks dropped: back to port.
        // The rock's slot is overwritten.
        hold(engine, &client, &["hundred_pirate_kelp"]);
        let said = climb(engine, &mut client).messages;
        assert!(said.iter().any(|m| m == "You return to port."), "{said:?}");
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z(), c.y()), (2669, 3162, 0), "{c:?}");
    });
}

/// Past the pen door with Nung's leave (stage 50), a giant crab that falls
/// gives its meat to the one who killed it. Source: the modern wiki's quest
/// page ("Kill a crab to get the crab meat"), not checked against 2011.
#[test]
fn a_giant_crab_gives_its_meat() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_crab", "hundred_pirate_giant_crab", 50);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for skill in [0, 1, 2, 3] {
                player.stats.levels[skill] = 99;
                player.stats.base_levels[skill] = 99;
            }
            // Full life points (varp 1240, bit 0 belongs to another).
            let bit0 = player.vars.get(1240).as_int() & 1;
            player.vars.set(1240, VarValue::Int((990 << 1) | bit0));
        }
        set_varpbit(engine, &client, "hundred_pirate_underwater_onfloor", 1);
        let mut got = false;
        let mut said: Vec<String> = Vec::new();
        let mut last: Option<(u16, u8, u16)> = None;
        for tick in 0..600 {
            if let Some(n) = engine.get_npc(nid) {
                let c = n.npc.pathing.coord;
                last = Some((c.x(), c.y(), c.z()));
            }
            if let Some(n) = engine.get_npc_mut(nid) {
                let stats = &mut n.npc.stats.levels;
                stats[NpcStat::Hitpoints as usize] = stats[NpcStat::Hitpoints as usize].min(1);
                stats[NpcStat::Defence as usize] = 1;
            }
            if tick % 8 == 0 {
                if let Some(n) = engine.get_npc(nid) {
                    let (x, y, z) = {
                        let c = n.npc.pathing.coord;
                        (c.x(), c.y(), c.z())
                    };
                    let p = engine.harness_player(client.pid).unwrap().pathing.coord;
                    if p.x().abs_diff(x) > 1 || p.z().abs_diff(z) > 1 {
                        if let Some((ax, az)) =
                            [(2i16, 0i16), (-1, 0), (0, 2), (0, -1), (2, 1), (-1, 1)]
                                .into_iter()
                                .map(|(dx, dz)| {
                                    (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz))
                                })
                                .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
                        {
                            engine.harness_telejump(client.pid, ax, y, az);
                        }
                    }
                }
                client.op_npc(2, nid);
            }
            engine.tick();
            said.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
            // The meat lies on the floor where the crab fell.
            let meat = obj(engine, "hundred_pirate_giant_crab_meat");
            if let Some((x, y, z)) = last {
                if engine
                    .zones
                    .zone(x, y, z)
                    .is_some_and(|zone| zone.objs.iter().any(|o| o.id() == meat))
                {
                    got = true;
                    break;
                }
            }
        }
        assert!(
            got,
            "the crab dropped no meat; alive {}, hp {:?}, xp {:?}, ground {:?}, player {:?}, crab {last:?}, said {said:?}",
            engine.get_npc(nid).is_some(),
            engine
                .get_npc(nid)
                .map(|n| n.npc.stats.levels[NpcStat::Hitpoints as usize]),
            engine.harness_player(client.pid).unwrap().stats.xp[0],
            last.and_then(|(x, y, z)| engine.zones.zone(x, y, z).map(|zone| zone
                .objs
                .iter()
                .map(|o| o.id().int())
                .collect::<Vec<_>>())),
            engine.harness_player(client.pid).unwrap().pathing.coord,
        );
    });
}

// ---- Part 4: the whole quest ----

/// Stands the player on a free tile beside the first `debugname` npc; its nid.
fn beside(engine: &mut Engine, client: &mut HarnessClient, debugname: &str) -> Nid {
    let id = engine.cache.npcs.get_by_debugname(debugname).unwrap().id;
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
        .unwrap_or_else(|| panic!("{debugname} is spawned"));
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    wait(engine, client, 3);
    nid
}

fn wait(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
        client.packets();
    }
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varpbit_named(engine, client, "hundred_pirate_quest_var")
}

#[track_caller]
fn coord_of(engine: &Engine, client: &HarnessClient) -> (u16, u16, u8) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

/// Adds `count` of `name` in the first empty backpack slot.
fn give(engine: &mut Engine, client: &HarnessClient, name: &str, count: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let pack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    let slot = (0..28).find(|&s| pack.get(s).is_none()).expect("room");
    pack.set(slot, id, count);
}

/// Walks to the ground obj at `(x, z)` and takes it.
fn take(engine: &mut Engine, client: &mut HarnessClient, name: &str, (x, z): (u16, u16)) {
    let before = total(engine, client, name);
    let id = obj(engine, name);
    client.op_obj(3, x, z, id);
    for _ in 0..80 {
        wait(engine, client, 1);
        if total(engine, client, name) > before {
            return;
        }
    }
    panic!(
        "could not take {name} at {x},{z}; player at {:?}",
        coord_of(engine, client)
    );
}

/// Fights the npc until `drop` lies where it fell, then takes it.
fn kill_and_take(engine: &mut Engine, client: &mut HarnessClient, nid: Nid, drop: &str) {
    {
        let player = engine.harness_player_mut(client.pid).unwrap();
        for skill in [0, 1, 2, 3] {
            player.stats.levels[skill] = 99;
            player.stats.base_levels[skill] = 99;
        }
    }
    let meat = obj(engine, drop);
    let mut last = None;
    for tick in 0..600 {
        if let Some(n) = engine.get_npc_mut(nid) {
            let c = n.npc.pathing.coord;
            last = Some((c.x(), c.y(), c.z()));
            let stats = &mut n.npc.stats.levels;
            stats[NpcStat::Hitpoints as usize] = stats[NpcStat::Hitpoints as usize].min(1);
            stats[NpcStat::Defence as usize] = 1;
        }
        {
            // Full life points (varp 1240, bit 0 belongs to another).
            let player = engine.harness_player_mut(client.pid).unwrap();
            let bit0 = player.vars.get(1240).as_int() & 1;
            player.vars.set(1240, VarValue::Int((990 << 1) | bit0));
        }
        if tick % 8 == 0 {
            client.op_npc(2, nid);
        }
        wait(engine, client, 1);
        if let Some((x, y, z)) = last {
            if engine
                .zones
                .zone(x, y, z)
                .is_some_and(|zone| zone.objs.iter().any(|o| o.id() == meat))
            {
                take(engine, client, drop, (x, z));
                return;
            }
        }
    }
    panic!(
        "no {drop} from npc {nid:?} at {last:?}; player at {:?}",
        coord_of(engine, client)
    );
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    choices: &[&str],
) -> Conversation {
    talk_to(client, nid);
    let said = converse(engine, client, choices, 400);
    wait(engine, client, 2);
    said
}

/// One player, start to finish: Aris, the Cook, Murphy, the dive, the kelp,
/// Nung, the mudskippers, the pen's crabs, back up the chain, the Cook again,
/// the fishcake and Pete. One quest point, 4,000 xp and the fishcake's 100.
#[test]
fn the_whole_quest_from_start_to_pete() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_pete_full", 0);
        set_varp_named(engine, &client, "cookquest", 2);
        // The tutorial's and Cook's Assistant's points, which the reward's
        // recount counts.
        set_varp_named(engine, &client, "qp", 2);
        let skills = [COOKING, CRAFTING, FISHING, SMITHING];
        let xp_before: i32 = skills.iter().map(|&s| xp(engine, &client, s)).sum();
        let qp_before = qp(engine, &client);

        // Aris, at Pete.
        let pete = engine
            .cache
            .locs
            .get_by_debugname("hundred_pirate_base")
            .unwrap()
            .id;
        client.op_loc(1, PETE.0, PETE.1, pete);
        converse(engine, &mut client, &[], 80);
        assert_eq!(stage(engine, &client), 10);

        // The Cook's recipe.
        let cook = beside(engine, &mut client, "cook");
        talk(
            engine,
            &mut client,
            cook,
            &[
                "Where do I get Ground Cod?",
                "Where do I get Ground Kelp?",
                "Where do I get Ground Giant",
                "Where do I get Breadcrumbs?",
                "Thanks!",
            ],
        );
        assert_eq!(stage(engine, &client), 15);

        // Murphy: the crabs, then the fishbowl.
        let murphy = beside(engine, &mut client, "murphy");
        talk(engine, &mut client, murphy, &[TOPIC]);
        assert_eq!(stage(engine, &client), 20);
        give(engine, &client, "fishbowl_empty", 1);
        talk(engine, &mut client, murphy, &[TOPIC, "Not just yet"]);
        for gear in [
            "hundred_pirate_diving_helmet",
            "hundred_pirate_diving_backpack",
        ] {
            let slot = slot_of(engine, &client, gear);
            let id = obj(engine, gear);
            client.if_button(2, BACKPACK, slot, id);
            wait(engine, &mut client, 3);
            assert_eq!(total(engine, &client, gear), 0, "{gear} worn");
        }
        talk_to(&mut client, murphy);
        dive(engine, &mut client);
        assert_eq!(coord_of(engine, &client), (2964, 9478, 1));

        // Kelp, then five rocks off the sea bed.
        op_loc1(engine, &mut client, "kelp_pickingpoint", KELP, 60);
        assert_eq!(
            total(engine, &client, "hundred_pirate_kelp"),
            1,
            "{:?}",
            coord_of(engine, &client)
        );
        for rock in ROCKS {
            take(engine, &mut client, "hundred_pirate_rock", rock);
        }

        // Nung asks for hides.
        let nung = beside(engine, &mut client, "100_pirate_mogre_nung");
        talk(engine, &mut client, nung, &[]);
        assert_eq!(stage(engine, &client), 30);

        // The mudskipper cave: five hides.
        engine.harness_telejump(client.pid, 2949, 1, 9514);
        wait(engine, &mut client, 3);
        let said = op_loc1(
            engine,
            &mut client,
            "seabed2_cavewall_mudskipper_caveentrancel",
            (2949, 9516),
            30,
        );
        assert_eq!(
            coord_of(engine, &client),
            (2949, 9520, 1),
            "said {said:?}, rocks {}",
            total(engine, &client, "hundred_pirate_rock")
        );
        let skippers: Vec<Nid> = {
            let ids: Vec<_> = [
                "hundred_pirate_giant_mudskipper",
                "hundred_pirate_giant_mudskipper_2",
            ]
            .iter()
            .map(|n| engine.cache.npcs.get_by_debugname(n).unwrap().id)
            .collect();
            engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .filter(|n| ids.contains(&n.npc.uid.id()))
                .map(|n| n.npc.uid.nid())
                .take(5)
                .collect()
        };
        assert_eq!(skippers.len(), 5);
        for nid in skippers {
            kill_and_take(engine, &mut client, nid, "hundred_pirate_mudskipper_hide");
        }
        assert_eq!(total(engine, &client, "hundred_pirate_mudskipper_hide"), 5);
        op_loc1(
            engine,
            &mut client,
            "seabed2_cavewall_mudskipper_caveexitr",
            (2949, 9519),
            60,
        );
        assert_eq!(coord_of(engine, &client), (2949, 9515, 1));

        // Hides, then the needle and wire.
        let nung = beside(engine, &mut client, "100_pirate_mogre_nung");
        talk(engine, &mut client, nung, &[]);
        assert_eq!(stage(engine, &client), 40);
        give(engine, &client, "needle", 1);
        give(engine, &client, "bronzecraftwire", 1);
        give(engine, &client, "bronzecraftwire", 1);
        give(engine, &client, "bronzecraftwire", 1);
        talk(engine, &mut client, nung, &[]);
        assert_eq!(stage(engine, &client), 50);

        // The pen: in through the door, a crab, out again.
        engine.harness_telejump(client.pid, 2974, 1, 9513);
        wait(engine, &mut client, 3);
        // The guards speak first; click through them.
        op_loc1(engine, &mut client, "pen_wall_doorl", (2974, 9514), 3);
        converse(engine, &mut client, &[], 80);
        wait(engine, &mut client, 3);
        assert_eq!(coord_of(engine, &client), (2974, 9515, 1));
        let crab = beside(engine, &mut client, "hundred_pirate_giant_crab");
        kill_and_take(engine, &mut client, crab, "hundred_pirate_giant_crab_meat");
        op_loc1(engine, &mut client, "pen_wall_doorl", (2974, 9514), 60);
        assert_eq!(coord_of(engine, &client), (2974, 9513, 1));

        // Drop the rocks and climb the chain.
        while total(engine, &client, "hundred_pirate_rock") > 0 {
            let slot = slot_of(engine, &client, "hundred_pirate_rock");
            let rock = obj(engine, "hundred_pirate_rock");
            client.if_button(8, BACKPACK, slot, rock);
            wait(engine, &mut client, 3);
        }
        engine.harness_telejump(client.pid, ANCHOR.0, 1, ANCHOR.1 + 1);
        wait(engine, &mut client, 3);
        climb(engine, &mut client);
        assert_eq!(coord_of(engine, &client).2, 0);

        // Grind and slice.
        for item in ["pestle_and_mortar", "knife", "raw_cod", "bread"] {
            give(engine, &client, item, 1);
        }
        for (tool, on) in [
            ("pestle_and_mortar", "raw_cod"),
            ("pestle_and_mortar", "hundred_pirate_kelp"),
            ("pestle_and_mortar", "hundred_pirate_giant_crab_meat"),
            ("knife", "bread"),
        ] {
            let (a, b) = (slot_of(engine, &client, tool), slot_of(engine, &client, on));
            use_item(engine, &mut client, (a, tool), (b, on));
        }

        // The Cook again, with all four.
        let cook = beside(engine, &mut client, "cook");
        talk(engine, &mut client, cook, &[]);
        assert_eq!(stage(engine, &client), 60);

        // Combine, cook, and feed Pete.
        let a = slot_of(engine, &client, "hundred_pirate_ground_cod");
        let b = slot_of(engine, &client, "hundred_pirate_ground_kelp");
        use_item(
            engine,
            &mut client,
            (a, "hundred_pirate_ground_cod"),
            (b, "hundred_pirate_ground_kelp"),
        );
        let raw = obj(engine, "hundred_pirate_raw_fishcake");
        let slot = slot_of(engine, &client, "hundred_pirate_raw_fishcake");
        engine.harness_telejump(client.pid, 3211, 0, 3214);
        wait(engine, &mut client, 3);
        set_cooking(engine, &client, 99);
        client.op_loc_t(RANGE.1, RANGE.2, TypeId::from(RANGE.0), BACKPACK, slot, raw);
        wait(engine, &mut client, 20);
        assert_eq!(total(engine, &client, "hundred_pirate_fishcake"), 1);
        engine.harness_telejump(client.pid, PETE.0 + 1, 0, PETE.1);
        wait(engine, &mut client, 3);
        let slot = slot_of(engine, &client, "hundred_pirate_fishcake");
        let cake = obj(engine, "hundred_pirate_fishcake");
        client.op_loc_t(PETE.0, PETE.1, pete, BACKPACK, slot, cake);
        converse(engine, &mut client, &[], 80);
        wait(engine, &mut client, 10);

        assert_eq!(stage(engine, &client), 110);
        assert_eq!(qp(engine, &client) - qp_before, 1);
        let xp_after: i32 = skills.iter().map(|&s| xp(engine, &client, s)).sum();
        // The engine counts xp in tenths.
        assert_eq!(xp_after - xp_before, 41_000);
    });
}

/// A player who makes the fishcake before going back to the Cook is not
/// stuck: with it in the pack the Cook's talk reaches the cook-ready stage.
#[test]
fn the_cook_with_a_fishcake_made_early() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_cook(engine, "rfd_cook_early", 50);
        hold(engine, &client, &["hundred_pirate_raw_fishcake"]);
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[], 400);
        assert!(said.said("cooked those up"), "{said:?}");
        assert_eq!(stage(engine, &client), 60);
    });
}

/// Whether a PLAYER_INFO among `packets` plays `seq`: the id once for each of
/// the anim block's four channels (info/player/anim.rs).
fn player_anim(engine: &Engine, packets: &[(u16, Vec<u8>)], seq: &str) -> bool {
    let id = engine.cache.seqs.get_by_debugname(seq).expect(seq).id;
    let block = (id.index() as u16).to_be_bytes().repeat(4);
    packets.iter().any(|(op, body)| {
        *op == ServerProt::PlayerInfo as u16 && body.windows(block.len()).any(|w| w == block)
    })
}

/// `ticks` cycles, keeping every packet.
fn collect(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        out.extend(client.packets());
    }
    out
}

fn bas(engine: &Engine, client: &HarnessClient) -> u16 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .info
        .readyanim
        .expect("a bas is set")
        .index() as u16
}

/// cache 786 `bas_267`: human_real_swimming_ready and human_real_swimming.
const SWIM: u16 = 267;
/// The plain human bas.
const STAND: u16 = 1426;

/// Down there the diver swims (bas 267), lands on the sea bed standing, kicks
/// off swimming again, and is the same after a relog. Each moment plays the
/// cache's own seq of that name.
#[test]
fn the_diver_swims_on_and_off_the_sea_bed() {
    runner::on_loaded_engine(|engine| {
        let name = "rfd_swim";
        let (mut client, nid) = at_npc(engine, name, "murphy", 50);
        set_varpbit(engine, &client, "hundred_pirate_first_dive", 1);
        wear(
            engine,
            &client,
            &[
                "hundred_pirate_diving_helmet",
                "hundred_pirate_diving_backpack",
            ],
        );
        engine.tick();
        talk_to(&mut client, nid);
        let packets = dive(engine, &mut client).packets;
        assert_eq!(coord_of(engine, &client), (2964, 9478, 1));
        assert_eq!(bas(engine, &client), SWIM, "after the dive");
        for seq in [
            "human_real_swimming_into_bombdive",
            "human_real_swimming_bombdive",
        ] {
            assert!(player_anim(engine, &packets, seq), "the dive plays {seq}");
        }

        // A rock taken while swimming.
        let rock = obj(engine, "hundred_pirate_rock");
        client.op_obj(3, ROCKS[0].0, ROCKS[0].1, rock);
        let packets = collect(engine, &mut client, 60);
        assert_eq!(total(engine, &client, "hundred_pirate_rock"), 1);
        assert!(player_anim(
            engine,
            &packets,
            "human_real_swimming_pickup_floor"
        ));
        assert_eq!(bas(engine, &client), SWIM, "after walking");

        let mut client = engine.harness_relog(client.pid, name).expect("relog");
        wait(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 50, "the quest is saved");
        assert_eq!(bas(engine, &client), SWIM, "after a relog while swimming");

        // Into the pen with five rocks: onto the sea bed.
        for _ in 0..4 {
            give(engine, &client, "hundred_pirate_rock", 1);
        }
        set_varpbit(engine, &client, "hundred_pirate_spoken_to_guards", 1);
        engine.harness_telejump(client.pid, 2974, 1, 9513);
        wait(engine, &mut client, 3);
        op_loc1(engine, &mut client, "pen_wall_doorl", (2974, 9514), 0);
        let packets = collect(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (2974, 9515, 1));
        assert_eq!(bas(engine, &client), STAND, "on the sea bed");
        assert!(player_anim(
            engine,
            &packets,
            "human_real_swimming_into_ready"
        ));

        let mut client = engine.harness_relog(client.pid, name).expect("relog");
        wait(engine, &mut client, 3);
        assert_eq!(
            varpbit_named(engine, &client, "hundred_pirate_underwater_onfloor"),
            1
        );
        assert_eq!(bas(engine, &client), STAND, "after a relog on the sea bed");

        op_loc1(engine, &mut client, "pen_wall_doorl", (2974, 9514), 0);
        let packets = collect(engine, &mut client, 10);
        assert_eq!(coord_of(engine, &client), (2974, 9513, 1));
        assert_eq!(bas(engine, &client), SWIM, "after kicking off");
        assert!(player_anim(
            engine,
            &packets,
            "human_ready_into_real_swimming"
        ));

        // The rocks dropped, the chain climbed.
        hold(engine, &client, &["hundred_pirate_kelp"; 5]);
        engine.harness_telejump(client.pid, ANCHOR.0, 1, ANCHOR.1 + 1);
        wait(engine, &mut client, 3);
        let packets = climb(engine, &mut client).packets;
        assert!(player_anim(
            engine,
            &packets,
            "human_real_swimming_climb_anchor"
        ));
        assert_eq!(coord_of(engine, &client).2, 0);
        assert_eq!(bas(engine, &client), STAND, "back in port");
    });
}

/// A death while swimming plays the swimmer's death.
#[test]
fn a_death_while_swimming_plays_the_swimming_death() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_swim_death", 50);
        engine.harness_telejump(client.pid, ANCHOR.0, 1, ANCHOR.1 + 1);
        wait(engine, &mut client, 3);
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,player_death]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("death");
        let packets = collect(engine, &mut client, 6);
        assert!(player_anim(engine, &packets, "human_real_swimming_death"));
    });
}

// ---- The facts of 2011 ----

/// Murphy's first menu.
const TOPIC: &str = "Talk about Recipe";
const DIVE: &[&str] = &["Talk about Recipe", "Yes, Let's go diving"];
/// Rocks before the cave, as `rfd_spawn_rocks` lays them.
const ROCKS: [(u16, u16); 5] = [
    (2949, 9514),
    (2949, 9513),
    (2951, 9513),
    (2947, 9512),
    (2948, 9512),
];

fn set_cooking(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let stats = &mut engine.harness_player_mut(client.pid).unwrap().stats;
    stats.levels[COOKING] = level;
    stats.base_levels[COOKING] = level;
}

/// After a click: the boat's dialogue (it opens behind a fade), then the rest
/// of the move. Everything said and sent on the way.
fn boat(engine: &mut Engine, client: &mut HarnessClient, first: &[&str]) -> Conversation {
    let mut out = converse(engine, client, first, 100);
    let more = converse(engine, client, &[], 30);
    out.texts.extend(more.texts);
    out.messages.extend(more.messages);
    out.packets.extend(more.packets);
    for _ in 0..12 {
        engine.tick();
        let packets = client.packets();
        out.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
        out.packets.extend(packets);
    }
    out
}

/// Murphy takes the player down; he has been spoken to already.
fn dive(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    boat(engine, client, DIVE)
}

/// The chain climbed.
fn climb(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    op_loc1(engine, client, "anchor_middle", ANCHOR, 0);
    boat(engine, client, &[])
}

/// A geared diver's dive and return, with Murphy's words on the boat.
#[test]
fn murphy_talks_on_the_boat_both_ways() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_boat", "murphy", 20);
        set_varpbit(engine, &client, "hundred_pirate_first_dive", 1);
        wear(
            engine,
            &client,
            &[
                "hundred_pirate_diving_helmet",
                "hundred_pirate_diving_backpack",
            ],
        );
        engine.tick();
        talk_to(&mut client, nid);
        let said = dive(engine, &mut client);
        assert!(said.said("All set for a dive?"), "{said:?}");
        assert!(said.said("Climb up the chain to get aboard."), "{said:?}");
        let said = climb(engine, &mut client);
        for line in ["How did it go?", "Not too bad.", "take us back in."] {
            assert!(said.said(line), "{line}: {said:?}");
        }
        assert_eq!(coord_of(engine, &client), (2669, 3162, 0));

        // A logout on the boat, mid-cutscene, comes back in port.
        engine.harness_telejump(client.pid, DECK.0, 1, DECK.1);
        wait(engine, &mut client, 3);
        let mut client = engine.harness_relog(client.pid, "rfd_boat").expect("relog");
        wait(engine, &mut client, 3);
        assert_eq!(coord_of(engine, &client), (2669, 3162, 0));
        assert!(!rsmod::is_flagged(DECK.0, DECK.1, 1, 0x100 | 0x200000));
    });
}

/// Murphy's deck, where the boat talk is held.
const DECK: (u16, u16) = (2670, 3167);

/// At least ten rocks lie before the cave after a dive.
#[test]
fn ten_rocks_or_more_lie_before_the_cave() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_rocks", "murphy", 20);
        set_varpbit(engine, &client, "hundred_pirate_first_dive", 1);
        wear(
            engine,
            &client,
            &[
                "hundred_pirate_diving_helmet",
                "hundred_pirate_diving_backpack",
            ],
        );
        engine.tick();
        talk_to(&mut client, nid);
        dive(engine, &mut client);
        let rock = obj(engine, "hundred_pirate_rock");
        let rocks: usize = [2944u16, 2952]
            .into_iter()
            .flat_map(|x| [(x, 9504u16), (x, 9512)])
            .filter_map(|(x, z)| engine.zones.zone(x, 1, z))
            .map(|zone| zone.objs.iter().filter(|o| o.id() == rock).count())
            .sum();
        assert!(rocks >= 10, "{rocks} rocks");
    });
}

/// The pestle and mortar tells what it grinds, the knife what it slices and
/// the four together what they make.
#[test]
fn making_the_fishcake_tells_each_step() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_steps", 15);
        for bit in [
            "hundred_pirate_cod_intro",
            "hundred_pirate_kelp_intro",
            "hundred_pirate_meat_intro",
            "hundred_pirate_crumb_intro",
        ] {
            set_varpbit(engine, &client, bit, 1);
        }
        hold(
            engine,
            &client,
            &[
                "pestle_and_mortar",
                "knife",
                "raw_cod",
                "hundred_pirate_kelp",
                "hundred_pirate_giant_crab_meat",
                "bread",
            ],
        );
        let mut said = Vec::new();
        for (tool, on) in [
            ("pestle_and_mortar", "raw_cod"),
            ("pestle_and_mortar", "hundred_pirate_kelp"),
            ("pestle_and_mortar", "hundred_pirate_giant_crab_meat"),
            ("knife", "bread"),
            ("hundred_pirate_ground_cod", "hundred_pirate_ground_kelp"),
        ] {
            let (a, b) = (slot_of(engine, &client, tool), slot_of(engine, &client, on));
            let (ida, idb) = (obj(engine, tool), obj(engine, on));
            client.if_button_t(BACKPACK, a, ida, BACKPACK, b, idb);
            said.extend(messages(engine, &mut client, 4));
        }
        for line in [
            "You grind the Cod into a paste.",
            "You grind the Kelp into flakes.",
            "You grind the Giant Crab meat into a paste.",
            "You slice the bread into breadcrumbs.",
            "You mix all the ingredients together to make an uncooked fishcake.",
        ] {
            assert!(said.iter().any(|m| m == line), "{line}: {said:?}");
        }
    });
}

fn messages(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    HarnessClient::game_messages(&collect(engine, client, ticks))
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// Raw fishcake in slot 0, used on the Lumbridge range at `level`.
fn cook_once(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    hold(engine, client, &["hundred_pirate_raw_fishcake"]);
    let raw = obj(engine, "hundred_pirate_raw_fishcake");
    client.op_loc_t(RANGE.1, RANGE.2, TypeId::from(RANGE.0), BACKPACK, 0, raw);
    converse(engine, client, &[], 20)
}

fn at_range(engine: &mut Engine, name: &str, level: u16) -> HarnessClient {
    let mut client = login(engine, name, 60);
    set_cooking(engine, &client, level);
    // The castle range is the Cook's until his quest is done.
    set_varp_named(engine, &client, "cookquest", 2);
    engine.harness_telejump(client.pid, 3211, 0, 3214);
    wait(engine, &mut client, 3);
    client
}

/// Below level 31 the fishcake is not cooked; at it, it is, or it burns, and
/// a cooked one pays 100 xp.
#[test]
fn cooking_the_fishcake_needs_level_31_and_can_burn() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_range(engine, "rfd_low", 30);
        let said = cook_once(engine, &mut client);
        assert!(said.said("Cooking level of 31"), "{said:?}");
        assert_eq!(total(engine, &client, "hundred_pirate_raw_fishcake"), 1);

        let mut client = at_range(engine, "rfd_burn", 31);
        let (mut cooked, mut burnt) = (0, 0);
        for _ in 0..40 {
            let before = xp(engine, &client, COOKING);
            let said = cook_once(engine, &mut client);
            let paid = xp(engine, &client, COOKING) - before;
            if total(engine, &client, "hundred_pirate_burned_fishcake") == 1 {
                burnt += 1;
                assert_eq!(paid, 0);
                assert!(
                    said.messages
                        .iter()
                        .any(|m| m.starts_with("You accidentally burn")),
                    "{said:?}"
                );
            } else {
                assert_eq!(total(engine, &client, "hundred_pirate_fishcake"), 1);
                cooked += 1;
                assert_eq!(paid, 1_000);
                assert!(
                    said.messages
                        .iter()
                        .any(|m| m == "You manage to cook a fishcake."),
                    "{said:?}"
                );
            }
            set_cooking(engine, &client, 31);
        }
        assert!(cooked > 0 && burnt > 0, "cooked {cooked}, burnt {burnt}");
    });
}

/// The scroll is titled for Pete and lists the four rewards and the two
/// accesses; Aris then counts the council members left.
#[test]
fn the_scroll_and_the_council_left() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rfd_scroll", 60);
        hold(engine, &client, &["hundred_pirate_fishcake"]);
        let pete = engine
            .cache
            .locs
            .get_by_debugname("hundred_pirate_base")
            .unwrap()
            .id;
        let cake = obj(engine, "hundred_pirate_fishcake");
        client.op_loc_t(PETE.0, PETE.1, pete, BACKPACK, 0, cake);
        let said = converse(engine, &mut client, &[], 80);
        for line in [
            "You have freed Pirate Pete!",
            "Access to the Mogre",
            "Culinaromancer",
            "You only have 7 council members left to protect!",
        ] {
            assert!(said.said(line), "{line}: {said:?}");
        }
    });
}

/// A walk click closes the talk on the boat: the player goes back to port, not left on the deck.
#[test]
fn walking_off_the_boat_talk_goes_back_to_port() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at_npc(engine, "rfd_deck_walk", "murphy", 20);
        set_varpbit(engine, &client, "hundred_pirate_first_dive", 1);
        wear(
            engine,
            &client,
            &[
                "hundred_pirate_diving_helmet",
                "hundred_pirate_diving_backpack",
            ],
        );
        engine.tick();
        talk_to(&mut client, nid);
        dive(engine, &mut client);
        op_loc1(engine, &mut client, "anchor_middle", ANCHOR, 0);
        converse_until(engine, &mut client, "How did it go?", 100);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z(), c.y()), (DECK.0, DECK.1, 1), "{c:?}");
        client.move_gameclick(DECK.0, DECK.1 + 1);
        for _ in 0..4 {
            engine.tick();
        }
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z(), c.y()), (2669, 3162, 0), "{c:?}");
    });
}
