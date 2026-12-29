//! Shadow of the Storm at 647 (`quests/quest_agrith`): Father Reen in Al Kharid starts it
//! (stage 10) for a player with 30 Crafting who has finished Demon Slayer and The Golem, and
//! Father Badden in Uzer takes it to stage 20 (2013 wiki Transcript, revision 9602138; the
//! requirements are the 2011 wiki's, revision 553061).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
const HITPOINTS: usize = 3;

fn set_bit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let bit = engine
        .cache
        .varpbits
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varbit {name}"));
    let (base, start, end) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let p = engine.harness_player_mut(client.pid).unwrap();
    let cur = p.vars.get(base).as_int() as u32;
    let mask = (u32::MAX >> (31 - (end - start))) << start;
    let next = (cur & !mask) | (((value as u32) << start) & mask);
    p.vars.set(base, VarValue::Int(next as i32));
}

fn get_bit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine
        .cache
        .varpbits
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varbit {name}"));
    let cur = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int() as u32;
    let mask = u32::MAX >> (31 - (bit.end_bit as u32 - bit.start_bit as u32));
    ((cur >> bit.start_bit) & mask) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn around(x: u16, level: u8, z: u16) -> Vec<(u16, u16)> {
    let mut tiles = Vec::new();
    for r in 1i16..=2 {
        for dx in -r..=r {
            for dz in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                let (tx, tz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if walkable(tx, level, tz) {
                    tiles.push((tx, tz));
                }
            }
        }
    }
    tiles
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    client
}

/// Talks to the spawned npc `name`, answering with `choices`, from each tile beside it in turn
/// until `done` holds. Returns whether it did.
fn talk_until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) -> bool {
    let want = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
    let (nid, level, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    for (sx, sz) in around(x, level, z) {
        engine.harness_telejump(client.pid, sx, level, sz);
        settle(engine, client, 3);
        talk_to(client, nid);
        converse(engine, client, choices, 40);
        settle(engine, client, 1);
        if engine.harness_player(client.pid).is_none() {
            panic!("player logged out");
        }
        if done(engine, client) {
            return true;
        }
    }
    false
}

fn qualify(engine: &mut Engine, client: &HarnessClient) {
    engine.harness_add_xp(client.pid, CRAFTING, 50_000_000);
    set_bit(engine, client, "demonslayer_main", 3);
    set_bit(engine, client, "golem_a", 10);
}

#[test]
fn reen_starts_and_badden_takes_it_to_stage_20() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_starter");
        qualify(engine, &client);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 0);
        let started = talk_until(engine, &mut client, "agrith_reen_alkharid", &[], |e, c| {
            get_bit(e, c, "agrith_quest") == 10
        });
        assert!(started, "Reen should start the quest at stage 10");
        // Badden stands at Uzer once the quest is begun.
        assert_eq!(get_bit(engine, &client, "agrith_badden_uzer"), 1);
        let talked = talk_until(
            engine,
            &mut client,
            "agrith_badden_uzer",
            &["So what do you want me to do?"],
            |e, c| get_bit(e, c, "agrith_quest") == 20,
        );
        assert!(talked, "Badden should take the quest to stage 20");
    });
}

#[test]
fn reen_does_not_start_it_without_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_unready");
        // 1 Crafting, Demon Slayer and The Golem unfinished.
        let started = talk_until(engine, &mut client, "agrith_reen_alkharid", &[], |e, c| {
            get_bit(e, c, "agrith_quest") == 10
        });
        assert!(!started);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 0);
    });
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn put(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str) {
    let o = obj_id(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn count(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> u32 {
    let o = obj_id(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

/// Worn slots: head, weapon, body, legs.
fn dress(engine: &mut Engine, client: &HarnessClient, weapon: &str) {
    put(engine, client, "worn", 0, "black_full_helm");
    put(engine, client, "worn", 3, weapon);
    put(engine, client, "worn", 4, "black_platebody");
    put(engine, client, "worn", 7, "black_platelegs");
}

fn in_lair(engine: &Engine, client: &HarnessClient) -> bool {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x() >> 6, c.z() >> 6) == (55, 77)
}

const DAVE_CHOICES: [&str; 2] = ["I want to join your group.", "I'm evil!"];

/// Black mushroom ink used on Silverlight dyes it, and on the desert shirt and robe.
#[test]
fn ink_dyes_silverlight_and_the_desert_clothes() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_dyer");
        for (n, (item, dyed)) in [
            ("silverlight", "agrith_silverlight_dyed"),
            ("desert_shirt", "agrith_desert_shirt_dyed"),
            ("desert_robe", "agrith_desert_robe_dyed"),
        ]
        .iter()
        .enumerate()
        {
            put(engine, &client, "inv", 0, "golem_ink");
            put(engine, &client, "inv", 1, item);
            client.if_button_t(
                BACKPACK,
                0,
                obj_id(engine, "golem_ink"),
                BACKPACK,
                1,
                obj_id(engine, item),
            );
            settle(engine, &mut client, 3);
            assert_eq!(
                count(engine, &client, "inv", dyed),
                1,
                "{item} dyed (round {n})"
            );
            assert_eq!(count(engine, &client, "inv", item), 0);
            assert_eq!(count(engine, &client, "inv", "golem_ink"), 0);
        }
    });
}

/// Evil Dave lets a player in black clothes with a dyed Silverlight through to Denath, who gives
/// the incantation in a random order and takes the player in (stage 30).
#[test]
fn dave_takes_an_evil_player_to_denath() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_infiltrator");
        set_bit(engine, &client, "agrith_quest", 20);
        dress(engine, &client, "agrith_silverlight_dyed");
        let joined = talk_until(
            engine,
            &mut client,
            "agrith_dave_at_portal",
            &DAVE_CHOICES,
            |e, c| get_bit(e, c, "agrith_quest") == 30,
        );
        assert!(joined, "Denath should accept the player at stage 30");
        assert!(
            in_lair(engine, &client),
            "Dave took the player into the lair"
        );
        let mut words: Vec<i32> = (1..=5)
            .map(|i| get_bit(engine, &client, &format!("agrith_incantation_{i}")))
            .collect();
        words.sort();
        assert_eq!(words, vec![1, 2, 3, 4, 5], "the five words in some order");
    });
}

/// With the plain Silverlight Dave says the player is not evil enough.
#[test]
fn dave_refuses_a_plain_silverlight() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_plain");
        set_bit(engine, &client, "agrith_quest", 20);
        dress(engine, &client, "silverlight");
        let joined = talk_until(
            engine,
            &mut client,
            "agrith_dave_at_portal",
            &DAVE_CHOICES,
            |e, c| get_bit(e, c, "agrith_quest") == 30,
        );
        assert!(!joined);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 20);
        assert!(!in_lair(engine, &client));
    });
}

/// Two black pieces are not enough even with the dyed Silverlight.
#[test]
fn dave_refuses_two_black_pieces() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_underdressed");
        set_bit(engine, &client, "agrith_quest", 20);
        dress(engine, &client, "agrith_silverlight_dyed");
        // Take off the helm and the platebody: two black pieces are left.
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.invs.get_mut(&worn).unwrap().delete_slot(0);
        p.invs.get_mut(&worn).unwrap().delete_slot(4);
        let joined = talk_until(
            engine,
            &mut client,
            "agrith_dave_at_portal",
            &DAVE_CHOICES,
            |e, c| get_bit(e, c, "agrith_quest") == 30,
        );
        assert!(!joined);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 20);
    });
}

// Part 3: the lair's people, the sigil, the golem, the kilns and the book.

const KILNS: [(&str, u16, u16); 4] = [
    ("agrith_kiln_1", 3456 + 11, 3072 + 51),
    ("agrith_kiln_2", 3456 + 22, 3072 + 10),
    ("agrith_kiln_3", 3456 + 16, 3072 + 20),
    ("agrith_kiln_4", 3456 + 44, 3072 + 12),
];

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

/// Jennifer gives the mould once.
#[test]
fn jennifer_gives_the_sigil_mould() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_moulder");
        set_bit(engine, &client, "agrith_quest", 30);
        let got = talk_until(
            engine,
            &mut client,
            "agrith_jennifer",
            &["Do you have the demonic sigil mould?"],
            |e, c| count(e, c, "inv", "agrith_sigil_mould") == 1,
        );
        assert!(got, "Jennifer should give the mould");
        // Asking again does not give a second.
        talk_until(
            engine,
            &mut client,
            "agrith_jennifer",
            &["Do you have the demonic sigil mould?"],
            |_, _| false,
        );
        assert_eq!(count(engine, &client, "inv", "agrith_sigil_mould"), 1);
    });
}

/// A silver bar and the mould at a furnace cast the sigil.
#[test]
fn a_silver_bar_and_the_mould_make_the_sigil() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_caster");
        set_bit(engine, &client, "agrith_quest", 30);
        // Lumbridge's furnace (loc 45310 at 3226,3256).
        let (loc, fx, fz) = (45310u16, 3226u16, 3256u16);
        let (sx, sz) = [(0, -1), (-1, 0), (0, 2), (2, 0), (-1, 1), (1, -1)]
            .into_iter()
            .map(|(dx, dz)| (fx.wrapping_add_signed(dx), fz.wrapping_add_signed(dz)))
            .find(|&(x, z)| walkable(x, 0, z))
            .expect("a walkable tile beside the furnace");
        let mut made = false;
        // The macro event may interrupt a cast: bounded retries.
        for _ in 0..6 {
            engine.harness_telejump(client.pid, sx, 0, sz);
            settle(engine, &mut client, 3);
            put(engine, &client, "inv", 0, "silver_bar");
            put(engine, &client, "inv", 1, "agrith_sigil_mould");
            let bar = obj_id(engine, "silver_bar");
            client.op_loc_t(fx, fz, TypeId::from_int(loc as i32), BACKPACK, 0, bar);
            settle(engine, &mut client, 6);
            assert!(
                engine
                    .harness_player(client.pid)
                    .unwrap()
                    .is_interface_open(438),
                "the silver casting should open"
            );
            client.if_button(1, (438 << 16) | 59, u16::MAX, TypeId::NULL);
            for _ in 0..8 {
                engine.tick();
            }
            if count(engine, &client, "inv", "agrith_sigil") == 1 {
                made = true;
                break;
            }
        }
        assert!(made, "the sigil should be cast");
        assert_eq!(count(engine, &client, "inv", "silver_bar"), 0);
    });
}

/// Matthew tells of Josef: stage 40, and Reen is not out yet.
#[test]
fn matthew_tells_of_josef_and_the_golem_of_the_kiln() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_listener");
        set_bit(engine, &client, "agrith_quest", 30);
        let told = talk_until(
            engine,
            &mut client,
            "agrith_matthew",
            &["Do you know what happened to Josef?"],
            |e, c| get_bit(e, c, "agrith_quest") == 40,
        );
        assert!(told, "Matthew's story should take the quest to 40");
        let heard = talk_until(
            engine,
            &mut client,
            "golem_golem",
            &["Did you see anything happen last night?"],
            |e, c| get_bit(e, c, "agrith_quest") == 60,
        );
        assert!(heard, "the golem's story should take the quest to 60");
        assert!(get_bit(engine, &client, "agrith_kiln") <= 3);
    });
}

/// Only the kiln the golem's story fixed holds the tome; Matthew then reads it (stage 70).
#[test]
fn the_right_kiln_holds_the_tome_and_matthew_reads_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for right in 0..4 {
            let mut client = login(engine, &format!("agrith_seeker{right}"));
            set_bit(engine, &client, "agrith_quest", 60);
            set_bit(engine, &client, "agrith_kiln", right);
            for (n, &(name, kx, kz)) in KILNS.iter().enumerate() {
                let loc = loc_id(engine, name);
                let (sx, sz) = around(kx, 0, kz)
                    .into_iter()
                    .next()
                    .expect("a walkable tile near the kiln");
                engine.harness_telejump(client.pid, sx, 0, sz);
                settle(engine, &mut client, 3);
                client.op_loc(1, kx, kz, loc);
                settle(engine, &mut client, 8);
                let books = count(engine, &client, "inv", "agrith_book");
                // The tome stays in the pack once found; the kilns before the right one give nothing.
                let held = u32::from(n as i32 >= right);
                assert_eq!(
                    books,
                    held,
                    "kiln {} with the tome in kiln {}",
                    n + 1,
                    right + 1
                );
            }
            assert_eq!(get_bit(engine, &client, "agrith_quest"), 60);
            if right == 0 {
                assert_eq!(
                    get_bit(engine, &client, "agrith_reen_uzer"),
                    1,
                    "Reen is out"
                );
                let read = talk_until(engine, &mut client, "agrith_matthew", &[], |e, c| {
                    get_bit(e, c, "agrith_quest") == 70
                });
                assert!(read, "Matthew reading the tome should take the quest to 70");
                assert_eq!(
                    count(engine, &client, "inv", "agrith_book"),
                    1,
                    "the tome is handed back"
                );
            }
        }
    });
}

/// The quest list's row for Shadow of the Storm (questlist.constant ^questlist_agrith).
const AGRITH_ROW: u16 = 97;

/// Opens the journal from the quest list and returns its text, with colour tags dropped.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.packets();
    client.if_button(1, com("questlist_v4:quests"), AGRITH_ROW, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    assert!(
        texts.iter().any(|(_, t)| t.contains("Shadow of the Storm")),
        "the journal opens with the quest's name: {texts:?}"
    );
    let first = com("questjournal_scroll:qj1") as u32;
    let mut lines: Vec<(u32, String)> = texts
        .into_iter()
        .filter(|(c, _)| *c >= first && *c < first + 60)
        .collect();
    lines.sort_by_key(|(c, _)| *c);
    let mut plain = String::new();
    for (_, raw) in lines {
        let mut tag = false;
        for ch in raw.chars() {
            match ch {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => plain.push(ch),
                _ => {}
            }
        }
        plain.push('\n');
    }
    plain
}

fn qp(engine: &Engine, client: &HarnessClient) -> i32 {
    let id = engine.cache.varps.get_by_debugname("qp").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

#[test]
fn journal_and_points() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_journal");
        let before = qp(engine, &client);
        let text = journal(engine, &mut client);
        assert_eq!(text.trim(), "", "no sourced wording before the quest");
        set_bit(engine, &client, "agrith_quest", 10);
        let text = journal(engine, &mut client);
        assert_eq!(text.trim(), "", "no sourced wording at stage 10");
        set_bit(engine, &client, "agrith_quest", 125);
        let text = journal(engine, &mut client);
        assert!(
            text.contains("QUEST COMPLETE"),
            "stage 125 is complete: {text:?}"
        );
        // The quest list is counted again at login: the finished quest is 1 quest point.
        let mut client = engine
            .harness_relog(client.pid, "agrith_journal")
            .expect("relog");
        settle(engine, &mut client, 10);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 125);
        assert_eq!(qp(engine, &client) - before, 1, "1 quest point");
    });
}

fn npc_present(engine: &Engine, name: &str) -> bool {
    let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .any(|n| n.npc.active && n.npc.uid.id() == want)
}

const WORDS: [&str; 5] = ["Caldar", "Nahudu", "Agrith-Naar", "Tarren", "Camerinthum"];
/// The incantation dealt to the test player: places 1-5 hold these words.
const ORDER: [i32; 5] = [3, 1, 5, 2, 4];

fn at_the_circle(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let mut client = login(engine, name);
    set_bit(engine, &client, "agrith_quest", stage);
    for (i, w) in ORDER.iter().enumerate() {
        set_bit(
            engine,
            &client,
            &format!("agrith_incantation_{}", i + 1),
            *w,
        );
    }
    put(engine, &client, "inv", 0, "agrith_sigil");
    engine.harness_telejump(client.pid, (55 << 6) + 31, 0, (77 << 6) + 46);
    settle(engine, &mut client, 3);
    client
}

fn chant(engine: &mut Engine, client: &mut HarnessClient, order: &[i32; 5]) {
    let sigil = obj_id(engine, "agrith_sigil");
    client.if_button(1, BACKPACK, 0, sigil);
    let words: Vec<&str> = order.iter().map(|w| WORDS[(*w - 1) as usize]).collect();
    converse(engine, client, &words, 120);
    // The cutscene pauses between boxes: talk on until it ends.
    converse(engine, client, &[], 30);
    settle(engine, client, 5);
}

/// Denath at the stage-70 end of the quest calls the player to the circle (stage 80).
#[test]
fn denath_calls_the_ritual_at_stage_70() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_caller");
        set_bit(engine, &client, "agrith_quest", 70);
        let called = talk_until(engine, &mut client, "agrith_denath", &["Okay."], |e, c| {
            get_bit(e, c, "agrith_quest") == 80
        });
        assert!(called, "Denath should call the ritual at stage 70");
    });
}

/// The right order at the circle: Denath is gone, his sigil lies on the floor, stage 90.
#[test]
fn the_right_incantation_ends_the_first_ritual() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_circle(engine, "agrith_chanter", 80);
        chant(engine, &mut client, &ORDER);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 90);
        assert!(!npc_present(engine, "agrith_denath"), "Denath vanished");
        assert!(!npc_present(engine, "agrith_eric"), "Eric left");
        assert!(!npc_present(engine, "agrith_tanya"), "Tanya left");
    });
}

/// A wrong order is refused and the player can try again.
#[test]
fn a_wrong_incantation_changes_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_circle(engine, "agrith_fumbler", 80);
        chant(engine, &mut client, &[1, 2, 3, 4, 5]);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 80);
        assert!(npc_present(engine, "agrith_denath"));
    });
}

/// Part 3: the gathering after the first ritual (stage 90 -> 100). 2013 wiki Transcript,
/// revision 9602138, "Gathering the Members"; the steps are the 2011 wiki's (revision 553061).
fn gatherer(engine: &mut Engine, name: &str, sigils: u32) -> HarnessClient {
    let client = login(engine, name);
    set_bit(engine, &client, "agrith_quest", 90);
    for slot in 0..sigils {
        put(engine, &client, "inv", slot as u16, "agrith_sigil");
    }
    client
}

/// Evil Dave, out in the passage, hands over Eric's sigil and goes back to the lair.
#[test]
fn evil_dave_gives_erics_sigil_and_returns() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "agrith_daver", 0);
        set_bit(engine, &client, "agrith_convinced_dave", 1);
        let done = talk_until(
            engine,
            &mut client,
            "agrith_dave_in_passage",
            &["You've got to get back to the throne room!"],
            |e, c| get_bit(e, c, "agrith_convinced_dave") == 3,
        );
        assert!(done, "Dave should walk back to the lair");
        assert_eq!(
            count(engine, &client, "inv", "agrith_sigil"),
            1,
            "Eric's sigil"
        );
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 100);
    });
}

/// Father Reen, given a sigil, walks to the lair.
#[test]
fn father_reen_takes_a_sigil_and_walks_to_the_lair() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "agrith_reener", 1);
        set_bit(engine, &client, "agrith_reen_uzer", 1);
        let done = talk_until(engine, &mut client, "agrith_reen_uzer", &[], |e, c| {
            get_bit(e, c, "agrith_reen_uzer") == 3
        });
        assert!(done, "Reen should arrive");
        assert_eq!(
            count(engine, &client, "inv", "agrith_sigil"),
            0,
            "the sigil went to Reen"
        );
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 100);
    });
}

/// Father Badden, given a sigil, walks to the lair.
#[test]
fn father_badden_takes_a_sigil_and_walks_to_the_lair() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "agrith_badder", 1);
        set_bit(engine, &client, "agrith_badden_uzer", 1);
        let done = talk_until(engine, &mut client, "agrith_badden_uzer", &[], |e, c| {
            get_bit(e, c, "agrith_badden_uzer") == 3
        });
        assert!(done, "Badden should arrive");
        assert_eq!(count(engine, &client, "inv", "agrith_sigil"), 0);
    });
}

/// Without a sigil to give, Reen stays where he is.
#[test]
fn father_reen_needs_a_sigil() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "agrith_nosigil", 0);
        set_bit(engine, &client, "agrith_reen_uzer", 1);
        let done = talk_until(engine, &mut client, "agrith_reen_uzer", &[], |e, c| {
            get_bit(e, c, "agrith_reen_uzer") == 3
        });
        assert!(!done);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 90);
    });
}

/// Out through the failing portal: the basement, Tanya's death and her sigil (2011 wiki, "take
/// her sigil").
#[test]
fn tanya_dies_as_the_player_comes_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_circle(engine, "agrith_leaver", 80);
        chant(engine, &mut client, &ORDER);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 90);
        let portal = engine
            .cache
            .locs
            .get_by_debugname("agrith_portal_closing")
            .unwrap()
            .id;
        // The portal stands at 31,19 of the lair's square.
        let (px, pz) = ((55u16 << 6) + 31, (77u16 << 6) + 19);
        let mut out = false;
        for (sx, sz) in around(px + 1, 0, pz + 1) {
            engine.harness_telejump(client.pid, sx, 0, sz);
            settle(engine, &mut client, 3);
            client.op_loc(1, px, pz, portal);
            settle(engine, &mut client, 8);
            if !in_lair(engine, &client) {
                out = true;
                break;
            }
        }
        assert!(out, "the portal leads out");
        assert_eq!(get_bit(engine, &client, "agrith_convinced_dave"), 1);
        let held = count(engine, &client, "inv", "agrith_sigil");
        let sigil = obj_id(engine, "agrith_sigil");
        client.op_obj(3, (42 << 6) + 31, (76 << 6) + 46, sigil);
        settle(engine, &mut client, 8);
        assert_eq!(
            count(engine, &client, "inv", "agrith_sigil"),
            held + 1,
            "Tanya's sigil"
        );
    });
}

/// The sandstorm hurts a player in Uzer who logged out and back in, not only one who has just
/// come out of the portal (2011 wiki, "you will occasionally take small amounts of damage").
#[test]
fn the_sandstorm_still_hurts_after_a_relog() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_stormy");
        set_bit(engine, &client, "agrith_quest", 100);
        engine.harness_add_xp(client.pid, HITPOINTS, 50_000_000);
        engine.harness_telejump(client.pid, (54 << 6) + 30, 0, (48 << 6) + 30);
        settle(engine, &mut client, 3);
        let mut client = engine
            .harness_relog(client.pid, "agrith_stormy")
            .expect("relog");
        settle(engine, &mut client, 3);
        life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
        let mut hurt = false;
        // A 1 in 4 hit every 5 ticks.
        for _ in 0..40 {
            client.send(ClientProt::NoTimeout, &[]);
            settle(engine, &mut client, 5);
            if life::get(engine, client.pid) < 990 {
                hurt = true;
                break;
            }
        }
        assert!(hurt, "the storm should hit");
    });
}

/// Everyone but the golem is in the lair and the player holds the last sigil.
fn three_gathered(engine: &mut Engine, name: &str) -> HarnessClient {
    let client = gatherer(engine, name, 1);
    set_bit(engine, &client, "agrith_quest", 100);
    set_bit(engine, &client, "agrith_convinced_dave", 3);
    set_bit(engine, &client, "agrith_reen_uzer", 3);
    set_bit(engine, &client, "agrith_badden_uzer", 3);
    client
}

fn golem_bit(engine: &Engine, client: &HarnessClient) -> i32 {
    get_bit(engine, client, "agrith_convinced_golem")
}

/// Uses the strange implement in `slot` on the golem, from each tile beside it in turn.
fn use_implement_on_golem(engine: &mut Engine, client: &mut HarnessClient) -> bool {
    let golem = engine
        .cache
        .npcs
        .get_by_debugname("golem_golem")
        .unwrap()
        .id;
    let (nid, level, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == golem)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("the golem is spawned");
    let key = obj_id(engine, "golem_golemkey");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let slot = (0..28)
        .find(|&s| {
            engine.harness_player(client.pid).unwrap().invs[&inv]
                .get(s)
                .is_some_and(|o| o.obj == key)
        })
        .expect("holds the implement");
    for (sx, sz) in around(x, level, z) {
        engine.harness_telejump(client.pid, sx, level, sz);
        settle(engine, client, 3);
        client.op_npc_t(nid, BACKPACK, slot, key);
        converse(engine, client, &[], 10);
        settle(engine, client, 1);
        if golem_bit(engine, client) == 1 {
            return true;
        }
    }
    false
}

/// The golem will not go through the portal until the instruction is taken out of its head
/// (2011 wiki, "programmed to never help summon demons").
#[test]
fn the_golem_refuses_until_reprogrammed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = three_gathered(engine, "agrith_golemno");
        talk_until(
            engine,
            &mut client,
            "golem_golem",
            &["I could just reprogram you again."],
            |_, _| false,
        );
        assert_eq!(golem_bit(engine, &client), 0);
        assert_eq!(count(engine, &client, "inv", "agrith_sigil"), 1);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 100);
    });
}

/// The strange implement from the basement, the scroll out, the sigil to the golem, then Matthew
/// gathers the circle (110) and the player says yes (120).
#[test]
fn the_golem_joins_and_matthew_gathers_the_circle() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = three_gathered(engine, "agrith_golemyes");
        let key = obj_id(engine, "golem_golemkey");
        let (kx, kz) = ((42u16 << 6) + 22, (76u16 << 6) + 45);
        for (sx, sz) in around(kx, 0, kz) {
            engine.harness_telejump(client.pid, sx, 0, sz);
            settle(engine, &mut client, 3);
            client.op_obj(3, kx, kz, key);
            settle(engine, &mut client, 6);
            if count(engine, &client, "inv", "golem_golemkey") == 1 {
                break;
            }
        }
        assert_eq!(count(engine, &client, "inv", "golem_golemkey"), 1);
        assert!(
            use_implement_on_golem(engine, &mut client),
            "scroll removed"
        );
        let joined = talk_until(engine, &mut client, "golem_golem", &[], |e, c| {
            golem_bit(e, c) == 2
        });
        assert!(joined, "the golem takes the sigil");
        assert_eq!(count(engine, &client, "inv", "agrith_sigil"), 0);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 110);

        talk_until(engine, &mut client, "agrith_matthew", &["No."], |_, _| {
            false
        });
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 110);
        let ready = talk_until(engine, &mut client, "agrith_matthew", &["Yes."], |e, c| {
            get_bit(e, c, "agrith_quest") == 120
        });
        assert!(ready, "the circle is ready");
    });
}

/// Whoever is won over last, the quest moves to 110.
#[test]
fn reen_as_the_last_one_completes_the_gathering() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = three_gathered(engine, "agrith_reenlast");
        set_bit(engine, &client, "agrith_reen_uzer", 1);
        set_bit(engine, &client, "agrith_convinced_golem", 2);
        let done = talk_until(engine, &mut client, "agrith_reen_uzer", &[], |e, c| {
            get_bit(e, c, "agrith_quest") == 110
        });
        assert!(done);
    });
}

/// The final ritual (stage 120): the incantation backwards.
const BACKWARDS: [i32; 5] = [4, 2, 5, 1, 3];

fn nid_of(engine: &Engine, name: &str) -> Option<rs_util::Nid> {
    let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.active && n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
}

/// Chants backwards at stage 120: the player and the Agrith Naar it called.
fn summon(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = at_the_circle(engine, name, 120);
    engine.harness_add_xp(client.pid, HITPOINTS, 50_000_000);
    chant(engine, &mut client, &BACKWARDS);
    client
}

/// Attacks Agrith Naar (held at 1 life point) until it is gone, the player kept alive.
fn slay(engine: &mut Engine, client: &mut HarnessClient, weapon: &str) {
    put(engine, client, "worn", 3, weapon);
    let nid = nid_of(engine, "agrith_naar").expect("Agrith Naar was called");
    let hp = rs_pack::types::NpcStat::Hitpoints as usize;
    for tick in 0..400 {
        if nid_of(engine, "agrith_naar").is_none() {
            break;
        }
        let Some(n) = engine.get_npc_mut(nid) else {
            break;
        };
        let c = n.npc.pathing.coord;
        let stats = &mut n.npc.stats.levels;
        stats[hp] = stats[hp].min(1);
        stats[rs_pack::types::NpcStat::Defence as usize] = 1;
        life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
        if tick % 6 == 0 {
            let near = [(-1i16, 0i16), (0, -1), (3, 0), (0, 3)]
                .into_iter()
                .map(|(dx, dz)| (c.x().wrapping_add_signed(dx), c.z().wrapping_add_signed(dz)))
                .find(|&(ax, az)| walkable(ax, 0, az));
            if let Some(at) = near {
                engine.harness_telejump(client.pid, at.0, 0, at.1);
            }
            client.op_npc(2, nid);
        }
        engine.tick();
        client.packets();
    }
    assert!(nid_of(engine, "agrith_naar").is_none(), "Agrith Naar dies");
    settle(engine, client, 10);
}

/// The player's own order (not backwards) calls nobody at stage 120.
#[test]
fn the_forward_incantation_calls_no_demon() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_circle(engine, "agrith_forward", 120);
        chant(engine, &mut client, &ORDER);
        assert!(!npc_present(engine, "agrith_naar"));
        assert!(npc_present(engine, "agrith_matthew"));
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 120);
    });
}

/// Backwards: Agrith Naar appears, kills Matthew, and a kill with Silverlight gives stage 124.
#[test]
fn silverlight_slays_agrith_naar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = summon(engine, "agrith_slayer");
        assert!(npc_present(engine, "agrith_naar"), "called");
        assert!(!npc_present(engine, "agrith_matthew"), "Matthew is dead");
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 120);
        slay(engine, &mut client, "silverlight");
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 124);
    });
}

/// A final blow without Silverlight equipped does not count.
#[test]
fn another_sword_does_not_end_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = summon(engine, "agrith_scimitar");
        slay(engine, &mut client, "rune_scimitar");
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 120);
    });
}

/// 2011 wiki: setting up a dwarf multicannon during the battle.
#[test]
fn no_cannon_against_agrith_naar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = summon(engine, "agrith_cannon");
        put(engine, &client, "inv", 1, "twpart1");
        settle(engine, &mut client, 2);
        let base = obj_id(engine, "twpart1");
        client.if_button(1, BACKPACK, 1, base);
        let said = converse(engine, &mut client, &[], 5);
        assert!(
            said.messages
                .iter()
                .any(|m| m.contains("Some kind of demonic magic prevents the cannon")),
            "{:?}",
            said.messages
        );
        assert_eq!(count(engine, &client, "inv", "twpart1"), 1);
    });
}

/// With Protect from Magic up, Agrith Naar comes in to use melee.
#[test]
fn protect_from_magic_brings_him_in() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = summon(engine, "agrith_protector");
        let nid = nid_of(engine, "agrith_naar").expect("called");
        set_bit(engine, &client, "varplayerbit_5954", 1);
        let c = engine.get_npc_mut(nid).unwrap().npc.pathing.coord;
        // Stand off him where the way between is clear for all three tiles of his width.
        let (x, z) = (i32::from(c.x()), i32::from(c.z()));
        let clear = |xs: std::ops::RangeInclusive<i32>, zs: std::ops::RangeInclusive<i32>| {
            xs.clone()
                .all(|x| zs.clone().all(|z| walkable(x as u16, 0, z as u16)))
        };
        let stand = [4, 3, 2]
            .into_iter()
            .flat_map(|d| {
                [
                    ((x + 1, z - d), clear(x..=x + 2, z - d..=z - 1)),
                    ((x + 1, z + 2 + d), clear(x..=x + 2, z + 3..=z + 2 + d)),
                    ((x - d, z + 1), clear(x - d..=x - 1, z..=z + 2)),
                    ((x + 2 + d, z + 1), clear(x + 3..=x + 2 + d, z..=z + 2)),
                ]
            })
            .find(|(_, clear)| *clear)
            .map(|(at, _)| at)
            .expect("an open side");
        engine.harness_telejump(client.pid, stand.0 as u16, 0, stand.1 as u16);
        // How far a player on `stand` is from his 3x3 footprint.
        let gap = |from: (i32, i32)| {
            let out = |d: i32| (-d).max(d - 2);
            out(stand.0 - from.0).max(out(stand.1 - from.1))
        };
        let before = gap((x, z));
        for _ in 0..30 {
            life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
            engine.tick();
        }
        client.packets();
        let c = engine.get_npc_mut(nid).unwrap().npc.pathing.coord;
        let p = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            (i32::from(p.x()), i32::from(p.z())),
            stand,
            "the player stood still"
        );
        // Naive pathing may leave him short of the player: he only has to come in.
        let after = gap((i32::from(c.x()), i32::from(c.z())));
        assert!(after < before, "he came in: npc {c:?}, player {p:?}");
    });
}

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const PRAYER: usize = 5;

/// `IF_BUTTON1` on a component with no obj or slot.
fn press(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    client.if_button(1, com(name), 0xFFFF, TypeId::NULL);
    settle(engine, client, 2);
}

/// Takes the weapon off from the worn tab and reads the dialogue that follows.
fn unequip_sword(engine: &mut Engine, client: &mut HarnessClient) -> rs_test::talk::Conversation {
    // No settle before converse: it reads the message's packets itself.
    client.if_button(1, com("wornitems:rhand"), 0xFFFF, TypeId::NULL);
    let said = converse(engine, client, &[], 10);
    settle(engine, client, 2);
    said
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

fn varp_named(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

/// Stage 124: Silverlight taken off shows the blood message and the skill screen; Attack gives
/// 10,000 experience, the sword is Darklight and the quest is complete with its point.
#[test]
fn unequipping_silverlight_gives_darklight_and_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_reward");
        set_bit(engine, &client, "agrith_quest", 124);
        let qp = varp_named(engine, &client, "qp");
        put(engine, &client, "worn", 3, "silverlight");
        let said = unequip_sword(engine, &mut client);
        assert!(
            said.said("Agrith-Naar's blood has fused with the blade"),
            "{:?}",
            said.messages
        );
        let before = xp(engine, &client, ATTACK);
        press(engine, &mut client, "interface_134:attack");
        press(engine, &mut client, "interface_134:confirm");
        settle(engine, &mut client, 3);
        assert_eq!(xp(engine, &client, ATTACK) - before, 100_000);
        assert_eq!(count(engine, &client, "inv", "darklight"), 1);
        assert_eq!(count(engine, &client, "inv", "silverlight"), 0);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 125);
        assert_eq!(varp_named(engine, &client, "qp"), qp + 1);
    });
}

/// 2011 wiki: dismissed, the message comes back on the next unequip. Prayer is not offered, and
/// the dyed sword counts too.
#[test]
fn the_reward_reshows_and_refuses_prayer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_again");
        set_bit(engine, &client, "agrith_quest", 124);
        put(engine, &client, "worn", 3, "agrith_silverlight_dyed");
        unequip_sword(engine, &mut client);
        let prayer = xp(engine, &client, PRAYER);
        press(engine, &mut client, "interface_134:prayer");
        press(engine, &mut client, "interface_134:confirm");
        assert_eq!(xp(engine, &client, PRAYER), prayer);
        assert_eq!(get_bit(engine, &client, "agrith_quest"), 124);
        // Walk away, put it on again and take it off.
        engine.harness_telejump(client.pid, 3222, 0, 3218);
        settle(engine, &mut client, 3);
        let dyed = obj_id(engine, "agrith_silverlight_dyed");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let slot = (0..28u16)
            .find(|&s| {
                let pack = engine
                    .harness_player(client.pid)
                    .unwrap()
                    .invs
                    .get(&inv)
                    .unwrap();
                pack.get(s).map(|i| i.obj) == Some(dyed)
            })
            .expect("the sword is in the pack");
        client.if_button(2, BACKPACK, slot, dyed);
        settle(engine, &mut client, 3);
        let said = unequip_sword(engine, &mut client);
        assert!(said.said("fused with the blade"), "{:?}", said.messages);
        let before = xp(engine, &client, DEFENCE);
        press(engine, &mut client, "interface_134:defence");
        press(engine, &mut client, "interface_134:confirm");
        settle(engine, &mut client, 3);
        assert_eq!(xp(engine, &client, DEFENCE) - before, 100_000);
        assert_eq!(count(engine, &client, "inv", "darklight"), 1);
    });
}

/// After the quest: the 2013 transcript's post-quest line, and the sigil still chants.
#[test]
fn after_the_quest_jennifer_and_the_sigil() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "agrith_after");
        set_bit(engine, &client, "agrith_quest", 125);
        engine.harness_telejump(client.pid, 3553, 0, 4974);
        settle(engine, &mut client, 5);
        let nid = nid_of(engine, "agrith_jennifer").expect("Jennifer stands in the throne room");
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[], 20);
        assert!(said.said("At least that's all over."), "{:?}", said.texts);
        put(engine, &client, "inv", 0, "agrith_sigil");
        let sigil = obj_id(engine, "agrith_sigil");
        client.if_button(1, BACKPACK, 0, sigil);
        let chant = converse(engine, &mut client, &["Caldar"; 5], 30);
        assert!(chant.said("Caldar..."), "{:?}", chant.messages);
    });
}

/// Darklight's special, Weaken: half the special energy, and the target's Defence drops.
#[test]
fn darklight_weakens() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = summon(engine, "agrith_weaken");
        put(engine, &client, "worn", 3, "darklight");
        settle(engine, &mut client, 2);
        let nid = nid_of(engine, "agrith_naar").expect("called");
        let def = rs_pack::types::NpcStat::Defence as usize;
        let start = engine.get_npc_mut(nid).unwrap().npc.stats.levels[def];
        let energy = engine.cache.varps.get_by_debugname("sa_energy").unwrap().id;
        let mut spent = false;
        let mut weakened = false;
        for tick in 0..600 {
            life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
            if tick % 12 == 0 {
                engine
                    .harness_player_mut(client.pid)
                    .unwrap()
                    .vars
                    .set(energy.g2(), VarValue::Int(1000));
                press(engine, &mut client, "combat_side:sp_attack_button");
                client.op_npc(2, nid);
            }
            engine.tick();
            client.packets();
            spent |= varp_named(engine, &client, "sa_energy") <= 600;
            let Some(n) = engine.get_npc_mut(nid) else {
                break;
            };
            n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 500;
            if n.npc.stats.levels[def] < start {
                weakened = true;
                break;
            }
        }
        assert!(spent, "the special used half the energy");
        assert!(weakened, "Defence fell from {start}");
    });
}
