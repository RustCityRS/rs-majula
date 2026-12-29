//! Mourning's End Part II at 647 (`quests/quest_mourning2`), part 1: Arianwyn's news, the Head
//! Mourner's offer and key, the excavation site, the dead dig team, Edern's journal and the
//! report back.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ARIANWYN: (u16, u16) = (2352, 3172);
const MOURNER: (u16, u16) = (2044, 4628);

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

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

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// `OPLOC1` (`p2_alt1(z) p2_alt1(loc) p1(ctrl) p2_alt2(x)`) or `OPLOC2` (`p2_alt1(loc)
/// p1_alt2(ctrl) p2_alt2(z) p2_alt3(x)`) on a loc, taking `choices`.
fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    if op == 1 {
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    } else {
        p.p2_alt1(loc.int())
            .p1_alt2(0)
            .p2_alt2(z as i32)
            .p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
    }
    shown(engine, client, choices)
}

/// What an op shows: a short look first (an op that only writes to the chat must not idle the
/// client out), then the boxes, taking `choices`.
fn shown(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut first: Vec<(u32, String)> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    for _ in 0..12 {
        engine.tick();
        let packets = client.packets();
        first.extend(settexts(&packets));
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        if !first.is_empty() {
            break;
        }
    }
    let mut t = Conversation {
        messages: chat,
        ..Default::default()
    };
    // A choice box the op itself opens is in that first look: answer it from there.
    let answer = choices
        .first()
        .and_then(|w| first.iter().find(|(_, o)| o.trim().starts_with(w)))
        .map(|&(com, _)| com);
    t.texts = first.iter().map(|(_, text)| text.clone()).collect();
    if !first.is_empty() {
        let more = match answer {
            Some(com) => {
                client.resume_pausebutton(com as i32, 0xFFFF);
                shown(engine, client, &choices[1..])
            }
            None => converse(engine, client, choices, 400),
        };
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        t.texts.extend(more.texts);
        t.messages.extend(more.messages);
    }
    t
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

/// Ops the spawned npc `name` from the tile west of `at`.
fn op_at(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    name: &str,
    at: (u16, u16),
    choices: &[&str],
) -> Conversation {
    let nid = npcs(engine, name)
        .into_iter()
        .min_by_key(|&(_, x, z, _)| x.abs_diff(at.0) + z.abs_diff(at.1))
        .unwrap_or_else(|| panic!("{name} is spawned"))
        .0;
    tele(engine, client, (at.0 - 1, at.1), 0);
    client.op_npc(op, nid);
    shown(engine, client, choices)
}

fn says(t: &Conversation, line: &str) {
    assert!(t.said(line), "{line:?} in {:?} (chat {:?})", t.texts, t.messages);
}

/// `mourning_quest_main`, varbit on bits 0-7 of `mourning_quest_part2`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "mourning_quest_part2") & 0xff
}

fn arianwyn(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    op_at(engine, client, 1, "wtl_arianwyn_0", ARIANWYN, &[])
}

fn mourner(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    op_at(engine, client, 1, "head_mourner_2372", MOURNER, &[])
}

fn desk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    tele(engine, client, (2043, 4628), 0);
    op_loc(engine, client, 1, "mourning_office_table", (2043, 4629), choices)
}

fn door(engine: &mut Engine, client: &mut HarnessClient) {
    op_loc(engine, client, 1, "mourner_hideout_door4", (2034, 4636), &[]);
    settle(engine, client, 4);
}

fn search(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
    from: (u16, u16),
) -> Conversation {
    tele(engine, client, from, 0);
    op_loc(engine, client, 1, loc, at, &[])
}

/// Walks west along the tunnel and reads whatever boxes the walk opens.
fn walk_to_bodies(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    tele(engine, client, (1946, 4639), 0);
    client.move_gameclick(1940, 4639);
    let mut texts: Vec<String> = Vec::new();
    for _ in 0..40 {
        engine.tick();
        texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        if !texts.is_empty() {
            break;
        }
    }
    if !texts.is_empty() {
        texts.extend(converse(engine, client, &[], 400).texts);
    }
    texts
}

#[test]
fn head_mourner_sends_the_player_to_the_dead_dig_team() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = engine.harness_login_returning("mourning2").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        let qp = var(engine, client, "qp");

        // Without Part I the Head Mourner has nothing to offer.
        let t = mourner(engine, client);
        assert!(!t.said("Accept Quest") && !t.said("missing"), "{:?}", t.texts);
        assert_eq!(stage(engine, client), 0);
        assert_eq!(held(engine, client, "mourning_excavation_key"), 0);

        set_var(engine, client, "varplayer_517", 8);

        // Before Arianwyn's news there is no task either.
        mourner(engine, client);
        assert_eq!(stage(engine, client), 0);

        let t = arianwyn(engine, client);
        says(&t, "Dear Seren no.");
        assert_ne!(var(engine, client, "mourning_quest_part2") & (1 << 13), 0);

        let t = mourner(engine, client);
        says(&t, "Do you have the key to the excavation site yet?");
        says(&t, "Good Luck!");
        assert_eq!(stage(engine, client), 10);
        assert_eq!(held(engine, client, "mourning_excavation_key"), 1);

        let t = mourner(engine, client);
        says(&t, "Any news yet on our missing dig team?");
        assert_eq!(held(engine, client, "mourning_excavation_key"), 1);

        // The door needs the key from the basement side.
        let t = desk(engine, client, &["Take a tarnished key."]);
        says(&t, "You take one of the tarnished keys.");
        assert_eq!(held(engine, client, "mourning_gnome_key"), 1);

        tele(engine, client, (2034, 4636), 0);
        door(engine, client);
        assert_eq!(coord(engine, client), (2033, 4636));
        tele(engine, client, (2033, 4636), 0);
        door(engine, client);
        assert_eq!(coord(engine, client), (2034, 4636));

        // The cut scene, once.
        let texts = walk_to_bodies(engine, client);
        assert!(
            texts.iter().any(|t| t.contains("this looks like the digteam")),
            "{texts:?}"
        );
        assert_eq!(stage(engine, client), 20);
        assert!(walk_to_bodies(engine, client).is_empty());

        let t = search(engine, client, "mourning_dead_guard2", (1924, 4639), (1925, 4639));
        assert!(
            t.messages.iter().any(|m| m == "The man died with nothing."),
            "{:?}",
            t.messages
        );

        let t = search(engine, client, "mourning_dead_guard1", (1925, 4642), (1925, 4641));
        assert!(
            t.messages.iter().any(|m| m == "You find a colour wheel and a journal.")
                || t.said("You find a colour wheel and a journal."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, client, "mourning_colour_wheel"), 1);
        assert_eq!(held(engine, client, "mourning_ederns_journal"), 1);

        let slot = slot_of(engine, client, "mourning_ederns_journal") as u16;
        let journal = id(engine, "obj", "mourning_ederns_journal");
        client.if_button(1, BACKPACK, slot, journal);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.tick();
            texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(texts.iter().any(|t| t.contains("I start this")), "{texts:?}");

        let t = arianwyn(engine, client);
        says(&t, "see what I can do.");
        assert_eq!(stage(engine, client), 30);
        assert_eq!(var(engine, client, "qp"), qp);

        // The quest list row opens the journal.
        client.if_button(1, com("questlist_v4:quests"), 77, TypeId::NULL);
        let mut titles = Vec::new();
        for _ in 0..3 {
            engine.tick();
            titles.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(
            titles.iter().any(|t| t.contains("Mourning's Ends Part II")),
            "{titles:?}"
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        no_errors(engine);
    });
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, o, 1);
}

fn clear(engine: &mut Engine, client: &HarnessClient, name: &str) {
    let slot = slot_of(engine, client, name) as u16;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().delete_slot(slot);
}

fn level(engine: &Engine, client: &HarnessClient) -> u8 {
    engine.harness_player(client.pid).unwrap().pathing.coord.y()
}

/// %life_points: bits 1-15 of varp 1240.
fn life_points(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine.harness_player(client.pid).unwrap().vars.get(1240).as_int() >> 1) & 0x7FFF
}

/// Ops `loc` from `from` and gives where the player ends up.
fn climb(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (loc, at): (&str, (u16, u16)),
    (from, from_level): ((u16, u16), u8),
) -> ((u16, u16), u8) {
    tele(engine, client, from, from_level);
    op_loc(engine, client, 1, loc, at, &[]);
    settle(engine, client, 6);
    (coord(engine, client), level(engine, client))
}

fn chat(t: &Conversation, line: &str) {
    assert!(
        t.said(line) || t.messages.iter().any(|m| m.contains(line)),
        "{line:?} in {:?} (chat {:?})",
        t.texts,
        t.messages
    );
}

/// Talks to the summoned Eluned.
fn eluned(engine: &mut Engine, client: &mut HarnessClient, obj: Option<&str>) -> Conversation {
    let (nid, x, z, _) = npcs(engine, "roving_female_woodelf_temp_1")
        .into_iter()
        .next()
        .expect("Eluned is summoned");
    // Arianwyn wanders, so take whichever side of her is open.
    let beside = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
        .into_iter()
        .find(|&(x, z)| walkable(x, 0, z))
        .expect("an open tile beside Eluned");
    tele(engine, client, beside, 0);
    match obj {
        None => {
            client.op_npc(1, nid);
        }
        Some(obj) => {
            let slot = slot_of(engine, client, obj);
            let mut p = ClientPacket::new();
            p.p2_alt2(id(engine, "obj", obj).int())
                .p2_alt2(slot)
                .p2_alt1(nid.int())
                .p4_alt3(BACKPACK)
                .p1_alt2(0);
            client.send(ClientProt::OpNpcT, &p.finish());
        }
    }
    shown(engine, client, &[])
}

#[test]
fn temple_traversal_brings_back_a_new_crystal() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = engine.harness_login_returning("mourning2b").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        set_var(engine, client, "varplayer_517", 8);
        set_var(engine, client, "mourning_quest_part2", 30 | (1 << 13));
        for (x, z) in [(1900, 4639), (1890, 4625), (1905, 4612), (1910, 4639)] {
            rs_test::world::calm(engine, x, z, 80);
        }

        // Stairs and ladders, both ways: (loc, tile), from, to.
        type At = ((u16, u16), u8);
        let base = "mourning_temple_circle_stairs_base";
        let top = "mourning_temple_circle_stairs_top";
        let up = "mourning_temple_stairs_base";
        let down = "mourning_temple_stairs_top";
        let climbs: [(&str, (u16, u16), At, At); 14] = [
            (base, (1902, 4638), ((1905, 4639), 0), ((1901, 4639), 1)),
            (top, (1902, 4638), ((1901, 4639), 1), ((1905, 4639), 0)),
            (base, (1887, 4638), ((1886, 4639), 0), ((1890, 4639), 1)),
            (top, (1887, 4638), ((1890, 4639), 1), ((1886, 4639), 0)),
            (base, (1890, 4635), ((1891, 4638), 1), ((1891, 4634), 2)),
            (top, (1890, 4635), ((1891, 4634), 2), ((1891, 4638), 1)),
            (base, (1890, 4641), ((1891, 4640), 1), ((1891, 4644), 2)),
            (top, (1890, 4641), ((1891, 4644), 2), ((1891, 4640), 1)),
            (up, (1893, 4620), ((1896, 4620), 1), ((1892, 4620), 2)),
            (down, (1893, 4620), ((1892, 4620), 2), ((1896, 4620), 1)),
            (up, (1893, 4658), ((1896, 4658), 1), ((1892, 4658), 2)),
            (down, (1893, 4658), ((1892, 4658), 2), ((1896, 4658), 1)),
            ("mourning_temple_ladder_wall", (1898, 4610), ((1898, 4611), 1), ((1898, 4612), 2)),
            ("mourning_temple_ladder_wall_top", (1898, 4610), ((1898, 4612), 2), ((1898, 4611), 1)),
        ];
        for (loc, at, from, to) in climbs {
            assert_eq!(climb(engine, client, (loc, at), from), to, "{loc} {at:?}");
        }

        // The rope down the rocks.
        let way = ("mourning_temple_way_down", (1876, 4620));
        give(engine, client, 1, "rope");
        tele(engine, client, (1875, 4620), 1);
        let t = op_loc(engine, client, 1, way.0, way.1, &["No"]);
        chat(&t, "You need to secure a rope here before you can climb down.");
        assert_eq!(held(engine, client, "rope"), 1);
        let t = op_loc(engine, client, 1, way.0, way.1, &["Yes"]);
        chat(&t, "You secure the rope to the rock.");
        assert_eq!(held(engine, client, "rope"), 0);
        assert_eq!(climb(engine, client, way, ((1875, 4620), 1)), ((1876, 4620), 0));
        let rope = ("mourning_temple_way_ropemulti", (1877, 4620));
        assert_eq!(climb(engine, client, rope, ((1876, 4620), 0)), ((1875, 4620), 1));

        // The lever fills the tray, the collector hands it over once.
        tele(engine, client, (1912, 4639), 1);
        let collector = "mourning_temple_light_wall_collector";
        let t = op_loc(engine, client, 1, collector, (1914, 4639), &[]);
        chat(&t, "There is nothing in the tray.");
        let t = op_loc(engine, client, 1, "mourning_temple_light_wall_lever", (1913, 4639), &[]);
        chat(&t, "You pull the lever");
        let t = op_loc(engine, client, 1, collector, (1914, 4639), &["Take all the items."]);
        chat(&t, "You take the items from the tray.");
        assert_eq!(held(engine, client, "mourning_mirror"), 4);
        assert_eq!(held(engine, client, "mourning_crystal_yellow"), 1);
        op_loc(engine, client, 1, "mourning_temple_light_wall_lever", (1913, 4639), &[]);
        let t = op_loc(engine, client, 1, collector, (1914, 4639), &[]);
        chat(&t, "There is nothing in the tray.");

        // The south-eastern chest.
        tele(engine, client, (1916, 4613), 1);
        op_loc(engine, client, 1, "mourning_temple_light_parts_2_closed", (1917, 4613), &[]);
        settle(engine, client, 3);
        let open = "mourning_temple_light_parts_2_open";
        let t = op_loc(engine, client, 1, open, (1917, 4613), &[]);
        chat(&t, "You find 2 mirrors and a cyan crystal.");
        assert_eq!(held(engine, client, "mourning_mirror"), 6);
        assert_eq!(held(engine, client, "mourning_crystal_cyan"), 1);
        let t = op_loc(engine, client, 1, open, (1917, 4613), &[]);
        chat(&t, "The chest is empty.");

        // The bank takes the logs and leaves the mirrors, without a line.
        give(engine, client, 20, "logs");
        engine.harness_telejump(client.pid, 3208, 2, 3220);
        settle(engine, client, 2);
        client.op_loc(2, 3208, 3221, TypeId::from_int(36786));
        settle(engine, client, 4);
        client.if_button(1, com("bank_v2_main:bank_inv_button"), 0xFFFF, TypeId::NULL);
        let mut said = Vec::new();
        for _ in 0..3 {
            engine.tick();
            said.extend(HarnessClient::game_messages(&client.packets()));
        }
        assert_eq!(held(engine, client, "logs"), 0, "{said:?}");
        assert_eq!(held(engine, client, "mourning_mirror"), 6);
        assert!(said.iter().all(|(_, m)| !m.contains("magical force")), "{said:?}");
        engine.harness_close_modal(client.pid);
        for name in ["mourning_mirror"; 6] {
            clear(engine, client, name);
        }

        // Across the handholds; a slip drops to the floor below for 50 life points.
        let (mut crossed, mut fell) = (false, false);
        for _ in 0..80 {
            set_var(engine, client, "varplayer_1240", 990 << 1);
            tele(engine, client, (1901, 4612), 1);
            op_loc(engine, client, 1, "mourning_temple_agility_hanging", (1902, 4612), &[]);
            settle(engine, client, 14);
            match (coord(engine, client), level(engine, client)) {
                ((1911, 4612), 1) => crossed = true,
                ((1905, 4612), 0) => {
                    assert_eq!(life_points(engine, client), 940);
                    fell = true;
                }
                other => panic!("ended at {other:?}"),
            }
            if crossed && fell {
                break;
            }
        }
        assert!(crossed && fell, "crossed {crossed}, fell {fell}");

        // The black crystal on the roof.
        give(engine, client, 0, "chisel");
        tele(engine, client, (1907, 4639), 2);
        let crystal = "mourning_temple_obsidian_crystal";
        let t = op_loc(engine, client, 1, crystal, (1908, 4638), &["Try to chisel"]);
        chat(&t, "You chip off one of the many blackened crystal shards that are here.");
        assert_eq!(held(engine, client, "mourning_crystal_sample"), 1);
        let t = op_loc(engine, client, 1, crystal, (1908, 4638), &["Try to chisel"]);
        chat(&t, "but you have no need for them.");
        assert_eq!(held(engine, client, "mourning_crystal_sample"), 1);

        let t = arianwyn(engine, client);
        says(&t, "Where did you get it?");
        says(&t, "Thank you for responding to my summons Eluned.");
        says(&t, "Alright, hand it here");
        assert_eq!(stage(engine, client), 35);

        let t = eluned(engine, client, Some("mourning_crystal_sample"));
        chat(&t, "You hand Eluned the blackened crystal shard.");
        says(&t, "this may take a few seconds.");
        assert_eq!(stage(engine, client), 38);
        assert_eq!(held(engine, client, "mourning_crystal_sample"), 0);

        let t = eluned(engine, client, None);
        says(&t, "Yes it is ready now, here.");
        assert_eq!(stage(engine, client), 40);
        assert_eq!(held(engine, client, "mourning_crystal_new_sample"), 1);
        settle(engine, client, 3);
        assert!(npcs(engine, "roving_female_woodelf_temp_1").is_empty());

        let t = arianwyn(engine, client);
        says(&t, "what am I meant to do with it?");

        clear(engine, client, "mourning_crystal_new_sample");
        let t = arianwyn(engine, client);
        says(&t, "I need another copy of that crystal");
        assert_eq!(held(engine, client, "mourning_crystal_new_sample"), 1);
        assert_eq!(stage(engine, client), 40);

        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        no_errors(engine);
    });
}

/// A tile and its level.
type Spot = ((u16, u16), u8);

/// An open tile next to `(x, z)`.
fn beside(((x, z), level): Spot) -> (u16, u16) {
    [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
        .into_iter()
        .find(|&(x, z)| walkable(x, level, z))
        .unwrap_or_else(|| panic!("an open tile beside ({x}, {z}) on level {level}"))
}

/// Pillar of Light `n` of floor `l` (1 is the ground floor).
fn pillar(name: &str) -> (String, Spot) {
    let at = match name {
        "1_3" => ((1898, 4665), 0),
        "1_6" => ((1898, 4650), 0),
        "1_7" => ((1909, 4650), 0),
        "2_2" => ((1887, 4665), 1),
        "2_3" => ((1898, 4665), 1),
        "2_5" => ((1887, 4650), 1),
        "2_6" => ((1898, 4650), 1),
        "2_7" => ((1909, 4650), 1),
        "2_9" => ((1909, 4639), 1),
        "2_11" => ((1898, 4628), 1),
        "2_15" => ((1898, 4613), 1),
        "3_1" => ((1860, 4665), 2),
        "3_2" => ((1887, 4665), 2),
        "3_3" => ((1898, 4665), 2),
        "3_8" => ((1860, 4639), 2),
        "3_13" => ((1860, 4613), 2),
        _ => panic!("no pillar {name}"),
    };
    (format!("mourning_temple_pillar_{name}"), at)
}

fn search_pillar(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let (loc, spot) = pillar(name);
    tele(engine, client, beside(spot), spot.1);
    op_loc(engine, client, 1, &loc, spot.0, choices)
}

/// Uses the backpack's `obj` on a pillar (`OPLOCT`, as `waterfall_quest` sends it).
fn fit(engine: &mut Engine, client: &mut HarnessClient, name: &str, obj: &str) -> Conversation {
    let (loc, spot) = pillar(name);
    tele(engine, client, beside(spot), spot.1);
    let slot = slot_of(engine, client, obj);
    let mut p = ClientPacket::new();
    p.p2_alt2(id(engine, "obj", obj).int())
        .p2_alt2(slot)
        .p2(spot.0.1 as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(spot.0.0 as i32)
        .p1_alt1(0)
        .p2_alt1(id(engine, "loc", &loc).int());
    client.send(ClientProt::OpLocT, &p.finish());
    shown(engine, client, &[])
}

/// The rotate interface's mirror views, in the order its button cycles them.
const UP: i32 = 1;
const DOWN: i32 = 2;
const NORTH: i32 = 3;
const EAST: i32 = 4;
const SOUTH: i32 = 5;
const WEST: i32 = 6;

/// Turns the mirror in a pillar from `from` to `to`.
fn turn(engine: &mut Engine, client: &mut HarnessClient, name: &str, from: i32, to: i32) {
    search_pillar(engine, client, name, &["Rotate the mirror."]);
    for _ in 0..(to - from).rem_euclid(6) {
        client.resume_pausebutton(com("lighttemple_piller:mirror_rotate") as i32, 0xFFFF);
        settle(engine, client, 2);
    }
    engine.harness_close_modal(client.pid);
    settle(engine, client, 2);
}

/// A new mirror faces north.
fn mirror(engine: &mut Engine, client: &mut HarnessClient, name: &str, to: i32) {
    let t = fit(engine, client, name, "mourning_mirror");
    chat(&t, "You place the mirror in the pillar.");
    if to != NORTH {
        turn(engine, client, name, NORTH, to);
    }
}

/// Whether the light door whose bit is `bit` of `mourning_quest_light_doors` is lit.
fn lit(engine: &Engine, client: &HarnessClient, bit: i32) -> bool {
    (var(engine, client, "mourning_quest_light_doors") >> bit) & 1 == 1
}

/// Pulls the collector's lever and takes everything from the tray.
fn collect(engine: &mut Engine, client: &mut HarnessClient) {
    tele(engine, client, (1912, 4639), 1);
    op_loc(engine, client, 1, "mourning_temple_light_wall_lever", (1913, 4639), &[]);
    let collector = "mourning_temple_light_wall_collector";
    let t = op_loc(engine, client, 1, collector, (1914, 4639), &["Take all the items."]);
    chat(&t, "You take the items from the tray.");
}

/// Passes a lit door at `at` from `from`.
fn pass(
    engine: &mut Engine,
    client: &mut HarnessClient,
    door: &str,
    at: (u16, u16),
    (from, level_of): Spot,
    to: (u16, u16),
) {
    tele(engine, client, from, level_of);
    let t = op_loc(engine, client, 1, door, at, &[]);
    chat(&t, "You step through the white light.");
    settle(engine, client, 3);
    assert_eq!((coord(engine, client), level(engine, client)), (to, level_of), "{door}");
}

/// Opens the chest at `at` and searches it.
fn loot(engine: &mut Engine, client: &mut HarnessClient, part: u8, spot: Spot) -> Conversation {
    tele(engine, client, beside(spot), spot.1);
    let closed = format!("mourning_temple_light_parts_{part}_closed");
    op_loc(engine, client, 1, &closed, spot.0, &[]);
    settle(engine, client, 3);
    let open = format!("mourning_temple_light_parts_{part}_open");
    op_loc(engine, client, 1, &open, spot.0, &[])
}

#[test]
fn light_beams_open_the_blue_magenta_and_cyan_doors() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = engine.harness_login_returning("mourning2c").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        set_var(engine, client, "varplayer_517", 8);
        set_var(engine, client, "mourning_quest_part2", 40 | (1 << 13));
        for (x, z) in [
            (1900, 4639),
            (1890, 4625),
            (1905, 4612),
            (1910, 4665),
            (1865, 4613),
            (1865, 4640),
            (1865, 4660),
            (1895, 4660),
        ] {
            rs_test::world::calm(engine, x, z, 80);
        }
        const BLUE: i32 = 13;
        const MAGENTA: i32 = 10;
        const CYAN: i32 = 4;

        // The blue door.
        collect(engine, client);
        let t = search_pillar(engine, client, "2_9", &[]);
        chat(&t, "There is nothing in the pillar.");
        mirror(engine, client, "2_9", NORTH);
        let t = fit(engine, client, "2_9", "mourning_crystal_yellow");
        chat(&t, "There's already something in this pillar.");
        mirror(engine, client, "2_7", WEST);
        mirror(engine, client, "2_6", SOUTH);
        fit(engine, client, "2_11", "mourning_crystal_yellow");
        assert_eq!(held(engine, client, "mourning_crystal_yellow"), 0);
        mirror(engine, client, "2_15", SOUTH);
        assert!(!lit(engine, client, BLUE), "a wrong rotation leaves the door shut");
        turn(engine, client, "2_15", SOUTH, EAST);
        assert!(lit(engine, client, BLUE), "the blue door is lit");
        pass(engine, client, "mourning_door_2_16_west", (1912, 4613), ((1911, 4613), 1), (1913, 4613));
        let t = loot(engine, client, 2, ((1917, 4613), 1));
        chat(&t, "You find 2 mirrors and a cyan crystal.");

        // The magenta door: the lever empties the pillars into the tray.
        collect(engine, client);
        assert!(!lit(engine, client, BLUE), "the lever takes the mirrors back");
        assert_eq!(held(engine, client, "mourning_mirror"), 6);
        mirror(engine, client, "2_9", NORTH);
        mirror(engine, client, "2_7", WEST);
        fit(engine, client, "2_6", "mourning_crystal_yellow");
        mirror(engine, client, "2_5", NORTH);
        mirror(engine, client, "2_2", EAST);
        assert!(!lit(engine, client, MAGENTA), "yellow light leaves the magenta door shut");
        fit(engine, client, "2_3", "mourning_crystal_cyan");
        assert!(lit(engine, client, MAGENTA), "the magenta door is lit");
        let t = search_pillar(engine, client, "2_3", &["Leave the crystal where it is."]);
        chat(&t, "There is a cyan crystal in the pillar.");
        pass(engine, client, "mourning_door_2_4_west", (1912, 4665), ((1911, 4665), 1), (1913, 4665));
        let t = loot(engine, client, 3, ((1917, 4665), 1));
        chat(&t, "You find 2 mirrors.");

        // The cyan door.
        collect(engine, client);
        assert_eq!(held(engine, client, "mourning_mirror"), 8);
        mirror(engine, client, "2_9", NORTH);
        mirror(engine, client, "2_7", DOWN);
        mirror(engine, client, "1_7", WEST);
        mirror(engine, client, "1_6", NORTH);
        mirror(engine, client, "1_3", UP);
        fit(engine, client, "2_3", "mourning_crystal_yellow");
        mirror(engine, client, "3_3", WEST);
        let t = search_pillar(engine, client, "3_2", &[]);
        chat(&t, "There is a magenta crystal in the pillar.");
        mirror(engine, client, "3_1", SOUTH);
        let t = search_pillar(engine, client, "3_8", &[]);
        chat(&t, "There is nothing in the pillar.");
        assert!(!lit(engine, client, CYAN));
        mirror(engine, client, "3_13", DOWN);
        assert!(lit(engine, client, CYAN), "the cyan door is lit");

        give(engine, client, 20, "rope");
        tele(engine, client, (1875, 4620), 1);
        op_loc(engine, client, 1, "mourning_temple_way_down", (1876, 4620), &["Yes"]);
        let way = ("mourning_temple_way_down", (1876, 4620));
        assert_eq!(climb(engine, client, way, ((1875, 4620), 1)), ((1876, 4620), 0));
        pass(engine, client, "mourning_door_1_13_east", (1863, 4613), ((1864, 4613), 0), (1862, 4613));
        let t = loot(engine, client, 4, ((1858, 4613), 0));
        chat(&t, "You find a blue crystal.");

        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
        no_errors(engine);
    });
}
