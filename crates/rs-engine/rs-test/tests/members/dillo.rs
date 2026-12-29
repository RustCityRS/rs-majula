//! TokTz-Ket-Dill, part 1 (registration, the start, TzHaar tourism): the TzHaar who give the
//! quest, Ket-Grol's tablet and quiz, the library, Reldo, the bookcase in Varrock's library and
//! Ket-Rok. Lines are the quest's transcript (the wiki's 2012 revision 6612126 where it and the
//! 2025 page differ, dropping post-2011 branches); the stage values 5 to 30 are content's own
//! (`quests/quest_dillo`).

// 647 only: the quest's scripts live in content/647 alone.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// The bookcase in Varrock's library that holds the guide (l50_54, 7,36).
const GUIDE_CASE: (u16, u16) = (3207, 3492);

/// `questlist_v4:quests` row of the quest (struct_648, param_847).
const ROW: u16 = 137;

/// `questlist_v4:quests` (190:18), `quest_intro:startyes_layer` (178:73) and `startno_layer`.
const QUEST_LIST: i32 = (190 << 16) | 18;
const START_YES: i32 = (178 << 16) | 73;
const START_NO: i32 = (178 << 16) | 74;

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = engine.cache.varps.get_by_debugname("dillo_var1").unwrap().id;
    let old = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !63) | stage));
}

/// `dillo_quest`: bits 0-5 of varp `dillo_var1`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine.cache.varps.get_by_debugname("dillo_var1").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 63
}

fn have(engine: &Engine, client: &HarnessClient, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let o = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i64
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

/// A player one step from the npc `name`, with the quest at `stage`.
fn visitor(engine: &mut Engine, name: &str, stage: i32) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning("dillo_hand").expect("login");
    settle(engine, &mut client, 10);
    let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let (nid, x, level, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, level, sz);
    set_stage(engine, &client, stage);
    settle(engine, &mut client, 3);
    (client, nid)
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    choices: &[&str],
) -> Conversation {
    talk_to(client, nid);
    let t = converse(engine, client, choices, 120);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

/// The quest-start window's Yes or No, and the lines that follow it.
fn answer_start(engine: &mut Engine, client: &mut HarnessClient, com: i32) -> Conversation {
    let open = engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(178);
    assert!(open, "the quest-start window (quest_intro) is open");
    client.if_button(1, com, 0xFFFF, TypeId::NULL);
    converse(engine, client, &[], 120)
}

#[test]
fn the_three_tzhaar_start_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for name in ["tzhaar_xil_tog", "tzhaar_mej_malk", "dillo_tzhaar_hur_frok"] {
            let (mut client, nid) = visitor(engine, name, 0);
            let t = talk(engine, &mut client, nid, &["What has happened here?"]);
            assert!(
                t.said("TokTz-Ket-Dill dug tunnels under city"),
                "{name}: said {:?}",
                t.texts
            );
            assert_eq!(stage(engine, &client), 0, "{name}: not before Yes");
            let t = answer_start(engine, &mut client, START_YES);
            assert!(t.said("Go speak to TzHaar-Ket-Grol"), "{name}: {:?}", t.texts);
            assert_eq!(stage(engine, &client), 5, "{name} starts the quest");
        }
        no_errors(engine);
    });
}

#[test]
fn declining_leaves_the_quest_unstarted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "tzhaar_xil_tog", 0);
        let t = talk(engine, &mut client, nid, &["What has happened here?"]);
        assert!(t.said("We need to stabilise tunnels"), "said {:?}", t.texts);
        let t = answer_start(engine, &mut client, START_NO);
        assert!(t.said("That's a shame."), "said {:?}", t.texts);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn ket_grol_carves_the_tablet() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "tzhaar_ket_grol", 5);
        let t = talk(engine, &mut client, nid, &["I was told to talk to you."]);
        assert!(t.said("carves something into a flat rock"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 10);
        assert_eq!(have(engine, &client, "dillo_stone_item_list"), 1);
        // Again: he sends the player to the library; nothing more is handed over.
        let t = talk(engine, &mut client, nid, &["I can't understand the list."]);
        assert!(t.said("go to library to learn how to read"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 10);
        assert_eq!(have(engine, &client, "dillo_stone_item_list"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_librarian_sends_the_player_to_varrock() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "tzhaar_mej_lor", 10);
        let t = talk(engine, &mut client, nid, &["I need help with the TzHaar language."]);
        assert!(t.said("two bookcases full of ashes"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 15);
        let t = talk(engine, &mut client, nid, &["Where did you get the \"books\"?"]);
        assert!(t.said("Lord of Library in JalYt town"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 15);
        no_errors(engine);
    });
}

#[test]
fn reldo_says_the_guide_is_in_the_library() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "reldo_normal", 15);
        let t = talk(engine, &mut client, nid, &[]);
        assert!(t.said("TzHaar Tourist Guide"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 20);
        let t = talk(engine, &mut client, nid, &[]);
        assert!(t.said("Could you remind me"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 20);
        no_errors(engine);
    });
}

#[test]
fn the_discoloured_bookcase_holds_the_guide() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "reldo_normal", 20);
        let case = engine.cache.locs.get_by_debugname("bookcase_31207").unwrap().id;
        client.op_loc(1, GUIDE_CASE.0, GUIDE_CASE.1, case);
        let mut said = Vec::new();
        for _ in 0..12 {
            engine.tick();
            said.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(
            said.iter().any(|m| m.contains("You find the TzHaar Tourist Guide.")),
            "said {said:?}"
        );
        assert_eq!(stage(engine, &client), 25);
        assert_eq!(have(engine, &client, "dillo_tzhaar_tourist_guide"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_quiz_passes_on_the_three_answers() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "tzhaar_ket_grol", 25);
        let t = talk(
            engine,
            &mut client,
            nid,
            &["I know what to bring now.", "A pickaxe.", "Oak planks.", "Blocks of stone."],
        );
        assert!(t.said("I will tell TzHaar-Ket-Rok"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 30);
        no_errors(engine);
    });
}

#[test]
fn a_wrong_answer_ends_the_quiz() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for wrong in [
            &["I know what to bring now.", "A saw."][..],
            &["I know what to bring now.", "A pickaxe.", "Teak planks."][..],
            &["I know what to bring now.", "A pickaxe.", "Oak planks.", "Steel bars."][..],
        ] {
            let (mut client, nid) = visitor(engine, "tzhaar_ket_grol", 25);
            let t = talk(engine, &mut client, nid, wrong);
            assert!(t.said("Come back when you have studied."), "{:?}", t.texts);
            assert_eq!(stage(engine, &client), 25, "{wrong:?}");
        }
        no_errors(engine);
    });
}

#[test]
fn ket_rok_lets_the_player_in_after_the_quiz() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "tzhaar_ket_rok", 30);
        let t = talk(engine, &mut client, nid, &["Can I go in here?"]);
        assert!(t.said("TzHaar-Ket-Grol told me you have permission."), "{:?}", t.texts);
        let (mut client, nid) = visitor(engine, "tzhaar_ket_rok", 10);
        let t = talk(engine, &mut client, nid, &["What are you guarding?"]);
        assert!(t.said("None of JalYt's business."), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn the_quest_list_opens_its_journal() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "tzhaar_ket_rok", 5);
        client.if_button(1, QUEST_LIST, ROW, TypeId::NULL);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.tick();
            texts.extend(settexts(&client.packets()));
        }
        assert!(
            texts.iter().any(|(_, t)| t.contains("TokTz-Ket-Dill")),
            "{texts:?}"
        );
        no_errors(engine);
    });
}

// Part 2, the theatre plot.

/// Moves the same player one step from the npc `name`, keeping the quest's varbits.
fn beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let (nid, x, level, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    nid
}

fn say(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let nid = beside(engine, client, name);
    talk(engine, client, nid, choices)
}

/// `dillo_var1` above `dillo_quest`: the plot and the four miners' varbits.
fn plot_bits(engine: &Engine, client: &HarnessClient) -> (i32, i32, i32, i32, i32) {
    let v = engine.cache.varps.get_by_debugname("dillo_var1").unwrap().id;
    let n = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    let bits = |at: i32| (n >> at) & 7;
    // plot, ket, xil, mej, hur
    (bits(6), bits(9), bits(12), bits(15), bits(18))
}

const BREKT: &str = "dillo_tzhaar_hur_brekt";
const KLAG: &str = "dillo_tzhaar_hur_klag";

#[test]
fn brekt_asks_for_help_with_his_play() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, BREKT, 30);
        let t = say(
            engine,
            &mut client,
            BREKT,
            &["Can you teach me magma mining?", "But it's very important!"],
        );
        assert!(t.said("convince other four TzHaar miners"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 35);
        no_errors(engine);
    });
}

#[test]
fn every_miner_is_persuaded_and_the_roles_are_named() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, BREKT, 35);
        say(
            engine,
            &mut client,
            BREKT,
            &["We should change the plot.", "The humans started it."],
        );
        let t = say(
            engine,
            &mut client,
            KLAG,
            &[
                "How can I make the story better?",
                "TzHaar who gets assaulted",
                "Nevermind.",
            ],
        );
        assert!(t.said("it is good that we get recognised"), "{:?}", t.texts);
        say(
            engine,
            &mut client,
            "tzhaar_mej_kol",
            &[
                "How can I make the story better?",
                "One is a TzHaar-Mej who is aware",
                "No, thanks.",
            ],
        );
        say(
            engine,
            &mut client,
            "tzhaar_xil_mor",
            &[
                "How can I make the story better?",
                "The criminal could be a TzHaar-Xil.",
            ],
        );
        let t = say(
            engine,
            &mut client,
            BREKT,
            &["We should decide an ending.", "The criminal's plans are foiled."],
        );
        assert!(t.said("That is better than first idea."), "{:?}", t.texts);
        say(
            engine,
            &mut client,
            "tzhaar_xil_mor",
            &[
                "How can I make the story better?",
                "The plans aren't always foiled.",
            ],
        );
        assert_eq!(plot_bits(engine, &client), (5, 0, 3, 1, 1));
        let t = say(engine, &mut client, BREKT, &["They are all happy with the plot."]);
        assert!(t.said("KetKul-Schmul"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 40);
        no_errors(engine);
    });
}

#[test]
fn an_upsetting_change_is_taken_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, BREKT, 35);
        say(
            engine,
            &mut client,
            BREKT,
            &["We should change the plot.", "The humans started it."],
        );
        let t = say(
            engine,
            &mut client,
            KLAG,
            &[
                "How can I make the story better?",
                "Rich TzHaar-Hur uncovers",
                "Nevermind.",
            ],
        );
        assert!(t.said("been fed enough power"), "{:?}", t.texts);
        let t = say(engine, &mut client, "tzhaar_mej_kol", &[]);
        assert!(t.said("The play is horrible!"), "{:?}", t.texts);
        let t = say(
            engine,
            &mut client,
            BREKT,
            &["I've still got some stuff to do."],
        );
        assert!(t.said("last story that seemed accepted"), "{:?}", t.texts);
        assert_eq!(plot_bits(engine, &client), (2, 0, 0, 0, 0));
        no_errors(engine);
    });
}

#[test]
fn brekt_will_not_start_while_the_miners_are_unhappy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, BREKT, 35);
        let t = say(engine, &mut client, BREKT, &["They are all happy with the plot."]);
        assert!(t.said("unless you convince them"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 35);
        no_errors(engine);
    });
}

#[test]
fn the_stone_slab_vein_needs_training() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, KLAG, 35);
        // The wall east of Hur-Klag (map spawn 2536,5200).
        let wall = engine.cache.locs.get_by_debugname("obsidian_wall").unwrap().id;
        engine.harness_telejump(client.pid, 2537, 0, 5200);
        settle(engine, &mut client, 3);
        client.op_loc(1, 2536, 5200, wall);
        let mut messages = Vec::new();
        for _ in 0..8 {
            engine.tick();
            messages.extend(HarnessClient::game_messages(&client.packets()));
        }
        assert!(
            messages
                .iter()
                .any(|(_, t)| t.contains("technique to mine stone slabs")),
            "{messages:?}"
        );
        no_errors(engine);
    });
}

// ---- Part 3: casting, training, slabs, pillars, planks and the tunnel permission ----

/// `Inventory` (149:0).
const PACK: i32 = 149 << 16;

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let o = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

#[test]
fn the_roles_are_cast_and_brekt_teaches_magma_mining() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, KLAG, 40);
        let t = say(
            engine,
            &mut client,
            KLAG,
            &[
                "You will play the role",
                "...the TzHaar-Hur.",
                "We should modify your current role.",
                "Eh, I guess so.",
                "That was it.",
            ],
        );
        assert!(t.said("who only gets disturbed"), "{:?}", t.texts);
        let t = say(
            engine,
            &mut client,
            "tzhaar_mej_kol",
            &[
                "You will play the role",
                "...KetKul-Schmul.",
                "We should modify your current role.",
                "That was it.",
            ],
        );
        assert!(t.said("Good idea, JalYt."), "{:?}", t.texts);
        let t = say(
            engine,
            &mut client,
            "tzhaar_ket_jok",
            &[
                "You will play the role",
                "...JalYt-Jenny.",
                "We should modify your current role.",
                "No, we can't have that.",
                "That was it.",
            ],
        );
        assert!(t.said("I guess that is good enough"), "{:?}", t.texts);
        // Not everyone has a role yet, so Brekt cannot be told they have.
        say(engine, &mut client, BREKT, &["Not yet."]);
        assert_eq!(stage(engine, &client), 41);
        let t = say(
            engine,
            &mut client,
            "tzhaar_xil_mor",
            &[
                "You will play the role",
                "...TokTz-Ket-Ek-Mack.",
                "What do you think of your current role?",
                "That was it.",
            ],
        );
        assert!(t.said("likes that role"), "{:?}", t.texts);
        let t = say(
            engine,
            &mut client,
            BREKT,
            &["Yes, all roles have been given out."],
        );
        assert!(t.said("Very good work, JalYt!"), "{:?}", t.texts);
        assert!(t.said("safely mine though magma"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 45);
        no_errors(engine);
    });
}

#[test]
fn a_trained_player_takes_two_slabs_from_a_wall() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, KLAG, 45);
        let loc = |engine: &Engine, name: &str| engine.cache.locs.get_by_debugname(name).unwrap().id;
        let walls = [
            loc(engine, "obsidian_wall"),
            loc(engine, "obsidian_wall_31229"),
        ];
        give(engine, &client, 0, "bronze_pickaxe");
        engine.harness_telejump(client.pid, 2537, 0, 5200);
        settle(engine, &mut client, 3);
        for (taken, wall) in walls.into_iter().enumerate() {
            client.op_loc(1, 2536, 5200, wall);
            settle(engine, &mut client, 20);
            assert_eq!(
                have(engine, &client, "dillo_stone_slab"),
                taken as i64 + 1
            );
        }
        // The wall is now empty.
        let empty = loc(engine, "obsidian_wall_31230");
        client.op_loc(1, 2536, 5200, empty);
        settle(engine, &mut client, 6);
        assert_eq!(have(engine, &client, "dillo_stone_slab"), 2);
        no_errors(engine);
    });
}

#[test]
fn a_chisel_makes_a_pillar_of_a_slab() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, KLAG, 45);
        give(engine, &client, 0, "chisel");
        give(engine, &client, 1, "hammer");
        give(engine, &client, 2, "dillo_stone_slab");
        let obj = |name: &str| engine.cache.objs.get_by_debugname(name).unwrap().id;
        let (chisel, slab) = (obj("chisel"), obj("dillo_stone_slab"));
        client.if_button_t(PACK, 0, chisel, PACK, 2, slab);
        settle(engine, &mut client, 6);
        assert_eq!(have(engine, &client, "dillo_stone_pillar"), 1);
        assert_eq!(have(engine, &client, "dillo_stone_slab"), 0);
        no_errors(engine);
    });
}

#[test]
fn frok_treats_oak_planks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "dillo_tzhaar_hur_frok", 45);
        give(engine, &client, 0, "plank_oak");
        give(engine, &client, 1, "plank_oak");
        let t = say(
            engine,
            &mut client,
            "dillo_tzhaar_hur_frok",
            &["Can you treat these oak planks", "Here you go."],
        );
        assert!(t.said("treats the planks"), "{:?}", t.texts);
        assert_eq!(have(engine, &client, "plank_oak"), 0);
        assert_eq!(have(engine, &client, "dillo_treated_oak_plank"), 2);
        no_errors(engine);
    });
}

#[test]
fn ket_grol_lets_a_trained_player_into_the_tunnels() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "tzhaar_ket_grol", 45);
        let t = say(
            engine,
            &mut client,
            "tzhaar_ket_grol",
            &["I know how to mine through magma now."],
        );
        assert!(t.said("Yes, you may."), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 50);
        no_errors(engine);
    });
}
