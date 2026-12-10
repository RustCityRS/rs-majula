//! Gunnar's Ground at 647 (`quests/quest_romcom`), from Dororan's first words to Gudrun sending
//! the player back to him, talked through as the client does. The lines checked are the ones
//! 2010-2011 recordings show (YouTube; each script cites its own id and second), where void-634
//! differs: the quest-start window with "Level 5 Crafting", the player's "How can I help?",
//! Dororan's "How do I do engrave that?" menu and his "Okay." option, the "complete disaster"
//! loop, Gunthor's "WHAT?" and the "Haakon" title. Quest points: Jagex's release news (wiki
//! "Update:Gunnar's Ground" rev 596809): 5, or none more for a player who did Romeo & Juliet.
//! Dororan's poem: the player says each word with "!", the word that fits is blue, the screen
//! fades as he starts writing, and the poem reads as the 2011 wiki has it (rev 535979).
//! The recital: Gudrun's "'Gunnar's Ground.'", the boxes titled "Gunthor" and "Haakon", Haakon's
//! "FOR GUNTHOR!", the camera's steps in a copy of the village, and the quest-complete scroll with
//! a full stop on every reward line, as 2010-2011 recordings show them.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::InteractionTarget;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server::subs;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static collision map: the cases
/// take turns.
static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
/// Crafting level 5's xp, in tenths (388 xp).
const LEVEL_5_XP: i32 = 3880;

/// `^romcom_*` (romcom.constant): %romcom_quest's stages.
const NOT_STARTED: i32 = 0;
const LOVE_POEM: i32 = 10;
const JEFFERY_RING: i32 = 15;
const ENGRAVE: i32 = 20;
const ENGRAVED_RING: i32 = 25;
const SHOW_GUDRUN: i32 = 30;
const MEET_CHIEFTAIN: i32 = 35;
const TELL_GUDRUN: i32 = 40;
const TELL_DORORAN: i32 = 45;
const WRITE_POEM: i32 = 50;
const MORE_POEM: i32 = 55;
const POEM: i32 = 70;
const RECITAL: i32 = 75;
const GUNNARS_GROUND: i32 = 80;
const COMPLETE: i32 = 100;

/// interface 178, quest_intro, and its Yes button (startyes_layer).
const QUEST_INTRO: u16 = 178;
const START_YES: i32 = (178 << 16) | 73;

/// fade_to_black (120), fade_from_black (170) and the letter scroll, letter_lj (156).
const FADE_TO_BLACK: u16 = 120;
const FADE_FROM_BLACK: u16 = 170;
const LETTER_LJ: u16 = 156;
/// Overlay 203 romcom_recital2_overlay, the recital's camera (clientscript romcom_recital2).
const RECITAL_OVERLAY: u16 = 203;
/// Varc 1007 tutorial3_cutscene_tracker, the camera's step.
const SHOT: u16 = 1007;

/// romcom_main's bits after the recital (romcom_main's varbits): %romcom_village_name 10,
/// %romcom_dororan_village 11, %romcom_gudrun_village 12, %romcom_dororan_house 13,
/// %romcom_gudrun_house 14, %romcom_dororan_village2 18, %romcom_gudrun_village2 19.
const VILLAGE_NAME: i32 = 1 << 10;
const VILLAGE_GONE: i32 = (1 << 11) | (1 << 12);
const HOUSE: i32 = (1 << 13) | (1 << 14);
const VILLAGE2: i32 = (1 << 18) | (1 << 19);
/// %romcom_postquest, romcom_main's bits 15-17: Dororan's engraving jobs done.
const POSTQUEST_SHIFT: i32 = 15;
/// romcom_main after the quest, as the recital leaves it.
const AFTER: i32 = COMPLETE | VILLAGE_NAME | VILLAGE_GONE | HOUSE;

/// The quest's row on the quest list (enum_2252 val 17, struct_1137).
const ROMCOM_ROW: u16 = 17;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let found = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => None,
    };
    found.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// The nid of the spawned `npc` and a walkable tile beside it.
fn beside(engine: &Engine, npc: &str) -> (u16, u16, u16) {
    let want = id(engine, "npc", npc);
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
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a walkable tile beside {npc}"));
    (nid, sx, sz)
}

/// A returning player beside `npc` with Gunnar's Ground at `stage`, Crafting at level 5 and
/// `objs` (name, count) in the backpack from slot 0. Returns the client and the npc's nid.
fn visitor(
    engine: &mut Engine,
    name: &str,
    npc: &str,
    stage: i32,
    objs: &[(&str, u32)],
) -> (HarnessClient, u16) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..5 {
        engine.cycle();
    }
    let (nid, x, z) = beside(engine, npc);
    engine.harness_telejump(client.pid, x, 0, z);
    let main = id(engine, "varp", "romcom_main");
    let inv = id(engine, "inv", "inv");
    let ids: Vec<(TypeId, u32)> = objs
        .iter()
        .map(|(o, n)| (id(engine, "obj", o), *n))
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    // %romcom_quest is bits 0-7 of romcom_main; the rest are 0 before the quest's end.
    player.vars.set(main.g2(), VarValue::Int(stage));
    player.stats.xp[CRAFTING] = LEVEL_5_XP;
    player.stats.levels[CRAFTING] = 5;
    player.stats.base_levels[CRAFTING] = 5;
    let backpack = player.invs.get_mut(&inv).unwrap();
    let mut slot = 0u16;
    for (obj, n) in ids {
        for _ in 0..n {
            backpack.set(slot, obj, 1);
            slot += 1;
        }
    }
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let main = id(engine, "varp", "romcom_main");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(main.g2())
        .as_int()
        & 0xff
}

fn carried(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let inv = id(engine, "inv", "inv");
    let obj = id(engine, "obj", obj);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj)
}

/// Talks to `nid`, taking `choices` in order, and collects a few ticks more so a closing box's
/// text is in.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: u16,
    choices: &[&str],
) -> Conversation {
    talk_to(client, nid);
    let mut talk = converse(engine, client, choices, 400);
    for _ in 0..4 {
        engine.cycle();
        let packets = client.packets();
        talk.texts
            .extend(settexts(&packets).into_iter().map(|(_, t)| t));
        talk.packets.extend(packets);
    }
    talk
}

fn says(talk: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(talk.said(line), "2011 shows {line:?}; set {:?}", talk.texts);
    }
}

/// How often `needle` was said, chat-box lines joined.
fn times(talk: &Conversation, needle: &str) -> usize {
    talk.texts.join(" ").matches(needle).count()
}

/// A text set exactly so: a box's title, or a one-line box.
fn titled(talk: &Conversation, title: &str) -> bool {
    talk.texts.iter().any(|t| t == title)
}

fn no_script_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

#[test]
fn dororan_opens_2011s_quest_window_and_gives_the_poem() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_start",
            "romcom_dororan_village_multi",
            NOT_STARTED,
            &[],
        );
        let opening = talk(
            engine,
            &mut client,
            nid,
            &[
                "'...ever learn to fly?'",
                "Yes.",
                "Angina?",
                "What's so special about her?",
                "But why is this making you sad?",
                "There must be something you can do.",
            ],
        );
        assert_eq!(opening.unanswered, None, "{:?}", opening.texts);
        says(
            &opening,
            &[
                "'My heart with burdens heavy does it lie.'",
                "'For never did I...'",
                "You're a poet too?",
                "Ah! Then I'm sure you can identify with the arduous state of my life.",
                "Love!",
                "If Gudrun could ever love a dwarf, surely she would need to see my artisanry.",
                "Will you help me? I am no crafter of metal.",
            ],
        );
        assert!(
            titled(&opening, "Dororan"),
            "his box is titled with his name"
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO),
            "2011's quest-start window opens (0Znx_CUB3VM, 43.5s); {:?}",
            opening.texts
        );
        assert!(
            opening.texts.iter().any(|t| t.contains("Level 5 Crafting")),
            "its requirements row reads \"Level 5 Crafting\"; {:?}",
            opening.texts
        );
        assert!(
            opening.texts.iter().any(|t| t == "Gunnar's Ground"),
            "the window names the quest"
        );
        assert_eq!(
            stage(engine, &client),
            NOT_STARTED,
            "not started before Yes"
        );

        client.if_button(1, START_YES, 0xFFFF, TypeId::NULL);
        let mut ring = converse(
            engine,
            &mut client,
            &["I'll return with a ring from Jeffery."],
            120,
        );
        assert_eq!(ring.unanswered, None, "{:?}", ring.texts);
        for _ in 0..3 {
            engine.cycle();
            ring.texts
                .extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        says(
            &ring,
            &[
                "How can I help?",
                "I need a ring of purest gold. Then we can engrave it with the words of my heart.",
                "Edgeville's metalsmith, Jeffery, labours like myself under the weight of unrequited love.",
                "Dororan gives you a poem.",
                "I'll return with a ring from Jeffery.",
            ],
        );
        assert!(
            !ring.said("jeffery"),
            "2011 writes Jeffery with a capital; {:?}",
            ring.texts
        );
        assert_eq!(stage(engine, &client), LOVE_POEM);
        assert_eq!(carried(engine, &client, "romcom_love_poem"), 1);
        no_script_errors(engine);
    });
}

#[test]
fn dororan_wants_crafting_level_5_before_the_window() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_low",
            "romcom_dororan_village_multi",
            NOT_STARTED,
            &[],
        );
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.xp[CRAFTING] = 0;
        player.stats.levels[CRAFTING] = 1;
        player.stats.base_levels[CRAFTING] = 1;
        let refused = talk(
            engine,
            &mut client,
            nid,
            &[
                "'...eat redberry pie?'",
                "No.",
                "Hypertension?",
                "Get to the point.",
                "Not to mention low stature.",
            ],
        );
        assert_eq!(refused.unanswered, None, "{:?}", refused.texts);
        says(
            &refused,
            &[
                "Oh. How can I expect you to identify with the arduous state of my life?",
                "Will you help me? I am no crafter of metal.",
                // void-634's, unconfirmed.
                "You need a Crafting level of at least 5 to start this quest.",
            ],
        );
        assert!(
            !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO),
            "no window under level 5"
        );
        assert_eq!(stage(engine, &client), NOT_STARTED);
        assert_eq!(carried(engine, &client, "romcom_love_poem"), 0);
        no_script_errors(engine);
    });
}

#[test]
fn jeffery_trades_his_gold_ring_for_the_poem() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_jeffery",
            "atvar_smithy_multi",
            LOVE_POEM,
            &[("romcom_love_poem", 1)],
        );
        let trade = talk(
            engine,
            &mut client,
            nid,
            &[
                "I'm here about a gold ring.",
                "I was hoping you would trade me a gold ring.",
                "This splendid love poem.",
                "Yes, he did.",
                "Just a plain, gold ring.",
            ],
        );
        assert_eq!(trade.unanswered, None, "{:?}", trade.texts);
        says(
            &trade,
            &[
                "Keep it quick. What do you want?",
                "Choose an option:",
                "You want to buy a gold ring? You want to sell a gold ring? You want to ask pointless questions about gold rings?",
                "A love poem? What?",
                "Wait...that dwarf put you up to this, didn't he?",
                "He just can't leave it alone, can he? Fine! I'll trade you for the poem. What is it you want?",
                "Jeffery trades you a gold ring for the poem.",
                "Now, leave me in peace!",
            ],
        );
        assert!(titled(&trade, "Jeffery"));
        assert_eq!(stage(engine, &client), JEFFERY_RING);
        assert_eq!(carried(engine, &client, "romcom_quest_ring"), 1);
        assert_eq!(carried(engine, &client, "romcom_love_poem"), 0);
        no_script_errors(engine);
    });
}

#[test]
fn dororan_asks_for_the_engraving_and_lends_a_chisel() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_engrave",
            "romcom_dororan_village_multi",
            JEFFERY_RING,
            &[("romcom_quest_ring", 1)],
        );
        let asked = talk(
            engine,
            &mut client,
            nid,
            &[
                "What do you want me to engrave?",
                "How do I do engrave that?",
                "Do you have a chisel I can use?",
                "Okay.",
            ],
        );
        assert_eq!(asked.unanswered, None, "{:?}", asked.texts);
        says(
            &asked,
            &[
                "'I await in eagerness for a loop of lustrous grandeur.' No, that just sounds ridiculous. Have you brought me a ring from Jeffery?",
                "I have one right here.",
                "You show Dororan the ring from Jeffery.",
                "'Gudrun the Fair, Gudrun the Fiery.'",
                "Just use a chisel on the gold ring.",
                "Isn't a chisel a bit clumsy for that?",
                "Dororan gives you a chisel.",
            ],
        );
        assert!(
            titled(&asked, "How do I do engrave that?"),
            "2011's menu has \"do\" twice; {:?}",
            asked.texts
        );
        assert!(
            titled(&asked, "How do I engrave that?"),
            "the player says it with one; {:?}",
            asked.texts
        );
        assert!(!asked.said("Not yet."), "2011's third option is \"Okay.\"");
        assert!(
            !asked.said("Jeffery?'"),
            "no stray quote mark after Jeffery?"
        );
        assert_eq!(stage(engine, &client), ENGRAVE);
        assert_eq!(carried(engine, &client, "chisel"), 1);
        assert_eq!(carried(engine, &client, "romcom_quest_ring"), 1);
        no_script_errors(engine);
    });
}

/// Uses backpack slot `a` (holding `obj_a`) on slot `b` (holding `obj_b`) and returns the texts
/// and game messages of the next few ticks.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (a, obj_a): (u16, &str),
    (b, obj_b): (u16, &str),
) -> (Vec<String>, Vec<String>) {
    let (ia, ib) = (id(engine, "obj", obj_a), id(engine, "obj", obj_b));
    client.if_button_t(BACKPACK, a, ia, BACKPACK, b, ib);
    let (mut texts, mut messages) = (Vec::new(), Vec::new());
    for _ in 0..4 {
        engine.cycle();
        let packets = client.packets();
        texts.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    (texts, messages)
}

#[test]
fn the_chisel_engraves_the_ring_for_125_crafting_xp() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "gg_chisel",
            "romcom_dororan_village_multi",
            ENGRAVE,
            &[("chisel", 1), ("romcom_quest_ring", 1)],
        );
        let (texts, _) = use_on(engine, &mut client, (0, "chisel"), (1, "romcom_quest_ring"));
        assert!(
            texts
                .join(" ")
                .replace("<br>", " ")
                .contains("You engrave 'Gudrun the Fair, Gudrun the Fiery' onto the ring."),
            "2011's item box; {texts:?}"
        );
        assert_eq!(stage(engine, &client), ENGRAVED_RING);
        assert_eq!(carried(engine, &client, "romcom_engraved_ring"), 1);
        assert_eq!(carried(engine, &client, "romcom_quest_ring"), 0);
        assert_eq!(carried(engine, &client, "chisel"), 1, "the chisel is kept");
        let stats = &engine.harness_player(client.pid).unwrap().stats;
        assert_eq!(
            stats.xp[CRAFTING] - LEVEL_5_XP,
            1250,
            "125 Crafting xp (tenths)"
        );
        assert_eq!(
            stats.base_levels[CRAFTING], 6,
            "level 5 to 6 at once, as 4X24Nol3c70 (2011-02-27) shows"
        );
        no_script_errors(engine);
    });
}

#[test]
fn the_ring_used_on_the_chisel_is_the_wrong_way_round() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "gg_backwards",
            "romcom_dororan_village_multi",
            ENGRAVE,
            &[("chisel", 1), ("romcom_quest_ring", 1)],
        );
        let (_, messages) = use_on(engine, &mut client, (1, "romcom_quest_ring"), (0, "chisel"));
        assert!(
            messages.iter().any(|m| m
                == "You can't engrave a chisel with a ring. Maybe you should engrave the ring with the chisel."),
            "the 2011 wiki's words (rev 535977); {messages:?}"
        );
        assert_eq!(stage(engine, &client), ENGRAVE);
        assert_eq!(carried(engine, &client, "romcom_quest_ring"), 1);
        assert_eq!(carried(engine, &client, "romcom_engraved_ring"), 0);
        no_script_errors(engine);
    });
}

#[test]
fn the_chisel_does_nothing_before_dororan_asks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "gg_early",
            "romcom_dororan_village_multi",
            JEFFERY_RING,
            &[("chisel", 1), ("romcom_quest_ring", 1)],
        );
        let (_, messages) = use_on(engine, &mut client, (0, "chisel"), (1, "romcom_quest_ring"));
        // void-634's, unconfirmed.
        assert!(
            messages.iter().any(|m| m == "Nothing interesting happens."),
            "{messages:?}"
        );
        assert_eq!(stage(engine, &client), JEFFERY_RING);
        assert_eq!(carried(engine, &client, "romcom_quest_ring"), 1);
        assert_eq!(carried(engine, &client, "romcom_engraved_ring"), 0);
        no_script_errors(engine);
    });
}

#[test]
fn a_complete_disaster_has_dororan_ask_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_disaster",
            "romcom_dororan_village_multi",
            ENGRAVED_RING,
            &[("romcom_engraved_ring", 1)],
        );
        let shown = talk(
            engine,
            &mut client,
            nid,
            &[
                "It's a complete disaster.",
                "It's come out perfectly.",
                "Of course.",
                "Very well.",
                "Where is she?",
            ],
        );
        assert_eq!(shown.unanswered, None, "{:?}", shown.texts);
        assert_eq!(
            times(&shown, "Have you created a work of magnificent beauty?"),
            2,
            "the disaster only has him ask again (0Znx_CUB3VM, g6Z_9M3a_ig); {:?}",
            shown.texts
        );
        assert!(
            !shown.said("I don't know what you mean"),
            "void-634's answer is not 2011's"
        );
        says(
            &shown,
            &[
                "It's a complete disaster.",
                "You show Dororan the engraved ring.",
                "You're right! It's perfect!",
                "Will you do one more thing for me?",
                "I fear she will only judge this poor book by its cover. Would you take the ring to Gudrun for me?",
                "Please don't tell her I'm a dwarf just yet.",
                "Inside the barbarian village.",
            ],
        );
        assert_eq!(stage(engine, &client), SHOW_GUDRUN);
        assert_eq!(carried(engine, &client, "romcom_engraved_ring"), 1);
        no_script_errors(engine);
    });
}

#[test]
fn gudrun_hears_kjell_out_and_takes_the_ring() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_gudrun",
            "romcom_gudrun_village_multi",
            SHOW_GUDRUN,
            &[("romcom_engraved_ring", 1)],
        );
        let given = talk(
            engine,
            &mut client,
            nid,
            &[
                "Presumably.",
                "The ring isn't from me!",
                "A short suitor.",
                "So, you want me to talk to your father?",
                "Where is he?",
            ],
        );
        assert_eq!(given.unanswered, None, "{:?}", given.texts);
        says(
            &given,
            &[
                "Gudrun! You caught enough fish?",
                "Just guard the hut like the chieftain told you to!",
                "Sorry about that, stranger. Did you want something?",
                "Are you Gudrun?",
                "This is for you.",
                "You show Gudrun the ring.",
                "This is a beautiful gift, stranger. Thank you.",
                "A petite paramour.",
                "A concise courter!",
                "I suppose that might work.",
                "In the longhouse at the north end of the village, drinking and shouting.",
            ],
        );
        assert!(titled(&given, "Kjell"), "Kjell's lines are his");
        assert!(titled(&given, "Gudrun"));
        assert!(!given.said("Presumable."), "2011 reads \"Presumably.\"");
        assert!(!given.said("something?."), "no \"?.\"");
        assert_eq!(
            given.texts.iter().filter(|t| *t == "What?").count(),
            2,
            "she asks \"What?\" twice (g6Z_9M3a_ig @323.7s, 326.2s)"
        );
        assert_eq!(stage(engine, &client), MEET_CHIEFTAIN);
        assert_eq!(carried(engine, &client, "romcom_engraved_ring"), 0);
        no_script_errors(engine);
    });
}

#[test]
fn gunthor_sends_the_player_away_with_haakon_cutting_in() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_gunthor",
            "romcom_gunthor_multi",
            MEET_CHIEFTAIN,
            &[],
        );
        let refused = talk(
            engine,
            &mut client,
            nid,
            &[
                "I need to speak with you, chieftain.",
                "Are you deaf?",
                "You're barbarians.",
                "Please wait a moment.",
                "I'm going!",
            ],
        );
        assert_eq!(refused.unanswered, None, "{:?}", refused.texts);
        says(
            &refused,
            &[
                "Begone, outerlander! Your kind are not welcome here!",
                "Make it short.",
                "Your daughter seeks permission to court an outerlander.",
                "Do you have ANY idea who we are?",
                "We are the storm that sweeps from the mountains! We are the scourge of these soft lands!",
                "Chieftain! May I interrupt?",
                "And do you honour Warlord Gunnar?",
                "Run back to Gudrun and tell her to remember her forefathers!",
                "Now go, before I have Haakon dismember you.",
            ],
        );
        assert!(
            titled(&refused, "WHAT?"),
            "one question mark; {:?}",
            refused.texts
        );
        assert!(!refused.said("WHAT??"));
        assert!(
            titled(&refused, "Chieftain Gunthor"),
            "his title in his talk"
        );
        assert!(titled(&refused, "Haakon"), "Haakon's title when he cuts in");
        assert!(
            !titled(&refused, "Haakon the Champion"),
            "not the npc's own name"
        );
        assert_eq!(stage(engine, &client), TELL_GUDRUN);
        no_script_errors(engine);
    });
}

#[test]
fn dororan_hears_there_is_a_problem() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_problem",
            "romcom_dororan_village_multi",
            MEET_CHIEFTAIN,
            &[],
        );
        let asked = talk(engine, &mut client, nid, &[]);
        says(
            &asked,
            &[
                "Did you give Gudrun the ring? What did she think?",
                "She liked it, but there's a problem. I'm dealing with it.",
                "Oh no!",
            ],
        );
        assert_eq!(stage(engine, &client), MEET_CHIEFTAIN);
        no_script_errors(engine);
    });
}

#[test]
fn gudrun_sends_the_player_back_to_dororan() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_back",
            "romcom_gudrun_village_multi",
            TELL_GUDRUN,
            &[],
        );
        let told = talk(
            engine,
            &mut client,
            nid,
            &[
                "Who is Gunnar?",
                "You don't seem to share your father's attitude towards him.",
            ],
        );
        assert_eq!(told.unanswered, None, "{:?}", told.texts);
        says(
            &told,
            &[
                "What did he say?",
                "He mentioned someone called Gunnar, and that you should think about his feelings.",
                "By the eyeballs of Guthix! Always Gunnar!",
                "He was my great-grandpapa! He founded this village a hundred years ago.",
                "I don't know. Maybe your mystery man has some ideas.",
                "I'll ask him.",
            ],
        );
        assert_eq!(stage(engine, &client), TELL_DORORAN);
        no_script_errors(engine);
    });
}

#[test]
fn the_journal_opens_from_the_quest_list() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "gg_journal",
            "romcom_dororan_village_multi",
            LOVE_POEM,
            &[],
        );
        client.if_button(1, com("questlist_v4:quests"), ROMCOM_ROW, TypeId::NULL);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.cycle();
            texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        let all = texts.join(" ");
        assert!(all.contains("Gunnar's Ground"), "{texts:?}");
        // void-634's journal, unconfirmed.
        assert!(
            all.contains("I met an unhappy dwarf named Dororan just outside the"),
            "{texts:?}"
        );
        assert!(all.contains("Ring from Jeffery"), "{texts:?}");
        no_script_errors(engine);
    });
}

/// The quest points after Doric's Quest is handed in (its completion recounts them), with
/// Romeo & Juliet and Gunnar's Ground done or not.
fn points_after_dorics_quest(engine: &mut Engine, name: &str, romeo: bool, gunnar: bool) -> i32 {
    let (mut client, nid) = visitor(
        engine,
        name,
        "doric",
        if gunnar { COMPLETE } else { NOT_STARTED },
        &[("clay", 6), ("copper_ore", 4), ("iron_ore", 2)],
    );
    let (doric, rj) = (
        id(engine, "varp", "doricquest"),
        id(engine, "varp", "rjquest"),
    );
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(doric.g2(), VarValue::Int(10));
    player
        .vars
        .set(rj.g2(), VarValue::Int(if romeo { 100 } else { 0 }));
    let done = talk(engine, &mut client, nid, &[]);
    assert!(
        done.said("You have completed Doric's Quest!"),
        "{:?}",
        done.texts
    );
    no_script_errors(engine);
    let qp = id(engine, "varp", "qp");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(qp.g2())
        .as_int()
}

/// Unstable Foundations (the tutorial, done for a returning player) and Doric's Quest: 1 each.
const BASE_POINTS: i32 = 2;

#[test]
fn neither_quest_adds_points() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            points_after_dorics_quest(engine, "gg_qp_none", false, false),
            BASE_POINTS
        );
    });
}

#[test]
fn romeo_and_juliet_alone_is_still_worth_5() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            points_after_dorics_quest(engine, "gg_qp_rj", true, false),
            BASE_POINTS + 5
        );
    });
}

#[test]
fn gunnars_ground_alone_is_worth_5() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            points_after_dorics_quest(engine, "gg_qp_gg", false, true),
            BASE_POINTS + 5
        );
    });
}

#[test]
fn both_quests_are_worth_5_together() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            points_after_dorics_quest(engine, "gg_qp_both", true, true),
            BASE_POINTS + 5,
            "no more points from Gunnar's Ground after Romeo & Juliet (rev 596809)"
        );
    });
}

/// Talks on after a pause with no dialogue open (a fade), taking `choices`, and adds what was
/// said to `talk`.
fn talk_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    talk: &mut Conversation,
    choices: &[&str],
) {
    let more = converse(engine, client, choices, 600);
    talk.texts.extend(more.texts);
    talk.packets.extend(more.packets);
    talk.unanswered = more.unanswered;
    for _ in 0..4 {
        engine.cycle();
        let packets = client.packets();
        talk.texts
            .extend(settexts(&packets).into_iter().map(|(_, t)| t));
        talk.packets.extend(packets);
    }
}

#[test]
fn dororan_writes_the_poem_from_the_players_words() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_poem",
            "romcom_dororan_village_multi",
            TELL_DORORAN,
            &[],
        );
        // Up to the fade: the conversation pauses with no box open while the screen is black.
        let mut poem = talk(
            engine,
            &mut client,
            nid,
            &["No, she liked the ring.", "What are we going to do?"],
        );
        assert_eq!(poem.unanswered, None, "{:?}", poem.texts);
        // Each line's three hints, then the word that fits: a wrong word gets a hint and the
        // hint's menu, "More words" turns to that hint's second menu.
        talk_on(
            engine,
            &mut client,
            &mut poem,
            &[
                "What's the problem?",
                "Cucumber.",
                "Ham.",
                "Lay.",
                "More words",
                "Stray.",
                "Stockade.",
                "Storm.",
                "Debt.",
                "More words",
                "Threat.",
                "Threw the ball.",
                "Cleaned the floor.",
                "Started a war.",
                "More words",
                "Swept to war.",
                "I'll get right on it.",
            ],
        );
        assert_eq!(poem.unanswered, None, "{:?}", poem.texts);
        says(
            &poem,
            &[
                "Did you give Gudrun the ring? What did she think? Did it capture her heart?",
                "Oh! Then what's the problem?",
                "An idea occurs to me, but it is hubris of the greatest magnitude.",
                "What is it?",
                "It is worth it just to try!",
                "'Even the bloodiest rose must settle.' Mixed metaphor. What settles? Detritus. That's hardly flattering.",
                "Alright, how about, uh...",
                "That doesn't really fit. It needs to be one syllable long.",
                "That doesn't really fit. It needs to rhyme with the word 'day'.",
                "That doesn't really fit. It needs to mean something like 'wandering aimlessly'.",
                "'And from his righteous purpose never <col=0000ff>stray.</col>'",
                "That fits! It fits perfectly. Right meaning, right length, right rhyme. Well done!",
                "The poem still isn't finished, though.",
                "That doesn't really fit. It needs to rhyme with the word 'yet'.",
                "That doesn't really fit. It needs to mean something like 'danger'.",
                "'But long is gone the author of that <col=0000ff>threat.</col>'",
                "Perfect! Yes!",
                "This one is tricky, though. It's a phrase I need. Someone did something.",
                "That doesn't really fit. It needs to rhyme with the word 'lore'.",
                "That doesn't really fit. It needs to imply some aggressive action, like 'started a fight'.",
                "That doesn't really fit. It needs to be three syllables long.",
                "'Who then, in face of madness, <col=0000ff>swept to war.</col>'",
                "That's it! That's brilliant!",
                "Are you ready to present it to the chieftain?",
                "Perhaps you could ask Gudrun to recite it to her father?",
                "Dororan gives you the poem.",
                "I'll get right on it.",
            ],
        );
        for word in [
            "Cucumber!",
            "Ham!",
            "Lay!",
            "Stray!",
            "Stockade!",
            "Threat!",
            "Threw the ball!",
            "Swept to war!",
        ] {
            assert!(
                titled(&poem, word),
                "2011's player says {word:?}; {:?}",
                poem.texts
            );
        }
        assert!(!poem.said("Whats settles"), "void-634's typo is not 2011's");
        assert!(!poem.said("tp rhyme"), "void-634's typo is not 2011's");
        let opened: Vec<u16> = subs(&poem.packets).into_iter().map(|(i, _)| i).collect();
        let to = opened.iter().position(|&i| i == FADE_TO_BLACK);
        let from = opened.iter().position(|&i| i == FADE_FROM_BLACK);
        assert!(
            matches!((to, from), (Some(a), Some(b)) if a < b),
            "the screen fades out and back (kkoN7TlJQuI @573-576s); {opened:?}"
        );
        assert!(
            rs_test::server::closed_after_opening(&poem.packets, FADE_FROM_BLACK),
            "the fade in closes once the screen is back"
        );
        assert_eq!(stage(engine, &client), POEM);
        assert_eq!(carried(engine, &client, "romcom_poem"), 1);
        no_script_errors(engine);
    });
}

#[test]
fn dororan_starts_the_missing_word_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_poem_again",
            "romcom_dororan_village_multi",
            MORE_POEM,
            &[],
        );
        let again = talk(
            engine,
            &mut client,
            nid,
            &[
                "Grass.",
                "More words",
                "Threat.",
                "Went for a walk.",
                "More words",
                "Swept to war.",
                "This had better be the last time.",
            ],
        );
        assert_eq!(again.unanswered, None, "{:?}", again.texts);
        says(
            &again,
            &[
                "The poem still isn't finished, though. I have another missing word. Give me another one; anything, to get me started.",
                "That doesn't really fit. It needs to rhyme with the word 'yet'.",
                "Perfect! Yes!",
                "It's coming together. We're nearly done! One more to go!",
                "That doesn't really fit. It needs to be three syllables long.",
                "At last! It's done! It's finished! My finest work! Thank you so much for your help!",
                "This had better be the last time.",
            ],
        );
        assert!(
            !again.said("Did you give Gudrun the ring?"),
            "not from the start; {:?}",
            again.texts
        );
        assert_eq!(stage(engine, &client), POEM);
        assert_eq!(carried(engine, &client, "romcom_poem"), 1);
        no_script_errors(engine);
    });
}

#[test]
fn dororan_has_a_second_draft_of_a_lost_poem() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_poem_lost",
            "romcom_dororan_village_multi",
            POEM,
            &[],
        );
        // void-634's, unconfirmed.
        let lost = talk(engine, &mut client, nid, &[]);
        says(
            &lost,
            &[
                "Er, I lost the poem.",
                "Luckily for you, I wrote a second draft.",
                "Dororan gives you another poem.",
                "Try not to lose this one.",
            ],
        );
        assert_eq!(carried(engine, &client, "romcom_poem"), 1);
        let kept = talk(engine, &mut client, nid, &["Everything will work out."]);
        assert_eq!(kept.unanswered, None, "{:?}", kept.texts);
        says(
            &kept,
            &["My poem is terrible, isn't it? The Chieftain will probably have me killed."],
        );
        assert_eq!(carried(engine, &client, "romcom_poem"), 1, "no second copy");
        assert_eq!(stage(engine, &client), POEM);
        no_script_errors(engine);
    });
}

#[test]
fn the_poem_reads_as_the_2011_wiki_has_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "gg_poem_read",
            "romcom_dororan_village_multi",
            POEM,
            &[("romcom_poem", 1)],
        );
        let poem = id(engine, "obj", "romcom_poem");
        client.if_button(1, BACKPACK, 0, poem);
        let mut packets = Vec::new();
        for _ in 0..3 {
            engine.cycle();
            packets.extend(client.packets());
        }
        let texts: Vec<String> = settexts(&packets).into_iter().map(|(_, t)| t).collect();
        assert!(
            subs(&packets).iter().any(|&(i, _)| i == LETTER_LJ),
            "the letter scroll opens"
        );
        for line in [
            "Gunnar's Ground",
            "Our people dwelt on mountains steeped in lore,",
            "Who then, in face of madness swept to war,",
            "And from his righteous purpose never stray.",
            "But long is gone the author of that threat",
            "And Gunnar's blood with beauty blessed.",
            "And let this be the time of Gunthor's peace.",
        ] {
            assert!(texts.iter().any(|t| t == line), "{line:?}; {texts:?}");
        }
        assert!(
            !texts.iter().any(|t| t.starts_with("lj")),
            "no line keeps the cache's placeholder; {texts:?}"
        );
        no_script_errors(engine);
    });
}

#[test]
fn gudrun_and_the_journal_wait_on_the_poem() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_poem_wait",
            "romcom_gudrun_village_multi",
            WRITE_POEM,
            &[],
        );
        // void-634's, unconfirmed.
        let waiting = talk(engine, &mut client, nid, &[]);
        says(
            &waiting,
            &["If there's anything you can do to make papa see sense, please do it."],
        );
        assert_eq!(stage(engine, &client), WRITE_POEM);
        // void-634's journal, unconfirmed.
        let writing = journal(engine, &mut client);
        assert!(
            writing.contains("a poem to convince Gunthor. I should check how he's getting on."),
            "{writing}"
        );
        let main = id(engine, "varp", "romcom_main");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(main.g2(), VarValue::Int(POEM));
        engine.cycle();
        let written = journal(engine, &mut client);
        assert!(
            written.contains("and ask her to read it to her father."),
            "{written}"
        );
        no_script_errors(engine);
    });
}

/// Sets romcom_main (the stage in bits 0-7, the npcs' bits above).
fn set_main(engine: &mut Engine, client: &mut HarnessClient, value: i32) {
    let main = id(engine, "varp", "romcom_main");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(main.g2(), VarValue::Int(value));
    engine.cycle();
    client.packets();
}

fn main_bits(engine: &Engine, client: &HarnessClient) -> i32 {
    let main = id(engine, "varp", "romcom_main");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(main.g2())
        .as_int()
}

/// The journal's text, opened from the quest list.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.if_button(1, com("questlist_v4:quests"), ROMCOM_ROW, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.cycle();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    engine.harness_close_modal(client.pid);
    texts.join(" ")
}

/// The player's tile within its 64x64 square: the recital's copy has its corner on a square's.
fn local(engine: &Engine, client: &HarnessClient) -> (u16, u16, bool) {
    let at = engine.harness_player(client.pid).unwrap().pathing.coord;
    (at.x() % 64, at.z() % 64, at.x() >= 6400)
}

#[test]
fn gudrun_recites_the_poem_and_the_quest_completes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_recital",
            "romcom_gudrun_village_multi",
            POEM,
            &[("romcom_poem", 1)],
        );
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
        // Gudrun takes the poem, and the screen fades to the longhouse door.
        let mut recital = talk(engine, &mut client, nid, &[]);
        assert_eq!(recital.unanswered, None, "{:?}", recital.texts);
        assert_eq!(stage(engine, &client), RECITAL);
        assert_eq!(carried(engine, &client, "romcom_poem"), 0);
        // At the door, in the copy: square 48_53's (6,43) moved 24 tiles east.
        assert_eq!(local(engine, &client), (30, 43, true));
        talk_on(
            engine,
            &mut client,
            &mut recital,
            &[
                "They're just starting.",
                "Why's that?",
                "Okay, I will.",
                "Why would he do that?",
                "Now's your chance to find out.",
            ],
        );
        assert_eq!(recital.unanswered, None, "{:?}", recital.texts);
        // In the longhouse: square 48_53's (11,34), moved.
        assert_eq!(local(engine, &client), (35, 34, true));
        // The recital, then Gudrun finds her poet.
        talk_on(engine, &mut client, &mut recital, &[]);
        talk_on(engine, &mut client, &mut recital, &[]);
        // Back in the village, the goodbye, and the end.
        talk_on(engine, &mut client, &mut recital, &["I'll see you soon."]);
        assert_eq!(recital.unanswered, None, "{:?}", recital.texts);
        for _ in 0..6 {
            engine.cycle();
            let packets = client.packets();
            recital
                .texts
                .extend(settexts(&packets).into_iter().map(|(_, t)| t));
            recital.packets.extend(packets);
        }
        says(
            &recital,
            &[
                "What have you got there?",
                "Another gift from your mysterious suitor.",
                "You show Gudrun the poem.",
                "'Gunnar's Ground.'",
                "Yes! I think this could work. I'll go to the longhouse right away!",
                "How long have they been in there?",
                "This isn't going to work.",
                "No! Wait, stay here, it's too late now. We'll just have to see how it turns out.",
                "He's probably considering the various tortures he has planned for me.",
                "The poem says you can honour your ancestors by settling peacefully on the land they conquered.",
                "Now's your chance to find out.",
                "I hope they at least give me a decent burial.",
                "Freemen! Freemen! I have an announcement!",
                "And though we honour them still, the time of our ancestors is past. This is the time of Gunthor!",
                "FOR GUNTHOR!",
                "FOR GUNNAR!",
                "Gunthor says: This is Gunnar's ground, bought with blood! Let it remain Gunnar's ground forever! Here we settle!",
                "GUNNAR'S GROUND!",
                "That was brilliant! I must know who wrote that poem.",
                "Um, that would be me. Hello.",
                "Uh, yes.",
                "I had no idea dwarves could be so romantic! Come here!",
                "Papa was so impressed by Dororan's poem, he's made him the village poet!",
                "I'm more than a little surprised! He even gave me a house to live in!",
                "Underneath them all was this magic lamp. You should have it as well!",
                "We're going to the new house. You should come and visit!",
                "Goodbye!",
            ],
        );
        // The recital's boxes are titled "Gunthor" and "Haakon" (lqenNO3FvnM @412.5s,
        // @445.5s), and both shout "GUNNAR'S GROUND!" (0Znx_CUB3VM @601.5s, ZMMTaQDWxX8 @396.0s).
        assert!(titled(&recital, "Gunthor"), "{:?}", recital.texts);
        assert!(titled(&recital, "Haakon"), "{:?}", recital.texts);
        assert_eq!(
            times(&recital, "GUNNAR'S GROUND!"),
            2,
            "{:?}",
            recital.texts
        );
        assert!(!recital.said("more then"), "void-634's typo is not 2011's");
        assert!(!recital.said("magic lamb"), "void-634's typo is not 2011's");
        assert!(
            !recital.said("Uh, Yes."),
            "void-634's capital is not 2011's"
        );
        // The camera: overlay 203 and its steps, fades between the shots; step 50 is not seen.
        let opened: Vec<u16> = subs(&recital.packets).into_iter().map(|(i, _)| i).collect();
        assert!(opened.contains(&RECITAL_OVERLAY), "{opened:?}");
        let shots: Vec<i32> = rs_test::server::varcs(&recital.packets)
            .into_iter()
            .filter(|&(v, _)| v == SHOT)
            .map(|(_, n)| n)
            .collect();
        assert_eq!(shots, [1, 2, 1, 3, 1, 40, 99, 100, 0], "{shots:?}");
        let minimap = rs_test::server::minimap_states(&recital.packets);
        assert_eq!(
            minimap,
            [2, 0],
            "black in the cutscene (0Znx_CUB3VM @601.5s)"
        );
        // Back by Gudrun and Dororan's spot: square 48_53's (9,24).
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((at.x(), at.y(), at.z()), (3081, 0, 3416));
        // The end: the track unlocks before the scroll's message (g6Z_9M3a_ig @781.5s,
        // 0Znx_CUB3VM @649.5s).
        let messages: Vec<String> = HarnessClient::game_messages(&recital.packets)
            .into_iter()
            .map(|(_, m)| m)
            .collect();
        let unlocked = messages
            .iter()
            .position(|m| m.contains("You have unlocked a new music track: Gunnarsgrunn."));
        let done = messages
            .iter()
            .position(|m| m == "Congratulations! Quest complete!");
        assert!(
            matches!((unlocked, done), (Some(a), Some(b)) if a < b),
            "{messages:?}"
        );
        for line in [
            "Quest complete: Gunnar's Ground",
            "5 Quest Points.",
            "300 Crafting XP.",
            "Antique lamp.",
            "Swanky boots.",
            "Talk to Dororan for more",
            "Crafting tasks.",
        ] {
            assert!(
                titled(&recital, line),
                "the scroll's {line:?} (0Znx_CUB3VM @649.5s); {:?}",
                recital.texts
            );
        }
        assert_eq!(stage(engine, &client), COMPLETE);
        assert_eq!(carried(engine, &client, "romcom_reward_lamp"), 1);
        assert_eq!(carried(engine, &client, "romcom_reward_boots"), 1);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING],
            xp + 3000
        );
        // Kjell takes up his guitar, the village npcs go, and the house's come.
        assert_eq!(
            main_bits(engine, &client),
            COMPLETE | VILLAGE_NAME | VILLAGE_GONE | HOUSE
        );
        no_script_errors(engine);
    });
}

#[test]
fn gudrun_asks_again_before_the_recital() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_recital_again",
            "romcom_gudrun_village_multi",
            RECITAL,
            &[],
        );
        // void-634's, unconfirmed.
        let later = talk(engine, &mut client, nid, &["Not right now."]);
        assert_eq!(later.unanswered, None, "{:?}", later.texts);
        says(
            &later,
            &["Are you ready for the recital?", "Not right now."],
        );
        let opened: Vec<u16> = subs(&later.packets).into_iter().map(|(i, _)| i).collect();
        assert!(!opened.contains(&RECITAL_OVERLAY), "{opened:?}");
        assert_eq!(stage(engine, &client), RECITAL);
        no_script_errors(engine);
    });
}

#[test]
fn gudrun_waits_for_a_mislaid_poem() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_recital_nopoem",
            "romcom_gudrun_village_multi",
            POEM,
            &[],
        );
        // void-634's, unconfirmed.
        let empty = talk(engine, &mut client, nid, &[]);
        says(
            &empty,
            &[
                "What is it?",
                "I was meant to bring you a poem, but I seem to have mislaid it.",
            ],
        );
        assert_eq!(stage(engine, &client), POEM);
        no_script_errors(engine);
    });
}

#[test]
fn a_full_backpack_keeps_dororan_waiting_in_the_village() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_recital_full",
            "romcom_dororan_village2_multi",
            GUNNARS_GROUND,
            &[("chisel", 27)],
        );
        set_main(
            engine,
            &mut client,
            GUNNARS_GROUND | VILLAGE_NAME | VILLAGE_GONE | VILLAGE2,
        );
        let full = talk(engine, &mut client, nid, &["I'll consider dropping in."]);
        assert_eq!(full.unanswered, None, "{:?}", full.texts);
        says(
            &full,
            &[
                "Papa was so impressed by Dororan's poem, he's made him the village poet!",
                "I'll consider dropping in.",
                "Goodbye!",
                // void-634's, unconfirmed.
                "You don't have room for the two reward items. Speak to Gudrun or Dororan again when you have room.",
            ],
        );
        assert_eq!(stage(engine, &client), GUNNARS_GROUND);
        assert_eq!(carried(engine, &client, "romcom_reward_lamp"), 0);
        assert_eq!(
            main_bits(engine, &client),
            GUNNARS_GROUND | VILLAGE_NAME | VILLAGE_GONE | VILLAGE2
        );
        no_script_errors(engine);
    });
}

#[test]
fn the_journal_follows_the_recital_to_the_end() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "gg_recital_journal",
            "romcom_gudrun_village_multi",
            RECITAL,
            &[],
        );
        // void-634's, unconfirmed.
        let waiting = journal(engine, &mut client);
        assert!(
            waiting.contains("once I'm ready for her to read the poem to her father."),
            "{waiting}"
        );
        set_main(
            engine,
            &mut client,
            GUNNARS_GROUND | VILLAGE_NAME | VILLAGE_GONE | VILLAGE2,
        );
        let after = journal(engine, &mut client);
        assert!(after.contains("about how the recital went."), "{after}");
        // The end, as ZMMTaQDWxX8 @618.0s shows it.
        set_main(
            engine,
            &mut client,
            COMPLETE | VILLAGE_NAME | VILLAGE_GONE | HOUSE,
        );
        let done = journal(engine, &mut client);
        for line in [
            "QUEST COMPLETE",
            "For completing this quest I received:",
            "5 Quest Points, 300 Crafting XP,",
            "1 pair of swanky boots, 1 antique lamp,",
            "Talk to Dororan for more Crafting tasks.",
            "Dororan has moved into a large house, east of the",
            "barbarian village and across the river. The house is north",
            "of the road and has roses outside.",
        ] {
            assert!(done.contains(line), "{line:?} in {done}");
        }
        no_script_errors(engine);
    });
}

/// Sets Crafting to level 90, its XP (in tenths) too: an XP gain recounts the level from it.
fn crafting_level_90(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.xp[CRAFTING] = 53_463_320;
    player.stats.levels[CRAFTING] = 90;
    player.stats.base_levels[CRAFTING] = 90;
}

fn crafting_xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING]
}

fn game_messages(talk: &Conversation) -> Vec<String> {
    HarnessClient::game_messages(&talk.packets)
        .into_iter()
        .map(|(_, m)| m)
        .collect()
}

#[test]
fn haakon_takes_up_the_challenge_and_attacks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "gg_haakon", "romcom_haakon", TELL_GUDRUN, &[]);
        let fight = talk(
            engine,
            &mut client,
            nid,
            &[
                "You argued with Gunthor.",
                "Don't you want to settle permanently?",
                "I'll take your challenge!",
            ],
        );
        assert_eq!(fight.unanswered, None, "{:?}", fight.texts);
        says(
            &fight,
            &[
                "I am Haakon, champion of this village. Do you seek to challenge me?",
                "There is no argument. I honour my father and my ancestors.",
                "You test my patience by questioning my loyalty to my chieftain. Take up my challenge, outerlander, that I might honourably split your skull open.",
                "Make peace with your god, outerlander!",
            ],
        );
        // His own talk is titled with his name (rn9P1l1a_iM @691.0s), its first menu "Choose an
        // option:" (@687.2s).
        assert!(titled(&fight, "Haakon the Champion"), "{:?}", fight.texts);
        assert!(titled(&fight, "Choose an option:"), "{:?}", fight.texts);
        let mut attacks = false;
        for _ in 0..5 {
            engine.cycle();
            client.packets();
            let npc = &engine.npc_list.npcs[nid as usize].as_ref().unwrap().npc;
            attacks |= matches!(npc.interaction.target,
                Some(InteractionTarget::Player { pid }) if pid == client.pid);
        }
        assert!(attacks, "Haakon attacks the player");
        no_script_errors(engine);
    });
}

#[test]
fn haakon_respects_the_chieftain_after_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "gg_haakon_after", "romcom_haakon", COMPLETE, &[]);
        set_main(engine, &mut client, AFTER);
        let settled = talk(
            engine,
            &mut client,
            nid,
            &["Are you glad the village has settled finally?"],
        );
        assert_eq!(settled.unanswered, None, "{:?}", settled.texts);
        says(
            &settled,
            &["I do as my chieftain commands. I respect his wisdom."],
        );
        assert!(!settled.said("You argued with Gunthor."));
        no_script_errors(engine);
    });
}

#[test]
fn kjell_sends_outerlanders_away_until_he_plays_guitar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "gg_kjell", "romcom_kjell_multi", NOT_STARTED, &[]);
        let away = talk(engine, &mut client, nid, &["Who are you?"]);
        assert_eq!(away.unanswered, None, "{:?}", away.texts);
        // 4X24Nol3c70 @522.8-524.3s; his answer is void-634's, unconfirmed.
        says(
            &away,
            &[
                "Get out of here, outerlander!",
                "What's in this hut you're guarding?",
                "My name is Kjell. Go away.",
            ],
        );
        set_main(engine, &mut client, AFTER);
        // void-634's, unconfirmed.
        let guitar = talk(
            engine,
            &mut client,
            nid,
            &[
                "Having trouble there?",
                "Maybe you should take some lessons.",
            ],
        );
        assert_eq!(guitar.unanswered, None, "{:?}", guitar.texts);
        says(
            &guitar,
            &[
                "Blast!",
                "I don't need the advice of an outerlander.",
                "Get out of here!",
            ],
        );
        assert!(
            guitar.texts.iter().any(|t| t.starts_with("...")),
            "a line of his song; {:?}",
            guitar.texts
        );
        no_script_errors(engine);
    });
}

#[test]
fn gunthor_welcomes_the_player_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_gunthor_after",
            "romcom_gunthor_multi",
            COMPLETE,
            &[],
        );
        set_main(engine, &mut client, AFTER);
        let back = talk(engine, &mut client, nid, &[]);
        // ZMMTaQDWxX8 @533.1s.
        says(
            &back,
            &["Welcome back, outerlander. Eat, drink, but do not trouble me with questions."],
        );
        assert!(!back.said("Begone"), "{:?}", back.texts);
        no_script_errors(engine);
    });
}

#[test]
fn dororan_has_three_pieces_to_engrave() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_engrave_jobs",
            "romcom_dororan_house_multi",
            COMPLETE,
            &[],
        );
        set_main(engine, &mut client, AFTER);
        crafting_level_90(engine, &client);
        let jobs: [(&[&str], &[&str], &str, i32); 3] = [
            (
                &[
                    "What is it?",
                    "What's the first piece?",
                    "Engrave the bracelet.",
                ],
                &[
                    "Come in, my friend, come in! There is another matter I could use your assistance with.",
                    "I have some more jewellery for Gudrun and I need your help to engrave them.",
                    "A magnificent ruby bracelet.",
                    "What do you want engraved on it?",
                    "'With beauty blessed.'",
                    "You carefully engrave 'With beauty blessed' onto the ruby bracelet.",
                    "Magnificent! Outstanding! I will give this to her immediately. Please, come back when you have time.",
                ],
                "You gained 2000 Crafting XP.",
                20_000,
            ),
            (
                &["What's this one?", "Engrave the necklace."],
                &[
                    "I have another piece of jewellery to engrave.",
                    "A fine dragonstone necklace.",
                    "There's not much room...how about just 'Gudrun'?",
                    "You skilfully engrave 'Gudrun' onto the dragonstone necklace.",
                    "Another astonishing piece of work! Please, come back later to see if I have other crafting tasks.",
                ],
                "You gained 10,000 Crafting XP.",
                100_000,
            ),
            (
                &["What is it?", "Engrave the amulet."],
                &[
                    "I have one last piece of jewellery to engrave.",
                    "An onyx amulet!",
                    "'The most beautiful girl in the room.'",
                    "You expertly engrave 'The most beautiful girl in the room' onto the onyx amulet.",
                    "That's fantastic! Excellent work.",
                ],
                "You gained 20,000 Crafting XP.",
                200_000,
            ),
        ];
        for (n, (choices, lines, message, xp)) in jobs.into_iter().enumerate() {
            let before = crafting_xp(engine, &client);
            let job = talk(engine, &mut client, nid, choices);
            assert_eq!(job.unanswered, None, "{:?}", job.texts);
            says(&job, lines);
            assert!(
                game_messages(&job).iter().any(|m| m == message),
                "{message:?}; {:?}",
                game_messages(&job)
            );
            assert_eq!(crafting_xp(engine, &client) - before, xp);
            assert_eq!(
                (main_bits(engine, &client) >> POSTQUEST_SHIFT) & 7,
                n as i32 + 1
            );
        }
        // All done (Uvdsd59xq1s @376.8-381.0s).
        let done = talk(engine, &mut client, nid, &["Goodbye."]);
        assert_eq!(done.unanswered, None, "{:?}", done.texts);
        says(
            &done,
            &[
                "Thanks so much for everything you've done for us!",
                "What can I do for you?",
                "How are things?",
                "This is a very large house.",
                "I'd like to see the poem you wrote for Gunthor.",
                "Goodbye!",
            ],
        );
        no_script_errors(engine);
    });
}

#[test]
fn dororan_waits_for_crafting_level_42() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_engrave_low",
            "romcom_dororan_house_multi",
            COMPLETE,
            &[],
        );
        set_main(engine, &mut client, AFTER);
        let before = crafting_xp(engine, &client);
        let low = talk(
            engine,
            &mut client,
            nid,
            &[
                "What is it?",
                "What's the first piece?",
                "Engrave the bracelet.",
            ],
        );
        assert_eq!(low.unanswered, None, "{:?}", low.texts);
        // void-634's, unconfirmed.
        says(
            &low,
            &[
                "You need a Crafting level of at least 42 to engrave the ruby bracelet.",
                "That's a shame. Maybe you can try again another time.",
            ],
        );
        assert_eq!(crafting_xp(engine, &client), before);
        assert_eq!((main_bits(engine, &client) >> POSTQUEST_SHIFT) & 7, 0);
        no_script_errors(engine);
    });
}

#[test]
fn dororan_replaces_lost_boots_and_copies_the_poem() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_house_boots",
            "romcom_dororan_house_multi",
            COMPLETE,
            &[],
        );
        set_main(engine, &mut client, AFTER | (3 << POSTQUEST_SHIFT));
        // void-634's, unconfirmed.
        let boots = talk(
            engine,
            &mut client,
            nid,
            &["I seem to have mislaid my swanky boots."],
        );
        assert_eq!(boots.unanswered, None, "{:?}", boots.texts);
        says(
            &boots,
            &[
                "Not to worry! There are some left. Here you go.",
                "Dororan gives you some more boots.",
                "Be more careful with these ones! I don't have an infinite supply.",
            ],
        );
        assert_eq!(carried(engine, &client, "romcom_reward_boots"), 1);
        let poem = talk(
            engine,
            &mut client,
            nid,
            &["I'd like to see the poem you wrote for Gunthor."],
        );
        assert_eq!(poem.unanswered, None, "{:?}", poem.texts);
        says(
            &poem,
            &["Dororan gives you a copy of the poem.", "There you go!"],
        );
        assert!(
            !poem.said("I seem to have mislaid my swanky boots."),
            "no boots' option with a pair carried"
        );
        assert_eq!(carried(engine, &client, "romcom_poem"), 1);
        no_script_errors(engine);
    });
}

#[test]
fn gudrun_talks_about_dororan_in_the_house() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "gg_house_gudrun",
            "romcom_gudrun_house_multi",
            COMPLETE,
            &[],
        );
        set_main(engine, &mut client, AFTER);
        let house = talk(
            engine,
            &mut client,
            nid,
            &[
                "I want to ask you something.",
                "How are things with Dororan?",
                "Goodbye.",
            ],
        );
        assert_eq!(house.unanswered, None, "{:?}", house.texts);
        // ZMMTaQDWxX8 @680.0-692.0s, dOSxFnj6hzs @437.5s.
        says(
            &house,
            &[
                "Hello!",
                "Of course, what is it?",
                "Where did this house come from?",
                "I really like him. He's funny, vulnerable and nothing like my people.",
                "You're going to stay together then?",
                "Oh, goodbye!",
            ],
        );
        no_script_errors(engine);
    });
}

#[test]
fn the_antique_lamp_gives_200_xp_above_level_5() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(
            engine,
            "gg_lamp",
            "romcom_gudrun_village_multi",
            COMPLETE,
            &[("romcom_reward_lamp", 1)],
        );
        const SMITHING: usize = 13;
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[SMITHING] = 10;
            player.stats.base_levels[SMITHING] = 10;
        }
        let lamp = id(engine, "obj", "romcom_reward_lamp");
        let none = TypeId::from_int(0xFFFF);
        let rub = |engine: &mut Engine, client: &mut HarnessClient, stat: &str| {
            client.if_button(1, BACKPACK, 0, lamp);
            for _ in 0..2 {
                engine.cycle();
            }
            let opened: Vec<u16> = subs(&client.packets())
                .into_iter()
                .map(|(i, _)| i)
                .collect();
            assert!(opened.contains(&134), "2011's lamp; {opened:?}");
            client.if_button(1, com(&format!("interface_134:{stat}")), 0xFFFF, none);
            engine.cycle();
            client.if_button(1, com("interface_134:confirm"), 0xFFFF, none);
            converse(engine, client, &[], 20)
        };
        // Crafting is at 5: not above it (void-634's words, unconfirmed).
        let low = rub(engine, &mut client, "crafting");
        says(
            &low,
            &["This skill is not high enough to gain experience from this lamp."],
        );
        assert_eq!(carried(engine, &client, "romcom_reward_lamp"), 1);
        // ZMMTaQDWxX8 @729.0s.
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[SMITHING];
        let granted = rub(engine, &mut client, "smithing");
        says(
            &granted,
            &[
                "Your wish has been granted!",
                "You have been awarded 200 Smithing experience!",
            ],
        );
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[SMITHING] - xp,
            2000
        );
        assert_eq!(carried(engine, &client, "romcom_reward_lamp"), 0);
        no_script_errors(engine);
    });
}
