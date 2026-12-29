//! Fur 'n' Seek, the Odd Old Man's second request: the start talk, scrubbing a fur with salt, the
//! rack and fire pit, the hand-in and the reward. Lines are the wiki transcript's (runescape.wiki,
//! Transcript:Fur 'n' Seek, 2025); the rewards are the 2011 wiki's (oldid 533607): 2 quest
//! points, 2,500 Constitution, 2,500 Slayer, 1,500 Prayer, 500 Crafting and 500 Firemaking xp.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;
/// The rack and pit, at l52_54 (36, 54) and (38, 54): the multilocs rag2_ribrack_multi and
/// rag2_fire_pit_multi.
const RACK: (u16, u16) = (3364, 3510);
const PIT: (u16, u16) = (3366, 3510);

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn varp_id(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

fn bits(engine: &Engine, client: &HarnessClient, varp: &str, lo: u32, width: u32) -> i32 {
    let v = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp_id(engine, varp))
        .as_int();
    (v >> lo) & ((1 << width) - 1)
}

fn set_bits(engine: &mut Engine, client: &HarnessClient, varp: &str, lo: u32, width: u32, val: i32) {
    let id = varp_id(engine, varp);
    let p = engine.harness_player_mut(client.pid).unwrap();
    let mask = ((1 << width) - 1) << lo;
    let old = p.vars.get(id).as_int();
    p.vars.set(id, VarValue::Int((old & !mask) | (val << lo)));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj(engine, name))
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn messages(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

/// A player beside the Odd Old Man, with Rag and Bone Man done and 25 Slayer.
fn visitor(engine: &mut Engine, name: &str) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let want = engine
        .cache
        .npcs
        .get_by_debugname("rag2_odd_old_man_multi")
        .expect("npc")
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
        .expect("the Odd Old Man is spawned");
    engine.harness_telejump(client.pid, x, 0, z - 1);
    set_bits(engine, &client, "rag_quest", 0, 3, 4);
    engine.harness_add_xp(client.pid, SLAYER, 90_000);
    settle(engine, &mut client, 3);
    (client, nid)
}

fn at_site(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    engine.harness_telejump(client.pid, RACK.0, 0, RACK.1 - 1);
    settle(engine, &mut client, 3);
    client
}

fn use_on_loc(client: &mut HarnessClient, loc: u16, pos: (u16, u16), item: u16, slot: u16) {
    client.op_loc_t(
        pos.0,
        pos.1,
        TypeId::from_int(loc as i32),
        BACKPACK,
        slot,
        TypeId::from_int(item as i32),
    );
}

#[test]
fn the_odd_old_man_gives_the_request_and_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "fns_start");
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Yes, I'll help you out."], 200);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "How's the sorting going?",
            "Oh yes... They also want a... stuffed rock crab. Apparently.",
            "That's right!",
        ] {
            assert!(talk.said(line), "{line:?}; {:?}", talk.texts);
        }
        assert_eq!(bits(engine, &client, "rag_quest", 3, 4), 1, "started");
    });
}

// Source: rs-majula-spec 647/quests/fur_n_seek.toml (wiki oldid=533607, 2011-05-20) lists Rag and Bone Man
// as a requirement, and rag_and_bone_man.toml (wiki oldid=548965) has the Odd Old Man start that quest.
// So a player without it gets the Rag and Bone Man talk and does not start Fur 'n' Seek.
#[test]
fn without_rag_and_bone_man_he_offers_that_quest_not_the_furs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "fns_refuse");
        set_bits(engine, &client, "rag_quest", 0, 3, 0);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(talk.said("Can I help you with something?"), "{:?}", talk.texts);
        assert!(!talk.said("How's the sorting going?"), "{:?}", talk.texts);
        assert_eq!(bits(engine, &client, "rag_quest", 3, 4), 0, "not started");
    });
}

#[test]
fn salt_scrubs_a_fur_and_a_rock_crab_carcass() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_site(engine, "fns_scrub");
        give(engine, &client, 0, "slayer_bag_of_salt", 2);
        give(engine, &client, 1, "rag2_fox_fur", 1);
        give(engine, &client, 2, "rag2_rock_crab_fur", 1);
        let salt = obj(engine, "slayer_bag_of_salt").int();
        let fox = obj(engine, "rag2_fox_fur").int();
        let crab = obj(engine, "rag2_rock_crab_fur").int();
        client.if_button_t(
            BACKPACK,
            0,
            TypeId::from_int(salt),
            BACKPACK,
            1,
            TypeId::from_int(fox),
        );
        let said = messages(engine, &mut client, 4);
        assert!(
            said.iter().any(|m| m == "You scrub the inside of the hide with salt."),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, "rag2_scrubbed_fox_fur"), 1);
        client.if_button_t(
            BACKPACK,
            0,
            TypeId::from_int(salt),
            BACKPACK,
            2,
            TypeId::from_int(crab),
        );
        let said = messages(engine, &mut client, 4);
        assert!(
            said.iter().any(|m| m == "The rock crab carcass doesn't appear to have skin. You scrub the inside of the carcass with salt instead."),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, "rag2_scrubbed_rock_crab_fur"), 1);
    });
}

#[test]
fn a_fur_goes_from_pit_and_rack_to_tanned() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_site(engine, "fns_rack");
        give(engine, &client, 0, "logs", 1);
        give(engine, &client, 1, "tinderbox", 1);
        give(engine, &client, 2, "rag2_scrubbed_fox_fur", 1);
        let logs = obj(engine, "logs").int() as u16;
        let tinder = obj(engine, "tinderbox").int() as u16;

        // The skin cannot be stretched before the logs are on.
        let scrubbed = obj(engine, "rag2_scrubbed_fox_fur").int() as u16;
        use_on_loc(&mut client, 44347, RACK, scrubbed, 2);
        let said = messages(engine, &mut client, 6);
        assert!(
            said.iter().any(|m| m == "You must place logs on the fire pit first."),
            "{said:?}"
        );

        use_on_loc(&mut client, 44366, PIT, logs, 0);
        let _ = messages(engine, &mut client, 6);
        assert_eq!(bits(engine, &client, "rag_bone_2", 24, 5), 1, "logs on the pit");

        client.op_loc(1, RACK.0, RACK.1, TypeId::from_int(44347));
        let _ = messages(engine, &mut client, 6);
        assert_eq!(bits(engine, &client, "rag_bone_2", 24, 5), 20, "fox stretched");

        use_on_loc(&mut client, 44366, PIT, tinder, 1);
        let _ = messages(engine, &mut client, 6);
        assert_eq!(bits(engine, &client, "rag_bone_2", 24, 5), 21, "burning");
        let _ = messages(engine, &mut client, 25);
        assert_eq!(bits(engine, &client, "rag_bone_2", 24, 5), 22, "tanned");

        client.op_loc(1, RACK.0, RACK.1, TypeId::from_int(44347));
        let _ = messages(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "rag2_tanned_fox_fur"), 1);
        assert_eq!(bits(engine, &client, "rag_bone_2", 24, 5), 0, "rack empty");
    });
}

#[test]
fn handing_in_every_skin_completes_the_quest_with_the_2011_rewards() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "fns_done");
        set_bits(engine, &client, "rag_quest", 3, 4, 1);
        for (slot, name) in [
            "rag2_tanned_unicorn_fur",
            "rag2_tanned_bear_fur",
            "rag2_tanned_cave_crawler_fur",
            "rag2_tanned_blackunicorn_fur",
            "rag2_tanned_cockatrice_fur",
            "rag2_tanned_hobgoblin_fur",
            "rag2_tanned_fox_fur",
            "rag2_tanned_wolf_fur",
            "rag2_scrubbed_rock_crab_fur",
        ]
        .iter()
        .enumerate()
        {
            give(engine, &client, slot as u16, name, 1);
        }
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 300);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("That's the last of them! I can now turn these furs into splendid stuffed animals for the museum!"),
            "{:?}",
            talk.texts
        );
        assert_eq!(bits(engine, &client, "rag_quest", 3, 4), 5, "complete");
        assert_eq!(held(engine, &client, "rag2_tanned_fox_fur"), 0);
    });
}
