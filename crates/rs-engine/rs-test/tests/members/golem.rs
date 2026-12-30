//! The Golem at 647 (`quests/quest_golem`): the statuette puzzle in the temple basement, which
//! opens the demon's portal once the two west statuettes face left and the two east ones right
//! (spec 647/quests/thegolem_quest.toml; cache 786's varbits on varp golem_quest), and Elissa's
//! answer about the letter (2013 Transcript, the wiki's revision 8971026).

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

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
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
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

/// Every walkable tile within two of (x, z) on `level`, nearest first.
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

#[test]
fn the_last_statuette_turned_opens_the_portal() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "golem_turner");
        set_bit(engine, &client, "golem_a", 4);
        set_bit(engine, &client, "golem_statuettestatusa", 1);
        set_bit(engine, &client, "golem_statuettestatusb", 1);
        set_bit(engine, &client, "golem_statuettestatusc", 0);
        set_bit(engine, &client, "golem_statuettestatusd", 1);
        // Alcove d at l42_76 (37, 32); the east statuette is turned to face right.
        let (x, z) = (42 * 64 + 37, 76 * 64 + 32);
        let loc = engine
            .cache
            .locs
            .get_by_debugname("golem_statuetted")
            .expect("loc")
            .id;
        for (sx, sz) in around(x, 0, z) {
            engine.harness_telejump(client.pid, sx, 0, sz);
            settle(engine, &mut client, 3);
            client.op_loc(1, x, z, loc);
            settle(engine, &mut client, 6);
            if get_bit(engine, &client, "golem_statuettestatusd") == 2 {
                break;
            }
        }
        assert_eq!(get_bit(engine, &client, "golem_statuettestatusd"), 2);
        assert_eq!(get_bit(engine, &client, "golem_a"), 5);
    });
}

#[test]
fn elissa_answers_about_the_letter() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "golem_reader");
        let want = engine
            .cache
            .npcs
            .get_by_debugname("golem_elissa")
            .expect("npc")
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
            .expect("Elissa is spawned");
        let mut t = None;
        for (sx, sz) in around(x, level, z) {
            engine.harness_telejump(client.pid, sx, level, sz);
            settle(engine, &mut client, 3);
            talk_to(&mut client, nid);
            let got = converse(
                engine,
                &mut client,
                &["I found a letter in the desert with your name on."],
                60,
            );
            let said = got.said("Ah, so you");
            t = Some(got);
            if said {
                break;
            }
        }
        let t = t.expect("a tile beside Elissa");
        assert!(t.said("Ah, so you"), "{:?} {:?}", t.texts, t.messages);
    });
}

const BACKPACK: i32 = 149 << 16;
const HITPOINTS: usize = 3;
const CRAFTING: usize = 12;
const THIEVING: usize = 17;
/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;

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

fn at(mx: u16, mz: u16, x: u16, z: u16) -> (u16, u16) {
    (mx * 64 + x, mz * 64 + z)
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(o) as i32)
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held"))
}

/// Puts `n` of an item the quest does not make (bought or gathered elsewhere) in `slot`.
fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, n: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .expect("the backpack")
        .set(slot, o, n);
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// What an op just sent does: any walk, then its boxes, taking `choices`.
fn finish(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let t = converse(engine, client, choices, 60);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

fn unreached(t: &Conversation) -> bool {
    t.messages.iter().any(|m| m == "I can't reach that!")
}

/// Teleports to each tile about (x, z) in turn until `op` reaches its target from there.
fn from_beside(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (x, z): (u16, u16),
    level: u8,
    choices: &[&str],
    op: &dyn Fn(&Engine, &mut HarnessClient),
) -> Conversation {
    for r in 1i16..=5 {
        for dx in -r..=r {
            for dz in -r..=r {
                let (tx, tz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if dx.abs().max(dz.abs()) != r || !walkable(tx, level, tz) {
                    continue;
                }
                engine.harness_telejump(client.pid, tx, level, tz);
                settle(engine, client, 3);
                op(engine, client);
                let t = finish(engine, client, choices);
                if !unreached(&t) {
                    return t;
                }
            }
        }
    }
    panic!("({x}, {z}) on level {level} was never reached");
}

fn send_op_loc(client: &mut HarnessClient, op: u8, loc: TypeId, (x, z): (u16, u16)) {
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
}

/// `OPLOCT`: the backpack's `obj` on a loc.
fn send_use_loc(
    engine: &Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: TypeId,
    (x, z): (u16, u16),
) {
    let slot = slot_of(engine, client, obj);
    let mut p = ClientPacket::new();
    p.p2_alt2(id(engine, "obj", obj).int())
        .p2_alt2(slot as i32)
        .p2(z as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(loc.int());
    client.send(ClientProt::OpLocT, &p.finish());
}

/// Clicks a loc from where the player stands, walking there.
fn walk_to_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    tile: (u16, u16),
) -> Conversation {
    let loc = id(engine, "loc", loc);
    send_op_loc(client, 1, loc, tile);
    let t = finish(engine, client, &[]);
    assert!(!unreached(&t), "{tile:?} is reached on foot");
    t
}

fn loc_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    tile: (u16, u16),
    level: u8,
) -> Conversation {
    let loc = id(engine, "loc", loc);
    from_beside(engine, client, tile, level, &[], &|_, c| {
        send_op_loc(c, op, loc, tile)
    })
}

fn use_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    tile: (u16, u16),
    level: u8,
) -> Conversation {
    let loc = id(engine, "loc", loc);
    from_beside(engine, client, tile, level, &[], &|e, c| {
        send_use_loc(e, c, obj, loc, tile)
    })
}

/// The spawned npc of that name: its nid, tile and level.
fn npc(engine: &Engine, name: &str) -> (Nid, (u16, u16), u8) {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), (c.x(), c.z()), c.y())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn npc_op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, tile, level) = npc(engine, name);
    from_beside(engine, client, tile, level, choices, &|_, c| {
        if op == 1 {
            talk_to(c, nid);
        } else {
            c.op_npc(op, nid);
        }
    })
}

fn use_on_golem(engine: &mut Engine, client: &mut HarnessClient, obj: &str) -> Conversation {
    let (nid, tile, level) = npc(engine, "golem_golem");
    let slot = slot_of(engine, client, obj);
    let held = id(engine, "obj", obj);
    from_beside(engine, client, tile, level, &[], &|_, c| {
        c.op_npc_t(nid, BACKPACK, slot, held)
    })
}

/// Takes the spawned ground item.
fn take(engine: &mut Engine, client: &mut HarnessClient, name: &str, tile: (u16, u16)) {
    let obj = id(engine, "obj", name);
    from_beside(engine, client, tile, 0, &[], &|_, c| {
        c.op_obj(3, tile.0, tile.1, obj)
    });
    assert_eq!(held(engine, client, name), 1, "{name} is taken");
}

fn read(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Conversation {
    let slot = slot_of(engine, client, name);
    client.if_button(1, BACKPACK, slot, id(engine, "obj", name));
    finish(engine, client, &[])
}

fn combine(engine: &mut Engine, client: &mut HarnessClient, from: &str, to: &str) -> Conversation {
    let (a, b) = (slot_of(engine, client, from), slot_of(engine, client, to));
    client.if_button_t(
        BACKPACK,
        a,
        id(engine, "obj", from),
        BACKPACK,
        b,
        id(engine, "obj", to),
    );
    finish(engine, client, &[])
}

/// Thieving 25 and Crafting 20 (the requirements), and life to spare for the phoenix.
fn ready(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (skill, level, xp) in [
        (THIEVING, 25, 78_420),
        (CRAFTING, 20, 44_700),
        (HITPOINTS, 99, 130_344_310),
    ] {
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
        player.stats.xp[skill] = xp;
    }
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

#[test]
fn the_golem_from_the_first_talk_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let varp = engine.cache.varps.get_by_debugname("golem_quest").unwrap();
        assert!(varp.scope == VarPlayerScope::Perm, "golem_quest is saved");

        let mut client = login(engine, "golem_whole");
        ready(engine, &client);
        let qp = var(engine, &client, "qp");
        let stage = |e: &Engine, c: &HarnessClient| get_bit(e, c, "golem_a");

        let t = npc_op(
            engine,
            &mut client,
            1,
            "golem_golem",
            &["Shall I try to repair you?"],
        );
        assert!(t.said("Repairs... needed..."), "{:?} {:?}", t.texts, t.messages);
        assert_eq!(stage(engine, &client), 1);
        for piece in 1..=4 {
            give(engine, &client, 0, "softclay", 1);
            use_on_golem(engine, &mut client, "softclay");
            assert_eq!(get_bit(engine, &client, "golem_clay"), piece);
        }
        let t = npc_op(engine, &mut client, 1, "golem_golem", &[]);
        assert!(t.said("A great demon."), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 3);

        // Down the temple's stairs and across the basement for the strange implement.
        loc_near(engine, &mut client, 1, "golem_insidestairs_top_custom", at(54, 48, 36, 17), 0);
        assert_eq!(coord(engine, &client), (42 * 64 + 36, 0, 76 * 64 + 20));
        take(engine, &mut client, "golem_golemkey", at(42, 76, 22, 45));
        loc_near(engine, &mut client, 1, "golem_black_mushrooms", at(42, 76, 21, 24), 0);
        assert_eq!(held(engine, &client, "golem_mushroom"), 1);
        loc_near(engine, &mut client, 1, "golem_insidestairs_base", at(42, 76, 33, 20), 0);
        assert_eq!(coord(engine, &client), (54 * 64 + 34, 0, 48 * 64 + 16));

        take(engine, &mut client, "golem_letter", at(54, 48, 33, 17));
        read(engine, &mut client, "golem_letter");
        npc_op(
            engine,
            &mut client,
            1,
            "golem_elissa",
            &["I found a letter in the desert with your name on."],
        );
        loc_near(engine, &mut client, 1, "bookcase_35226", at(52, 52, 38, 4), 0);
        assert_eq!(held(engine, &client, "golem_notes"), 1);
        read(engine, &mut client, "golem_notes");

        npc_op(
            engine,
            &mut client,
            1,
            "curator",
            &[
                "I'm looking for a statuette recovered from the city of Uzer.",
                "Well, I, er, just want it.",
            ],
        );
        assert_eq!(stage(engine, &client), 4);
        for _ in 0..20 {
            if held(engine, &client, "golem_statuettekey") > 0 {
                break;
            }
            npc_op(engine, &mut client, 3, "curator", &[]);
            settle(engine, &mut client, 10);
        }
        assert_eq!(held(engine, &client, "golem_statuettekey"), 1);
        loc_near(engine, &mut client, 2, "vm_timeline_terracotta_statue", at(50, 53, 55, 61), 1);
        assert_eq!(held(engine, &client, "golem_statuette"), 1);

        // The alcove, the four statuettes and the doors.
        use_near(engine, &mut client, "golem_statuette", "golem_statuetted", at(42, 76, 37, 32), 0);
        assert_eq!(get_bit(engine, &client, "golem_statuettestatusd"), 1);
        for (loc, x, z) in [
            ("golem_statuettea", 30, 35),
            ("golem_statuetteb", 30, 32),
            ("golem_statuetted", 37, 32),
        ] {
            assert_eq!(stage(engine, &client), 4);
            loc_near(engine, &mut client, 1, loc, at(42, 76, x, z), 0);
        }
        assert_eq!(stage(engine, &client), 5);
        loc_near(engine, &mut client, 1, "golem_portal", at(42, 76, 32, 48), 0);
        assert_eq!(coord(engine, &client), (55 * 64 + 31, 0, 77 * 64 + 46));
        assert_eq!(stage(engine, &client), 6);

        give(engine, &client, 20, "hammer", 1);
        give(engine, &client, 21, "chisel", 1);
        use_near(engine, &mut client, "chisel", "golem_demon_throne", at(55, 77, 31, 50), 0);
        for gem in ["ruby", "emerald", "sapphire"] {
            assert_eq!(held(engine, &client, gem), 2, "{gem}");
        }
        // Out by the portal, on foot from the landing tile.
        engine.harness_telejump(client.pid, 55 * 64 + 31, 0, 77 * 64 + 46);
        settle(engine, &mut client, 3);
        walk_to_loc(engine, &mut client, "golem_demon_portal", at(55, 77, 31, 19));
        assert_eq!(coord(engine, &client), (42 * 64 + 32, 0, 76 * 64 + 45));
        walk_to_loc(engine, &mut client, "golem_insidestairs_base", at(42, 76, 33, 20));
        assert_eq!(coord(engine, &client), (54 * 64 + 34, 0, 48 * 64 + 16));

        let t = npc_op(engine, &mut client, 1, "golem_golem", &[]);
        assert!(t.said("Demon must be defeated!"), "{:?}", t.texts);

        for _ in 0..20 {
            if held(engine, &client, "golem_phoenixfeather") > 0 {
                break;
            }
            npc_op(engine, &mut client, 3, "golem_phoenix", &[]);
            settle(engine, &mut client, 10);
        }
        assert_eq!(held(engine, &client, "golem_phoenixfeather"), 1);
        give(engine, &client, 22, "pestle_and_mortar", 1);
        give(engine, &client, 23, "vial_empty", 1);
        give(engine, &client, 24, "papyrus", 1);
        combine(engine, &mut client, "pestle_and_mortar", "golem_mushroom");
        assert_eq!(held(engine, &client, "golem_ink"), 1);
        combine(engine, &mut client, "golem_phoenixfeather", "golem_ink");
        assert_eq!(held(engine, &client, "golem_pen"), 1);
        combine(engine, &mut client, "golem_pen", "papyrus");
        assert_eq!(held(engine, &client, "golem_program"), 1);

        let thieving = xp(engine, &client, THIEVING);
        let crafting = xp(engine, &client, CRAFTING);
        use_on_golem(engine, &mut client, "golem_golemkey");
        // The head shuts again after 10 ticks, which the talk's wait above outlasts.
        settle(engine, &mut client, 10);
        assert_eq!(get_bit(engine, &client, "golem_head_open"), 0, "shut");
        // He walks about: from beside where he is now, and until the key has reached him.
        let (golem, (x, z), level) = npc(engine, "golem_golem");
        let (x, z) = rs_test::world::beside(level, x, z).expect("a tile beside the golem");
        engine.harness_telejump(client.pid, x, level, z);
        engine.tick();
        let key = slot_of(engine, &client, "golem_golemkey");
        let obj = id(engine, "obj", "golem_golemkey");
        client.op_npc_t(golem, BACKPACK, key, obj);
        for _ in 0..20 {
            if get_bit(engine, &client, "golem_head_open") == 1 {
                break;
            }
            settle(engine, &mut client, 1);
        }
        assert_eq!(get_bit(engine, &client, "golem_head_open"), 1, "open");
        let program = slot_of(engine, &client, "golem_program");
        let obj = id(engine, "obj", "golem_program");
        client.op_npc_t(golem, BACKPACK, program, obj);
        let t = finish(engine, &mut client, &[]);
        assert!(t.said("Task complete!"), "{:?} {:?}", t.texts, t.messages);
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 10);
        assert_eq!(xp(engine, &client, THIEVING) - thieving, 10_000);
        assert_eq!(xp(engine, &client, CRAFTING) - crafting, 10_000);
        assert_eq!(var(engine, &client, "qp") - qp, 1);
        assert_eq!(held(engine, &client, "golem_program"), 0);
    });
}
