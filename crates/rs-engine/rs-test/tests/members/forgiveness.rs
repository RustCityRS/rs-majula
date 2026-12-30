//! Forgiveness of a Chaos Dwarf at 647: the start with Commander Veldaban, and the order slip
//! handed to the Grand Exchange clerk for the package. `ra3_quest` is bits 0-15 of varp
//! `ra3_base` (cache 786, quest config 35: started at 10, complete at 80). Dialogue: RuneScape
//! Wiki "Transcript:Forgiveness of a Chaos Dwarf" (oldid 17047580).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};

static TURN: Mutex<()> = Mutex::new(());

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("ra3_base").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
        & 0xffff
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, v: i32) {
    let varp = engine.cache.varps.get_by_debugname("ra3_base").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(v));
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

/// Moves the player beside the first spawned npc of `name` and returns its nid.
fn to_npc(engine: &mut Engine, client: &HarnessClient, name: &str) -> Nid {
    let t = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == t)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (bx, bz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a walkable tile beside");
    engine.harness_telejump(client.pid, bx, y, bz);
    for _ in 0..3 {
        engine.tick();
    }
    nid
}

#[test]
fn forgiveness_start_and_order_slip() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("forgive_a").expect("login");
        for _ in 0..10 {
            engine.tick();
        }

        // The Giant Dwarf is done (giantdwarf_quest, the low bits of giantdwarf_main).
        let v = engine.cache.varps.get_by_debugname("giantdwarf_main").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(v.g2(), VarValue::Int(50));
        let nid = to_npc(engine, &client, "dwarf_city_black_guard_leader");
        client.packets();
        talk_to(&mut client, nid);
        let start = converse(
            engine,
            &mut client,
            &["Do you have a quest for me?", "Let me help."],
            400,
        );
        assert_eq!(start.unanswered, None, "{:?}", start.texts);
        for line in [
            "I'm sorry, Forgive A, I'm just a bit stressed at the",
            "That's very good of you",
            "Chaos dwarves, by the watchtower in the south mines!",
        ] {
            assert!(
                start.texts.iter().any(|t| t.contains(line)),
                "shows {line:?}; {:?}",
                start.texts
            );
        }
        assert_eq!(stage(engine, &client), 10, "started");

        // The order slip at the Grand Exchange clerk (after the clerk's lesson, exchange_tutorial 1).
        let tut = engine
            .cache
            .varps
            .get_by_debugname("exchange_tutorial")
            .unwrap()
            .id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(tut.g2(), VarValue::Int(1));
        set_stage(engine, &client, 20);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let note = engine.cache.objs.get_by_debugname("ra3_note").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, note, 1);
        let nid = to_npc(engine, &client, "grand_exchange_clerk");
        client.packets();
        talk_to(&mut client, nid);
        let ge = converse(engine, &mut client, &[], 400);
        assert!(
            ge.texts
                .iter()
                .any(|t| t.contains("Your order has completed.")),
            "{:?}",
            ge.texts
        );
        assert_eq!(held(engine, &client, "ra3_note"), 0, "slip taken");
        assert_eq!(held(engine, &client, "ra3_package"), 1, "package given");
        assert_eq!(stage(engine, &client), 30, "package stage");
    });
}

/// The reward's hand cannon asks for the finished quest (param_743 = 160), which the
/// client's quest script counts at 90.
#[test]
fn the_hand_cannon_can_be_wielded_after_the_quest_gap() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("forgive_b").expect("login");
        engine.tick();
        let obj = engine.cache.objs.get_by_debugname("ra3_arquebus").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        for skill in 0..player.stats.levels.len() {
            player.stats.levels[skill] = 99;
            player.stats.base_levels[skill] = 99;
            player.stats.xp[skill] = 130_344_310;
        }
        player.invs.get_mut(&inv).expect("backpack").set(0, obj, 1);
        set_stage(engine, &client, 90);

        client.if_button(2, BACKPACK, 0, obj);
        engine.tick();

        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.invs.get(&worn).is_some_and(|w| w.has_at(3, obj)));
    });
}
