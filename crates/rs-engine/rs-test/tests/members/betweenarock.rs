//! Between a Rock... at 2011 (cache 786 quest 19, `dwarfrock_quest` 10 started, 110 done).
//! Lines are the 2013-06-23 wiki transcript's (runescape.wiki oldid 8273542); the rewards and
//! requirements are the 2011-05-19 wiki quest page's (revision 4295363): 2 quest points, 5,000
//! Defence, Mining and Smithing xp, and a rune pickaxe. The stages between are content's own.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::Engine;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const DEFENCE: usize = 1;
const SMITHING: usize = 13;
const MINING: usize = 14;
/// Quoted on the 2011-05-19 quest page.
const FORGED: &str = "You forge a beautiful and very heavy golden helmet out of solid gold. Who knows, this might become a new fashion rage?";

fn varp_id(engine: &Engine) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname("dwarfrock_main")
        .expect("varp dwarfrock_main")
        .id
}

/// A player beside `npc` (a map-spawned type), the quest at `stage`, `objs` carried.
fn visitor(
    engine: &mut Engine,
    npc: &str,
    stage: i32,
    objs: &[(&str, u32)],
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("rock_helper")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let want = engine
        .cache
        .npcs
        .get_by_debugname(npc)
        .unwrap_or_else(|| panic!("npc {npc}"))
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a reachable tile beside the npc");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let varp = varp_id(engine);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u32)> = objs
        .iter()
        .map(|(o, n)| (engine.cache.objs.get_by_debugname(o).unwrap().id, *n))
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(varp.g2(), VarValue::Int(stage));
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

/// `dwarfrock_quest`: bits 0-7 of varp `dwarfrock_main`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = varp_id(engine);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 0xFF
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
fn dondakan_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "dwarfrock_multi_dondakan", 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Why are you firing a cannon at a wall?",
                "So why were you trying to get through the rock again?",
                "Sounds interesting!",
                "Any idea on what's inside the rock?",
            ],
            200,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "I said hello!",
            "It's not a wall! It's a rock!",
            "Welcome aboard then!",
            "No, but that's where you come in!",
            "Oh, why so difficult? Look, try the city, further down the stream here. There's bound to be someone there who knows something. If you still can't find anyone, go to the librarian, he knows a lot.",
        ] {
            assert!(talk.said(line), "transcript has {line:?}; set {:?}", talk.texts);
        }
        assert_eq!(
            stage(engine, &client) & 0xFF,
            10,
            "Between a Rock... started"
        );
    });
}

#[test]
fn rolad_sends_the_player_after_three_pages() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "dwarfrock_rolad", 10, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "It's this rock that Dondakan is trying to break open. You know Dondakan, right?",
                "Yeah, that's the one. What can you tell me about it?",
                "What? No! I need that book!",
                "Where should I start looking?",
                "What, in the mining guild?",
                "Okay, thanks, I'll go and look for the pages then.",
            ],
            400,
        );
        let _ = talk;
        assert_eq!(stage(engine, &client), 20, "Rolad lost the pages");
    });
}

#[test]
fn rolad_binds_the_book_from_three_pages() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "dwarfrock_rolad",
            20,
            &[
                ("dwarf_rock_page1", 1),
                ("dwarf_rock_page2", 1),
                ("dwarf_rock_page3", 1),
            ],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Of course."], 200);
        assert!(
            talk.said("Oh yes, quite right... let me see them, please, and I'll put the book back together for you."),
            "{:?}",
            talk.texts
        );
        assert_eq!(
            carried(engine, &client, "dwarf_rock_book"),
            1,
            "Dwarven lore"
        );
        for page in ["dwarf_rock_page1", "dwarf_rock_page2", "dwarf_rock_page3"] {
            assert_eq!(carried(engine, &client, page), 0, "{page} handed over");
        }
        assert_eq!(stage(engine, &client), 30);
    });
}

#[test]
fn dondakan_rewards_the_victory() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "dwarfrock_multi_dondakan", 90, &[]);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp;
        let (d, m, s) = (xp[DEFENCE], xp[MINING], xp[SMITHING]);
        talk_to(&mut client, nid);
        let mut talk = converse(engine, &mut client, &[], 200);
        for _ in 0..8 {
            engine.tick();
            let packets = client.packets();
            talk.texts
                .extend(settexts(&packets).into_iter().map(|(_, t)| t));
        }
        for line in [
            "The whole cave was shaking! What happened in there?",
            "Great, thanks a lot!",
        ] {
            assert!(
                talk.said(line),
                "transcript has {line:?}; set {:?}",
                talk.texts
            );
        }
        assert_eq!(stage(engine, &client), 110, "quest complete");
        assert_eq!(carried(engine, &client, "rune_pickaxe"), 1);
        let after = engine.harness_player(client.pid).unwrap().stats.xp;
        assert_eq!(after[DEFENCE] - d, 50000, "5,000 Defence xp (tenths)");
        assert_eq!(after[MINING] - m, 50000, "5,000 Mining xp (tenths)");
        assert_eq!(after[SMITHING] - s, 50000, "5,000 Smithing xp (tenths)");
    });
}

/// Lumbridge's furnace (loc 45310) and anvil (loc 12692), as the smithing tests use them.
const FURNACE: (u16, u16, u16) = (45310, 3226, 3256);
const ANVIL: (u16, u16, u16) = (12692, 3229, 3254);

/// A player beside `at`, the quest at `stage`, `objs` in the backpack and Smithing 60;
/// `used` (a carried obj) is used on the loc and the messages are returned.
fn use_on_loc(
    engine: &mut Engine,
    at: (u16, u16, u16),
    stage: i32,
    objs: &[(&str, u32)],
    used: &str,
) -> (HarnessClient, Vec<String>) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("rock_smith").expect("login");
    engine.tick();
    let (sx, sz) = [(0, -1), (-1, 0), (0, 1), (1, 0), (-1, -1), (1, 1)]
        .into_iter()
        .map(|(dx, dz)| (at.1.wrapping_add_signed(dx), at.2.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the loc");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let varp = varp_id(engine);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u32)> = objs
        .iter()
        .map(|(o, n)| (engine.cache.objs.get_by_debugname(o).unwrap().id, *n))
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(varp.g2(), VarValue::Int(stage));
    player.stats.levels[SMITHING] = 60;
    player.stats.base_levels[SMITHING] = 60;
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
    let used = engine.cache.objs.get_by_debugname(used).unwrap().id;
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    let slot = (0..28)
        .find(|&s| backpack.get(s).is_some_and(|o| o.obj == used))
        .expect("the used obj is carried");
    client.op_loc_t(
        at.1,
        at.2,
        TypeId::from_int(at.0 as i32),
        BACKPACK,
        slot,
        used,
    );
    let mut said = Vec::new();
    for _ in 0..10 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    (client, said)
}

#[test]
fn the_mould_turns_a_gold_bar_into_a_gold_cannonball() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, _) = use_on_loc(
            engine,
            FURNACE,
            40,
            &[("ammo_mould", 1), ("gold_bar", 1)],
            "ammo_mould",
        );
        assert_eq!(carried(engine, &client, "dwarf_rock_cannonball_gold"), 1);
        assert_eq!(carried(engine, &client, "gold_bar"), 0);
    });
}

#[test]
fn only_one_gold_cannonball_is_carried() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, said) = use_on_loc(
            engine,
            FURNACE,
            40,
            &[
                ("ammo_mould", 1),
                ("gold_bar", 2),
                ("dwarf_rock_cannonball_gold", 1),
            ],
            "ammo_mould",
        );
        assert!(
            said.iter().any(|m| m == "One gold cannonball is enough!"),
            "{said:?}"
        );
        assert_eq!(carried(engine, &client, "dwarf_rock_cannonball_gold"), 1);
        assert_eq!(carried(engine, &client, "gold_bar"), 2);
    });
}

#[test]
fn three_gold_bars_on_an_anvil_make_the_gold_helmet() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, said) = use_on_loc(
            engine,
            ANVIL,
            60,
            &[("hammer", 1), ("gold_bar", 4)],
            "gold_bar",
        );
        assert!(said.iter().any(|m| m == FORGED), "{said:?}");
        assert_eq!(carried(engine, &client, "dwarf_goldrock_helmet"), 1);
        assert_eq!(carried(engine, &client, "gold_bar"), 1);
    });
}

#[test]
fn only_one_gold_helmet_is_carried() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, said) = use_on_loc(
            engine,
            ANVIL,
            60,
            &[("hammer", 1), ("gold_bar", 3), ("dwarf_goldrock_helmet", 1)],
            "gold_bar",
        );
        assert!(!said.iter().any(|m| m == FORGED), "{said:?}");
        assert_eq!(carried(engine, &client, "dwarf_goldrock_helmet"), 1);
        assert_eq!(carried(engine, &client, "gold_bar"), 3);
    });
}
