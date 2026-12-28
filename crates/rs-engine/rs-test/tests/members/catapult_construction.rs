//! Catapult Construction at 647 (`quests/quest_catapult_construction`): the Tyras Camp catapult.
//! Dialogue is the wiki's `Transcript:Catapult Construction`; stages are `catcon_main`, bits 0-5
//! of varp `catcon_1`.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;
const FLETCHING: usize = 9;
const CONSTRUCTION: usize = 22;
const QUEST_INTRO_YES: i32 = (178 << 16) | 73;
const REPAIR_COMPLETED_CLOSE: i32 = (681 << 16) | 112;

fn varp_raw(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `catcon_main`: bits 0-5 of `catcon_1`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp_raw(engine, client, "catcon_1") & 0x3f
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "catcon_1");
    let player = engine.harness_player_mut(client.pid).unwrap();
    let old = player.vars.get(v.g2()).as_int();
    player
        .vars
        .set(v.g2(), VarValue::Int((old & !0x3f) | stage));
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn skills(engine: &mut Engine, client: &HarnessClient, construction: u16, fletching: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[CONSTRUCTION] = construction;
    player.stats.levels[CONSTRUCTION] = construction;
    player.stats.base_levels[FLETCHING] = fletching;
    player.stats.levels[FLETCHING] = fletching;
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

#[allow(dead_code)]
fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    assert!(
        walkable(x, level, z),
        "({x}, {z}) on level {level} is walkable"
    );
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16, u8)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .collect()
}

/// Talks to an npc that wanders or stands in a cell: from each walkable tile near it in turn,
/// until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let mut last = Conversation::default();
    for attempt in 0..12usize {
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| {
                [
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, -r),
                    (r, -r),
                    (-r, r),
                ]
            })
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        // A short look first: a talk that never starts must not idle the client out. The
        // first box's lines are kept for what the talk said.
        let mut first: Vec<String> = Vec::new();
        let mut chat: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            chat.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
            if !first.is_empty() {
                break;
            }
        }
        last = Conversation::default();
        last.messages = chat;
        if !first.is_empty() {
            // With no choices to make, one tick at a time, so the talk stops the moment the
            // quest window opens: the window waits on its buttons, and idling beside it is not
            // the player's click.
            let mut more = Conversation::default();
            if choices.is_empty() {
                let mut quiet = 0;
                for _ in 0..300 {
                    if is_open(engine, client, 178) {
                        break;
                    }
                    let step = converse(engine, client, &[], 1);
                    quiet = if step.texts.is_empty() && step.messages.is_empty() {
                        quiet + 1
                    } else {
                        0
                    };
                    if quiet >= 6 {
                        break;
                    }
                    more.unanswered = step.unanswered;
                    more.texts.extend(step.texts);
                    more.messages.extend(step.messages);
                    if more.unanswered.is_some() {
                        break;
                    }
                }
            } else {
                more = converse(engine, client, choices, 300);
            }
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            first.extend(more.texts);
            last.texts = first;
            last.messages.extend(more.messages);
            return last;
        }
    }
    panic!("{npc} was never reached: {:?}", last.messages);
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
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

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line) || t.messages.iter().any(|m| m.contains(line)),
            "289 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn set_slot(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str, n: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get(inv).unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, n);
}

fn worn_total(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("worn").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn is_open(engine: &Engine, client: &HarnessClient, iface: u16) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface)
}

/// Holds a reward of `name` after the quest's end.
fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

#[test]
fn the_guard_starts_the_quest_and_sends_the_player_to_the_general() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_start", 0);
        let first = talk_near(engine, &mut client, "regicide_tyras_lazy_guard", &[]);
        says(
            &first,
            &["Oh, 'ello again. Thanks for that roast rabbit, filled me up a treat, that did."],
        );
        assert!(is_open(engine, &client, 178), "the quest window opens");
        {
            let p = engine.harness_player(client.pid).unwrap();
            assert!(
                p.resume_buttons.as_ref().is_some_and(|b| b.contains(&QUEST_INTRO_YES.into())),
                "Yes is a resume button: {:?}, script {}",
                p.resume_buttons,
                p.state.active_script.is_some()
            );
        }
        client.if_button(1, QUEST_INTRO_YES, 0xFFFF, TypeId::NULL);
        let rest = converse(
            engine,
            &mut client,
            &[
                "I guess you're going to get fired",
                "What do you suggest?",
                "Alright, I'll go and speak",
            ],
            400,
        );
        says(&rest, &["He's inside the camp, towards the back."]);
        assert_eq!(stage(engine, &client), 5);
        no_errors(engine);
    });
}

#[test]
fn the_general_gives_the_letter() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_hining", 5);
        let t = talk_near(
            engine,
            &mut client,
            "regicide_general_hining",
            &[
                "So, the Tyras Camp catapult is broken?",
                "Perhaps I can help to repair it?",
                "General, I believe I can be of service to you.",
            ],
        );
        says(
            &t,
            &["A letter has arrived for the engineer.", "And be sure to move with urgency"],
        );
        assert_eq!(stage(engine, &client), 10);
        assert_eq!(held(engine, &client, "catcon_letter"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_engineer_takes_the_letter_and_gives_the_schematics() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_engineer", 10);
        give(engine, &client, 0, "catcon_letter");
        let t = talk_near(
            engine,
            &mut client,
            "catcon_catapult_engineer",
            &[
                "General Hining asked me to find you.",
                "I'm quite an experienced carpenter.",
            ],
        );
        says(
            &t,
            &[
                "Thank you, it's probably from the chief catapult engineer.",
                "Here's a copy of the catapult schematics. I hope you have better luck than me.",
            ],
        );
        assert_eq!(held(engine, &client, "catcon_letter"), 0);
        assert_eq!(held(engine, &client, "catcon_catapult_plans"), 1);
        assert_eq!(stage(engine, &client), 20);
        no_errors(engine);
    });
}

#[test]
fn rolad_sends_the_player_to_port_sarim() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_rolad", 20);
        let t = talk_near(
            engine,
            &mut client,
            "dwarfrock_rolad",
            &["Can I have the metal parts for the Tyras Camp catapult please?"],
        );
        says(&t, &["Thaki hasn't returned yet, perhaps something is holding him up."]);
        assert_eq!(stage(engine, &client), 25);
        no_errors(engine);
    });
}

#[test]
fn thaki_refuses_a_landlubber_and_hands_the_parts_to_a_sailor() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_thaki", 25);
        let refused = talk_near(
            engine,
            &mut client,
            "catcon_npc_delivery_dwarf",
            &["You're right, I'm not a sailor."],
        );
        says(&refused, &["You ain't no sailor! Comin' in here trying to trick me!"]);
        assert_eq!(stage(engine, &client), 30);
        assert_eq!(held(engine, &client, "catcon_metal_parts"), 0);

        // Search the sleeping sailor for the hat, then wear it.
        let (nid, x, z, level) = npcs(engine, "catcon_sleeping_drunken_sailor")[0];
        let at = (x + 1, z);
        assert!(walkable(at.0, level, at.1));
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, &mut client, 2);
        client.op_npc(3, nid);
        for _ in 0..6 {
            engine.tick();
        }
        client.packets();
        assert_eq!(held(engine, &client, "catcon_sailor_hat"), 1);
        set_slot(engine, &client, "worn", 0, "catcon_sailor_hat", 1);

        let given = talk_near(engine, &mut client, "catcon_npc_delivery_dwarf", &[]);
        says(
            &given,
            &["Here's the special delivery, take good care of it, Rolad says."],
        );
        assert_eq!(held(engine, &client, "catcon_metal_parts"), 1);
        assert_eq!(worn_total(engine, &client, "catcon_sailor_hat"), 1);
        assert_eq!(stage(engine, &client), 35);
        no_errors(engine);
    });
}

#[test]
fn the_schematics_make_the_wooden_parts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_parts", 35);
        skills(engine, &client, 44, 42);
        give(engine, &client, 0, "catcon_catapult_plans");
        set_slot(engine, &client, "inv", 1, "plank_mahogany", 10);
        set_slot(engine, &client, "inv", 2, "nails_mithril", 90);
        set_slot(engine, &client, "inv", 3, "hammer", 1);
        set_slot(engine, &client, "inv", 4, "knife", 1);
        set_slot(engine, &client, "inv", 5, "poh_saw", 1);
        let plans = id(engine, "obj", "catcon_catapult_plans");
        client.if_button(1, BACKPACK, 0, plans);
        let t = converse(engine, &mut client, &["Make the repair parts"], 200);
        says(&t, &["You carefully make the wooden parts to repair the catapult."]);
        assert_eq!(held(engine, &client, "plank_mahogany"), 0);
        assert_eq!(held(engine, &client, "nails_mithril"), 0);
        for n in 1..=10 {
            assert_eq!(held(engine, &client, &format!("catcon_wooden_part_{n}")), 1);
        }
        no_errors(engine);
    });
}

#[test]
fn the_repair_puzzle_opens_and_its_solution_fixes_the_catapult() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_repair", 35);
        give(engine, &client, 0, "catcon_metal_parts");
        for n in 1..=10u16 {
            give(engine, &client, n, &format!("catcon_wooden_part_{n}"));
        }
        let t = talk_near(engine, &mut client, "regicide_tyras_lazy_guard", &[]);
        says(&t, &["Are ya ready to fix the catapult yet?"]);
        assert!(is_open(engine, &client, 681), "the repair puzzle opens");
        client.if_button(1, REPAIR_COMPLETED_CLOSE, 0xFFFF, TypeId::NULL);
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 40);
        assert_eq!(held(engine, &client, "catcon_metal_parts"), 0);
        assert!(!is_open(engine, &client, 681));
        no_errors(engine);
    });
}

#[test]
fn the_guard_pays_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_reward", 50);
        let build = xp(engine, &client, CONSTRUCTION);
        let fletch = xp(engine, &client, FLETCHING);
        let t = talk_near(engine, &mut client, "regicide_tyras_lazy_guard", &[]);
        says(
            &t,
            &["I don't have much to give as a reward, but here's some stuff I found around the camp."],
        );
        settle(engine, &mut client, 5);
        assert_eq!(held(engine, &client, "coins"), 2000);
        assert_eq!(held(engine, &client, "adamant_halberd"), 1);
        assert_eq!(held(engine, &client, "cert_plank_teak"), 30);
        assert!(xp(engine, &client, CONSTRUCTION) > build);
        assert!(xp(engine, &client, FLETCHING) > fletch);
        assert_eq!(stage(engine, &client), 60);
        no_errors(engine);
    });
}

#[test]
fn the_guard_wants_two_free_slots_for_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cc_nospace", 50);
        for slot in 0..27u16 {
            set_slot(engine, &client, "inv", slot, "logs", 1);
        }
        let t = talk_near(engine, &mut client, "regicide_tyras_lazy_guard", &[]);
        says(
            &t,
            &["Oh, ya don't have enough space in your inventory. Come and see me when ya have 2 more free spaces."],
        );
        assert_eq!(stage(engine, &client), 50);
        no_errors(engine);
    });
}
