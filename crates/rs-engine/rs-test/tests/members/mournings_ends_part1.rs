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
use rs_test::names::{BACKPACK, com};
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
    for tick in 0..ticks {
        // A silent client is logged out after 100 ticks.
        if tick % 50 == 49 {
            client.send(ClientProt::NoTimeout, &[]);
        }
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

/// Puts an item in the first free backpack slot.
fn hand(engine: &mut Engine, client: &HarnessClient, name: &str, count: u32) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let backpack = player.invs.get(&inv).unwrap();
    let free = (0..28u16)
        .find(|&s| backpack.get(s).is_none())
        .expect("a free slot");
    give(engine, client, free, name, count);
}

/// Logs a fresh player in and runs `run`, with no script errors.
fn play(who: &'static str, run: impl FnOnce(&mut Engine, &mut HarnessClient) + Send + 'static) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning(who).expect("login");
        settle(engine, &mut client, 10);
        run(engine, &mut client);
        no_errors(engine);
    });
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
    op_at(
        engine,
        client,
        1,
        "roving_female_woodelf",
        ELUNED_HOME,
        choices,
    )
}

fn says(t: &Conversation, line: &str) {
    assert!(
        t.said(line),
        "{line:?} in {:?} (chat {:?})",
        t.texts,
        t.messages
    );
}

#[test]
fn eluned_takes_the_player_to_arianwyn() {
    play("mourning1", |engine, client| {
        arianwyn_part(engine, client, false)
    });
}

/// `full`: the player got here by playing the parts before, so nothing is put in place.
fn arianwyn_part(engine: &mut Engine, client: &mut HarnessClient, _full: bool) {
    let qp = var(engine, client, "qp");

    // Without the three quests she has nothing to offer.
    let t = eluned(engine, client, &[ACCEPT]);
    assert!(t.texts.is_empty(), "{:?}", t.texts);
    assert_eq!(var(engine, client, "varplayer_517"), 0);
    tele(engine, client, (TREES.0 - 1, TREES.1 + 1), 0);
    let t = op_loc(engine, client, 1, "elf_village_treegate", TREES, &[]);
    assert!(
        t.messages
            .iter()
            .any(|m| m == "You can see no way past the trees."),
        "{:?}",
        t.messages
    );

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
    assert_eq!(
        var(engine, client, "mourning_quest_bits") & 1,
        0,
        "Eluned has gone"
    );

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
    hand(engine, client, "coins", 750);
    op_at(engine, client, 3, "roving_female_woodelf", ELUNED_HOME, &[]);
    assert_eq!(held(engine, client, "mourning_teleport_crystal_3"), 1);
    assert_eq!(held(engine, client, "coins"), 0);

    // The trees let the player by.
    tele(engine, client, (TREES.0 - 1, TREES.1 + 1), 0);
    op_loc(engine, client, 1, "elf_village_treegate", TREES, &[]);
    settle(engine, client, 4);
    assert_eq!(coord(engine, client), (TREES.0 + 1, TREES.1 + 1));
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
    // A wandering npc can have a wall between it and a tile beside it: try its sides in turn.
    for attempt in 0..16 {
        let (nid, x, z, level) = *npcs(engine, name)
            .first()
            .unwrap_or_else(|| panic!("{name} is spawned"));
        let sides: Vec<(u16, u16)> = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
            .into_iter()
            .filter(|&(a, b)| walkable(a, level, b))
            .collect();
        tele(engine, client, sides[attempt % sides.len()], level);
        client.op_npc(1, nid);
        let t = shown(engine, client, choices);
        if !t.messages.iter().any(|m| m == "I can't reach that!") {
            return t;
        }
    }
    panic!("{name} was never reached")
}

/// Uses one carried item on another.
fn use_on(engine: &mut Engine, client: &mut HarnessClient, from: &str, to: &str) -> Conversation {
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

/// The tile within 10 of (x, z) holding obj `name`: a mourner dies wherever it has walked to.
fn floor_tile(engine: &Engine, (x, z): (u16, u16), name: &str) -> (u16, u16) {
    let o = id(engine, "obj", name);
    (x - 10..=x + 10)
        .flat_map(|tx| (z - 10..=z + 10).map(move |tz| (tx, tz)))
        .find(|&(tx, tz)| {
            engine
                .zones
                .zone(tx, 0, tz)
                .is_some_and(|zone| zone.objs.iter().any(|ob| ob.is_at(tx, tz) && ob.id() == o))
        })
        .unwrap_or_else(|| panic!("{name} is on the floor"))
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
    play("mourning2", |engine, client| {
        disguise_part(engine, client, false)
    });
}

/// `full`: the player got here by playing the parts before, so nothing is put in place.
fn disguise_part(engine: &mut Engine, client: &mut HarnessClient, full: bool) {
    if !full {
        set_var(engine, client, "varplayer_517", 2);
    }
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

    // The inventory the rest of the step starts with.
    for name in DISGUISE {
        if full {
            let obj = id(engine, "obj", name);
            let (ox, oz) = floor_tile(engine, (x, z), name);
            client.op_obj(3, ox, oz, obj);
            settle(engine, client, 12);
            assert_eq!(held(engine, client, name), 1, "{name} is picked up");
        } else {
            hand(engine, client, name, 1);
        }
    }

    // Tegid, his soap, and the bloody top.
    let t = talk(engine, client, "eadgar_druid_washing", &[]);
    says(&t, "laundry");
    says(&t, "secret recipe");
    beside(engine, client, BASKET, 0);
    let here = coord(engine, client);
    assert!(here.0.abs_diff(BASKET.0) + here.1.abs_diff(BASKET.1) == 1);
    op_loc(
        engine,
        client,
        1,
        "eadgar_laundry_basket",
        BASKET,
        &["Steal the soap."],
    );
    assert_eq!(held(engine, client, "mourning_soap"), 1);

    let t = use_on(
        engine,
        client,
        "mourning_soap",
        "mourning_bloody_mourner_top",
    );
    messaged(&t, "The dry soap has no effect.");
    hand(engine, client, "bucket_water", 1);
    let t = use_on(
        engine,
        client,
        "bucket_water",
        "mourning_bloody_mourner_top",
    );
    messaged(&t, "Just wetting the top will not remove the bloodstains.");
    use_on(
        engine,
        client,
        "mourning_soap",
        "mourning_bloody_mourner_top",
    );
    assert_eq!(held(engine, client, "mourning_mourner_top"), 1);
    assert_eq!(held(engine, client, "mourning_bloody_mourner_top"), 0);
    assert_eq!(held(engine, client, "bucket_empty"), 1);
    assert_eq!(held(engine, client, "mourning_soap"), 1);

    // Oronwen mends the trousers for two sheets of silk and some bear fur.
    let t = talk(engine, client, "oronwen", &["Do you mend clothes?"]);
    says(&t, "some bear fur");
    assert_eq!(held(engine, client, "mourning_ripped_mourner_legs"), 0);
    hand(engine, client, "silk", 1);
    hand(engine, client, "silk", 1);
    hand(engine, client, "fur", 1);
    let ask = "What do you need to mend my trousers?";
    let t = talk(engine, client, "oronwen", &[ask]);
    says(&t, "I have all I need");
    assert_eq!(held(engine, client, "silk"), 0);
    assert_eq!(held(engine, client, "fur"), 0);
    talk(
        engine,
        client,
        "oronwen",
        &["I have all I need to mend my trousers."],
    );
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
}

const HQ_DOOR: (u16, u16) = (2551, 3320);
const TRAPDOOR: (u16, u16) = (2542, 3327);
const BASEMENT: (u16, u16) = (2044, 4649);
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
    play("mourning3", |engine, client| {
        headquarters_part(engine, client, false)
    });
}

/// `full`: the player got here by playing the parts before, so nothing is put in place.
fn headquarters_part(engine: &mut Engine, client: &mut HarnessClient, full: bool) {
    if !full {
        set_var(engine, client, "varplayer_517", 2);
    }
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
        if full {
            item_op(engine, client, 2, name);
            assert!(wearing(engine, client, name), "{name} is worn");
        } else {
            wear(engine, client, slot, name);
        }
    }
    op_loc(engine, client, 1, "mournerstewdoor", HQ_DOOR, &[]);
    settle(engine, client, 5);
    assert_eq!(coord(engine, client), (HQ_DOOR.0, HQ_DOOR.1 + 1));

    if full {
        beside(engine, client, TRAPDOOR, 0);
        op_loc(
            engine,
            client,
            1,
            "mourning_hideout_trap_door",
            TRAPDOOR,
            &[],
        );
        settle(engine, client, 6);
        assert_eq!(coord(engine, client), BASEMENT, "down the trapdoor");
    }

    // Downstairs: the gnome's door is locked until the Head Mourner hands out the key.
    let outside = (TORTURE_DOOR.0, TORTURE_DOOR.1 + 1);
    tele(engine, client, outside, 0);
    let t = op_loc(
        engine,
        client,
        1,
        "mourner_hideout_door3",
        TORTURE_DOOR,
        &[],
    );
    messaged(&t, "This door is locked.");
    settle(engine, client, 5);
    assert_eq!(coord(engine, client), outside);

    if !full {
        hand(engine, client, "mourning_mourner_message", 1);
    }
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
    op_loc(
        engine,
        client,
        1,
        "mourning_office_chest_closed",
        CHEST,
        &[],
    );
    settle(engine, client, 3);
    let t = op_loc(engine, client, 1, "mourning_office_chest_open", CHEST, &[]);
    says(&t, "full of broken strange devices");

    tele(engine, client, outside, 0);
    op_loc(
        engine,
        client,
        1,
        "mourner_hideout_door3",
        TORTURE_DOOR,
        &[],
    );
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

    hand(engine, client, "feather", 1);
    let t = use_on_rack(engine, client, "feather");
    says(&t, "This isn't quite working");
    hand(engine, client, "toad_crunchies", 1);
    let t = use_on_rack(engine, client, "feather");
    says(&t, "a log from a magic tree");
    assert_eq!(held(engine, client, "toad_crunchies"), 1);

    let t = op_loc(engine, client, 2, "mourning_gnome_rack", RACK, &[]);
    says(&t, "not making friends");
    hand(engine, client, "leather", 1);
    hand(engine, client, "magic_logs", 1);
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
}

const COLOURS: [&str; 4] = ["red", "green", "blue", "yellow"];

/// A field of `mourning_quest_bits`.
fn quest_bits(engine: &Engine, client: &HarnessClient, start: u32, len: u32) -> i32 {
    (var(engine, client, "mourning_quest_bits") >> start) & ((1 << len) - 1)
}

fn loaded(engine: &Engine, client: &HarnessClient) -> i32 {
    quest_bits(engine, client, 16, 3)
}

/// `mourning_sheep_red`, `_green`, `_blue`, `_yellow`.
fn dyed(engine: &Engine, client: &HarnessClient) -> [i32; 4] {
    [13, 15, 12, 14].map(|bit| quest_bits(engine, client, bit, 1))
}

/// Presses a backpack op on a carried item.
fn item_op(engine: &mut Engine, client: &mut HarnessClient, op: u8, name: &str) -> Conversation {
    let slot = slot_of(engine, client, name) as u16;
    let obj = id(engine, "obj", name);
    client.if_button(op, BACKPACK, slot, obj);
    shown(engine, client, &[])
}

fn wearing(engine: &Engine, client: &HarnessClient, name: &str) -> bool {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("worn").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .is_some_and(|i| i.total(o) > 0)
}

/// Takes the fixed device out of the hands and into backpack slot 20.
fn unwield(engine: &mut Engine, client: &mut HarnessClient) {
    // Closes the sights first: with a main screen open the worn tab's buttons are refused.
    engine.harness_close_modal(client.pid);
    press(client, "wornitems:rhand");
    let mut chat = Vec::new();
    for _ in 0..2 {
        engine.tick();
        chat.extend(HarnessClient::game_messages(&client.packets()));
    }
    assert!(
        !wearing(engine, client, "mourning_paint_gun"),
        "removed (chat {chat:?}, coord {:?})",
        coord(engine, client)
    );
}

fn press(client: &mut HarnessClient, button: &str) {
    client.if_button(1, com(button), 0xFFFF, TypeId::NULL);
}

/// Fires the worn device at the player's own tile moved by `(dx, dz)`, all in one tick.
fn fire(engine: &mut Engine, client: &mut HarnessClient, dx: i32, dz: i32) -> Conversation {
    press(client, "combat_side:button1");
    // The sights open on the script's tick; the aim buttons need them visible. Nothing here
    // opens a chat box, so no `shown`: it would wait for one until the player is logged out.
    settle(engine, client, 2);
    for _ in 0..dx.abs() {
        press(
            client,
            if dx > 0 {
                "paint_cannon:toad_gun_right"
            } else {
                "paint_cannon:toad_gun_left"
            },
        );
    }
    for _ in 0..dz.abs() {
        press(
            client,
            if dz > 0 {
                "paint_cannon:toad_gun_up"
            } else {
                "paint_cannon:toad_gun_down"
            },
        );
    }
    press(client, "paint_cannon:toad_gun_fire");
    let mut t = Conversation::default();
    for _ in 0..12 {
        engine.tick();
        t.messages.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    t
}

/// Stands beside the first spawned `sheep` and fires at it, again while it has not been hit:
/// it may step off its tile on the tick of the shot.
fn shoot_sheep(engine: &mut Engine, client: &mut HarnessClient, sheep: &str) -> Conversation {
    let (nid, x, z, level) = *npcs(engine, sheep)
        .first()
        .unwrap_or_else(|| panic!("{sheep} is spawned"));
    beside(engine, client, (x, z), level);
    let (x, z, _) = npcs(engine, sheep)
        .into_iter()
        .find(|n| n.0 == nid)
        .map(|n| (n.1, n.2, n.3))
        .unwrap();
    let (px, pz) = coord(engine, client);
    fire(engine, client, x as i32 - px as i32, z as i32 - pz as i32)
}

#[test]
fn the_player_dyes_the_sheep_with_the_fixed_device() {
    play("mourning4", |engine, client| {
        sheep_part(engine, client, false)
    });
}

/// `full`: the player got here by playing the parts before, so nothing is put in place.
fn sheep_part(engine: &mut Engine, client: &mut HarnessClient, full: bool) {
    if !full {
        set_var(engine, client, "varplayer_517", 3);
    }
    if !full {
        hand(engine, client, "mourning_paint_gun", 1);
    }

    // Unloaded and under 60 Ranged it stays in the backpack.
    item_op(engine, client, 2, "mourning_paint_gun");
    assert!(!wearing(engine, client, "mourning_paint_gun"), "unloaded");

    // Each dye goes into an empty pair of bellows.
    for colour in COLOURS {
        hand(engine, client, &format!("{colour}dye"), 1);
    }
    hand(engine, client, "empty_ogre_bellows", 1);
    for colour in COLOURS {
        let dye = format!("{colour}dye");
        let bellows = format!("mourning_ogre_bellows_{colour}");
        let toad = format!("mourning_bloated_toad_{colour}");
        let t = use_on(engine, client, &dye, "empty_ogre_bellows");
        messaged(&t, &format!("You suck the {colour} dye into the bellows."));
        assert_eq!(held(engine, client, &dye), 0);
        assert_eq!(held(engine, client, &bellows), 1);

        // A swamp toad is inflated with the dye; another takes its place in time.
        let mut t = Conversation::default();
        for attempt in 0..200 {
            if held(engine, client, &toad) == 1 {
                break;
            }
            // A caught toad stays in the list until it respawns, so take them in turn.
            let toads = npcs(engine, "toad");
            let (nid, x, z, level) = toads[attempt % toads.len()];
            beside(engine, client, (x, z), level);
            let slot = slot_of(engine, client, &bellows) as u16;
            let obj = id(engine, "obj", &bellows);
            client.op_npc_t(nid, BACKPACK, slot, obj);
            t = shown(engine, client, &[]);
        }
        messaged(
            &t,
            &format!("You manage to catch the toad and inflate it with the {colour} dye."),
        );
        messaged(&t, "You add the bloated toad to your inventory.");
        assert_eq!(held(engine, client, &toad), 1);
        assert_eq!(held(engine, client, "empty_ogre_bellows"), 1);
    }

    // A dropped toad pops.
    let t = item_op(engine, client, 8, "mourning_bloated_toad_yellow");
    messaged(&t, "The toad pops as you drop it on the floor.");
    assert_eq!(held(engine, client, "mourning_bloated_toad_yellow"), 0);
    assert_eq!(
        on_floor(
            engine,
            coord(engine, client),
            "mourning_bloated_toad_yellow"
        ),
        0
    );

    // Loading, and taking the toad out again.
    let t = use_on(
        engine,
        client,
        "mourning_bloated_toad_red",
        "mourning_paint_gun",
    );
    messaged(&t, "You put the dye-filled toad in to the firing chamber.");
    assert_eq!(held(engine, client, "mourning_bloated_toad_red"), 0);
    assert_eq!(loaded(engine, client), 1);
    item_op(engine, client, 1, "mourning_paint_gun");
    assert_eq!(held(engine, client, "mourning_bloated_toad_red"), 1);
    assert_eq!(loaded(engine, client), 0);
    use_on(
        engine,
        client,
        "mourning_bloated_toad_red",
        "mourning_paint_gun",
    );

    if !full {
        let t = item_op(engine, client, 2, "mourning_paint_gun");
        messaged(&t, "You need to have a Ranged level of 60.");
        assert!(
            !wearing(engine, client, "mourning_paint_gun"),
            "under 60 Ranged"
        );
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
    }
    item_op(engine, client, 2, "mourning_paint_gun");
    assert!(wearing(engine, client, "mourning_paint_gun"), "wielded");

    // The wrong sheep is not dyed, and the toad is spent.
    let mut t = Conversation::default();
    for _ in 0..30 {
        reload(engine, client, "red", 1);
        t = shoot_sheep(engine, client, "plaguesheep_2");
        assert_eq!(
            loaded(engine, client),
            0,
            "the toad is fired (first block, worn {}, chat {:?}, texts {:?}, coord {:?})",
            wearing(engine, client, "mourning_paint_gun"),
            t.messages,
            t.texts,
            coord(engine, client)
        );
        if !t.messages.is_empty() {
            break;
        }
    }
    messaged(
        &t,
        "I'm sure I was told to dye them the same colour as they are now",
    );
    assert_eq!(dyed(engine, client), [0; 4]);

    // Before all four the Head Mourner waits.
    unwield(engine, client);
    let t = talk(engine, client, "head_mourner_2372", &[]);
    says(&t, "Not yet, but I'm working on it.");
    assert_eq!(var(engine, client, "varplayer_517"), 3);

    // Each group takes its own colour.
    for (i, colour) in COLOURS.iter().enumerate() {
        let toad = format!("mourning_bloated_toad_{colour}");
        if held(engine, client, &toad) == 0 {
            hand(engine, client, &toad, 1);
        }
        let sheep = format!("plaguesheep_{}", i + 1);
        for _ in 0..30 {
            if dyed(engine, client)[i] == 1 {
                break;
            }
            reload(engine, client, colour, i as i32 + 1);
            let t = shoot_sheep(engine, client, &sheep);
            assert_eq!(
                loaded(engine, client),
                0,
                "the toad is fired (colour {colour}, worn {}, chat {:?}, texts {:?}, coord {:?})",
                wearing(engine, client, "mourning_paint_gun"),
                t.messages,
                t.texts,
                coord(engine, client)
            );
        }
        assert_eq!(
            dyed(engine, client)[i],
            1,
            "{sheep} is dyed {colour}: sheep {:?}, player {:?}, aim {}",
            npcs(engine, &sheep),
            coord(engine, client),
            var(engine, client, "mourning_gun_aim")
        );
        unwield(engine, client);
    }

    let t = talk(engine, client, "head_mourner_2372", &[]);
    says(&t, "Yes, it is done. What next?");
    says(&t, "Return when you have fulfilled the task.");
    assert_eq!(var(engine, client, "varplayer_517"), 4);
}

/// Leaves the device worn and loaded with `colour`'s toad (ammo `ammo`): it loads only in the
/// backpack and wields only when loaded.
fn reload(engine: &mut Engine, client: &mut HarnessClient, colour: &str, ammo: i32) {
    if wearing(engine, client, "mourning_paint_gun") {
        if loaded(engine, client) == ammo {
            return;
        }
        unwield(engine, client);
    }
    if loaded(engine, client) != 0 {
        item_op(engine, client, 1, "mourning_paint_gun");
    }
    let toad = format!("mourning_bloated_toad_{colour}");
    if held(engine, client, &toad) == 0 {
        hand(engine, client, &toad, 1);
    }
    use_on(engine, client, &toad, "mourning_paint_gun");
    item_op(engine, client, 2, "mourning_paint_gun");
}

const PILE: (u16, u16) = (2487, 3374);
const PRESS: (u16, u16) = (2484, 3374);
const SACKS: [(&str, u16, u16, u8); 3] = [
    ("mourning_sack_full1", 2517, 3313, 0),
    ("mourning_sack_full2", 2531, 3290, 1),
    ("mourning_sack_full3", 2467, 3288, 0),
];
const COOKS_RANGE: (u16, u16) = (3212, 3215);
const HITPOINTS: usize = 3;
const THIEVING: usize = 17;

/// Uses a carried item on a loc.
fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let slot = slot_of(engine, client, obj) as u16;
    let (loc, obj) = (id(engine, "loc", loc), id(engine, "obj", obj));
    client.op_loc_t(x, z, loc, BACKPACK, slot, obj);
    shown(engine, client, &[])
}

/// Uses a carried item on another, the target being the one a script is keyed on.
fn mix(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) -> Conversation {
    use_on(engine, client, used, target)
}

fn xp_of(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

/// Mourning's End Part I from the plague task to the end: Elena, the apples, the toxin, the
/// grain stores, the Head Mourner's discovery, the reward and Arianwyn. The still itself is the
/// 289 one (regicide) and has its own tests: the barrel of naphtha is handed over.
#[test]
fn the_player_makes_the_toxin_and_finishes_the_quest() {
    play("mourning5", |engine, client| {
        toxin_part(engine, client, false)
    });
}

/// `full`: the player got here by playing the parts before, so nothing is put in place.
fn toxin_part(engine: &mut Engine, client: &mut HarnessClient, full: bool) {
    if !full {
        set_var(engine, client, "varplayer_517", 4);
    }
    // Elena is at home once Plague City is done.
    set_var(engine, client, "elenaquest", 29);
    set_var(engine, client, "elenaquest_extra_bits", 1 << 1);
    // The cook lets nobody else use his range.
    set_var(engine, client, "cookquest", 2);
    {
        let player = engine.harness_player_mut(client.pid).unwrap();
        for level in player.stats.levels.iter_mut() {
            *level = 99;
        }
        for level in player.stats.base_levels.iter_mut() {
            *level = 99;
        }
        player.stats.xp[HITPOINTS] = 1_000_000;
        player.stats.xp[THIEVING] = 1_000_000;
        rs_test::life::set(player, 990);
    }
    let (hp0, thieving0) = (
        xp_of(engine, client, HITPOINTS),
        xp_of(engine, client, THIEVING),
    );
    assert!(
        on_floor(engine, (2486, 3374), "regicide_barrel_empty") >= 1,
        "an empty barrel lies by the apples"
    );

    // An apple from the pile.
    tele(engine, client, (PILE.0 - 1, PILE.1), 0);
    let t = op_loc(engine, client, 1, "mourning_orchard_applepile", PILE, &[]);
    messaged(&t, "You take a rotten apple.");
    assert_eq!(held(engine, client, "rottenapples"), 1);

    // Elena takes the apple and tests it for a minute.
    let t = talk(engine, client, "elena2", &["Well I'll start from..."]);
    assert_eq!(
        quest_bits(engine, client, 19, 3),
        2,
        "asked for an apple: {:?} chat {:?}",
        t.texts,
        t.messages
    );
    let t = talk(engine, client, "elena2", &[]);
    says(&t, "You hand Elena the rotten apple.");
    assert_eq!(held(engine, client, "rottenapples"), 0);
    assert_eq!(quest_bits(engine, client, 19, 3), 3);
    settle(engine, client, 110);
    assert_eq!(quest_bits(engine, client, 19, 3), 4);
    let t = talk(engine, client, "elena2", &[]);
    says(&t, "Elena hands you a large sieve.");
    assert_eq!(held(engine, client, "mourning_sieve"), 1);
    assert_eq!(var(engine, client, "varplayer_517"), 5);

    // Apples to mush: a barrel scooped from the pile, pressed in the orchard.
    if full {
        let obj = id(engine, "obj", "regicide_barrel_empty");
        tele(engine, client, (2486, 3374), 0);
        client.op_obj(3, 2486, 3374, obj);
        settle(engine, client, 4);
    } else {
        hand(engine, client, "regicide_barrel_empty", 1);
    }
    tele(engine, client, (PILE.0 - 1, PILE.1), 0);
    let slot = slot_of(engine, client, "regicide_barrel_empty") as u16;
    let (pile, barrel) = (
        id(engine, "loc", "mourning_orchard_applepile"),
        id(engine, "obj", "regicide_barrel_empty"),
    );
    client.op_loc_t(PILE.0, PILE.1, pile, BACKPACK, slot, barrel);
    shown(engine, client, &[]);
    assert_eq!(held(engine, client, "applebarrel_full"), 1);
    use_on_loc(
        engine,
        client,
        "applebarrel_full",
        "mourning_orchard_applebarrel_empty",
        PRESS,
    );
    assert_eq!(held(engine, client, "mourning_applebarrel_mush"), 1);

    // Naphtha from the still, the sieve and the range.
    hand(engine, client, "regicide_barrel_naphtha", 1);
    mix(
        engine,
        client,
        "mourning_applebarrel_mush",
        "regicide_barrel_naphtha",
    );
    assert_eq!(held(engine, client, "mourning_applebarrel_naphtha_mush"), 1);
    assert_eq!(held(engine, client, "regicide_barrel_empty"), 1);
    mix(
        engine,
        client,
        "mourning_applebarrel_naphtha_mush",
        "mourning_sieve",
    );
    assert_eq!(held(engine, client, "mourning_toxic_naphtha"), 1);
    beside(engine, client, COOKS_RANGE, 0);
    use_on_loc(
        engine,
        client,
        "mourning_toxic_naphtha",
        "cooksquestrange",
        COOKS_RANGE,
    );
    assert_eq!(
        held(engine, client, "mourning_apple_toxin"),
        2,
        "toxin: naphtha {}, coord {:?}",
        held(engine, client, "mourning_toxic_naphtha"),
        coord(engine, client)
    );
    assert_eq!(held(engine, client, "mourning_toxic_naphtha"), 0);

    // Two of the three grain stores take it.
    for (i, (sack, x, z, level)) in SACKS.iter().take(2).enumerate() {
        // The stores stand against walls: try the tiles round each until one reaches it.
        let t = [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (2, 0),
            (0, 2),
            (2, 1),
            (1, 2),
        ]
        .into_iter()
        .map(|(dx, dz): (i32, i32)| ((i32::from(*x) + dx) as u16, (i32::from(*z) + dz) as u16))
        .filter(|&(a, b)| walkable(a, *level, b))
        .find_map(|at| {
            tele(engine, client, at, *level);
            let slot = slot_of(engine, client, "mourning_apple_toxin") as u16;
            let (loc, obj) = (
                id(engine, "loc", sack),
                id(engine, "obj", "mourning_apple_toxin"),
            );
            client.op_loc_t(*x, *z, loc, BACKPACK, slot, obj);
            let t = shown(engine, client, &[]);
            (!t.messages.iter().any(|m| m == "I can't reach that!")).then_some(t)
        })
        .unwrap_or_else(|| panic!("{sack} was never reached"));
        says(&t, "You add the toxin to the grain");
        assert_eq!(quest_bits(engine, client, 22 + i as u32, 1), 1);
    }
    assert_eq!(held(engine, client, "mourning_apple_toxin"), 0);
    assert_eq!(var(engine, client, "varplayer_517"), 6);

    let t = talk(engine, client, "elena2", &[]);
    says(&t, "It's all done.");
    assert_eq!(quest_bits(engine, client, 19, 3), 6);

    // The Head Mourner's discovery ends the quest.
    let t = talk(engine, client, "head_mourner_2372", &[]);
    says(&t, "This is good news");
    says(&t, "Report in regularly and I will see that you get a copy");
    assert_eq!(var(engine, client, "varplayer_517"), 8);
    settle(engine, client, 5);
    assert_eq!(xp_of(engine, client, HITPOINTS) - hp0, 250_000);
    assert_eq!(xp_of(engine, client, THIEVING) - thieving0, 250_000);

    let t = talk(engine, client, "head_mourner_2372", &[]);
    says(&t, "Do you have the key to the excavation site yet?");

    // Arianwyn: told of the temple once, then reminded.
    let t = op_at(engine, client, 1, "wtl_arianwyn_0", (2352, 3172), &[]);
    says(&t, "They have rediscovered the Temple of Light?");
    let t = op_at(engine, client, 1, "wtl_arianwyn_0", (2352, 3172), &[]);
    says(&t, "We cannot allow the power in the temple of light");
}

/// From not started to complete with one player: only the prerequisite quests and the levels are
/// set, never the quest's own stage or bits.
#[test]
fn the_whole_quest() {
    play("mourning6", |engine, client| {
        arianwyn_part(engine, client, false);
        disguise_part(engine, client, true);
        headquarters_part(engine, client, true);
        sheep_part(engine, client, true);
        toxin_part(engine, client, true);
        // Completion recounts every finished quest: Big Chompy 2, Sheep Herder 4, Roving Elves 1,
        // Plague City 1, Cook's Assistant 1 and this quest's 2.
        assert_eq!(var(engine, client, "qp"), 2 + 4 + 1 + 1 + 1 + 2);
    });
}
