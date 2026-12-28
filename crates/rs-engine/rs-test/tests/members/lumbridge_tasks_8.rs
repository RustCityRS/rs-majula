//! Lumbridge and Draynor Tasks done by talking: Morgan's and Father Aereck's clay rings (101, 100), Beefy Bill's
//! banking (111) and the Wise Old Man's look through the bank (89); and the Duke's shield after Dragon Slayer. The
//! words are 2011 recordings' (the scripts name them).

// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_inv::{Inventory, StackMode};
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_util::Nid;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to, task_done};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        let messages = HarnessClient::game_messages(&client.packets());
        said.extend(messages.into_iter().map(|(_, t)| t));
    }
    said
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    let obj = engine.cache.objs.get_by_debugname(name);
    obj.unwrap_or_else(|| panic!("no obj {name}")).id
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv);
    inv.map_or(0, |inv| inv.total(obj_id(engine, name)))
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(id.g2(), VarValue::Int(value));
}

/// A player past the tutorial beside npc `npc`, with `items` in the backpack from slot 0; and the npc.
fn beside(
    engine: &mut Engine,
    name: &str,
    npc: &str,
    items: &[(&str, u32)],
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    tick_said(engine, &mut client, 10);
    let id = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let (nid, c) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .unwrap_or_else(|| panic!("{npc} is on the map"));
    engine.harness_telejump(client.pid, c.x(), c.y(), c.z());
    let ids: Vec<_> = items.iter().map(|&(n, c)| (obj_id(engine, n), c)).collect();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let inv = player.invs.get_mut(&inv).unwrap();
    for (slot, (id, count)) in (0u16..).zip(ids) {
        inv.set(slot, id, count);
    }
    tick_said(engine, &mut client, 3);
    (client, nid)
}

/// The rest of the conversation, and the Tasks it completed.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
) -> (Conversation, Vec<String>) {
    let talk = converse(engine, client, choices, 80);
    let mut said = talk.messages.clone();
    said.extend(tick_said(engine, client, 3));
    let done = said.iter().filter_map(|m| task_done(m));
    let done = done.map(str::to_owned).collect();
    (talk, done)
}

fn use_on(engine: &Engine, client: &mut HarnessClient, obj: &str, nid: Nid) {
    client.op_npc_t(nid, BACKPACK, 0, obj_id(engine, obj));
}

#[test]
fn morgan_buys_a_clay_ring() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let items = [("clay_ring", 1), ("clay_ring", 1)];
        let (mut client, nid) = beside(engine, "t8_morgan", "morgan", &items);
        client.op_npc(3, nid);
        let (talk, done) = talk(engine, &mut client, &[]);
        assert!(talk.said("I've brought clay rings for you."), "{talk:?}");
        assert!(talk.said("Morgan trades your ring for a small pile of coins, and stashes it safely away for later."), "{talk:?}");
        assert_eq!(done.len(), 1, "{talk:?}");
        assert_eq!(total(engine, &client, "inv", "clay_ring"), 1);
        assert_eq!(total(engine, &client, "inv", "coins"), 10);
    });
}

/// "will not accept rings of devotion" (2011 wiki, Morgan).
#[test]
fn morgan_refuses_a_ring_of_devotion() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t8_morgan_no", "morgan", &[("ring_of_prayer", 1)]);
        client.op_npc(3, nid);
        let (talk, done) = talk(engine, &mut client, &[]);
        assert!(done.is_empty(), "{talk:?}");
        assert_eq!(total(engine, &client, "inv", "ring_of_prayer"), 1);
    });
}

#[test]
fn father_aereck_blesses_a_clay_ring() {
    const PRIEST_COMPLETE: i32 = 5;
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for used in [false, true] {
            let name = if used { "t8_bless_use" } else { "t8_bless" };
            let (mut client, nid) = beside(engine, name, "father_aereck", &[("clay_ring", 1)]);
            set_varp(engine, &client, "prieststart", PRIEST_COMPLETE);
            if used {
                use_on(engine, &mut client, "clay_ring", nid);
            } else {
                talk_to(&mut client, nid);
            }
            let (talk, done) = talk(
                engine,
                &mut client,
                if used {
                    &[]
                } else {
                    &["Can you bless my ring?"]
                },
            );
            assert_eq!(
                talk.said("Welcome back to the church of holy Saradomin, my friend!"),
                !used
            );
            assert!(
                talk.said("and offers a brief benediction over it."),
                "{talk:?}"
            );
            assert_eq!(done.len(), 1, "{talk:?}");
            assert_eq!(total(engine, &client, "inv", "clay_ring"), 0);
            assert_eq!(total(engine, &client, "inv", "ring_of_prayer"), 1);
        }
    });
}

#[test]
fn father_aereck_offers_no_blessing_without_a_ring() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t8_noring", "father_aereck", &[]);
        set_varp(engine, &client, "prieststart", 5);
        talk_to(&mut client, nid);
        let (talk, _) = talk(engine, &mut client, &[]);
        let menu = [
            "Can you change my gravestone now?",
            "Who's Saradomin?",
            "Nice place you've got here.",
        ];
        assert_eq!(
            talk.unanswered.as_deref(),
            Some(&menu.map(str::to_owned)[..]),
            "{talk:?}"
        );
    });
}

#[test]
fn beefy_bill_banks_nine_hides_of_ten() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let hides = [("cow_hide", 1); 10];
        let (mut client, nid) = beside(engine, "t8_bill", "gnomecopter_merchant", &hides);
        use_on(engine, &mut client, "cow_hide", nid);
        let (talk, done) = talk(engine, &mut client, &["Bank 9, Bill keeps 1."]);
        assert!(talk.said("Bill keeps 1 item out of every 10:"), "{talk:?}");
        assert!(
            talk.said("Pleasure doing business with ya, mate!"),
            "{talk:?}"
        );
        // "Deposit an item into your bank." is a Task too.
        assert_eq!(done, ["Hang on to Something", "Where's The Beef?"]);
        assert_eq!(total(engine, &client, "inv", "cow_hide"), 0);
        assert_eq!(total(engine, &client, "bank", "cow_hide"), 9);
    });
}

/// The recording's: he keeps the one, and the Task is done.
#[test]
fn beefy_bill_keeps_a_single_item() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(
            engine,
            "t8_bill_one",
            "gnomecopter_merchant",
            &[("raw_beef", 1)],
        );
        use_on(engine, &mut client, "raw_beef", nid);
        let (talk, done) = talk(engine, &mut client, &["Bank 0, Bill keeps 1."]);
        assert_eq!(done, ["Where's The Beef?"], "{talk:?}");
        assert_eq!(total(engine, &client, "inv", "raw_beef"), 0);
        assert_eq!(total(engine, &client, "bank", "raw_beef"), 0);
    });
}

#[test]
fn beefy_bill_takes_a_coin_and_lets_one_forget_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let items = [("coins", 5), ("pot_flour", 1)];
        let (mut client, nid) = beside(engine, "t8_bill_coin", "gnomecopter_merchant", &items);
        use_on(engine, &mut client, "coins", nid);
        let (thanks, done) = talk(engine, &mut client, &[]);
        assert!(thanks.said("Thanks!"), "{thanks:?}");
        assert!(done.is_empty());
        assert_eq!(total(engine, &client, "inv", "coins"), 4);
        let flour = obj_id(engine, "pot_flour");
        client.op_npc_t(nid, BACKPACK, 1, flour);
        let (_, done) = talk(engine, &mut client, &["Forget it."]);
        assert!(done.is_empty());
        assert_eq!(total(engine, &client, "inv", "pot_flour"), 1);
    });
}

#[test]
fn the_wise_old_man_looks_through_the_bank() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t8_wom", "wom_multi", &[]);
        let silverlight = obj_id(engine, "silverlight");
        let bank = engine.cache.invs.get_by_debugname("bank").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        let bank = player
            .invs
            .entry(bank)
            .or_insert_with(|| Inventory::with_stack_mode(516, StackMode::Always));
        bank.set(0, silverlight, 1);
        talk_to(&mut client, nid);
        let (talk, done) = talk(
            engine,
            &mut client,
            &["Could you check my bank for junk, please?"],
        );
        assert!(talk.said("So you're a wise old man, huh?"), "{talk:?}");
        assert!(
            talk.said("The Wise Old Man concentrates for a moment..."),
            "{talk:?}"
        );
        assert!(talk.said("I see you've still got Silverlight,"), "{talk:?}");
        assert_eq!(done.len(), 1, "{talk:?}");
    });
}

#[test]
fn the_duke_hands_a_dragon_slayer_another_shield() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t8_duke", "duke_of_lumbridge", &[]);
        set_varp(engine, &client, "dragonquest", 10);
        talk_to(&mut client, nid);
        let (talk, _) = talk(engine, &mut client, &["I seek a shield"]);
        assert!(
            talk.said("What, another one? You adventurers do like to stockpile, don't you..."),
            "{talk:?}"
        );
        assert!(talk.said("The Duke hands you the shield."), "{talk:?}");
        assert_eq!(total(engine, &client, "inv", "antidragonbreathshield"), 1);
    });
}
