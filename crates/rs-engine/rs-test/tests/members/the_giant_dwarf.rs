//! The Giant Dwarf at 647 (`quests/quest_the_giant_dwarf`): quest config 134, done at
//! `giantdwarf_quest` = 50, the boatman's crash, Veldaban's offer and the sculptor's first talks.
//!
//! Lines are the 2011 wiki's (The Giant Dwarf, oldid 557288). The stage value 10 (Blasidar's
//! errands taken on) is content's own.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_LIST: i32 = 190 << 16 | 18;
const GIANT_DWARF: i32 = 54;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;

const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
const MAGIC: usize = 6;
const THIEVING: usize = 17;

/// The mine's boatman, Veldaban, Blasidar and Riki: cache 786's maps n44_158, n44_159 and n45_159.
const BOATMAN: (u16, u16) = (2842, 10129);
const SCULPTOR: (u16, u16) = (2906, 10205);

fn varp(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine
        .cache
        .varps
        .get_by_debugname("giantdwarf_main")
        .expect("giantdwarf_main")
        .id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `giantdwarf_quest`, bits 0-6 of varp 482.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client) & 0x7F
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = engine
        .cache
        .varps
        .get_by_debugname("giantdwarf_main")
        .unwrap()
        .id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn beside(x: u16, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with the quest at `value` of its varp, standing beside `at`, with the stats the quest asks.
fn login(engine: &mut Engine, name: &str, value: i32, at: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, value);
    for stat in [FIREMAKING, CRAFTING, MAGIC, THIEVING] {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[stat] = 50;
        player.stats.base_levels[stat] = 50;
    }
    let (x, z) = beside(at.0, at.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
}

fn npc_near(engine: &Engine, client: &HarnessClient, name: &str) -> rs_util::Nid {
    let want = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let p = n.npc.pathing.coord;
            p.x().abs_diff(c.x()) as u32 + p.z().abs_diff(c.z()) as u32
        })
        .unwrap_or_else(|| panic!("npc {name} is spawned"))
        .npc
        .uid
        .nid()
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let nid = npc_near(engine, client, npc);
    talk_to(client, nid);
    let t = converse(engine, client, choices, 600);
    assert!(
        t.unanswered.is_none(),
        "{:?} after {:?}",
        t.unanswered,
        t.texts
    );
    t
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(GIANT_DWARF);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    let mut plain = String::new();
    for line in 0..40 {
        let text = texts
            .iter()
            .find(|(c, _)| *c == JOURNAL_LINE_1 + line)
            .map_or("", |(_, t)| t.as_str());
        let mut tag = false;
        for ch in text.chars() {
            match ch {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => plain.push(ch),
                _ => {}
            }
        }
        plain.push(' ');
    }
    plain
}

const YES: &str = "Yes, I'm ready and don't mind it taking a few minutes.";

#[test]
fn the_quests_varp_is_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("giantdwarf_main")
            .expect("giantdwarf_main is registered");
        assert_eq!(varp.scope, VarPlayerScope::Perm);
    });
}

#[test]
fn the_boatman_crashes_the_player_into_veldabans_offer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_start", 0, BOATMAN);
        let t = talk(
            engine,
            &mut client,
            "dwarven_boatman_2205",
            &[YES, "Not Right Now"],
        );
        says(
            &t,
            &[
                "Ho there, human!",
                "For a human like you, I can do it for free!",
                "Well, let's not waste any more time then!",
                "Five hundred years have passed since the rule of King Alvis, saviour of Keldagrim, victim of his own intentions.",
                "Look, there's the statue of King Alvis, guarding the entrance to Keldagrim!",
                "Halt! By the order of the Black Guard, you are under arrest!",
                "Come with us, human! Commander Veldaban wants a word with you!",
                "Identify yourself, human!",
                "Ah, so you're the one who knocked over the statue of our glorious king!",
                "But let me introduce myself. I am Veldaban, son of Dondakan. I am the Commander of the Black Guard in Keldagrim.",
                "Now listen carefully. I have a task for you.",
                "You destroy our statue and you cannot be bothered to help rebuild it? By Guthix, you are rude... even for a human!",
            ],
        );
        assert_eq!(stage(engine, &client), 0, "rejected");
        assert_eq!((varp(engine, &client) >> 7) & 1, 1, "Veldaban introduced");
        no_script_errors(engine, "the grand entrance");
    });
}

#[test]
fn declining_the_ride_leaves_the_quest_alone() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_decline", 0, BOATMAN);
        let t = talk(
            engine,
            &mut client,
            "dwarven_boatman_2205",
            &["No, I don't have time right now"],
        );
        says(&t, &["Sure, sure! Come back when you need to!"]);
        assert_eq!(varp(engine, &client), 0);
    });
}

#[test]
fn the_boatman_greets_a_returning_player_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_again", 1 << 7, BOATMAN);
        let t = talk(
            engine,
            &mut client,
            "dwarven_boatman_2205",
            &["What, on your ship?"],
        );
        says(
            &t,
            &[
                "Want to go back to Keldagrim?",
                "Hey, it was only a little accident! Calm down!",
            ],
        );
    });
}

#[test]
fn veldaban_offers_and_the_player_accepts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_accept", 1 << 7, (2826, 10215));
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_black_guard_leader",
            &["Accept Quest"],
        );
        says(
            &t,
            &[
                "Will you do this for us?",
                "Now, I need you to go to Blasidar, he is a sculptor who lives in Keldagrim-East, in the building north-west of the brewery.",
                "I'll see what I can do.",
            ],
        );
        assert_eq!(stage(engine, &client), 5, "started");
        // 2011's journal text was not found: only the title is shown while in progress.
        let text = journal(engine, &mut client);
        assert!(text.trim().is_empty(), "{text}");
        no_script_errors(engine, "the offer");
    });
}

#[test]
fn veldaban_wants_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_reqs", 1 << 7, (2826, 10215));
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[MAGIC] = 32;
            player.stats.base_levels[MAGIC] = 32;
        }
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_black_guard_leader",
            &["Accept Quest"],
        );
        assert!(
            t.messages
                .iter()
                .any(|m| m
                    .contains("You do not meet the requirements to start : 'The Giant Dwarf'.")),
            "{:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn veldaban_asks_how_the_statue_goes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_status", (1 << 7) | 5, (2826, 10215));
        let t = talk(engine, &mut client, "dwarf_city_black_guard_leader", &[]);
        says(
            &t,
            &[
                "How are you getting on with rebuilding our statue,",
                "I haven't really done much yet...",
                "Get back to it as soon as you can, please!",
            ],
        );
    });
}

#[test]
fn blasidar_takes_the_player_on_and_riki_waits() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_sculptor", (1 << 7) | 5, SCULPTOR);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture",
            &["Yes, I will do this."],
        );
        says(
            &t,
            &[
                "Excuse me, are you Blasidar, the famous sculptor?",
                "Why, yes, yes, that I am!",
                "Excellent, excellent! Now what I need is the following...",
                "But it's a beautiful city, Keldagrim is. I'm sure you'll see many things while you do these tasks!",
            ],
        );
        assert_eq!(stage(engine, &client), 10, "errands taken on");
        assert_eq!((varp(engine, &client) >> 8) & 1, 1, "sculptor introduced");
        let t = talk(engine, &mut client, "dwarf_city_shop_sculpture", &[]);
        says(
            &t,
            &[
                "How are you getting along with those items,",
                "I don't have your boots yet.",
                "Look a little harder please!",
            ],
        );
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture_model_multi",
            &[],
        );
        says(
            &t,
            &["Don't worry, I'll be back later with all those items!"],
        );
        no_script_errors(engine, "Blasidar");
    });
}

#[test]
fn blasidar_offers_again_after_a_refusal_and_riki_sends_the_player_to_him() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_refuse", (1 << 7) | 5, SCULPTOR);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture_model_multi",
            &[],
        );
        says(&t, &["Talk... to Blasidar.", "Alright, alright."]);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture",
            &["No, I can't be bothered."],
        );
        says(
            &t,
            &["How rude is that? I don't think the Black Guard will be very pleased with you!"],
        );
        assert_eq!(stage(engine, &client), 5);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture",
            &["No, I can't be bothered."],
        );
        says(&t, &["What was it you needed doing again?"]);
        let _ = TypeId::NULL;
    });
}

// Part 2: Clothes fit for a king.

const LIBRARIAN: (u16, u16) = (2858, 10225);
const VERMUNDI: (u16, u16) = (2887, 10189);
const LADDER_BOOKCASE: (u16, u16) = (2859, 10228);
const SPINNING_MACHINE: (u16, u16) = (2885, 10188);
const BACKPACK: i32 = 149 << 16;
const ERRANDS: i32 = (1 << 7) | (1 << 8) | 10;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn named_varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let inv = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    let slot = (0..28u16)
        .find(|&s| !inv.has_at(s, o) && inv.get(s).is_none())
        .expect("a free slot");
    inv.set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// Stands the player on a walkable tile within three of `(x, z)`, nearest first.
fn stand_near(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    let mut tiles: Vec<(i16, i16)> = (-3i16..=3)
        .flat_map(|dx| (-3i16..=3).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    let (ax, az) = tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| !rsmod::is_flagged(ax, az, 0, 0x100 | 0x200000))
        .expect("a tile by the loc");
    engine.harness_telejump(client.pid, ax, 0, az);
    settle(engine, client, 3);
}

fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        engine.tick();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    t
}

fn op_loc1(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    ticks: usize,
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    watch(engine, client, ticks)
}

fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
    ticks: usize,
) -> Conversation {
    let slot = slot_of(engine, client, obj);
    let (obj, loc) = (id(engine, "obj", obj), id(engine, "loc", loc));
    let mut p = ClientPacket::new();
    p.p2_alt2(obj.int())
        .p2_alt2(slot)
        .p2(z as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(loc.int());
    client.send(ClientProt::OpLocT, &p.finish());
    watch(engine, client, ticks)
}

fn use_on_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    npc: &str,
) -> Conversation {
    let nid = npc_near(engine, client, npc);
    let slot = slot_of(engine, client, obj);
    let obj = id(engine, "obj", obj);
    let mut p = ClientPacket::new();
    p.p2_alt2(obj.int())
        .p2_alt2(slot)
        .p2_alt1(nid.int())
        .p4_alt3(BACKPACK)
        .p1_alt2(0);
    client.send(ClientProt::OpNpcT, &p.finish());
    let t = converse(engine, client, &[], 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

#[test]
fn clothes_fit_for_a_king_from_the_book_to_riki() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_clothes", ERRANDS, LIBRARIAN);

        // Without the librarian's word the bookcase gives nothing.
        stand_near(engine, &mut client, LADDER_BOOKCASE);
        op_loc1(
            engine,
            &mut client,
            "dwarf_keldagrim_bookcase_ladder",
            LADDER_BOOKCASE,
            25,
        );
        assert_eq!(
            held(engine, &client, "dwarf_library_book"),
            0,
            "no word yet"
        );

        // Vermundi sends the player to the library.
        stand_near(engine, &mut client, VERMUNDI);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_cloth_poor",
            &["Yes, I'm looking for some special clothes."],
        );
        says(
            &t,
            &["Welcome to my clothes stall, can I help you with anything?"],
        );

        // The librarian names the book.
        stand_near(engine, &mut client, LIBRARIAN);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_librarian",
            &["Do you know anything about King Alvis's clothes?"],
        );
        says(&t, &["Welcome to the Keldagrim library, human traveller!"]);
        assert_eq!(named_varp(engine, &client, "giantdwarf_clothes") & 1, 1);

        // The bookcase now gives the book.
        stand_near(engine, &mut client, LADDER_BOOKCASE);
        let t = op_loc1(
            engine,
            &mut client,
            "dwarf_keldagrim_bookcase_ladder",
            LADDER_BOOKCASE,
            25,
        );
        assert_eq!(
            held(engine, &client, "dwarf_library_book"),
            1,
            "{:?}",
            t.messages
        );
        assert!(
            t.messages
                .iter()
                .any(|m| m.contains("Scholars Guide to Dwarven Costumes")),
            "{:?}",
            t.messages
        );

        // The book shown, then fuel for the spinning machine.
        stand_near(engine, &mut client, VERMUNDI);
        talk(
            engine,
            &mut client,
            "dwarf_city_shop_cloth_poor",
            &["Yes, about those special clothes again..."],
        );
        assert_eq!((varp(engine, &client) >> 28) & 1, 1, "book shown");

        give(engine, &client, "coal", 1);
        give(engine, &client, "logs", 1);
        give(engine, &client, "tinderbox", 1);
        stand_near(engine, &mut client, SPINNING_MACHINE);
        use_on_loc(
            engine,
            &mut client,
            "coal",
            "dwarf_keldagrim_spinning_machine",
            SPINNING_MACHINE,
            6,
        );
        use_on_loc(
            engine,
            &mut client,
            "logs",
            "dwarf_keldagrim_spinning_machine",
            SPINNING_MACHINE,
            6,
        );
        assert_eq!(held(engine, &client, "coal"), 0);
        assert_eq!(held(engine, &client, "logs"), 0);
        // The light can fail: try again.
        for _ in 0..40 {
            use_on_loc(
                engine,
                &mut client,
                "tinderbox",
                "dwarf_keldagrim_spinning_machine",
                SPINNING_MACHINE,
                6,
            );
            if named_varp(engine, &client, "giantdwarf_clothes") & 0b10000 != 0 {
                break;
            }
        }
        assert_ne!(
            named_varp(engine, &client, "giantdwarf_clothes") & 0b10000,
            0,
            "lit"
        );

        // 200 coins for the clothes.
        give(engine, &client, "coins", 200);
        stand_near(engine, &mut client, VERMUNDI);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_cloth_poor",
            &[
                "Yes, about those special clothes again...",
                "I'll pay, I'll pay.",
            ],
        );
        says(&t, &["Can I have those clothes now?"]);
        assert_eq!(held(engine, &client, "dwarf_clothes"), 1);
        assert_eq!(held(engine, &client, "coins"), 0);

        // Riki wears them.
        stand_near(engine, &mut client, SCULPTOR);
        let t = use_on_npc(
            engine,
            &mut client,
            "dwarf_clothes",
            "dwarf_city_shop_sculpture_model_multi",
        );
        says(
            &t,
            &["And look, I have some clothes as well!", "Thank... you."],
        );
        assert_eq!(held(engine, &client, "dwarf_clothes"), 0);
        assert_eq!((varp(engine, &client) >> 11) & 0x7 & 2, 2, "torso");
        no_script_errors(engine, "clothes fit for a king");
    });
}

const SARO: (u16, u16) = (2827, 10199);
const DROMUND: (u16, u16) = (2835, 10225);
const RIGHT_BOOT: (u16, u16) = (2836, 10226);
const LEFT_BOOT: (u16, u16) = (2841, 10226);

fn take_boot(
    engine: &mut Engine,
    client: &mut HarnessClient,
    boot: &str,
    at: (u16, u16),
) -> Conversation {
    let o = id(engine, "obj", boot);
    client.op_obj(3, at.0, at.1, o);
    watch(engine, client, 6)
}

#[test]
fn boots_fit_for_a_king_from_saro_to_riki() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_boots", ERRANDS, SARO);

        // Before Saro's word the boot is not needed.
        stand_near(engine, &mut client, RIGHT_BOOT);
        let t = take_boot(engine, &mut client, "dwarf_perfect_right_boot", RIGHT_BOOT);
        assert!(
            t.messages
                .iter()
                .any(|m| m.contains("You do not need this boot.")),
            "{:?}",
            t.messages
        );
        assert_eq!(held(engine, &client, "dwarf_perfect_right_boot"), 0);

        // Saro names Dromund.
        stand_near(engine, &mut client, SARO);
        let t = talk(
            engine,
            &mut client,
            "saro",
            &["Yes, I'm looking for a pair of special boots."],
        );
        says(
            &t,
            &["Welcome to my store, human! Are you interested in buying anything?"],
        );
        assert_ne!(
            named_varp(engine, &client, "giantdwarf_clothes") & (1 << 5),
            0,
            "saro talked"
        );

        // Dromund tells the player to get out.
        stand_near(engine, &mut client, DROMUND);
        let t = talk(engine, &mut client, "dwarf_city_excentric_dwarf", &[]);
        says(&t, &["You're trespassing, get out!"]);
        assert_ne!(
            named_varp(engine, &client, "giantdwarf_clothes") & (1 << 6),
            0,
            "dromund talked"
        );

        // The left boot comes off the table when his back is turned.
        stand_near(engine, &mut client, LEFT_BOOT);
        for _ in 0..40 {
            take_boot(engine, &mut client, "dwarf_perfect_left_boot", LEFT_BOOT);
            if held(engine, &client, "dwarf_perfect_left_boot") > 0 {
                break;
            }
            settle(engine, &mut client, 3);
        }
        assert_eq!(
            held(engine, &client, "dwarf_perfect_left_boot"),
            1,
            "left boot"
        );

        // The right boot by Telekinetic Grab.
        give(engine, &client, "lawrune", 1);
        give(engine, &client, "airrune", 1);
        stand_near(engine, &mut client, RIGHT_BOOT);
        let boot = id(engine, "obj", "dwarf_perfect_right_boot");
        for _ in 0..40 {
            client.op_obj_t(
                RIGHT_BOOT.0,
                RIGHT_BOOT.1,
                boot,
                com("magic:sb16"),
                u16::MAX,
                TypeId::NULL,
            );
            watch(engine, &mut client, 8);
            if held(engine, &client, "dwarf_perfect_pair_of_boots") > 0 {
                break;
            }
            settle(engine, &mut client, 3);
        }
        assert_eq!(
            held(engine, &client, "dwarf_perfect_pair_of_boots"),
            1,
            "the pair"
        );
        assert_eq!(held(engine, &client, "dwarf_perfect_left_boot"), 0);
        assert_eq!(held(engine, &client, "dwarf_perfect_right_boot"), 0);
        assert_ne!(varp(engine, &client) & (1 << 30), 0, "gotpair");

        // Riki wears them.
        stand_near(engine, &mut client, SCULPTOR);
        let t = use_on_npc(
            engine,
            &mut client,
            "dwarf_perfect_pair_of_boots",
            "dwarf_city_shop_sculpture_model_multi",
        );
        says(
            &t,
            &["Here, I have these boots for you to wear.", "Thank... you."],
        );
        assert_eq!(held(engine, &client, "dwarf_perfect_pair_of_boots"), 0);
        assert_eq!((varp(engine, &client) >> 11) & 0x7 & 1, 1, "boots");
        no_script_errors(engine, "boots fit for a king");
    });
}

const SMITHING: usize = 13;
const RIKI: &str = "dwarf_city_shop_sculpture_model_multi";

/// Teleports beside the nearest spawn of `name`.
fn go(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    let nid = npc_near(engine, client, name);
    let c = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.nid() == nid)
        .unwrap()
        .npc
        .pathing
        .coord;
    // The Consortium's npcs are upstairs, some behind a desk.
    let level = c.y();
    let (x, z) = [1i16, 2]
        .into_iter()
        .flat_map(|d| [(d, 0i16), (-d, 0), (0, d), (0, -d)])
        .map(|(dx, dz)| (c.x().wrapping_add_signed(dx), c.z().wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile by {name}"));
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

fn use_on_obj(
    engine: &mut Engine,
    client: &mut HarnessClient,
    used: &str,
    target: &str,
) -> Conversation {
    let (us, ts) = (
        slot_of(engine, client, used),
        slot_of(engine, client, target),
    );
    let (u, t) = (id(engine, "obj", used), id(engine, "obj", target));
    client.if_button_t(BACKPACK, us as u16, u, BACKPACK, ts as u16, t);
    converse(engine, client, &[], 60)
}

fn wield(engine: &mut Engine, client: &mut HarnessClient, obj: &str) -> Conversation {
    let slot = slot_of(engine, client, obj);
    let o = id(engine, "obj", obj);
    client.if_button(1, BACKPACK, slot as u16, o);
    converse(engine, client, &[], 60)
}

fn drop_all(engine: &mut Engine, client: &HarnessClient) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let inv = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    inv.clear();
}

const PARTICULAR: &str = "Yes, I'm looking for a particular battleaxe.";
const FOR_BLASIDAR: &str = "Blasidar the sculptor needs it for his statue.";
const REPAIR: &str = "Perhaps I can repair the axe?";
const ANCIENT: &str = "Can you help me with this ancient axe?";

#[test]
fn an_axe_fit_for_a_king_by_the_librarian_and_reldo() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_axe", ERRANDS, LIBRARIAN);

        go(engine, &mut client, "dwarf_city_shop_weapons");
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_weapons",
            &[PARTICULAR, FOR_BLASIDAR, REPAIR],
        );
        says(
            &t,
            &[
                "Welcome, human, to the Quality Weapons Shop!",
                "Perhaps the librarian, just due east of here",
            ],
        );
        assert_eq!(held(engine, &client, "dwarf_battleaxe_old"), 1);
        let t = wield(engine, &mut client, "dwarf_battleaxe_old");
        says(&t, &["it's almost a museum piece!"]);

        give(engine, &client, "uncut_sapphire", 1);
        let t = use_on_obj(engine, &mut client, "uncut_sapphire", "dwarf_battleaxe_old");
        says(&t, &["This sapphire must be cut"]);
        give(engine, &client, "sapphire", 1);
        let t = use_on_obj(engine, &mut client, "sapphire", "dwarf_battleaxe_old");
        says(&t, &["You need three sapphires"]);
        give(engine, &client, "sapphire", 1);
        give(engine, &client, "sapphire", 1);
        let t = use_on_obj(engine, &mut client, "sapphire", "dwarf_battleaxe_old");
        says(&t, &["You take three of your sapphires"]);
        assert_eq!(held(engine, &client, "sapphire"), 0);
        assert_eq!(held(engine, &client, "dwarf_battleaxe_sapphires"), 1);

        go(engine, &mut client, "dwarf_city_librarian");
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_librarian",
            &["Can you help me find an Imcando dwarf?"],
        );
        says(&t, &["Tell him Hugi the librarian sent you"]);

        go(engine, &mut client, "reldo_normal");
        let t = talk(
            engine,
            &mut client,
            "reldo_normal",
            &["Hugi suggested I speak to you about Imcando dwarves."],
        );
        says(&t, &["They REALLY like redberry pie."]);

        go(engine, &mut client, "thurgo");
        give(engine, &client, "redberry_pie", 1);
        let t = talk(
            engine,
            &mut client,
            "thurgo",
            &["Would you like some redberry pie?"],
        );
        says(&t, &["THAT was a good pie!"]);
        assert_eq!(held(engine, &client, "redberry_pie"), 0);

        let t = talk(engine, &mut client, "thurgo", &[ANCIENT]);
        says(&t, &["Can you get me one bar of iron?"]);
        let t = talk(engine, &mut client, "thurgo", &[ANCIENT]);
        says(&t, &["Did you get me a bar of iron?"]);
        give(engine, &client, "iron_bar", 1);
        let t = talk(
            engine,
            &mut client,
            "thurgo",
            &[ANCIENT, "Explore the area before returning."],
        );
        says(&t, &["good as new."]);
        assert_eq!(held(engine, &client, "iron_bar"), 0);
        assert_eq!(held(engine, &client, "dwarf_battleaxe_sapphires"), 0);
        assert_eq!(held(engine, &client, "dwarf_battleaxe_new"), 1);
        let t = wield(engine, &mut client, "dwarf_battleaxe_new");
        says(&t, &["I went through all this trouble"]);

        go(engine, &mut client, "dwarf_city_shop_sculpture");
        let t = talk(engine, &mut client, "dwarf_city_shop_sculpture", &[]);
        says(&t, &["Good job! Riki is your man"]);
        go(engine, &mut client, RIKI);
        let t = use_on_npc(engine, &mut client, "dwarf_battleaxe_new", RIKI);
        says(&t, &["And finally, I have this battleaxe for you!"]);
        assert_eq!(held(engine, &client, "dwarf_battleaxe_new"), 0);
        assert_eq!((varp(engine, &client) >> 11) & 0x7 & 4, 4, "axe");
        no_script_errors(engine, "an axe fit for a king");
    });
}

#[test]
fn a_knight_needs_no_pie_and_a_lost_axe_comes_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_axe_ks", ERRANDS, LIBRARIAN);
        let squire = id(engine, "varp", "squire");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(squire.g2(), VarValue::Int(7));
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .stats
            .base_levels[SMITHING] = 99;

        go(engine, &mut client, "dwarf_city_shop_weapons");
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_weapons",
            &[PARTICULAR, FOR_BLASIDAR, REPAIR],
        );
        says(
            &t,
            &[
                "Clearly you are a master smith",
                "I know where I can find an Imcando dwarf!",
            ],
        );
        drop_all(engine, &client);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_weapons",
            &[PARTICULAR],
        );
        says(&t, &["At least you are honest"]);
        assert_eq!(held(engine, &client, "dwarf_battleaxe_old"), 1);

        go(engine, &mut client, "thurgo");
        give(engine, &client, "iron_bar", 1);
        let t = talk(
            engine,
            &mut client,
            "thurgo",
            &[ANCIENT, "Return to Keldagrim immediately."],
        );
        says(
            &t,
            &[
                "You make excellent redberry pies",
                "probably some sapphires that are missing",
            ],
        );
        assert_eq!(held(engine, &client, "dwarf_battleaxe_sharpened"), 1);
        settle(engine, &mut client, 10);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z()), (2888, 10225), "back in Keldagrim");

        drop_all(engine, &client);
        go(engine, &mut client, "thurgo");
        let t = talk(engine, &mut client, "thurgo", &[]);
        says(&t, &["I did find something washed up on the beach"]);
        assert_eq!(held(engine, &client, "dwarf_battleaxe_sharpened"), 1);
        give(engine, &client, "sapphire", 1);
        give(engine, &client, "sapphire", 1);
        give(engine, &client, "sapphire", 1);
        use_on_obj(engine, &mut client, "sapphire", "dwarf_battleaxe_sharpened");
        assert_eq!(held(engine, &client, "dwarf_battleaxe_new"), 1);
        no_script_errors(engine, "a knight's axe");
    });
}

/// Stage 10 with the sculptor met (bit 9) and all three items on Riki (bits 11-13).
const ALL_ITEMS: i32 = 10 | 1 << 9 | 7 << 11;
const HEAD: i32 = 15;
const SUPPORTING: i32 = 20;
const HELP: &str = "Is there anything I can help you with?";
const TAKE: &str = "I'll take it.";

/// The obj and count of "We need 3 pieces of iron ore in ..." or "We need 3 iron bars in ...".
fn asked_for(engine: &Engine, t: &Conversation) -> (&'static str, u32) {
    // A long line is sent over several chat components.
    let line = t.texts.join(" ").replace("<br>", " ").replace('|', " ");
    assert!(line.contains("We need "), "a task; {:?}", t.texts);
    let rest = line.split("We need ").nth(1).unwrap();
    let count: u32 = rest.split(' ').next().unwrap().parse().expect("a count");
    assert!((2..=5).contains(&count), "2 to 5: {line}");
    let name = [
        "clay",
        "copper_ore",
        "tin_ore",
        "iron_ore",
        "silver_ore",
        "coal",
        "gold_ore",
        "mithril_ore",
        "bronze_bar",
        "iron_bar",
        "silver_bar",
        "gold_bar",
        "mithril_bar",
    ]
    .into_iter()
    .find(|n| {
        let shown = n.replace('_', " ");
        let _ = id(engine, "obj", n);
        rest.contains(&shown)
    })
    .unwrap_or_else(|| panic!("a known material: {line}"));
    (name, count)
}

#[test]
fn a_company_is_impressed_joined_and_supported() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gdcompany", ALL_ITEMS, SCULPTOR);
        let t = talk(engine, &mut client, "dwarf_city_shop_sculpture", &[]);
        says(
            &t,
            &[
                "I still need to make the head.",
                "I'll build the statue up to the neck!",
            ],
        );
        assert_eq!(stage(engine, &client), HEAD);
        let t = talk(engine, &mut client, "dwarf_city_shop_sculpture", &[]);
        says(&t, &["Any word from the Consortium yet?"]);

        go(engine, &mut client, "dwarf_city_director_purple_pewter");
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_director_purple_pewter",
            &[],
        );
        says(&t, &["go and see my secretary."]);

        let secretary = "dwarf_city_secretary_purple_pewter";
        go(engine, &mut client, secretary);
        let t = talk(
            engine,
            &mut client,
            secretary,
            &["I need to speak to the director."],
        );
        says(&t, &["And I would grant you such a request, why?"]);
        for done in 0..5 {
            drop_all(engine, &client);
            let t = talk(engine, &mut client, secretary, &[HELP, TAKE]);
            says(&t, &["Thanks, it's appreciated."]);
            let (obj, count) = asked_for(engine, &t);
            for _ in 0..count {
                give(engine, &client, obj, 1);
            }
            let t = talk(engine, &mut client, secretary, &["I have to go!"]);
            says(&t, &["I've completed your task!"]);
            says(
                &t,
                &[[
                    "And not a minute too late as well.",
                    "recognises your performance.",
                    "Wonderful!",
                    "Wonderful!",
                    "I knew you were the right human for the job!",
                ][done]],
            );
            assert_eq!(held(engine, &client, obj), 0, "the material is handed over");
        }

        let director = "dwarf_city_director_purple_pewter";
        go(engine, &mut client, director);
        for done in 0..3 {
            drop_all(engine, &client);
            let t = talk(
                engine,
                &mut client,
                director,
                &["Do you have any more tasks for me?", TAKE],
            );
            says(&t, &["I'm counting on you!"]);
            let (obj, count) = asked_for(engine, &t);
            for _ in 0..count {
                give(engine, &client, obj, 1);
            }
            let t = talk(engine, &mut client, director, &["Thank you for your time."]);
            says(
                &t,
                &[[
                    "You never fail to satisfy",
                    "You are a true asset",
                    "Guthix be praised!",
                ][done]],
            );
            assert_eq!(held(engine, &client, obj), 0, "the bars are handed over");
            assert!(
                held(engine, &client, "coins") > 0,
                "paid for the director's task"
            );
        }

        let t = talk(
            engine,
            &mut client,
            director,
            &["I'd like to officially join your company."],
        );
        says(&t, &["trusted associate", "I will not disappoint you!"]);
        assert_eq!(
            (varp(engine, &client) >> 19) & 15,
            1,
            "giantdwarf_current_company"
        );
        let t = talk(
            engine,
            &mut client,
            director,
            &[
                "Blasidar the sculptor has sent me.",
                "I would support you.",
                "Yes! Long live the Purple Pewter!",
            ],
        );
        says(
            &t,
            &["Hreidmar suggested that it should be one of us.", "Hurrah!"],
        );
        assert_eq!(stage(engine, &client), SUPPORTING);
        no_script_errors(engine, "the companies");
    });
}

#[test]
fn some_companies_will_not_have_the_player() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let head = (ALL_ITEMS & !0x7F) | HEAD;
        let red = "dwarf_city_secretary_red_axe_multi";
        let mut client = login(engine, "gdrefused", head, SCULPTOR);
        go(engine, &mut client, red);
        let t = talk(engine, &mut client, red, &[]);
        says(&t, &["Don't bother me!"]);
        let director = "dwarf_city_director_red_axe_multi";
        go(engine, &mut client, director);
        let t = talk(engine, &mut client, director, &[]);
        says(&t, &["I am conducting a meeting here, begone!"]);
        // A man who has not done the Fremennik Trials.
        let brown = "dwarf_city_secretary_brown_engine";
        go(engine, &mut client, brown);
        let nid = npc_near(engine, &client, brown);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 20);
        assert!(!t.said("And what can I do for you?"), "{:?}", t.texts);
        let yellow = "dwarf_city_secretary_yellow_fortune";
        go(engine, &mut client, yellow);
        let nid = npc_near(engine, &client, yellow);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 20);
        assert!(!t.said("And what can I do for you?"), "{:?}", t.texts);
        no_script_errors(engine, "the refusals");
    });
}

/// Stage 20 with all three of the model's items given and `company` supported and joined.
fn supporting(company: i32) -> i32 {
    20 | (1 << 7) | (1 << 8) | (7 << 11) | (company << 15) | (company << 19)
}

const COMMANDER: (u16, u16) = (2826, 10215);
const NOTES: &str = "dwarf_meeting_notes1";

/// Reports to Veldaban with `choices` and checks what the quest's end pays.
fn finish(engine: &mut Engine, name: &str, choices: &[&str]) -> Conversation {
    let mut client = login(engine, name, supporting(2), COMMANDER);
    let xp = engine.harness_player(client.pid).unwrap().stats.xp;
    let qp = named_varp(engine, &client, "qp");
    let t = talk(
        engine,
        &mut client,
        "dwarf_city_black_guard_leader",
        choices,
    );
    let mut t = t;
    let after = watch(engine, &mut client, 20);
    t.texts.extend(after.texts);
    assert_eq!(stage(engine, &client), 50, "complete; {:?}", t.texts);
    let gained = engine.harness_player(client.pid).unwrap().stats.xp;
    for (stat, tenths) in [
        (CRAFTING, 25000),
        (14, 25000), // mining
        (13, 25000), // smithing
        (FIREMAKING, 15000),
        (MAGIC, 15000),
        (THIEVING, 15000),
    ] {
        assert_eq!(gained[stat] - xp[stat], tenths, "stat {stat}'s xp");
    }
    assert_eq!(named_varp(engine, &client, "qp") - qp, 2, "2 quest points");
    assert_eq!(held(engine, &client, NOTES), 1, "the meeting's notes");
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    assert!(
        c.x().abs_diff(COMMANDER.0) <= 3 && c.z().abs_diff(COMMANDER.1) <= 3 && c.y() == 0,
        "back beside Veldaban"
    );
    engine.harness_close_modal(client.pid);
    settle(engine, &mut client, 2);
    // the backpack's first button op (`[if_button1,inventory:inv]` runs `opheld1`): Read
    let slot = slot_of(engine, &client, NOTES);
    let mut p = ClientPacket::new();
    p.p4(149 << 16)
        .p2_alt3(id(engine, "obj", NOTES).int())
        .p2_alt1(slot);
    client.send(ClientProt::IfButton1, &p.finish());
    let notes = watch(engine, &mut client, 3);
    for line in ["Consortium Meeting 43517", "Yellow Fortune was suggested"] {
        let all = notes.texts.join(" ");
        assert!(all.contains(line), "{line:?}; {all}");
    }
    no_script_errors(engine, "the finish");
    t
}

#[test]
fn the_meeting_is_attended_and_the_quest_ends() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let t = finish(
            engine,
            "gdmeeting",
            &["I'm ready.", "I want to attend, no matter how long it takes!"],
        );
        says(
            &t,
            &[
                "I have told the director of the Yellow Fortune",
                "Clearly it is I who is most suitable.",
                "let the human speak.",
                "I choose... The Yellow Fortune!",
                "You'll regret this, all of you!",
                "A little while later...",
            ],
        );
        // The cutscene's tiles are open floor, and its cast does not stay behind.
        for (x, z) in [
            (2879, 10193),
            (2880, 10193),
            (2877, 10201),
            (2879, 10201),
            (2881, 10201),
            (2877, 10195),
            (2879, 10195),
            (2881, 10195),
            (2876, 10198),
            (2882, 10198),
        ] {
            assert!(
                !rsmod::is_flagged(x, z, 2, 0x100 | 0x200000),
                "{x}, {z} is open floor"
            );
        }
        assert!(
            !rsmod::is_flagged(2878, 10171, 0, 0x100 | 0x200000),
            "the statue's viewer stands on open floor"
        );
        for npc in [
            "dwarf_city_director_red_axe_cutscene",
            "dwarf_city_black_guard_leader_cutscene",
        ] {
            let want = id(engine, "npc", npc);
            assert!(
                !engine
                    .npc_list
                    .npcs
                    .iter()
                    .flatten()
                    .any(|n| n.npc.uid.id() == want),
                "{npc} is gone"
            );
        }
    });
}

#[test]
fn the_meeting_is_skipped_for_its_notes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let t = finish(
            engine,
            "gdnotes",
            &[
                "I'm ready.",
                "I do NOT want to attend, I don't have time to waste.",
            ],
        );
        assert!(!t.said("Clearly it is I"), "no cutscene; {:?}", t.texts);
    });
}
