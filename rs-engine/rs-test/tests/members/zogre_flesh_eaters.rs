//! Zogre Flesh Eaters at 647: Grish's offer, the quest-start window and the ogre guard at the
//! barricades. Lines: the runescape.wiki transcript (Transcript:Zogre_Flesh_Eaters, read
//! 2026-12-14); rs-majula-spec 647/quests/zogre_flesh_eaters.toml.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// interface 178, quest_intro, and its Yes button (startyes_layer).
const START_YES: i32 = (178 << 16) | 73;
/// The progress varpbit zogre is bits 0-4 of the varp zombie_ogre.
const MASK: i32 = 31;

fn varp(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

fn zombie_ogre(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = varp(engine, "zombie_ogre");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    zombie_ogre(engine, client) & MASK
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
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
        engine.cycle();
    }
    client.packets();
}

/// Logs in with the quest's requirements met (or not) and the quest at 0.
fn login(engine: &mut Engine, name: &str, qualified: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    if qualified {
        set_varp(engine, &client, "druidquest", 4);
        set_varp(engine, &client, "chompybird", 65);
        set_varp(engine, &client, "junglepotion", 12);
        let player = engine.harness_player_mut(client.pid).unwrap();
        // Strength 20 (2), Ranged 30 (4), Fletching 30 (9), Smithing 4 (13), Herblore 8 (15).
        for (stat, level) in [(2usize, 20u16), (4, 30), (9, 30), (13, 4), (15, 8)] {
            player.stats.levels[stat] = level;
            player.stats.base_levels[stat] = level;
        }
    }
    client
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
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
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, 0, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "transcript has {line:?}; {:?}", t.texts);
    }
}

#[test]
fn grish_turns_away_a_player_who_is_too_green() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "zogre_green", false);
        let t = talk(
            engine,
            &mut client,
            "zogre_ogre_shaman",
            &["What are Zogres?", "Can I help in any way?"],
        );
        says(
            &t,
            &[
                "Hello there, what's going on here?",
                "Sorry, yous creatures, but yous is too green behind da ears for dis job Grish finks.",
                "Yes you are and that's final!",
            ],
        );
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn grish_offers_the_quest_and_gives_food_and_potions_on_yes() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "zogre_start", true);
        let t = talk(
            engine,
            &mut client,
            "zogre_ogre_shaman",
            &["What are Zogres?", "Can I help in any way?"],
        );
        says(
            &t,
            &[
                "Yes creatures...yous does good fings for Grish and learn why Zogries at Jiggig and den get da Zogries back in da ground.",
            ],
        );
        assert_eq!(stage(engine, &client), 0, "not started before Yes");
        client.if_button(1, START_YES, 0xFFFF, TypeId::NULL);
        let t = converse(engine, &mut client, &[], 120);
        assert!(t.said("Yes, I.m really sure!"), "DBG {:?} {:?} {:?} {}", t.texts, t.messages, t.unanswered, stage(engine, &client));
        says(&t, &["Yes, I'm really sure!"]);
        assert_eq!(stage(engine, &client), 1, "started");
        assert_eq!(held(engine, &client, "cooked_chompy"), 3);
        assert_eq!(held(engine, &client, "3dose2restore"), 2);
    });
}

#[test]
fn the_ogre_guard_opens_the_barricades() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "zogre_guard", true);
        set_varp(engine, &client, "zombie_ogre", 1);
        let t = talk(engine, &mut client, "zogre_ogre_guard", &[]);
        says(&t, &["Ok, I opens da stoppa's for yous creature."]);
        assert_eq!(
            (zombie_ogre(engine, &client) >> 16) & 1,
            1,
            "thzfe_blocking_barricade set"
        );
    });
}
