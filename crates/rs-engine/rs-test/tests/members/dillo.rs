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
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{Conversation, converse, converse_to, settexts, talk_to};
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
                "...TzHaar-Hur.",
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
        client.if_button_t(rs_test::names::BACKPACK, 0, chisel, rs_test::names::BACKPACK, 2, slab);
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

// ---- Part 4: the three tunnels ----

/// The city's crack (l39_80), where Ket-Grol sends the player.
const CRACK: (u16, u16) = (2512, 5167);

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).unwrap().id
}

/// Where the player stands: x, level, z.
fn here(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn life(engine: &Engine, client: &HarnessClient) -> i32 {
    let p = engine.harness_player(client.pid).unwrap();
    (p.vars.get(1240).as_int() >> 1) & 0x7FFF
}

/// Enough life for several cave-ins.
fn set_life(engine: &mut Engine, client: &HarnessClient, life: i32) {
    let p = engine.harness_player_mut(client.pid).unwrap();
    let old = p.vars.get(1240).as_int();
    p.vars
        .set(1240, VarValue::Int((old & !(0x7FFF << 1)) | (life << 1)));
}

fn clear_inv(engine: &mut Engine, client: &HarnessClient) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .clear();
}

/// The instance's south-west corner: it is a whole 64x64 square.
fn origin(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let (x, _, z) = here(engine, client);
    assert!(x > 6400, "in a tunnel instance: {x} {z}");
    (x & !63, z & !63)
}

/// Through the city's crack into the player's own tunnels.
fn enter(engine: &mut Engine, client: &mut HarnessClient) -> (u16, u16) {
    let crack = loc_id(engine, "dillo_tzhaar_wall_crack_tunnel_1_entrance");
    engine.harness_telejump(client.pid, CRACK.0, 0, CRACK.1 + 1);
    settle(engine, client, 3);
    client.op_loc(1, CRACK.0, CRACK.1, crack);
    settle(engine, client, 8);
    origin(engine, client)
}

/// (level, x, z, loc, takes a stone pillar) in square 32_88: the cave-ins the map places.
const SPOTS: [(u8, u16, u16, &str, bool); 24] = [
    (0, 29, 41, "dillo_wall_cave_in_light", false),
    (0, 18, 26, "dillo_wall_cave_in_medium", false),
    (0, 35, 18, "dillo_wall_cave_in_severe", true),
    (0, 41, 26, "dillo_wall_cave_in_severe", true),
    (0, 41, 19, "dillo_damage_light", false),
    (0, 26, 32, "dillo_damage_medium", true),
    (0, 28, 26, "dillo_damage_severe", true),
    (1, 32, 12, "dillo_wall_cave_in_medium", false),
    (1, 39, 39, "dillo_wall_cave_in_medium", false),
    (1, 25, 18, "dillo_wall_cave_in_severe", true),
    (1, 35, 18, "dillo_wall_cave_in_severe", true),
    (1, 36, 44, "dillo_wall_cave_in_severe", true),
    (1, 28, 27, "dillo_damage_light", false),
    (1, 23, 41, "dillo_damage_medium", true),
    (1, 24, 45, "dillo_damage_severe", true),
    (1, 36, 40, "dillo_damage_severe", true),
    (2, 7, 26, "dillo_wall_cave_in_severe", true),
    (2, 11, 17, "dillo_wall_cave_in_severe", true),
    (2, 20, 29, "dillo_wall_cave_in_severe", true),
    (2, 21, 8, "dillo_wall_cave_in_severe", true),
    (2, 23, 13, "dillo_wall_cave_in_severe", true),
    (2, 35, 18, "dillo_wall_cave_in_severe", true),
    (2, 11, 31, "dillo_damage_light", false),
    (2, 24, 21, "dillo_damage_severe", true),
];

/// Uses `obj` on spot `i` from each tile around it until the pack loses it.
fn use_on_spot(engine: &mut Engine, client: &mut HarnessClient, o: (u16, u16), i: usize, obj: &str) {
    let (level, lx, lz, name, _) = SPOTS[i];
    let (x, z) = (o.0 + lx, o.1 + lz);
    let loc = loc_id(engine, name);
    let item = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
        let (sx, sz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(sx, sz, level, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, sx, level, sz);
        settle(engine, client, 2);
        clear_inv(engine, client);
        let count = if obj == "dillo_treated_oak_plank" { 2 } else { 1 };
        for slot in 0..count {
            give(engine, client, slot, obj);
        }
        client.op_loc_t(x, z, loc, rs_test::names::BACKPACK, 0, item);
        settle(engine, client, 6);
        if have(engine, client, obj) < i64::from(count) {
            return;
        }
    }
    panic!("spot {i} ({name} {level} {lx},{lz}) takes {obj}");
}

fn repair(engine: &mut Engine, client: &mut HarnessClient, o: (u16, u16), spots: std::ops::Range<usize>) {
    for i in spots {
        let obj = if SPOTS[i].4 {
            "dillo_stone_pillar"
        } else {
            "dillo_treated_oak_plank"
        };
        let before = life(engine, client);
        use_on_spot(engine, client, o, i, obj);
        assert_eq!(life(engine, client), before, "spot {i} repaired safely");
    }
}

/// Ops the loc at local (x, z), standing on local `from` first.
fn op_local(
    engine: &mut Engine,
    client: &mut HarnessClient,
    o: (u16, u16),
    level: u8,
    from: (u16, u16),
    at: (u16, u16),
    name: &str,
) {
    let loc = loc_id(engine, name);
    engine.harness_telejump(client.pid, o.0 + from.0, level, o.1 + from.1);
    settle(engine, client, 2);
    client.op_loc(1, o.0 + at.0, o.1 + at.1, loc);
    settle(engine, client, 10);
}

fn tunneller(engine: &mut Engine) -> HarnessClient {
    let (client, _) = visitor(engine, "tzhaar_ket_grol", 50);
    give(engine, &client, 27, "bronze_pickaxe");
    client
}

#[test]
fn the_crack_leads_into_the_tunnels_and_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = tunneller(engine);
        let o = enter(engine, &mut client);
        let crack = "dillo_tzhaar_wall_crack_tunnel_1_entrance";
        op_local(engine, &mut client, o, 0, (30, 42), (30, 43), crack);
        let (x, _, z) = here(engine, &client);
        assert!(x < 6400 && (2510..2516).contains(&x), "back in the city: {x} {z}");
        no_errors(engine);
    });
}

#[test]
fn all_three_tunnels_are_repaired_and_mined_through() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = tunneller(engine);
        let o = enter(engine, &mut client);
        let at = |x: u16, level: u8, z: u16| (o.0 + x, level, o.1 + z);
        let exit = |n: u8| format!("dillo_tzhaar_wall_crack_tunnel_{n}_exit2");
        let clear = |n: u8| format!("dillo_tzhaar_wall_crack_tunnel_{n}_exit2_clear");

        repair(engine, &mut client, o, 0..7);
        clear_inv(engine, &client);
        give(engine, &client, 27, "bronze_pickaxe");
        op_local(engine, &mut client, o, 0, (46, 30), (47, 29), &exit(1));
        assert_eq!(stage(engine, &client), 50);
        op_local(engine, &mut client, o, 0, (46, 30), (47, 29), &clear(1));
        assert_eq!(here(engine, &client), at(16, 1, 31));
        // And back again.
        let back = "dillo_tzhaar_wall_crack_tunnel_2_entrance2";
        op_local(engine, &mut client, o, 1, (16, 31), (14, 30), back);
        assert_eq!(here(engine, &client), at(46, 0, 30));

        repair(engine, &mut client, o, 7..16);
        clear_inv(engine, &client);
        give(engine, &client, 27, "bronze_pickaxe");
        op_local(engine, &mut client, o, 1, (28, 49), (27, 50), &exit(2));
        assert_eq!(stage(engine, &client), 50);
        op_local(engine, &mut client, o, 1, (28, 49), (27, 50), &clear(2));
        assert_eq!(here(engine, &client), at(43, 2, 17));

        repair(engine, &mut client, o, 16..24);
        clear_inv(engine, &client);
        give(engine, &client, 27, "bronze_pickaxe");
        op_local(engine, &mut client, o, 2, (9, 46), (7, 45), &exit(3));
        assert_eq!(stage(engine, &client), 55);
        op_local(engine, &mut client, o, 2, (9, 46), (7, 45), &clear(3));
        assert_eq!(here(engine, &client), (2520, 0, 5200), "with the captives");

        // Their side's cave entrance leads back to the third tunnel.
        let cave = loc_id(engine, "loc_31278");
        client.op_loc(1, 2521, 5199, cave);
        settle(engine, &mut client, 8);
        let o = origin(engine, &client);
        assert_eq!(here(engine, &client), (o.0 + 9, 2, o.1 + 46));
        no_errors(engine);
    });
}

#[test]
fn the_wrong_material_and_an_early_mine_through_hurt() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = tunneller(engine);
        let o = enter(engine, &mut client);
        set_life(engine, &client, 500);
        let full = life(engine, &client);
        // Spot 2 is severe: planks fall apart on the player.
        use_on_spot(engine, &mut client, o, 2, "dillo_treated_oak_plank");
        let hurt = full - life(engine, &client);
        assert!((40..=130).contains(&hurt), "{hurt}");
        let before = life(engine, &client);
        give(engine, &client, 27, "bronze_pickaxe");
        let exit = "dillo_tzhaar_wall_crack_tunnel_1_exit2";
        op_local(engine, &mut client, o, 0, (46, 30), (47, 29), exit);
        assert!(life(engine, &client) < before, "the cave falls in");
        assert_eq!(stage(engine, &client), 50);
        no_errors(engine);
    });
}

#[test]
fn a_pillar_can_be_pushed_over_and_repairs_are_kept() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = tunneller(engine);
        let o = enter(engine, &mut client);
        repair(engine, &mut client, o, 2..3);
        // Spot 2's pillar stands between the wall's two halves.
        let pillar = "dillo_pillar_support";
        let id = loc_id(engine, pillar);
        let (px, pz) = (o.0 + 35, o.1 + 19);
        assert!(engine.zones.loc_at(px, 0, pz, id).is_some(), "a pillar");

        // Out and in again: the pillar is still there.
        let crack = "dillo_tzhaar_wall_crack_tunnel_1_entrance";
        op_local(engine, &mut client, o, 0, (30, 42), (30, 43), crack);
        let o = enter(engine, &mut client);
        let (px, pz) = (o.0 + 35, o.1 + 19);
        assert!(engine.zones.loc_at(px, 0, pz, id).is_some(), "still there");

        let strength = engine.harness_player(client.pid).unwrap().stats.xp[2];
        for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)] {
            let (sx, sz) = (px.wrapping_add_signed(dx), pz.wrapping_add_signed(dz));
            if rsmod::is_flagged(sx, sz, 0, 0x100 | 0x200000) {
                continue;
            }
            engine.harness_telejump(client.pid, sx, 0, sz);
            settle(engine, &mut client, 2);
            client.op_loc(1, px, pz, id);
            settle(engine, &mut client, 6);
            break;
        }
        assert!(engine.zones.loc_at(px, 0, pz, id).is_none(), "pushed over");
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[2] - strength;
        assert_eq!(gained, 300, "30 Strength xp");
        no_errors(engine);
    });
}

// ---- Part 5: the captives, the boss, the finish and the post-quest mine ----

/// The rubble to the bank, the captives' side and the city's.
const RUBBLE_IN: (u16, u16) = (2508, 5191);
const RUBBLE_OUT: (u16, u16) = (2509, 5181);
/// The beast's cave: the captives' side, and the way out.
const CAVE_IN: (u16, u16) = (2508, 5215);
const CAVE_OUT: (u16, u16) = (2524, 5228);

/// A click on the loc at `at` from (x, z), then the pages it opens.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    from: (u16, u16),
    at: (u16, u16),
    loc: &str,
    choices: &[&str],
) -> Conversation {
    let id = loc_id(engine, loc);
    engine.harness_telejump(client.pid, from.0, 0, from.1);
    settle(engine, client, 3);
    client.op_loc(1, at.0, at.1, id);
    for _ in 0..6 {
        engine.tick();
    }
    // A click that opens nothing runs converse to its limit: keep it under the
    // engine's 100-tick no-response logout.
    client.send(ClientProt::NoTimeout, &[]);
    let t = converse(engine, client, choices, 60);
    settle(engine, client, 4);
    t
}

#[test]
fn the_rubble_is_mined_through_to_the_bank() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "dillo_tzhaar_hur_captive1", 55);
        // No pickaxe: nothing happens.
        click(engine, &mut client, (2509, 5193), RUBBLE_IN, "loc_31277", &[]);
        assert_eq!(stage(engine, &client), 55);
        give(engine, &client, 27, "bronze_pickaxe");
        click(engine, &mut client, (2509, 5193), RUBBLE_IN, "loc_31277", &[]);
        assert_eq!(stage(engine, &client), 57);
        // Through, and back.
        click(engine, &mut client, (2509, 5193), RUBBLE_IN, "loc_31277", &[]);
        assert_eq!(here(engine, &client), (2510, 0, 5180), "the city side");
        click(engine, &mut client, (2510, 5180), RUBBLE_OUT, "loc_31276", &[]);
        assert_eq!(here(engine, &client), (2509, 0, 5193), "the captives' side");
        no_errors(engine);
    });
}

#[test]
fn a_captive_says_where_the_beast_went() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for name in [
            "dillo_tzhaar_hur_captive1",
            "dillo_tzhaar_hur_captive2",
            "dillo_tzhaar_hur_captive3",
        ] {
            let (mut client, nid) = visitor(engine, name, 55);
            let t = talk(engine, &mut client, nid, &["Have you seen a big armadillo?"]);
            assert!(t.said("small cave just north"), "{name}: {:?}", t.texts);
        }
        no_errors(engine);
    });
}

fn boss_ids(engine: &Engine) -> [TypeId; 2] {
    ["toktz_ket_dill", "dillo_armadillo_cracked_armour"]
        .map(|n| engine.cache.npcs.get_by_debugname(n).unwrap().id)
}

/// The beast in its cave: (nid, npc id).
fn beast(engine: &Engine) -> Option<(Nid, TypeId)> {
    let ids = boss_ids(engine);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| ids.contains(&n.npc.uid.id()))
        .map(|n| (n.npc.uid.nid(), n.npc.uid.id()))
}

fn boss_hitpoints(engine: &Engine) -> i32 {
    let ids = boss_ids(engine);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| ids.contains(&n.npc.uid.id()))
        .map(|n| i32::from(n.npc.stats.levels[NpcStat::Hitpoints as usize]))
        .unwrap_or(0)
}

#[test]
fn the_cave_asks_before_it_lets_the_player_in() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "dillo_tzhaar_hur_captive1", 55);
        set_life(engine, &client, 990);
        let t = click(engine, &mut client, (2509, 5214), CAVE_IN, "cave_entrance_31292", &["No."]);
        assert!(t.said("big creature moving around"), "{:?}", t.texts);
        assert_eq!(here(engine, &client), (2509, 0, 5214));
        assert!(beast(engine).is_none());
        click(engine, &mut client, (2509, 5214), CAVE_IN, "cave_entrance_31292", &["Yes."]);
        assert_eq!(here(engine, &client), (2525, 0, 5230), "in the cave");
        let (_, id) = beast(engine).expect("the TokTz-Ket-Dill");
        assert_eq!(id, boss_ids(engine)[0], "its shell is whole");
        // The beast is at the player all along.
        set_life(engine, &client, 990);
        let t = click(engine, &mut client, (2525, 5230), CAVE_OUT, "cave_entrance_31292", &[]);
        assert_eq!(
            here(engine, &client),
            (2509, 0, 5214),
            "out again, with {} life: {:?} {:?}",
            life(engine, &client),
            t.messages,
            t.texts
        );
        no_errors(engine);
    });
}

/// Wields `obj` through the backpack, so the combat stats are worked out again.
fn wield(engine: &mut Engine, client: &mut HarnessClient, obj: &str) {
    let o = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    give(engine, client, 0, obj);
    client.if_button(2, BACKPACK, 0, o);
    engine.tick();
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let p = engine.harness_player(client.pid).unwrap();
    assert!(p.invs.get(&worn).unwrap().has_at(3, o), "{obj} is wielded");
}

/// Picks an attack style on the combat tab: button1 is Spike, button3 Smash.
fn set_style(engine: &mut Engine, client: &mut HarnessClient, button: u8) {
    client.if_button(
        1,
        com(&format!("combat_side:button{button}")),
        0xFFFF,
        TypeId::NULL,
    );
    engine.tick();
}

/// Attacks the beast for up to `ticks`, the player kept alive, until `done`.
fn fight(
    engine: &mut Engine,
    client: &mut HarnessClient,
    ticks: usize,
    done: impl Fn(&Engine) -> bool,
) {
    for tick in 0..ticks {
        if done(engine) {
            return;
        }
        set_life(engine, client, 990);
        if tick % 8 == 0 {
            if let Some((nid, _)) = beast(engine) {
                client.op_npc(2, nid);
            }
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        client.packets();
    }
}

#[test]
fn the_shell_is_broken_with_a_pickaxe_and_the_beast_dies_to_crushing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "dillo_tzhaar_hur_captive1", 55);
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            for i in [0, 1, 2, 3] {
                p.stats.levels[i] = 99;
                p.stats.base_levels[i] = 99;
            }
        }
        set_life(engine, &client, 990);
        click(engine, &mut client, (2509, 5214), CAVE_IN, "cave_entrance_31292", &["Yes."]);
        let [whole, cracked] = boss_ids(engine);
        let full = boss_hitpoints(engine);
        assert!(full > 0);

        // A crush weapon does nothing to the whole shell.
        wield(engine, &mut client, "rune_pickaxe");
        set_style(engine, &mut client, 3);
        fight(engine, &mut client, 60, |_| false);
        assert_eq!(beast(engine).unwrap().1, whole);
        assert_eq!(boss_hitpoints(engine), full);

        // The spike breaks it, without hurting.
        set_style(engine, &mut client, 1);
        fight(engine, &mut client, 600, |e| beast(e).unwrap().1 == cracked);
        assert_eq!(beast(engine).unwrap().1, cracked, "the shell breaks");
        let full = boss_hitpoints(engine);

        // Stabbing does nothing now.
        fight(engine, &mut client, 60, |_| false);
        assert_eq!(boss_hitpoints(engine), full);

        // Crushing kills it.
        set_style(engine, &mut client, 3);
        // The fewest hitpoints seen and the ticks taken: a beast that despawns
        // is gone too, so a failure below has to tell it from a kill.
        let seen = std::cell::Cell::new((full, 0));
        fight(engine, &mut client, 3000, |e| {
            let (low, ticks) = seen.get();
            let gone = beast(e).is_none();
            let now = if gone { low } else { low.min(boss_hitpoints(e)) };
            seen.set((now, ticks + 1));
            gone
        });
        assert!(beast(engine).is_none(), "dead: {}", boss_hitpoints(engine));
        for _ in 0..5 {
            engine.tick();
        }
        let (low, ticks) = seen.get();
        assert_eq!(
            stage(engine, &client),
            60,
            "lowest hitpoints {low} of {full} after {ticks} ticks"
        );
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        for (obj, count) in [("tzhaar_token", 1000), ("big_bones", 1)] {
            let o = engine.cache.objs.get_by_debugname(obj).unwrap().id;
            let found = (2520..2536)
                .flat_map(|x| (5228..5242).map(move |z| (x, z)))
                .find_map(|(x, z)| engine.zones.obj_at(x, 0, z, o, Some(me)))
                .unwrap_or_else(|| panic!("{obj} on the ground"));
            assert_eq!(found.count(), count, "{obj}");
        }
        no_errors(engine);
    });
}

#[test]
fn the_report_finishes_the_quest_and_pays_the_rewards() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "tzhaar_xil_tog", 60);
        let qp = engine.cache.varps.get_by_debugname("qp").unwrap().id;
        let points = |e: &Engine, c: &HarnessClient| {
            e.harness_player(c.pid).unwrap().vars.get(qp.g2()).as_int()
        };
        let before = engine.harness_player(client.pid).unwrap().stats.xp;
        let had = points(engine, &client);
        let t = talk(engine, &mut client, nid, &[]);
        assert!(t.said("Are tunnels fixed"), "{:?}", t.texts);
        assert!(t.said("Yes, very impressive."), "{:?}", t.texts);
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 63);
        assert_eq!(points(engine, &client), had + 1, "1 quest point");
        let after = engine.harness_player(client.pid).unwrap().stats.xp;
        for (i, gain) in [(0, 50000), (2, 50000), (12, 100000), (14, 150000), (22, 200000)] {
            assert_eq!(after[i] - before[i], gain, "stat {i}");
        }
        no_errors(engine);
    });
}

#[test]
fn the_mine_behind_the_captives_has_its_rocks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let cat = engine
            .cache
            .categories
            .get_by_debugname("mining_rock_normal")
            .unwrap()
            .id;
        for n in [31167, 31168, 31169, 31170, 31173, 31174] {
            let rock = engine
                .cache
                .locs
                .get_by_debugname(&format!("rocks_{n}"))
                .unwrap();
            assert_eq!(rock.category, Some(cat), "rocks_{n}");
        }
        no_errors(engine);
    });
}

#[test]
fn the_tzhaar_mine_has_a_way_in_and_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "tzhaar_ket_rok", 30);
        let cave = "cave_entrance_31292";
        click(engine, &mut client, (2527, 5180), (2526, 5181), cave, &[]);
        let (x, _, z) = here(engine, &client);
        assert!((2540..2546).contains(&x) && (5188..5194).contains(&z), "in the mine: {x} {z}");
        click(engine, &mut client, (x, z), (2542, 5190), cave, &[]);
        let (x, _, z) = here(engine, &client);
        assert!((2524..2529).contains(&x) && (5179..5184).contains(&z), "out: {x} {z}");
        no_errors(engine);
    });
}

// Part 6, the ThreeTokKul Opera after the quest.

/// The theatre in l37_81, where the play npcs stand.
fn in_theatre(engine: &Engine, client: &HarnessClient) -> bool {
    let (x, level, z) = here(engine, client);
    level == 0 && (2390..=2413).contains(&x) && (5200..=5224).contains(&z)
}

#[test]
fn brekt_shows_his_opera_after_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, BREKT, 63);
        let from = here(engine, &client);

        let t = talk(
            engine,
            &mut client,
            nid,
            &["How is the play coming along?", "Not right now."],
        );
        assert!(t.said("Just come talk to me again"), "{:?}", t.texts);
        assert_eq!(here(engine, &client), from);

        let nid = beside(engine, &mut client, BREKT);
        let from = here(engine, &client);
        let t = talk(
            engine,
            &mut client,
            nid,
            &["How is the play coming along?", "Yeah, I'd love to."],
        );
        for line in [
            "exclusive preview of ThreeTokKul Opera",
            "Tremble in my presence, JalYt!",
            "There are not enough TzHaar-Hur in this play!",
        ] {
            assert!(t.said(line), "{line}: {:?}", t.texts);
        }
        // The fade back leaves a few ticks with no box open.
        let after = converse(engine, &mut client, &[], 40);
        for line in ["So what do you think", "Goodbye"] {
            assert!(after.said(line), "{line}: {:?}", after.texts);
        }
        settle(engine, &mut client, 5);
        assert_eq!(here(engine, &client), from, "back where they asked");
        assert_eq!(stage(engine, &client), 63);
        no_errors(engine);
    });
}

#[test]
fn walking_out_of_the_opera_brings_the_player_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, BREKT, 63);
        let from = here(engine, &client);
        talk_to(&mut client, nid);
        converse_to(
            engine,
            &mut client,
            &["How is the play coming along?", "Yeah, I'd love to."],
            Some("Tremble in my presence"),
            100,
        );
        assert!(in_theatre(engine, &client), "{:?}", here(engine, &client));
        client.move_gameclick(2399, 5209);
        settle(engine, &mut client, 6);
        assert_eq!(here(engine, &client), from, "back where they asked");
        no_errors(engine);
    });
}
