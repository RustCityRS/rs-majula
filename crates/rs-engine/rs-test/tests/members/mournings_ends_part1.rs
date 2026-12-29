//! Mourning's End Part I at 647 (`quests/quest_mourning1`), part 1: Eluned's offer, the way
//! into Lletya, the teleport crystal and Arianwyn's briefing. Lines are the 2014 transcript's
//! (rev 12159033), with the later transcript's (rev 37119334) where 2014 has none.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ELUNED_HOME: (u16, u16) = (2289, 3145);
const LLETYA: (u16, u16) = (2353, 3171);
const TREES: (u16, u16) = (2305, 3191);
const ACCEPT: &str = "Yes, I should go see him now.";
const DECLINE: &str = "I have a few things to do right now.";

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
    let mut first: Vec<String> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    for _ in 0..12 {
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
    let mut t = Conversation {
        messages: chat,
        ..Default::default()
    };
    if !first.is_empty() {
        let more = converse(engine, client, choices, 400);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        t.messages.extend(more.messages);
    }
    t.texts = first;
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

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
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

fn eluned(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    op_at(engine, client, 1, "roving_female_woodelf", ELUNED_HOME, choices)
}

fn says(t: &Conversation, line: &str) {
    assert!(t.said(line), "{line:?} in {:?} (chat {:?})", t.texts, t.messages);
}

#[test]
fn eluned_takes_the_player_to_arianwyn() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("mourning1").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        let qp = var(engine, client, "qp");

        // Without the three quests she has nothing to offer.
        let t = eluned(engine, client, &[ACCEPT]);
        assert!(t.texts.is_empty(), "{:?}", t.texts);
        assert_eq!(var(engine, client, "varplayer_517"), 0);
        tele(engine, client, (TREES.0 - 1, TREES.1 + 1), 0);
        let t = op_loc(engine, client, 1, "elf_village_treegate", TREES, &[]);
        assert!(t.messages.iter().any(|m| m == "You can see no way past the trees."), "{:?}", t.messages);

        set_var(engine, client, "chompybird", 65);
        set_var(engine, client, "sheepherderquest", 3);
        set_var(engine, client, "varplayer_402", 6);

        let t = eluned(engine, client, &[DECLINE]);
        says(&t, "I hear you finished consecrating");
        assert_eq!(var(engine, client, "varplayer_517"), 0);

        let t = eluned(engine, client, &[ACCEPT]);
        says(&t, "I have been asked to inform you");
        says(&t, "Thanks a lot Eluned!");
        assert_eq!(var(engine, client, "varplayer_517"), 1);
        assert_eq!(coord(engine, client), LLETYA);
        assert_eq!(held(engine, client, "mourning_teleport_crystal_4"), 1);
        assert_eq!(var(engine, client, "mourning_quest_bits") & 1, 0, "Eluned has gone");

        let t = op_at(engine, client, 1, "wtl_arianwyn_0", (2352, 3172), &[]);
        says(&t, "This is what King Lathas would have you believe.");
        says(&t, "see what I can do.");
        assert_eq!(var(engine, client, "varplayer_517"), 2);
        let t = op_at(engine, client, 1, "wtl_arianwyn_0", (2352, 3172), &[]);
        says(&t, "You want me to infiltrate the Mourners");
        assert_eq!(var(engine, client, "qp"), qp);

        // The crystal: a charge a teleport, down to the tiny crystal.
        for next in [
            "mourning_teleport_crystal_3",
            "mourning_teleport_crystal_2",
            "mourning_teleport_crystal_1",
            "elf_crystal_tiny",
        ] {
            tele(engine, client, ELUNED_HOME, 0);
            let held_now = ["4", "3", "2", "1"]
                .map(|n| format!("mourning_teleport_crystal_{n}"))
                .into_iter()
                .find(|n| held(engine, client, n) == 1)
                .expect("a charged crystal");
            let slot = slot_of(engine, client, &held_now) as u16;
            let obj = id(engine, "obj", &held_now);
            client.if_button(1, BACKPACK, slot, obj);
            settle(engine, client, 8);
            assert_eq!(coord(engine, client), LLETYA);
            assert_eq!(held(engine, client, next), 1, "{next}");
        }

        // Eluned sings three charges back for 750 coins.
        let slot = slot_of(engine, client, "elf_crystal_tiny") as u16;
        give(engine, client, slot, "elf_crystal_tiny", 1);
        give(engine, client, 27, "coins", 750);
        op_at(engine, client, 3, "roving_female_woodelf", ELUNED_HOME, &[]);
        assert_eq!(held(engine, client, "mourning_teleport_crystal_3"), 1);
        assert_eq!(held(engine, client, "coins"), 0);

        // The trees let the player by.
        tele(engine, client, (TREES.0 - 1, TREES.1 + 1), 0);
        op_loc(engine, client, 1, "elf_village_treegate", TREES, &[]);
        settle(engine, client, 4);
        assert_eq!(coord(engine, client), (TREES.0 + 1, TREES.1 + 1));
        no_errors(engine);
    });
}

const OVERPASS: (u16, u16) = (2376, 3334);
const BASKET: (u16, u16) = (2912, 3418);
const DISGUISE: [&str; 7] = [
    "gasmask",
    "mourning_bloody_mourner_top",
    "mourning_ripped_mourner_legs",
    "mourning_mourner_gloves",
    "mourning_mourner_boots",
    "mourning_mourner_cloak",
    "mourning_mourner_message",
];

/// Teleports to the first walkable tile orthogonal to (x, z).
fn beside(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    let at = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
        .into_iter()
        .find(|&(a, b)| walkable(a, level, b))
        .unwrap_or_else(|| panic!("a free tile beside ({x}, {z})"));
    tele(engine, client, at, level);
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, x, z, level) = *npcs(engine, name)
        .first()
        .unwrap_or_else(|| panic!("{name} is spawned"));
    beside(engine, client, (x, z), level);
    client.op_npc(1, nid);
    shown(engine, client, choices)
}

/// Uses one carried item on another.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    from: &str,
    to: &str,
) -> Conversation {
    let (from_slot, to_slot) = (
        slot_of(engine, client, from) as u16,
        slot_of(engine, client, to) as u16,
    );
    let (from, to) = (id(engine, "obj", from), id(engine, "obj", to));
    client.if_button_t(BACKPACK, from_slot, from, BACKPACK, to_slot, to);
    shown(engine, client, &[])
}

/// Of obj `name` on the floor within 10 tiles of (x, z), level 0.
fn on_floor(engine: &Engine, (x, z): (u16, u16), name: &str) -> u32 {
    let o = id(engine, "obj", name);
    let mut count = 0;
    for tx in x - 10..=x + 10 {
        for tz in z - 10..=z + 10 {
            let Some(zone) = engine.zones.zone(tx, 0, tz) else {
                continue;
            };
            for obj in zone
                .objs
                .iter()
                .filter(|ob| ob.is_at(tx, tz) && ob.id() == o)
            {
                count += obj.count();
            }
        }
    }
    count
}

fn messaged(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "{line:?} in chat {:?} ({:?})",
        t.messages,
        t.texts
    );
}

#[test]
fn the_player_gets_the_mourner_disguise() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("mourning2").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        set_var(engine, client, "varplayer_517", 2);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for level in player.stats.levels.iter_mut() {
                *level = 99;
            }
            for level in player.stats.base_levels.iter_mut() {
                *level = 99;
            }
            for xp in player.stats.xp.iter_mut() {
                *xp = 130_344_310;
            }
            rs_test::life::set(player, 990);
        }

        // A mourner by the overpass drains whoever fights it and carries the disguise.
        rs_test::world::calm(engine, OVERPASS.0, OVERPASS.1, 16);
        let (nid, x, z, level) = npcs(engine, "mourner_2349")
            .into_iter()
            .find(|&(_, x, z, _)| x.abs_diff(OVERPASS.0) + z.abs_diff(OVERPASS.1) <= 12)
            .expect("an Arandar mourner");
        beside(engine, client, (x, z), level);
        client.op_npc(2, nid);
        let mut drained = false;
        let mut dropped = false;
        for _ in 0..1000 {
            engine.tick();
            client.send(ClientProt::NoTimeout, &[]);
            client.packets();
            let player = engine.harness_player(client.pid).unwrap();
            if !drained && player.stats.levels[0] <= 20 {
                // attack, defence, strength, hitpoints, ranged, prayer, magic
                for (stat, level) in player.stats.levels.iter().enumerate().take(7) {
                    assert_eq!(*level, 20, "stat {stat}");
                }
                assert!(rs_test::life::of(player) <= 200);
                drained = true;
            }
            if on_floor(engine, (x, z), "gasmask") > 0 {
                dropped = true;
                break;
            }
        }
        assert!(drained, "the potion drains the player");
        assert!(dropped, "the mourner dies and drops the gas mask");
        for name in DISGUISE {
            assert_eq!(on_floor(engine, (x, z), name), 1, "{name}");
        }
        settle(engine, client, 10);

        // The inventory the rest of the step starts with (life topped up to walk away).
        for (slot, name) in DISGUISE.into_iter().enumerate() {
            give(engine, client, slot as u16, name, 1);
        }

        // Tegid, his soap, and the bloody top.
        let t = talk(engine, client, "eadgar_druid_washing", &[]);
        says(&t, "laundry");
        says(&t, "secret recipe");
        beside(engine, client, BASKET, 0);
        let here = coord(engine, client);
        assert!(here.0.abs_diff(BASKET.0) + here.1.abs_diff(BASKET.1) == 1);
        op_loc(engine, client, 1, "eadgar_laundry_basket", BASKET, &["Steal the soap."]);
        assert_eq!(held(engine, client, "mourning_soap"), 1);

        let t = use_on(engine, client, "mourning_soap", "mourning_bloody_mourner_top");
        messaged(&t, "The dry soap has no effect.");
        give(engine, client, 10, "bucket_water", 1);
        let t = use_on(engine, client, "bucket_water", "mourning_bloody_mourner_top");
        messaged(&t, "Just wetting the top will not remove the bloodstains.");
        use_on(engine, client, "mourning_soap", "mourning_bloody_mourner_top");
        assert_eq!(held(engine, client, "mourning_mourner_top"), 1);
        assert_eq!(held(engine, client, "mourning_bloody_mourner_top"), 0);
        assert_eq!(held(engine, client, "bucket_empty"), 1);
        assert_eq!(held(engine, client, "mourning_soap"), 1);

        // Oronwen mends the trousers for two sheets of silk and some bear fur.
        let t = talk(engine, client, "oronwen", &["Do you mend clothes?"]);
        says(&t, "some bear fur");
        assert_eq!(held(engine, client, "mourning_ripped_mourner_legs"), 0);
        give(engine, client, 11, "silk", 1);
        give(engine, client, 12, "silk", 1);
        give(engine, client, 13, "fur", 1);
        let ask = "What do you need to mend my trousers?";
        let t = talk(engine, client, "oronwen", &[ask]);
        says(&t, "I have all I need");
        assert_eq!(held(engine, client, "silk"), 0);
        assert_eq!(held(engine, client, "fur"), 0);
        talk(engine, client, "oronwen", &["I have all I need to mend my trousers."]);
        let t = talk(
            engine,
            client,
            "oronwen",
            &["How are you doing with my trousers?"],
        );
        says(&t, "They will be done soon.");
        for _ in 0..120 {
            engine.tick();
            client.send(ClientProt::NoTimeout, &[]);
            client.packets();
        }
        let t = talk(engine, client, "oronwen", &[]);
        says(&t, "trousers ready");
        assert_eq!(held(engine, client, "mourning_mourner_legs"), 1);
        no_errors(engine);
    });
}

const HQ_DOOR: (u16, u16) = (2551, 3320);
const TORTURE_DOOR: (u16, u16) = (2037, 4633);
const DESK: (u16, u16) = (2043, 4629);
const CHEST: (u16, u16) = (2039, 4633);
const RACK: (u16, u16) = (2035, 4629);
const FULL_GEAR: [(u16, &str); 6] = [
    (0, "gasmask"),
    (1, "mourning_mourner_cloak"),
    (4, "mourning_mourner_top"),
    (7, "mourning_mourner_legs"),
    (9, "mourning_mourner_gloves"),
    (10, "mourning_mourner_boots"),
];

fn wear(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("worn").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

/// Uses a carried item on the gnome's rack.
fn use_on_rack(engine: &mut Engine, client: &mut HarnessClient, obj: &str) -> Conversation {
    let slot = slot_of(engine, client, obj) as u16;
    let (loc, obj) = (
        id(engine, "loc", "mourning_gnome_rack"),
        id(engine, "obj", obj),
    );
    client.op_loc_t(RACK.0, RACK.1, loc, BACKPACK, slot, obj);
    shown(engine, client, &[])
}

#[test]
fn the_player_earns_the_mourners_trust_and_the_gnomes_help() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("mourning3").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        set_var(engine, client, "varplayer_517", 2);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for level in player.stats.levels.iter_mut() {
                *level = 99;
            }
            for level in player.stats.base_levels.iter_mut() {
                *level = 99;
            }
            for xp in player.stats.xp.iter_mut() {
                *xp = 130_344_310;
            }
            rs_test::life::set(player, 990);
        }
        rs_test::world::calm(engine, 2040, 4632, 32);

        // The headquarters door: nothing without the whole disguise.
        tele(engine, client, HQ_DOOR, 0);
        let t = op_loc(engine, client, 1, "mournerstewdoor", HQ_DOOR, &[]);
        says(&t, "Who are you? Go away!");
        settle(engine, client, 5);
        assert_eq!(coord(engine, client), HQ_DOOR);
        for (slot, name) in FULL_GEAR {
            wear(engine, client, slot, name);
        }
        op_loc(engine, client, 1, "mournerstewdoor", HQ_DOOR, &[]);
        settle(engine, client, 5);
        assert_eq!(coord(engine, client), (HQ_DOOR.0, HQ_DOOR.1 + 1));

        // Downstairs: the gnome's door is locked until the Head Mourner hands out the key.
        let outside = (TORTURE_DOOR.0, TORTURE_DOOR.1 + 1);
        tele(engine, client, outside, 0);
        let t = op_loc(engine, client, 1, "mourner_hideout_door3", TORTURE_DOOR, &[]);
        messaged(&t, "This door is locked.");
        settle(engine, client, 5);
        assert_eq!(coord(engine, client), outside);

        give(engine, client, 0, "mourning_mourner_message", 1);
        let t = talk(
            engine,
            client,
            "head_mourner_2372",
            &["Yes.", "Yes.", "No."],
        );
        says(&t, "Lathas");
        says(&t, "fat green parcels");
        says(&t, "a tarnished key");
        assert_eq!(var(engine, client, "varplayer_517"), 3);
        assert_eq!(held(engine, client, "mourning_mourner_message"), 0);
        assert_eq!(held(engine, client, "mourning_paint_gun_broken"), 1);
        assert_eq!(held(engine, client, "mourning_gnome_key"), 1);

        // His desk and chest hand out replacements only.
        beside(engine, client, DESK, 0);
        let t = op_loc(engine, client, 1, "mourning_office_table", DESK, &[]);
        says(&t, "you leave them alone");
        op_loc(engine, client, 1, "mourning_office_chest_closed", CHEST, &[]);
        settle(engine, client, 3);
        let t = op_loc(engine, client, 1, "mourning_office_chest_open", CHEST, &[]);
        says(&t, "full of broken strange devices");

        tele(engine, client, outside, 0);
        op_loc(engine, client, 1, "mourner_hideout_door3", TORTURE_DOOR, &[]);
        settle(engine, client, 5);
        assert_eq!(coord(engine, client), TORTURE_DOOR);

        // The gnome lets his weakness slip.
        let t = op_loc(
            engine,
            client,
            1,
            "mourning_gnome_rack",
            RACK,
            &["You said about toad crunchies and being tickled."],
        );
        says(&t, "craving toad crunchies");
        says(&t, "sooner or later");

        give(engine, client, 1, "feather", 1);
        let t = use_on_rack(engine, client, "feather");
        says(&t, "This isn't quite working");
        give(engine, client, 2, "toad_crunchies", 1);
        let t = use_on_rack(engine, client, "feather");
        says(&t, "a log from a magic tree");
        assert_eq!(held(engine, client, "toad_crunchies"), 1);

        let t = op_loc(engine, client, 2, "mourning_gnome_rack", RACK, &[]);
        says(&t, "not making friends");
        give(engine, client, 3, "leather", 1);
        give(engine, client, 4, "magic_logs", 1);
        let t = op_loc(engine, client, 1, "mourning_gnome_rack", RACK, &[]);
        says(&t, "I have it all here.");
        let t = op_loc(engine, client, 2, "mourning_gnome_rack", RACK, &[]);
        says(&t, "proper paperwork");
        says(&t, "You untie the bonds");
        for name in [
            "toad_crunchies",
            "leather",
            "magic_logs",
            "mourning_paint_gun_broken",
        ] {
            assert_eq!(held(engine, client, name), 0, "{name}");
        }

        let t = talk(engine, client, "mourner_hideout_gnome", &[]);
        says(&t, "wait a bit");
        for _ in 0..40 {
            engine.tick();
            client.send(ClientProt::NoTimeout, &[]);
            client.packets();
        }
        let t = talk(engine, client, "mourner_hideout_gnome", &[]);
        says(&t, "here you go");
        assert_eq!(held(engine, client, "mourning_paint_gun"), 1);
        let t = talk(engine, client, "mourner_hideout_gnome", &[]);
        says(&t, "What are you after now?");
        no_errors(engine);
    });
}
