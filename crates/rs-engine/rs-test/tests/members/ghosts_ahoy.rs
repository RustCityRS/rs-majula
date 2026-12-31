//! Ghosts Ahoy, part 1: the quest list entry, Velorina's start (the quest-start window and
//! the requirements), Necrovarus's refusal, Velorina's second talk and the Old crone's
//! nettle tea. The wiki step list (t.txt) is the source of every line.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const PRIESTPERIL: u16 = 302;
const PRIESTSTART: u16 = 107; // The Restless Ghost
const AHOY_VARBITS_1: u16 = 408;
const PRIESTPERIL_COMPLETE: i32 = 60;
const PRIEST_COMPLETE: i32 = 5;
const AGILITY: usize = 16;
const COOKING: usize = 7;

fn npc_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.npcs.get_by_debugname(name).expect(name).id
}

fn questvar(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(AHOY_VARBITS_1)
        .as_int()
        >> 28)
        & 0xF
}

fn beside(engine: &Engine, npc: &str) -> (Nid, (u16, u16)) {
    let want = npc_id(engine, npc);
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
        .expect("spawned");
    let at = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a tile beside the npc");
    (nid, at)
}

/// The neck slot of the worn inventory.
const NECK: u16 = 2;

/// Takes the ghostspeak amulet `player` puts on off again.
fn bare(engine: &mut Engine, client: &mut HarnessClient) {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&worn)
        .unwrap()
        .delete_slot(NECK);
    settle(engine, client, 2);
}

/// A player beside `npc`, wearing the ghostspeak amulet.
fn player(
    engine: &mut Engine,
    npc: &str,
    met: bool,
    quest: i32,
    items: &[(&str, u16)],
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let (nid, at) = beside(engine, npc);
    let mut client = engine.harness_login_returning("ahoyman").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u16)> = items
        .iter()
        .map(|(o, n)| (engine.cache.objs.get_by_debugname(o).expect(o).id, *n))
        .collect();
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.vars.set(
        PRIESTPERIL,
        VarValue::Int(if met { PRIESTPERIL_COMPLETE } else { 0 }),
    );
    p.vars.set(
        PRIESTSTART,
        VarValue::Int(if met { PRIEST_COMPLETE } else { 0 }),
    );
    p.vars.set(AHOY_VARBITS_1, VarValue::Int(quest << 28));
    let level = if met { 30 } else { 1 };
    for s in [AGILITY, COOKING] {
        p.stats.base_levels[s] = level;
        p.stats.levels[s] = level;
        // Level 30's experience (tenths): a later stat_advance keeps the level.
        p.stats.xp[s] = if met { 133_630 } else { 0 };
    }
    let backpack = p.invs.get_mut(&inv).unwrap();
    for (slot, (id, n)) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, n as u32);
    }
    // No ticks of its own: the amulet is simply on.
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let amulet = obj_type(engine, "amulet_of_ghostspeak");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&worn)
        .unwrap()
        .set(NECK, amulet, 1);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

const ACCEPT_PATH: [&str; 3] = ["Why, what is the matter?", "Yes, I do.", "Accept Quest"];

#[test]
fn velorina_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_velorina", true, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &ACCEPT_PATH, 120);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(178),
            "the quest-start window; {:?} msgs {:?}",
            talk.texts,
            talk.messages
        );
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            0,
            "errors before the click; {:?} msgs {:?}",
            talk.texts,
            talk.messages
        );
        client.if_button(1, (178 << 16) | 73, 0xFFFF, TypeId::NULL);
        let talk = converse(engine, &mut client, &[], 30);
        let open = engine.harness_player(client.pid).map(|p| {
            (
                p.is_interface_open(178),
                p.vars.get(AHOY_VARBITS_1).as_int(),
            )
        });
        assert!(
            talk.said("Oh, thank you!"),
            "{:?} msgs {:?} open/var {:?} err {}",
            talk.texts,
            talk.messages,
            open,
            counters::get(&COUNTERS.script_errors)
        );
        assert!(
            talk.said("If he declines, there may yet be another way."),
            "{:?}",
            talk.texts
        );
        assert_eq!(questvar(engine, &client), 1);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn velorina_refuses_without_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_velorina", false, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &ACCEPT_PATH, 120);
        let said = talk.said("You do not meet the requirements to start : 'Ghosts Ahoy'.")
            || talk
                .messages
                .iter()
                .any(|m| m.contains("You do not meet the requirements to start : 'Ghosts Ahoy'."));
        assert!(said, "{:?} {:?}", talk.texts, talk.messages);
        assert_eq!(questvar(engine, &client), 0);
    });
}

#[test]
fn necrovarus_refuses_and_velorina_goes_on() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_necrovarus", true, 1, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(
            talk.said("You dare to speak that name in this place?????"),
            "{:?}",
            talk.texts
        );
        let (mut client, nid) = player(engine, "ahoy_velorina", true, 1, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("I sense that you have not yet spoken to Necrovarus."),
            "{:?}",
            talk.texts
        );
    });
}

// ---- Part 3: the Robes of Necrovarus (t.txt "The Robes of Necrovarus") ----

const SIGNATURES_SHIFT: i32 = 10;
const SIGNATURES_MASK: i32 = 0x1F;
const TEMPLEDOOR_BIT: i32 = 23;
const CRONE_REMEMBERS: i32 = 4;
const THE_PETITION: &str = "After hearing Velorina's story I will be happy to help out.";

fn obj_type(engine: &Engine, obj: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(obj).expect(obj).id
}

fn held(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj_type(engine, obj);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id)
}

fn signatures(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(AHOY_VARBITS_1)
        .as_int()
        >> SIGNATURES_SHIFT)
        & SIGNATURES_MASK
}

fn set_signatures(engine: &mut Engine, client: &HarnessClient, n: i32) {
    let p = engine.harness_player_mut(client.pid).unwrap();
    let v = p.vars.get(AHOY_VARBITS_1).as_int();
    p.vars.set(
        AHOY_VARBITS_1,
        VarValue::Int((v & !(SIGNATURES_MASK << SIGNATURES_SHIFT)) | (n << SIGNATURES_SHIFT)),
    );
}

fn slot_is_empty(engine: &mut Engine, client: &HarnessClient, slot: u16) -> bool {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let p = engine.harness_player(client.pid).unwrap();
    p.invs.get(&inv).unwrap().get(slot).is_none()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str, n: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj_type(engine, obj);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, id, n);
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut msgs = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        for (_, m) in HarnessClient::game_messages(&client.packets()) {
            msgs.push(m);
        }
    }
    msgs
}

/// 2011 cooking asks how many (interface 905): answer "All", then the only product.
fn cook_it(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut msgs = settle(engine, client, 8);
    client.if_button(1, com("skillmulti2010_numbers:all"), 0xFFFF, TypeId::NULL);
    msgs.extend(settle(engine, client, 1));
    client.resume_pausebutton(com("skillmulti2010:a"), 0xFFFF);
    msgs.extend(settle(engine, client, 20));
    msgs
}

fn villager(engine: &Engine, n: usize) -> (Nid, (u16, u16)) {
    let want = npc_id(engine, "ahoy_ghost_villager");
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|v| v.npc.uid.id() == want)
        .map(|v| {
            (
                v.npc.uid.nid(),
                (v.npc.pathing.coord.x(), v.npc.pathing.coord.z()),
            )
        })
        .nth(n)
        .expect("a ghost villager")
}

#[test]
fn gravingas_hands_out_the_petition_and_counts_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(
            engine,
            "protester_ghostspeak_multi",
            true,
            CRONE_REMEMBERS,
            &[],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[THE_PETITION], 120);
        assert!(
            talk.said("Excellent, excellent!!"),
            "{:?} {:?}",
            talk.texts,
            talk.messages
        );
        assert!(
            talk.said("The ghost hands you a petition."),
            "{:?}",
            talk.texts
        );
        assert_eq!(held(engine, &client, "ahoy_petition"), 1);
        let petition = obj_type(engine, "ahoy_petition");
        client.if_button(1, rs_test::names::BACKPACK, 0, petition);
        let msgs = settle(engine, &mut client, 3);
        assert!(
            msgs.iter()
                .any(|m| m == "You haven't got any signatures yet."),
            "{msgs:?}"
        );
        set_signatures(engine, &client, 3);
        client.if_button(1, rs_test::names::BACKPACK, 0, petition);
        let msgs = settle(engine, &mut client, 3);
        assert!(
            msgs.iter().any(|m| m == "You have obtained 3 signatures."),
            "{msgs:?}"
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("Well, that's a start I suppose"),
            "{:?}",
            talk.texts
        );
        assert!(talk.said("You need 7 more signatures."), "{:?}", talk.texts);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn villagers_turn_away_a_mortal_and_a_plain_sheet() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(
            engine,
            "ahoy_ghost_villager",
            true,
            CRONE_REMEMBERS,
            &[("ahoy_petition", 1)],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("Would you sign this petition form, please?"),
            "{:?}",
            talk.texts
        );
        assert!(
            talk.said("I'm sorry, but it's hard to believe that a mortal could be interested in helping us."),
            "{:?}",
            talk.texts
        );
        give(engine, &client, 1, "ahoy_bedsheet", 1);
        let sheet = obj_type(engine, "ahoy_bedsheet");
        client.if_button(2, rs_test::names::BACKPACK, 1, sheet);
        settle(engine, &mut client, 3);
        let (nid2, at2) = villager(engine, 1);
        engine.harness_telejump(client.pid, at2.0 + 1, 0, at2.1);
        settle(engine, &mut client, 3);
        talk_to(&mut client, nid2);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("Why are you wearing that bedsheet? If you're trying to pretend to be one of us, you're not fooling anybody"),
            "{:?}",
            talk.texts
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn ten_signatures_buy_the_petition_a_burning() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(
            engine,
            "ahoy_ghost_villager",
            true,
            CRONE_REMEMBERS,
            &[
                ("ahoy_petition", 1),
                ("ahoy_bedsheetgreen", 1),
                ("ectotoken", 200),
            ],
        );
        set_signatures(engine, &client, 9);
        let sheet = obj_type(engine, "ahoy_bedsheetgreen");
        client.if_button(2, rs_test::names::BACKPACK, 1, sheet);
        settle(engine, &mut client, 3);
        let mut done = false;
        for attempt in 0..60 {
            let (nid, at) = villager(engine, attempt % 3);
            engine.harness_telejump(client.pid, at.0 + 1, 0, at.1);
            settle(engine, &mut client, 3);
            talk_to(&mut client, nid);
            let talk = converse(engine, &mut client, &["Okay, if you insist."], 80);
            if talk.said("You have succeeded in obtaining 10 signatures on the petition form!") {
                assert!(
                    talk.said("Thank you for your kind support."),
                    "{:?}",
                    talk.texts
                );
                done = true;
                break;
            }
        }
        assert!(done, "ten signatures, have {}", signatures(engine, &client));
        assert_eq!(signatures(engine, &client), 10);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);

        let (mut client, nid) = player(
            engine,
            "ahoy_necrovarus",
            true,
            CRONE_REMEMBERS,
            &[("ahoy_petition", 1)],
        );
        set_signatures(engine, &client, 10);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 160);
        assert!(
            talk.said(
                "Get out of my sight before I burn every ounce of flesh from your bones!!!!!"
            ),
            "{:?}",
            talk.texts
        );
        assert!(
            talk.messages
                .iter()
                .any(|m| m == "The petition form turns to ashes in your hand."),
            "{:?}",
            talk.messages
        );
        assert_eq!(held(engine, &client, "ahoy_petition"), 0);
        assert_eq!(held(engine, &client, "ashes"), 1);
        let key = obj_type(engine, "ahoy_bone_key");
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        let dropped = (3654..=3666).any(|x| {
            (3510..=3522).any(|z| {
                [0u8, 1]
                    .iter()
                    .any(|&y| engine.zones.find_obj(x, y, z, key, Some(me)).is_some())
            })
        });
        assert!(dropped, "a bone key under Necrovarus");
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_bone_key_opens_the_temple_door_and_the_coffin_gives_the_robes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(
            engine,
            "ahoy_necrovarus",
            true,
            CRONE_REMEMBERS,
            &[("ahoy_bone_key", 1)],
        );
        let door = engine
            .cache
            .locs
            .get_by_debugname("ahoy_harbour_door")
            .unwrap()
            .id;
        let coffin = engine
            .cache
            .locs
            .get_by_debugname("ahoy_coffin")
            .unwrap()
            .id;
        let open = engine
            .cache
            .locs
            .get_by_debugname("ahoy_coffin_open")
            .unwrap()
            .id;
        let key = obj_type(engine, "ahoy_bone_key");
        engine.harness_telejump(client.pid, 3655, 1, 3514);
        settle(engine, &mut client, 3);
        bare(engine, &mut client);
        client.op_loc(1, 3656, 3514, door);
        let talk = converse(engine, &mut client, &[], 40);
        assert!(
            talk.messages.iter().any(|m| m == "You get the general impression that the ghost doesn't want you to open the door."),
            "{:?} {:?}",
            talk.texts,
            talk.messages
        );
        client.op_loc_t(3656, 3514, door, rs_test::names::BACKPACK, 0, key);
        let msgs = settle(engine, &mut client, 8);
        assert!(msgs.iter().any(|m| m == "You unlock the door."), "{msgs:?}");
        let bits = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(AHOY_VARBITS_1)
            .as_int();
        assert_eq!((bits >> TEMPLEDOOR_BIT) & 1, 1);
        engine.harness_telejump(client.pid, 3658, 1, 3514);
        settle(engine, &mut client, 3);
        client.op_loc(1, 3659, 3513, coffin);
        let msgs = settle(engine, &mut client, 8);
        assert!(
            msgs.iter().any(|m| m == "The coffin creaks open..."),
            "{msgs:?}"
        );
        client.op_loc(1, 3659, 3513, open);
        let talk = converse(engine, &mut client, &[], 40);
        assert!(
            talk.said("You take the Robes of Necrovarus from the remains of his mortal body."),
            "{:?} {:?}",
            talk.texts,
            talk.messages
        );
        assert_eq!(held(engine, &client, "ahoy_robes_of_necrovarus"), 1);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_innkeeper_sends_a_sheet_to_robin() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_ghost_innkeeper", true, CRONE_REMEMBERS, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Do you have any jobs I can do?", "Yes, I'd be delighted."],
            160,
        );
        assert!(
            talk.said("Oh, thank you. Be careful with that Robin, though"),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        assert_eq!(held(engine, &client, "ahoy_bedsheet"), 1);
        let (mut client, nid) = player(
            engine,
            "ahoy_robin",
            true,
            CRONE_REMEMBERS,
            &[("ahoy_bedsheet", 1)],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Talk about something else."], 120);
        assert!(
            talk.said("Well it's about time. Run along now, I need some Robin time."),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        assert_eq!(held(engine, &client, "ahoy_bedsheet"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

// ---- Part 1 chained: Velorina -> Necrovarus -> Velorina -> the Old crone with milky nettle tea ----
// (t.txt "Pleading to Necrovarus", "Netty's Plan")

#[test]
fn the_quest_chain_reaches_the_crone_remembering() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(
            engine,
            "ahoy_necrovarus",
            true,
            1,
            &[("chinacup_of_nettletea_milky", 1)],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(
            talk.said("You dare to speak that name in this place?????"),
            "{:?}",
            talk.texts
        );
        assert_eq!(questvar(engine, &client), 2);
        let (nid, at) = beside(engine, "ahoy_velorina");
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        settle(engine, &mut client, 3);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(
            talk.said("I feared as much. His spirit is a thing of fire and wrath."),
            "{:?}",
            talk.texts
        );
        assert_eq!(questvar(engine, &client), 3);
        let (nid, at) = beside(engine, "old_crone");
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        settle(engine, &mut client, 3);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["I'm here about Necrovarus."], 120);
        assert!(
            talk.said(
                "Ah, that's better. Now, let me see... Yes, I was once a disciple of Necrovarus."
            ),
            "{:?}",
            talk.texts
        );
        assert_eq!(questvar(engine, &client), CRONE_REMEMBERS);
        assert_eq!(held(engine, &client, "chinacup_of_nettletea_milky"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

const AHOY_ROW: u16 = 53;

/// The journal the quest list opens for the given stage and given_* flag bits (7 manual, 8 robes,
/// 9 book of ahoy_varbits_1), as one string.
fn journal(engine: &mut Engine, quest: i32, flags: i32) -> String {
    let (mut client, _) = player(engine, "old_crone", true, quest, &[]);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(AHOY_VARBITS_1, VarValue::Int((quest << 28) | flags));
    client.if_button(1, com("questlist_v4:quests"), AHOY_ROW, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    // The journal's colour tags land mid-phrase; compare the plain words.
    let mut plain = String::new();
    let mut tag = false;
    for c in texts.join(" ").chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => plain.push(c),
            _ => {}
        }
    }
    plain
}

#[test]
fn the_journal_lists_the_three_items_then_the_enchanted_amulet() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let all = journal(engine, 4, 0);
        for item in [
            "Robes of Necrovarus",
            "Book of Haricanto",
            "translate the book",
        ] {
            assert!(all.contains(item), "stage 4 lists {item}: {all}");
        }
        // The robes handed in are struck off, the other two stay to find.
        let all = journal(engine, 4, 1 << 8);
        assert!(
            all.contains("gave the old crone the Robes of Necrovarus"),
            "{all}"
        );
        assert!(all.contains("Book of Haricanto"), "{all}");
        let all = journal(engine, 5, (1 << 7) | (1 << 8) | (1 << 9));
        assert!(all.contains("enchanted"), "stage 5: {all}");
        assert!(all.contains("command Necrovarus"), "stage 5: {all}");
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

// ---- Part 2: the flag, the old man's key, the chest and the map ----

const FLAG_TARGET: u16 = 2148;
const FLAG_DYED: u16 = 2171;
const TOYBOAT_SHIFT: i32 = 24;
const WRECK_X: u16 = 3584;
const WRECK_Z: u16 = 3520;

fn npc_nid(engine: &Engine, npc: &str) -> Nid {
    let want = npc_id(engine, npc);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("spawned")
}

fn stand_on_the_wreck(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    engine.harness_telejump(client.pid, WRECK_X + x, 1, WRECK_Z + z);
    settle(engine, client, 3);
}

#[test]
fn the_old_man_gives_the_key_for_the_right_flag_and_the_captains_chest_gives_a_scrap() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(
            engine,
            "old_crone",
            true,
            CRONE_REMEMBERS,
            &[("ahoy_toy_boat_repaired", 1)],
        );
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.vars.set(FLAG_TARGET, VarValue::Int(0b100101));
            p.vars.set(FLAG_DYED, VarValue::Int(0b100101));
        }
        stand_on_the_wreck(engine, &mut client, 32, 24);
        let nid = npc_nid(engine, "ahoy_oldman");
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Is this your toy boat?"], 120);
        assert!(talk.said("My word"), "{:?}", talk.texts);
        assert_eq!(
            held(engine, &client, "ahoy_chest_key"),
            1,
            "{:?}",
            talk.texts
        );
        let bits = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(AHOY_VARBITS_1)
            .as_int();
        assert_eq!((bits >> TOYBOAT_SHIFT) & 3, 1);
        let chest = engine
            .cache
            .locs
            .get_by_debugname("ahoy_chest_locked")
            .unwrap()
            .id;
        let key = obj_type(engine, "ahoy_chest_key");
        stand_on_the_wreck(engine, &mut client, 35, 24);
        client.op_loc_t(
            WRECK_X + 35,
            WRECK_Z + 25,
            chest,
            rs_test::names::BACKPACK,
            1,
            key,
        );
        settle(engine, &mut client, 10);
        assert_eq!(held(engine, &client, "ahoy_map_scrap_1"), 1);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_old_man_wants_the_flag_right_before_the_key() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(
            engine,
            "old_crone",
            true,
            CRONE_REMEMBERS,
            &[("ahoy_toy_boat_repaired", 1)],
        );
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.vars.set(FLAG_TARGET, VarValue::Int(0b100101));
            p.vars.set(FLAG_DYED, VarValue::Int(0b000111));
        }
        stand_on_the_wreck(engine, &mut client, 32, 24);
        let nid = npc_nid(engine, "ahoy_oldman");
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Is this your toy boat?"], 120);
        assert!(
            talk.said("the colours on the flag were different"),
            "{:?}",
            talk.texts
        );
        assert_eq!(held(engine, &client, "ahoy_chest_key"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_three_scraps_join_into_the_map() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(
            engine,
            "old_crone",
            true,
            CRONE_REMEMBERS,
            &[
                ("ahoy_map_scrap_1", 1),
                ("ahoy_map_scrap_2", 1),
                ("ahoy_map_scrap_3", 1),
            ],
        );
        let one = obj_type(engine, "ahoy_map_scrap_1");
        let two = obj_type(engine, "ahoy_map_scrap_2");
        // slot 0 on slot 1 (the used item is the first)
        client.if_button_t(
            rs_test::names::BACKPACK,
            0,
            one,
            rs_test::names::BACKPACK,
            1,
            two,
        );
        settle(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "ahoy_map_complete"), 1);
        assert_eq!(held(engine, &client, "ahoy_map_scrap_1"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

// ---- Part 3: the ghost captain's rowing boat, Dragontooth Island and the book ----

const PORT_CAPTAIN: (u16, u16) = (3703, 3487);
const ISLAND_CAPTAIN: (u16, u16) = (3792, 3560);
const BOOK_TILE: (u16, u16) = (3803, 3530);

fn near(engine: &Engine, client: &HarnessClient, at: (u16, u16), within: u16) -> bool {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    c.x().abs_diff(at.0) <= within && c.z().abs_diff(at.1) <= within
}

fn captain_at(engine: &Engine, at: (u16, u16)) -> Nid {
    let want = npc_id(engine, "ahoy_ghost_captain_1");
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            n.npc.uid.id() == want
                && n.npc.pathing.coord.x() == at.0
                && n.npc.pathing.coord.z() == at.1
        })
        .map(|n| n.npc.uid.nid())
        .expect("captain spawned")
}

#[test]
fn the_captain_rows_to_dragontooth_island_for_tokens_and_the_dig_gives_the_book() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(
            engine,
            "old_crone",
            true,
            CRONE_REMEMBERS,
            &[("ahoy_map_complete", 1), ("spade", 1), ("ectotoken", 25)],
        );
        engine.harness_telejump(client.pid, PORT_CAPTAIN.0, 0, PORT_CAPTAIN.1 - 1);
        settle(engine, &mut client, 3);
        let nid = captain_at(engine, PORT_CAPTAIN);
        client.op_npc(3, nid);
        settle(engine, &mut client, 15);
        assert!(near(engine, &client, ISLAND_CAPTAIN, 3), "on the island");
        assert_eq!(held(engine, &client, "ectotoken"), 0, "25 tokens spent");

        // Digging off the tile finds nothing; on it the book.
        engine.harness_telejump(client.pid, BOOK_TILE.0 + 1, 0, BOOK_TILE.1);
        settle(engine, &mut client, 2);
        let spade = obj_type(engine, "spade");
        client.if_button(1, rs_test::names::BACKPACK, 1, spade);
        settle(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "ahoy_book_of_haricanto"), 0);
        engine.harness_telejump(client.pid, BOOK_TILE.0, 0, BOOK_TILE.1);
        settle(engine, &mut client, 2);
        client.if_button(1, rs_test::names::BACKPACK, 1, spade);
        settle(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "ahoy_book_of_haricanto"), 1);
        // A second dig gives no second book.
        client.if_button(1, rs_test::names::BACKPACK, 1, spade);
        settle(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "ahoy_book_of_haricanto"), 1);

        // The island captain takes the player back.
        engine.harness_telejump(client.pid, ISLAND_CAPTAIN.0, 0, ISLAND_CAPTAIN.1 - 1);
        settle(engine, &mut client, 3);
        let nid = captain_at(engine, ISLAND_CAPTAIN);
        client.op_npc(3, nid);
        settle(engine, &mut client, 15);
        assert!(
            near(engine, &client, PORT_CAPTAIN, 3),
            "back in Port Phasmatys"
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_captain_wants_the_tokens_first() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(
            engine,
            "old_crone",
            true,
            CRONE_REMEMBERS,
            &[("ectotoken", 24)],
        );
        engine.harness_telejump(client.pid, PORT_CAPTAIN.0, 0, PORT_CAPTAIN.1 - 1);
        settle(engine, &mut client, 3);
        let nid = captain_at(engine, PORT_CAPTAIN);
        client.op_npc(3, nid);
        settle(engine, &mut client, 15);
        assert!(near(engine, &client, PORT_CAPTAIN, 3), "still in the port");
        assert_eq!(held(engine, &client, "ectotoken"), 24);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

// ---- Part 4: the Translation Manual (transcript "The Translation Manual") ----

const RUNEDRAW: u16 = 9;
const WINS_SHIFT: i32 = 19;
const GAME: &str = "Yes, I'll give you a game.";

fn wins(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(AHOY_VARBITS_1)
        .as_int()
        >> WINS_SHIFT)
        & 0xF
}

fn drawing(engine: &Engine, client: &HarnessClient) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(RUNEDRAW)
}

#[test]
fn a_runedraw_hand_is_won_or_costs_25_coins() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(
            engine,
            "ahoy_robin",
            true,
            CRONE_REMEMBERS,
            &[("oak_longbow", 1), ("coins", 1000)],
        );
        let (mut won, mut lost) = (false, false);
        for _ in 0..60 {
            let (before_wins, before_coins) =
                (wins(engine, &client), held(engine, &client, "coins"));
            talk_to(&mut client, nid);
            let talk = converse(engine, &mut client, &[GAME], 60);
            assert!(
                drawing(engine, &client),
                "{:?} {:?}",
                talk.texts,
                talk.unanswered
            );
            client.if_button(
                1,
                com("ahoy_runedraw:runedraw_btn_draw"),
                0xFFFF,
                TypeId::NULL,
            );
            settle(engine, &mut client, 3);
            client.if_button(
                1,
                com("ahoy_runedraw:runedraw_btn_hold"),
                0xFFFF,
                TypeId::NULL,
            );
            settle(engine, &mut client, 3);
            let (after_wins, after_coins) = (wins(engine, &client), held(engine, &client, "coins"));
            if after_coins == before_coins {
                assert_eq!(after_wins, (before_wins + 1).min(4));
                won = true;
            } else {
                assert_eq!((after_wins, after_coins), (before_wins, before_coins - 25));
                lost = true;
            }
            if after_wins == 4 || (won && lost) {
                break;
            }
        }
        assert!(won && lost, "won {won} lost {lost}");
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn leaving_a_runedraw_hand_loses_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(
            engine,
            "ahoy_robin",
            true,
            CRONE_REMEMBERS,
            &[("oak_longbow", 1), ("coins", 100)],
        );
        talk_to(&mut client, nid);
        converse(engine, &mut client, &[GAME], 60);
        assert!(drawing(engine, &client));
        talk_to(&mut client, nid);
        converse(
            engine,
            &mut client,
            &["No, I don't approve of gambling."],
            60,
        );
        assert_eq!(held(engine, &client, "coins"), 75);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn four_wins_get_the_bow_signed_and_ak_haranu_trades_the_manual() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(
            engine,
            "ahoy_akharanu_multi",
            true,
            CRONE_REMEMBERS,
            &[("oak_longbow", 1)],
        );
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Okay, wait here - I'll get you your bow."],
            80,
        );
        assert!(
            talk.said("A translation manual I have"),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );

        let (mut client, nid) = player(
            engine,
            "ahoy_robin",
            true,
            CRONE_REMEMBERS,
            &[("oak_longbow", 1)],
        );
        let p = engine.harness_player_mut(client.pid).unwrap();
        let v = p.vars.get(AHOY_VARBITS_1).as_int();
        p.vars
            .set(AHOY_VARBITS_1, VarValue::Int(v | (4 << WINS_SHIFT)));
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(
            talk.said("Yes, anything!!!"),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        assert_eq!(held(engine, &client, "oak_longbow"), 0);
        assert_eq!(held(engine, &client, "oak_longbow_signed"), 1);

        let (mut client, nid) = player(
            engine,
            "ahoy_akharanu_multi",
            true,
            CRONE_REMEMBERS,
            &[("oak_longbow_signed", 1)],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(
            talk.said("May honour be bestowed upon you and your family!"),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        assert_eq!(held(engine, &client, "oak_longbow_signed"), 0);
        assert_eq!(held(engine, &client, "ahoy_translation_manual"), 1);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_crone_enchants_the_amulet_and_the_command_completes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        const PRAYER: usize = 5;
        const QP: u16 = 101;
        let (mut client, nid) = player(
            engine,
            "old_crone",
            true,
            CRONE_REMEMBERS,
            &[
                ("amulet_of_ghostspeak", 1),
                ("ahoy_translation_manual", 1),
                ("ahoy_book_of_haricanto", 1),
                ("ahoy_robes_of_necrovarus", 1),
            ],
        );
        bare(engine, &mut client);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["I'm here about Necrovarus."], 120);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("perform the ritual of enchantment"),
            "{:?}",
            talk.texts
        );
        assert_eq!(questvar(engine, &client), 5);
        assert_eq!(held(engine, &client, "amulet_of_ghostspeak_enchanted"), 1);
        for gone in [
            "amulet_of_ghostspeak",
            "ahoy_translation_manual",
            "ahoy_book_of_haricanto",
            "ahoy_robes_of_necrovarus",
        ] {
            assert_eq!(held(engine, &client, gone), 0, "{gone}");
        }

        // Necrovarus is commanded with the enchanted amulet worn, which spends it.
        let amulet = obj_type(engine, "amulet_of_ghostspeak_enchanted");
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let (_, at) = beside(engine, "ahoy_necrovarus");
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.invs.get_mut(&inv).unwrap().clear();
        p.invs.get_mut(&worn).unwrap().set(2, amulet, 1);
        for _ in 0..3 {
            engine.tick();
        }
        let (necro, _) = beside(engine, "ahoy_necrovarus");
        talk_to(&mut client, necro);
        let talk = converse(engine, &mut client, &["Let any ghost who so wishes"], 120);
        assert!(
            talk.said("pass into the next world"),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        assert_eq!(questvar(engine, &client), 6);
        let plain = obj_type(engine, "amulet_of_ghostspeak");
        assert_eq!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&worn)
                .unwrap()
                .total(plain),
            1
        );

        let (velorina, at) = beside(engine, "ahoy_velorina");
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        for _ in 0..3 {
            engine.tick();
        }
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[PRAYER];
        talk_to(&mut client, velorina);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(
            talk.said("This is an Ectophial."),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(questvar(engine, &client), 8);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.stats.xp[PRAYER] - xp, 24_000, "2,400 Prayer xp");
        assert_eq!(
            p.vars.get(QP).as_int(),
            5,
            "the tutorial, Priest in Peril, The Restless Ghost and 2 of this"
        );
        assert_eq!(held(engine, &client, "ectophial"), 1);

        // Emptying it lands beside the Ectofuntus, where it refills.
        let slot = {
            let want = obj_type(engine, "ectophial");
            let p = engine.harness_player(client.pid).unwrap();
            let pack = p.invs.get(&inv).unwrap();
            (0..28u16)
                .find(|&i| pack.get(i).is_some_and(|o| o.obj == want))
                .unwrap()
        };
        client.packets();
        client.if_button(
            1,
            rs_test::names::BACKPACK,
            slot,
            obj_type(engine, "ectophial"),
        );
        settle(engine, &mut client, 8);
        assert!(near(engine, &client, (3659, 3517), 0));
        assert!(
            rsmod::can_travel(0, 3659, 3517, 0, -1, 1, 0, CollisionType::Normal),
            "the landing tile is open"
        );
        assert_eq!(held(engine, &client, "ectophial"), 1);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

// ---- Play-test blockers: the whole way on foot ----

fn loc_type(engine: &Engine, loc: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(loc).expect(loc).id
}

/// Clicks a loc and lets the walk and the script run.
fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    x: u16,
    z: u16,
) -> Vec<String> {
    let id = loc_type(engine, loc);
    client.op_loc(1, x, z, id);
    settle(engine, client, 10)
}

fn stand(engine: &mut Engine, client: &mut HarnessClient, level: u8, from: (u16, u16)) {
    engine.harness_telejump(client.pid, from.0, level, from.1);
    settle(engine, client, 3);
}

fn empty_pack(engine: &mut Engine, client: &HarnessClient) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .clear();
}

#[test]
fn ten_signatures_do_not_stop_the_command() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        const AMULET_READY: i32 = 5;
        let (mut client, nid) = player(engine, "ahoy_necrovarus", true, AMULET_READY, &[]);
        set_signatures(engine, &client, 10);
        let amulet = obj_type(engine, "amulet_of_ghostspeak_enchanted");
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let p = engine.harness_player_mut(client.pid).unwrap();
        let v = p.vars.get(AHOY_VARBITS_1).as_int();
        p.vars
            .set(AHOY_VARBITS_1, VarValue::Int(v | (1 << TEMPLEDOOR_BIT)));
        p.invs.get_mut(&worn).unwrap().set(2, amulet, 1);
        settle(engine, &mut client, 3);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Let any ghost who so wishes"], 120);
        assert!(
            talk.said("pass into the next world"),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        assert_eq!(questvar(engine, &client), 6);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_ship_ladders_reach_the_mast_deck() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(engine, "ahoy_velorina", true, CRONE_REMEMBERS, &[]);
        for z in [3541u16, 3545] {
            stand(engine, &mut client, 1, (3614, z));
            use_loc(engine, &mut client, "ahoy_ghostship_ladder", 3615, z);
            let at = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert_eq!((at.x(), at.y(), at.z()), (3616, 2, z), "up at {z}");
            let told = use_loc(engine, &mut client, "ahoy_ghostship_laddertop", 3615, z);
            let at = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert_eq!(
                (at.x(), at.y(), at.z()),
                (3614, 1, z),
                "down at {z}, told {told:?}"
            );
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_rocks_lead_to_the_far_chest_and_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(engine, "ahoy_velorina", true, CRONE_REMEMBERS, &[]);
        stand(engine, &mut client, 1, (WRECK_X + 21, WRECK_Z + 25));
        use_loc(
            engine,
            &mut client,
            "ahoy_gangplank_shipwreck_on",
            WRECK_X + 21,
            WRECK_Z + 26,
        );
        assert!(
            near(engine, &client, (WRECK_X + 21, WRECK_Z + 28), 0),
            "off the gangplank"
        );
        let jump = |engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)| {
            for _ in 0..40 {
                use_loc(
                    engine,
                    client,
                    "ahoy_rock_invisible",
                    WRECK_X + x,
                    WRECK_Z + z,
                );
                let at = engine.harness_player(client.pid).unwrap().pathing.coord;
                if (at.x(), at.z()) == (WRECK_X + x, WRECK_Z + z) {
                    return;
                }
                let p = engine.harness_player_mut(client.pid).unwrap();
                p.stats.levels[3] = p.stats.base_levels[3];
            }
            let msgs = use_loc(
                engine,
                client,
                "ahoy_rock_invisible",
                WRECK_X + x,
                WRECK_Z + z,
            );
            let at = engine.harness_player(client.pid).unwrap().pathing.coord;
            panic!(
                "never reached the rock ({x}, {z}): at ({}, {}, {}), told {msgs:?}",
                at.x() - WRECK_X,
                at.z() - WRECK_Z,
                at.y()
            );
        };
        for rock in [(20, 30), (18, 30), (13, 32), (11, 36), (13, 41), (17, 44)] {
            jump(engine, &mut client, rock);
        }
        use_loc(
            engine,
            &mut client,
            "ahoy_chest_closed",
            WRECK_X + 22,
            WRECK_Z + 44,
        );
        use_loc(
            engine,
            &mut client,
            "ahoy_chest_open",
            WRECK_X + 22,
            WRECK_Z + 44,
        );
        converse(engine, &mut client, &[], 40);
        assert_eq!(held(engine, &client, "ahoy_map_scrap_2"), 1);
        for rock in [(15, 44), (13, 39), (11, 34), (15, 32), (20, 30)] {
            jump(engine, &mut client, rock);
        }
        use_loc(
            engine,
            &mut client,
            "ahoy_gangplank_shipwreck_off",
            WRECK_X + 21,
            WRECK_Z + 27,
        );
        assert!(
            near(engine, &client, (WRECK_X + 21, WRECK_Z + 25), 1),
            "back aboard"
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn nettle_tea_is_brewed_from_picked_nettles() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(engine, "ahoy_velorina", true, CRONE_REMEMBERS, &[]);
        // Vampire juveniles roam the nettle patch and kill a fresh account.
        strong(engine, &mut client);
        stand(engine, &mut client, 0, (3590, 3481));
        use_loc(engine, &mut client, "nettles", 3591, 3481);
        assert_eq!(held(engine, &client, "nettles_picked"), 0, "bare hands");
        let gloves = obj_type(engine, "leather_gloves");
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
            .unwrap()
            .set(9, gloves, 1);
        empty_pack(engine, &client);
        let told = use_loc(engine, &mut client, "nettles", 3591, 3481);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            held(engine, &client, "nettles_picked"),
            1,
            "picking at ({}, {}), told {told:?}",
            at.x(),
            at.z()
        );
        give(engine, &client, 5, "bowl_water", 1);
        settle(engine, &mut client, 2);
        let picked = obj_type(engine, "nettles_picked");
        let water = obj_type(engine, "bowl_water");
        client.if_button_t(
            rs_test::names::BACKPACK,
            0,
            picked,
            rs_test::names::BACKPACK,
            5,
            water,
        );
        let told = settle(engine, &mut client, 4);
        assert_eq!(
            held(engine, &client, "bowl_nettlewater"),
            1,
            "nettles on water, told {told:?}"
        );
        stand(engine, &mut client, 0, (3676, 3469));
        let mut said = Vec::new();
        for _ in 0..30 {
            empty_pack(engine, &client);
            give(engine, &client, 0, "bowl_nettlewater", 1);
            settle(engine, &mut client, 2);
            let range = loc_type(engine, "ahoy_range");
            let brew = obj_type(engine, "bowl_nettlewater");
            client.op_loc_t(3676, 3467, range, rs_test::names::BACKPACK, 0, brew);
            said = cook_it(engine, &mut client);
            if held(engine, &client, "bowl_nettletea") == 1 {
                break;
            }
        }
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            held(engine, &client, "bowl_nettletea"),
            1,
            "at ({}, {}), told {said:?}",
            at.x(),
            at.z()
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_ectofuntus_pays_five_tokens_a_worship() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        const PRAYER: usize = 5;
        let (mut client, _) = player(
            engine,
            "ahoy_velorina",
            true,
            CRONE_REMEMBERS,
            &[("dragon_bones", 1), ("pot_empty", 1), ("bucket_empty", 1)],
        );
        // Up to the grinder.
        stand(engine, &mut client, 0, (3665, 3518));
        use_loc(
            engine,
            &mut client,
            "ahoy_tower_stairs_lv1_withwall",
            3666,
            3518,
        );
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.y(),
            1,
            "up the tower"
        );
        use_loc(engine, &mut client, "ahoy_grinder_loader", 3660, 3525);
        settle(engine, &mut client, 20);
        assert_eq!(held(engine, &client, "pot_bonemeal_dragon"), 1);
        use_loc(engine, &mut client, "ahoy_tower_stairs_lv1_top", 3666, 3521);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.y(),
            0,
            "down the tower"
        );
        // Down to the slime.
        stand(engine, &mut client, 0, (3654, 3519));
        use_loc(engine, &mut client, "ahoy_trapdoor", 3653, 3519);
        use_loc(engine, &mut client, "ahoy_trapdoor_open", 3653, 3519);
        assert!(
            near(engine, &client, (3669, 9888), 3),
            "through the trapdoor"
        );
        use_loc(engine, &mut client, "ahoy_cavern_stairs_top", 3689, 9887);
        settle(engine, &mut client, 30);
        use_loc(engine, &mut client, "ahoy_cavern_stairs_top", 3672, 9887);
        settle(engine, &mut client, 30);
        use_loc(engine, &mut client, "ahoy_cavern_stairs_top", 3684, 9887);
        settle(engine, &mut client, 30);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.y(),
            0,
            "at the pool"
        );
        let pool = loc_type(engine, "ahoy_new_green_floor");
        let bucket = obj_type(engine, "bucket_empty");
        let slot = {
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let pack = engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&inv)
                .unwrap();
            (0..28u16)
                .find(|&i| pack.get(i).is_some_and(|o| o.obj == bucket))
                .expect("a bucket")
        };
        client.op_loc_t(3682, 9888, pool, rs_test::names::BACKPACK, slot, bucket);
        settle(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "bucket_ectoplasm"), 1);
        use_loc(engine, &mut client, "ahoy_cavern_stairs", 3684, 9887);
        settle(engine, &mut client, 30);
        use_loc(engine, &mut client, "ahoy_cavern_stairs", 3672, 9887);
        settle(engine, &mut client, 30);
        use_loc(engine, &mut client, "ahoy_cavern_stairs", 3689, 9887);
        settle(engine, &mut client, 30);
        use_loc(engine, &mut client, "ahoy_ladder_from_cellar", 3668, 9888);
        settle(engine, &mut client, 30);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            (at.y(), at.z() < 4000),
            (0, true),
            "back up to the Ectofuntus"
        );
        // Worship, then ask a disciple for the tokens.
        stand(engine, &mut client, 0, (3659, 3517));
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[PRAYER];
        use_loc(engine, &mut client, "ahoy_ectofuntus", 3658, 3518);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[PRAYER] - xp,
            2_880,
            "four times 72"
        );
        assert_eq!(held(engine, &client, "pot_empty"), 1);
        assert_eq!(held(engine, &client, "bucket_empty"), 1);
        let want = npc_id(engine, "ahoy_disciple");
        let (disciple, at) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.y() == 0)
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()),
                )
            })
            .expect("a disciple");
        stand(engine, &mut client, 0, (at.0 + 1, at.1));
        // Collect needs no ghostspeak amulet.
        bare(engine, &mut client);
        client.op_npc(3, disciple);
        converse(engine, &mut client, &[], 30);
        assert_eq!(held(engine, &client, "ectotoken"), 5);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn the_old_man_asks_about_the_boat_the_crone_gave() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "old_crone", true, CRONE_REMEMBERS, &[]);
        talk_to(&mut client, nid);
        converse(
            engine,
            &mut client,
            &[
                "I'm here about Necrovarus.",
                "You are doing so much for me - is there anything I can do for you?",
            ],
            120,
        );
        assert_eq!(held(engine, &client, "ahoy_toy_boat"), 1);
        empty_pack(engine, &client);
        give(engine, &client, 0, "ahoy_toy_boat_repaired", 1);
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.vars.set(FLAG_TARGET, VarValue::Int(0b100101));
            p.vars.set(FLAG_DYED, VarValue::Int(0b100101));
        }
        stand_on_the_wreck(engine, &mut client, 32, 24);
        let nid = npc_nid(engine, "ahoy_oldman");
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Is this your toy boat?"], 120);
        assert!(
            talk.said("My word"),
            "{:?} {:?}",
            talk.texts,
            talk.unanswered
        );
        assert_eq!(
            held(engine, &client, "ahoy_chest_key"),
            1,
            "{:?}",
            talk.texts
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

// ---- The whole quest, start to reward, through real triggers ----
// Only supplies are given and the player is moved between places; no quest var is set.

fn slot_of(engine: &Engine, client: &HarnessClient, obj: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let want = obj_type(engine, obj);
    let pack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28u16)
        .find(|&i| pack.get(i).is_some_and(|o| o.obj == want))
        .unwrap_or_else(|| panic!("no {obj} in the pack"))
}

/// Puts `n` separate copies of `obj` into the first free slots.
/// Five bones ground, five buckets of slime, five worships and the disciple's 25 tokens.
fn worship_five(engine: &mut Engine, c: &mut HarnessClient) {
    let tokens = held(engine, c, "ectotoken");
    supply(engine, c, "dragon_bones", 5);
    supply(engine, c, "pot_empty", 5);
    let filled = held(engine, c, "bucket_ectoplasm");
    supply(engine, c, "bucket_empty", (5 - filled) as u16);
    for _ in 0..8 {
        if held(engine, c, "bucket_ectoplasm") == 5 {
            break;
        }
        stand(engine, c, 0, (3683, 9888));
        use_on_loc(
            engine,
            c,
            "bucket_empty",
            "ahoy_new_green_floor",
            (3682, 9888),
        );
        settle(engine, c, 6);
    }
    stand(engine, c, 1, (3660, 3524));
    for _ in 0..5 {
        use_loc(engine, c, "ahoy_grinder_loader", 3660, 3525);
        settle(engine, c, 20);
    }
    assert_eq!(held(engine, c, "pot_bonemeal_dragon"), 5, "ground");
    stand(engine, c, 0, (3659, 3517));
    for _ in 0..5 {
        use_loc(engine, c, "ahoy_ectofuntus", 3658, 3518);
    }
    let want = npc_id(engine, "ahoy_disciple");
    let (disciple, at) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.y() == 0)
        .map(|n| {
            (
                n.npc.uid.nid(),
                (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()),
            )
        })
        .expect("a disciple");
    stand(engine, c, 0, (at.0 + 1, at.1));
    c.op_npc(3, disciple);
    converse(engine, c, &[], 30);
    assert_eq!(held(engine, c, "ectotoken"), tokens + 25, "worshipped");
    for junk in ["pot_empty", "bucket_empty", "bowl_empty"] {
        discard(engine, c, junk);
    }
}

/// Drops every one of `obj` from the backpack, as a player clearing junk does.
fn discard(engine: &mut Engine, client: &HarnessClient, obj: &str) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    while held(engine, client, obj) > 0 {
        let slot = slot_of(engine, client, obj);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .delete_slot(slot);
    }
}

fn supply(engine: &mut Engine, client: &HarnessClient, obj: &str, n: u16) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    for _ in 0..n {
        let pack = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap();
        let slot = (0..28u16)
            .find(|&i| pack.get(i).is_none())
            .unwrap_or_else(|| panic!("no free slot for {obj}"));
        give(engine, client, slot, obj, 1);
    }
    for _ in 0..2 {
        engine.tick();
    }
}

fn wear(engine: &mut Engine, client: &mut HarnessClient, slot: u16, obj: &str) {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let id = obj_type(engine, obj);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&worn)
        .unwrap()
        .set(slot, id, 1);
    settle(engine, client, 2);
}

fn use_on(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) {
    let (a, b) = (
        slot_of(engine, client, used),
        slot_of(engine, client, target),
    );
    let (x, y) = (obj_type(engine, used), obj_type(engine, target));
    client.if_button_t(
        rs_test::names::BACKPACK,
        a,
        x,
        rs_test::names::BACKPACK,
        b,
        y,
    );
}

fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
) {
    let slot = slot_of(engine, client, obj);
    let (id, held) = (loc_type(engine, loc), obj_type(engine, obj));
    client.op_loc_t(x, z, id, rs_test::names::BACKPACK, slot, held);
}

/// Stands beside a spawned npc, talks and answers.
fn chat(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> (Vec<String>, Vec<String>) {
    let (nid, at) = beside(engine, npc);
    stand(engine, client, 0, at);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 160);
    (talk.texts, talk.messages)
}

#[test]
fn the_whole_quest_from_velorina_to_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        const PRAYER: usize = 5;
        const QP: u16 = 101;
        let (mut client, _) = player(engine, "ahoy_velorina", true, 0, &[]);
        let c = &mut client;
        wear(engine, c, 2, "amulet_of_ghostspeak");

        // Start, the refusal, and the crone's name.
        chat(engine, c, "ahoy_velorina", &ACCEPT_PATH);
        c.if_button(1, (178 << 16) | 73, 0xFFFF, TypeId::NULL);
        converse(engine, c, &[], 30);
        assert_eq!(questvar(engine, c), 1, "started");
        chat(engine, c, "ahoy_necrovarus", &[]);
        assert_eq!(questvar(engine, c), 2, "refused");
        chat(engine, c, "ahoy_velorina", &[]);
        assert_eq!(questvar(engine, c), 3, "told of the crone");
        chat(engine, c, "old_crone", &["I'm here about Necrovarus."]);

        // Nettle tea.
        // Vampire juveniles roam the nettle patch and kill a fresh account.
        strong(engine, c);
        wear(engine, c, 9, "leather_gloves");
        stand(engine, c, 0, (3590, 3481));
        use_loc(engine, c, "nettles", 3591, 3481);
        supply(engine, c, "bowl_water", 1);
        use_on(engine, c, "nettles_picked", "bowl_water");
        settle(engine, c, 4);
        stand(engine, c, 0, (3676, 3469));
        for _ in 0..30 {
            if held(engine, c, "bowl_nettletea") == 1 {
                break;
            }
            use_on_loc(engine, c, "bowl_nettlewater", "ahoy_range", (3676, 3467));
            cook_it(engine, c);
        }
        assert_eq!(
            held(engine, c, "bowl_nettletea"),
            1,
            "tea: nettles {}, water {}, nettle water {}",
            held(engine, c, "nettles_picked"),
            held(engine, c, "bowl_water"),
            held(engine, c, "bowl_nettlewater"),
        );
        chat(engine, c, "old_crone", &["I'm here about Necrovarus."]);
        assert_eq!(held(engine, c, "chinacup_empty"), 1, "her cup");
        use_on(engine, c, "bowl_nettletea", "chinacup_empty");
        settle(engine, c, 4);
        supply(engine, c, "bucket_milk", 1);
        use_on(engine, c, "bucket_milk", "chinacup_of_nettletea");
        settle(engine, c, 4);
        chat(
            engine,
            c,
            "old_crone",
            &[
                "I'm here about Necrovarus.",
                "You are doing so much for me - is there anything I can do for you?",
                "I'll go and search for those items you need.",
            ],
        );
        assert_eq!(questvar(engine, c), CRONE_REMEMBERS, "she remembers");
        assert_eq!(held(engine, c, "ahoy_toy_boat"), 1, "the toy boat");

        // The petition form.
        chat(engine, c, "protester_ghostspeak_multi", &[THE_PETITION]);
        assert_eq!(held(engine, c, "ahoy_petition"), 1, "the form");

        // The bedsheet to Robin, then the signed bow and the manual.
        const JOB: [&str; 2] = ["Do you have any jobs I can do?", "Yes, I'd be delighted."];
        chat(
            engine,
            c,
            "ahoy_akharanu_multi",
            &["Okay, wait here - I'll get you your bow."],
        );
        chat(engine, c, "ahoy_ghost_innkeeper", &JOB);
        chat(engine, c, "ahoy_robin", &["Talk about something else."]);
        supply(engine, c, "oak_longbow", 1);
        // Coins stack: one slot holds them all.
        let free = (0..28u16)
            .find(|&i| slot_is_empty(engine, c, i))
            .expect("a slot for coins");
        give(engine, c, free, "coins", 5000);
        let draw = com("ahoy_runedraw:runedraw_btn_draw");
        let hold = com("ahoy_runedraw:runedraw_btn_hold");
        for _ in 0..150 {
            if wins(engine, c) == 4 {
                break;
            }
            chat(engine, c, "ahoy_robin", &[GAME]);
            for _ in 0..12 {
                if !drawing(engine, c) {
                    break;
                }
                c.if_button(1, draw, 0xFFFF, TypeId::NULL);
                settle(engine, c, 3);
                c.if_button(1, hold, 0xFFFF, TypeId::NULL);
                settle(engine, c, 3);
            }
        }
        assert_eq!(wins(engine, c), 4, "beaten at Rune-Draw");
        chat(engine, c, "ahoy_robin", &[]);
        assert_eq!(held(engine, c, "oak_longbow_signed"), 1, "signed");
        chat(engine, c, "ahoy_akharanu_multi", &[]);
        assert_eq!(held(engine, c, "ahoy_translation_manual"), 1, "the manual");

        // Ectoplasm on a second sheet.
        if held(engine, c, "ahoy_bedsheet") == 0 {
            chat(engine, c, "ahoy_ghost_innkeeper", &JOB);
        }
        supply(engine, c, "bucket_empty", 1);
        stand(engine, c, 0, (3683, 9888));
        use_on_loc(
            engine,
            c,
            "bucket_empty",
            "ahoy_new_green_floor",
            (3682, 9888),
        );
        settle(engine, c, 6);
        use_on(engine, c, "bucket_ectoplasm", "ahoy_bedsheet");
        settle(engine, c, 4);
        assert_eq!(held(engine, c, "ahoy_bedsheetgreen"), 1, "green sheet");

        // Ecto-tokens. Ten signatures cost up to 30 of them, so two trips.
        worship_five(engine, c);
        worship_five(engine, c);
        assert_eq!(held(engine, c, "ectotoken"), 50, "tokens");

        // Ten signatures in the sheet.
        // Back into the town: the sheet is only worn there.
        let (_, at) = villager(engine, 0);
        stand(engine, c, 0, (at.0 + 1, at.1));
        let sheet = obj_type(engine, "ahoy_bedsheetgreen");
        let slot = slot_of(engine, c, "ahoy_bedsheetgreen");
        c.if_button(2, rs_test::names::BACKPACK, slot, sheet);
        settle(engine, c, 3);
        for attempt in 0..90 {
            if signatures(engine, c) == 10 {
                break;
            }
            let (nid, at) = villager(engine, attempt % 3);
            stand(engine, c, 0, (at.0 + 1, at.1));
            talk_to(c, nid);
            converse(engine, c, &["Okay, if you insist."], 80);
        }
        assert_eq!(signatures(engine, c), 10, "signatures");
        c.if_button(2, rs_test::names::BACKPACK, slot, sheet);
        settle(engine, c, 3);

        // Necrovarus burns it and drops the key.
        chat(engine, c, "ahoy_necrovarus", &[]);
        assert_eq!(held(engine, c, "ashes"), 1, "burnt");
        let key = obj_type(engine, "ahoy_bone_key");
        let me = engine.harness_player(c.pid).unwrap().uid.username37();
        let (x, z, y) = (3654..=3666u16)
            .flat_map(|x| (3510..=3522u16).flat_map(move |z| [(x, z, 0u8), (x, z, 1)]))
            .find(|&(x, z, y)| engine.zones.find_obj(x, y, z, key, Some(me)).is_some())
            .expect("a bone key");
        stand(engine, c, y, (x, z));
        c.op_obj(3, x, z, key);
        settle(engine, c, 4);
        assert_eq!(held(engine, c, "ahoy_bone_key"), 1, "picked up");

        // The temple door and the coffin.
        stand(engine, c, 1, (3655, 3514));
        use_on_loc(
            engine,
            c,
            "ahoy_bone_key",
            "ahoy_harbour_door",
            (3656, 3514),
        );
        settle(engine, c, 8);
        stand(engine, c, 1, (3658, 3514));
        use_loc(engine, c, "ahoy_coffin", 3659, 3513);
        use_loc(engine, c, "ahoy_coffin_open", 3659, 3513);
        converse(engine, c, &[], 30);
        assert_eq!(held(engine, c, "ahoy_robes_of_necrovarus"), 1, "robes");

        // The ship: the flag, its colours, the key, the three scraps.
        for obj in ["ashes", "ahoy_bone_key"] {
            discard(engine, c, obj);
        }
        for obj in ["silk", "needle", "thread"] {
            supply(engine, c, obj, 1);
        }
        use_on(engine, c, "silk", "ahoy_toy_boat");
        settle(engine, c, 6);
        assert_eq!(held(engine, c, "ahoy_toy_boat_repaired"), 1, "flag sewn");

        stand(engine, c, 1, (3614, 3541));
        use_loc(engine, c, "ahoy_ghostship_ladder", 3615, 3541);
        let mut colours: [Option<String>; 3] = [None, None, None];
        for _ in 0..60 {
            for m in use_loc(engine, c, "ahoy_mast", 3619, 3543) {
                for (i, part) in ["top", "bottom", "skull"].iter().enumerate() {
                    let head = format!("The {part} of the flag at the top of the mast is ");
                    if let Some(rest) = m.strip_prefix(&head) {
                        colours[i] = Some(rest.trim_end_matches('.').to_string());
                    }
                }
            }
            if colours.iter().all(Option::is_some) {
                break;
            }
        }
        for (i, part) in ["Top", "Bottom", "Skull"].iter().enumerate() {
            let colour = colours[i].clone().expect("every part seen from the mast");
            let dye = format!("{colour}dye");
            supply(engine, c, &dye, 1);
            use_on(engine, c, &dye, "ahoy_toy_boat_repaired");
            converse(engine, c, &[part], 20);
        }

        stand_on_the_wreck(engine, c, 32, 24);
        let nid = npc_nid(engine, "ahoy_oldman");
        talk_to(c, nid);
        converse(engine, c, &["Is this your toy boat?"], 120);
        assert_eq!(held(engine, c, "ahoy_chest_key"), 1, "chest key");
        use_on_loc(
            engine,
            c,
            "ahoy_chest_key",
            "ahoy_chest_locked",
            (WRECK_X + 35, WRECK_Z + 25),
        );
        settle(engine, c, 10);
        assert_eq!(held(engine, c, "ahoy_map_scrap_1"), 1, "first scrap");

        stand(engine, c, 1, (WRECK_X + 21, WRECK_Z + 25));
        use_loc(
            engine,
            c,
            "ahoy_gangplank_shipwreck_on",
            WRECK_X + 21,
            WRECK_Z + 26,
        );
        let jump = |engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)| {
            for _ in 0..40 {
                use_loc(
                    engine,
                    client,
                    "ahoy_rock_invisible",
                    WRECK_X + x,
                    WRECK_Z + z,
                );
                let p = engine.harness_player_mut(client.pid).unwrap();
                p.stats.levels[3] = p.stats.base_levels[3];
                let at = p.pathing.coord;
                if (at.x(), at.z()) == (WRECK_X + x, WRECK_Z + z) {
                    return;
                }
            }
            let msgs = use_loc(
                engine,
                client,
                "ahoy_rock_invisible",
                WRECK_X + x,
                WRECK_Z + z,
            );
            let at = engine.harness_player(client.pid).unwrap().pathing.coord;
            panic!(
                "never reached the rock ({x}, {z}): at ({}, {}, {}), told {msgs:?}",
                at.x() - WRECK_X,
                at.z() - WRECK_Z,
                at.y()
            );
        };
        for rock in [(20, 30), (18, 30), (13, 32), (11, 36), (13, 41), (17, 44)] {
            jump(engine, c, rock);
        }
        use_loc(engine, c, "ahoy_chest_closed", WRECK_X + 22, WRECK_Z + 44);
        use_loc(engine, c, "ahoy_chest_open", WRECK_X + 22, WRECK_Z + 44);
        assert_eq!(held(engine, c, "ahoy_map_scrap_2"), 1, "second scrap");
        for rock in [(15, 44), (13, 39), (11, 34), (15, 32), (20, 30)] {
            jump(engine, c, rock);
        }
        use_loc(
            engine,
            c,
            "ahoy_gangplank_shipwreck_off",
            WRECK_X + 21,
            WRECK_Z + 27,
        );

        // The lobster's chest.
        lobster_chest(engine, c);
        use_on(engine, c, "ahoy_map_scrap_1", "ahoy_map_scrap_2");
        settle(engine, c, 4);
        assert_eq!(held(engine, c, "ahoy_map_complete"), 1, "the map");

        // Dragontooth Island and back.
        worship_five(engine, c);
        supply(engine, c, "spade", 1);
        stand(engine, c, 0, (PORT_CAPTAIN.0, PORT_CAPTAIN.1 - 1));
        let nid = captain_at(engine, PORT_CAPTAIN);
        c.op_npc(3, nid);
        settle(engine, c, 15);
        assert!(near(engine, c, ISLAND_CAPTAIN, 3), "on the island");
        stand(engine, c, 0, BOOK_TILE);
        let spade = obj_type(engine, "spade");
        let slot = slot_of(engine, c, "spade");
        c.if_button(1, rs_test::names::BACKPACK, slot, spade);
        settle(engine, c, 8);
        assert_eq!(held(engine, c, "ahoy_book_of_haricanto"), 1, "the book");
        stand(engine, c, 0, (ISLAND_CAPTAIN.0, ISLAND_CAPTAIN.1 - 1));
        let nid = captain_at(engine, ISLAND_CAPTAIN);
        c.op_npc(3, nid);
        settle(engine, c, 15);

        // The enchantment, the command, the reward.
        chat(engine, c, "old_crone", &["I'm here about Necrovarus."]);
        assert_eq!(questvar(engine, c), 5, "amulet enchanted");
        chat(
            engine,
            c,
            "ahoy_necrovarus",
            &["Let any ghost who so wishes"],
        );
        assert_eq!(questvar(engine, c), 6, "commanded");
        let xp = engine.harness_player(c.pid).unwrap().stats.xp[PRAYER];
        chat(engine, c, "ahoy_velorina", &[]);
        settle(engine, c, 10);
        assert_eq!(questvar(engine, c), 8, "complete");
        assert_eq!(held(engine, c, "ectophial"), 1);
        let p = engine.harness_player(c.pid).unwrap();
        assert_eq!(p.stats.xp[PRAYER] - xp, 24_000);
        assert_eq!(p.vars.get(QP).as_int(), 5, "quest points");
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

/// Opens the lobster's chest, kills the lobster and takes the third scrap.
// 99 in the four melee stats, with the life that goes with them.
fn strong(engine: &mut Engine, c: &mut HarnessClient) {
    let p = engine.harness_player_mut(c.pid).unwrap();
    for stat in 0..4 {
        p.stats.base_levels[stat] = 99;
        p.stats.levels[stat] = 99;
        // Level 99's experience (tenths): a hit's stat_advance keeps the level.
        p.stats.xp[stat] = 130_344_310;
    }
    // 647 keeps life in %life_points, not in the hitpoints level: 99's is 990.
    rs_test::life::set(p, 99 * rs_test::life::SCALE);
}

// Wield through the backpack's own option: that is what works out the attack
// bonus and max hit, which an item put straight into `worn` never does.
fn wield(engine: &mut Engine, client: &mut HarnessClient, obj: &str) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj_type(engine, obj);
    let player = engine.harness_player_mut(client.pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    let slot = (0..28)
        .find(|s| backpack.get(*s).is_none())
        .expect("a free slot");
    backpack.set(slot, id, 1);
    settle(engine, client, 1);
    client.if_button(2, BACKPACK, slot, id);
    settle(engine, client, 2);
}

fn lobster_chest(engine: &mut Engine, c: &mut HarnessClient) {
    strong(engine, c);
    wield(engine, c, "rune_scimitar");
    stand(engine, c, 0, (WRECK_X + 34, WRECK_Z + 23));
    let opened = use_loc(engine, c, "ahoy_chest_closed", WRECK_X + 34, WRECK_Z + 22);
    let want = npc_id(engine, "giant_lobster");
    let lobster = |engine: &Engine| {
        engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| {
                let at = n.npc.pathing.coord;
                (n.npc.uid.nid(), (at.x(), at.z()))
            })
    };
    assert!(lobster(engine).is_some(), "no lobster, told {opened:?}");
    let mut told = Vec::new();
    // Under the npc's 300 ticks, so a lobster gone by now was killed, not despawned.
    for _ in 0..12 {
        let Some((nid, _)) = lobster(engine) else {
            break;
        };
        c.op_npc(2, nid);
        told.extend(settle(engine, c, 20));
    }
    let at = engine.harness_player(c.pid).unwrap().pathing.coord;
    assert!(
        lobster(engine).is_none(),
        "lobster alive at {:?}, player at ({}, {}), told {told:?}",
        lobster(engine).map(|l| l.1),
        at.x(),
        at.z()
    );
    stand(engine, c, 0, (WRECK_X + 34, WRECK_Z + 23));
    let mut told = use_loc(engine, c, "ahoy_chest_closed", WRECK_X + 34, WRECK_Z + 22);
    told.extend(use_loc(
        engine,
        c,
        "ahoy_chest_open",
        WRECK_X + 34,
        WRECK_Z + 22,
    ));
    assert_eq!(
        held(engine, c, "ahoy_map_scrap_3"),
        1,
        "third scrap, told {told:?}, attack xp {}",
        engine.harness_player(c.pid).unwrap().stats.xp[0]
    );
}

#[test]
fn the_lobster_guards_the_third_scrap() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = player(engine, "ahoy_velorina", true, CRONE_REMEMBERS, &[]);
        lobster_chest(engine, &mut client);
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn without_the_amulet_the_ghosts_only_wail() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        const WAIL: &str = "Woooo wooo wooooo woooo";
        for (npc, quest, wail) in [
            ("ahoy_velorina", 0, WAIL),
            ("ahoy_necrovarus", 1, WAIL),
            ("ahoy_ghost_innkeeper", CRONE_REMEMBERS, WAIL),
            ("ahoy_ghost_villager", CRONE_REMEMBERS, WAIL),
            ("ahoy_ghost_captain_1", CRONE_REMEMBERS, WAIL),
            ("protester_ghostspeak_multi", 0, "Woo woo Woo!"),
            (
                "protester_ghostspeak_multi",
                CRONE_REMEMBERS,
                "Woo woo Woo!",
            ),
            ("ahoy_disciple", CRONE_REMEMBERS, "Wooo woooo wooooo woo"),
        ] {
            let (mut client, nid) = player(engine, npc, true, quest, &[("ahoy_petition", 1)]);
            bare(engine, &mut client);
            talk_to(&mut client, nid);
            let talk = converse(engine, &mut client, &[], 60);
            assert!(talk.said(wail), "{npc}: {:?}", talk.texts);
            assert!(talk.unanswered.is_none(), "{npc}: {:?}", talk.unanswered);
            assert_eq!(questvar(engine, &client), quest, "{npc}");
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}

#[test]
fn a_villager_without_a_petition_does_not_speak_ghost() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = player(engine, "ahoy_ghost_villager", true, CRONE_REMEMBERS, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(talk.said("Wooo wooo wooooo"), "{:?}", talk.texts);
        assert!(
            talk.said("I'm sorry, I don't speak Ghost."),
            "{:?}",
            talk.texts
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), 0);
    });
}
