//! A Soul's Bane at 647 (`quests/quest_souls_bane`): Launa's start and the quest-list wiring.
//! Dialogue is the wiki transcript (oldid 517232).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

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

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "soulbane", stage);
    client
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

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "289 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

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
            let more = converse(engine, client, choices, 300);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            first.extend(more.texts);
            last.texts = first;
            last.messages.extend(more.messages);
            return last;
        }
    }
    panic!("{npc} was never reached: {:?}", last.messages);
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

#[test]
fn launa_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_start", 0);
        let t = talk_near(
            engine,
            &mut client,
            "soulbane_launa_multi",
            &["Accept quest"],
        );
        says(&t, &["You would do that? Oh thank you so much!"]);
        assert_eq!(var(engine, &client, "soulbane") & 31, 1);
    });
}

#[test]
fn launa_turned_down_leaves_it_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_decline", 0);
        let t = talk_near(
            engine,
            &mut client,
            "soulbane_launa_multi",
            &["Not right now"],
        );
        says(&t, &["How could you say such a thing? Get away from me!"]);
        assert_eq!(var(engine, &client, "soulbane") & 31, 0);
    });
}

#[test]
fn launa_reminds_a_started_player() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_again", 1);
        let t = talk_near(engine, &mut client, "soulbane_launa_multi", &[]);
        says(
            &t,
            &["Go into the rift beside me and find my husband and son!"],
        );
    });
}

/// The rift rope (`soulbane_falloff2_rope_multi`, l51_53 46,60): a rope used on the rift
/// is tied on (`soulbane_riftrope_pres`), then Enter climbs down into the first room.
#[test]
fn rope_down_after_start() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_rope", 1);
        let rift = id(engine, "loc", "soulbane_falloff2_rope_multi");
        let rope = *engine.cache.objs.debugnames.get("rope").expect("rope");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let (rx, rz): (u16, u16) = (51 * 64 + 46, 53 * 64 + 60);
        let at = [(-1i16, 0i16), (1, 0), (0, -1), (0, 1), (-2, 0), (0, -2)]
            .into_iter()
            .map(|(dx, dz)| (rx.wrapping_add_signed(dx), rz.wrapping_add_signed(dz)))
            .find(|&(x, z)| walkable(x, 0, z))
            .expect("a tile beside the rift");
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, rope, 1);
        settle(engine, &mut client, 2);
        // Entering before the rope is tied does nothing.
        client.op_loc(1, rx, rz, rift);
        settle(engine, &mut client, 8);
        assert_eq!(var(engine, &client, "soulbane2") >> 11 & 1, 0);
        client.op_loc_t(rx, rz, rift, BACKPACK, 0, rope);
        settle(engine, &mut client, 8);
        assert_eq!(var(engine, &client, "soulbane2") >> 11 & 1, 1, "rope tied");
        client.op_loc(1, rx, rz, rift);
        settle(engine, &mut client, 12);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            (c.x() >> 6, c.z() >> 6, c.y()),
            (47, 81, 0),
            "in the rage room"
        );
    });
}

// ---- Part 2: the rage room (wiki oldid 517232: weapon rack, four creatures, x10 damage) ----

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn kills(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "soulbane_unprotected") >> 1 & 0xfff
}

/// In the rage room at the rack, quest started; the rack is used and `weapon` picked.
fn at_rack(engine: &mut Engine, name: &str, weapon: &str) -> HarnessClient {
    let mut client = login(engine, name, 1);
    engine.harness_telejump(client.pid, 47 * 64 + 5, 0, 81 * 64 + 58);
    settle(engine, &mut client, 3);
    let rack = id(engine, "loc", "soulbane_rack_multi");
    client.op_loc(1, 47 * 64 + 4, 81 * 64 + 59, rack);
    let t = converse(engine, &mut client, &[weapon], 300);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    settle(engine, &mut client, 4);
    client
}

fn wield(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    let obj = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let slot = {
        let p = engine.harness_player(client.pid).unwrap();
        (0..28)
            .find(|&s| p.invs[&inv].has_at(s, obj))
            .expect("its slot")
    };
    client.if_button(2, BACKPACK, slot, obj);
    settle(engine, client, 3);
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    assert!(engine.harness_player(client.pid).unwrap().invs[&worn].has_at(3, obj));
}

/// Attacks the nearest `creature` at 1 hitpoint until the kill count passes `want` (bounded).
fn slay(engine: &mut Engine, client: &mut HarnessClient, creature: &str, want: i32) {
    let mut seen: Vec<String> = Vec::new();
    for tick in 0..300 {
        if kills(engine, client) >= want {
            return;
        }
        if tick % 10 == 0 {
            if let Some((nid, ..)) = npcs(engine, creature).into_iter().next() {
                engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
                client.op_npc(2, nid);
            }
        }
        life::set(
            engine.harness_player_mut(client.pid).unwrap(),
            99 * life::SCALE,
        );
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        seen.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    let near: Vec<_> = npcs(engine, creature)
        .into_iter()
        .map(|(nid, x, z, _)| {
            let hp = engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize];
            (x, z, hp)
        })
        .collect();
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    panic!(
        "kills still {} (want {want}); player at {},{}; {creature} {near:?}; messages {seen:?}",
        kills(engine, client),
        c.x(),
        c.z()
    );
}

#[test]
fn rack_gives_the_weapon_and_the_creatures_come() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let client = at_rack(engine, "sb_rack", "Anger sword");
        assert_eq!(held(engine, &client, "soulbane_anger_swordq"), 1);
        assert_eq!(
            var(engine, &client, "soulbane2") >> 6 & 7,
            1,
            "sword missing from rack"
        );
        for c in [
            "soulbane_anger_bear",
            "angry_unicorn",
            "angry_giant_rat",
            "soulbane_anger_goblin",
        ] {
            assert_eq!(npcs(engine, c).len(), 1, "{c} spawned");
        }
    });
}

#[test]
fn wrong_weapon_does_no_harm() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_rack(engine, "sb_wrong", "Anger sword");
        wield(engine, &mut client, "soulbane_anger_swordq");
        let (nid, ..) = npcs(engine, "soulbane_anger_bear")[0];
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        for tick in 0..80 {
            if tick % 10 == 0 {
                client.op_npc(2, nid);
            }
            life::set(
                engine.harness_player_mut(client.pid).unwrap(),
                99 * life::SCALE,
            );
            client.send(ClientProt::NoTimeout, &[]);
            engine.tick();
        }
        assert_eq!(kills(engine, &client), 0);
        let hp = engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize];
        assert_eq!(hp, 1, "the bear was not hurt by the sword");
    });
}

#[test]
fn rage_room_flow() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_rack(engine, "sb_rage", "Anger sword");
        wield(engine, &mut client, "soulbane_anger_swordq");
        slay(engine, &mut client, "angry_unicorn", 1);
        assert_eq!(kills(engine, &client), 1);
        assert_eq!(npcs(engine, "angry_unicorn").len(), 1, "it comes back");
        // No experience for the kill.
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.base_levels[0],
            1
        );
        set_var(
            engine,
            &client,
            "soulbane_unprotected",
            var(engine, &client, "soulbane_unprotected") & !(0xfff << 1) | 9 << 1,
        );
        slay(engine, &mut client, "angry_unicorn", 10);
        // The rage cutscene (transcript wayback 2016): the player's line, then Launa and Tolna.
        let scene = converse(engine, &mut client, &[], 300);
        says(&scene, &["Wow! How did I do that?", "TOLNA !!!!!"]);
        settle(engine, &mut client, 10);
        assert_eq!(var(engine, &client, "soulbane") & 31, 2, "rage room done");
        assert_eq!(
            var(engine, &client, "soulbane2") >> 5 & 1,
            1,
            "the flames are gone"
        );
        assert_eq!(var(engine, &client, "soulbane2") >> 6 & 7, 0, "rack reset");
        for c in [
            "soulbane_anger_bear",
            "angry_unicorn",
            "angry_giant_rat",
            "soulbane_anger_goblin",
        ] {
            assert!(npcs(engine, c).is_empty(), "{c} cleared");
        }
        assert_eq!(held(engine, &client, "soulbane_anger_swordq"), 0);
    });
}

// ---- Part 3: the fear and confusion rooms (wiki oldid 517232) ----

fn bits(engine: &Engine, client: &HarnessClient, name: &str, lo: u32, width: u32) -> i32 {
    var(engine, client, name) >> lo & ((1 << width) - 1)
}

fn set_bits(
    engine: &mut Engine,
    client: &HarnessClient,
    name: &str,
    lo: u32,
    width: u32,
    value: i32,
) {
    let old = var(engine, client, name);
    let mask = ((1i64 << width) - 1) as i32;
    set_var(
        engine,
        client,
        name,
        old & !(mask << lo) | (value & mask) << lo,
    );
}

/// A walkable tile within two of (x, z), so a loc there can be reached.
fn beside(x: u16, z: u16) -> (u16, u16) {
    for r in 1..=2i16 {
        for (dx, dz) in [
            (0, -r),
            (0, r),
            (-r, 0),
            (r, 0),
            (r, r),
            (-r, -r),
            (r, -r),
            (-r, r),
        ] {
            let (tx, tz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
            if walkable(tx, 0, tz) {
                return (tx, tz);
            }
        }
    }
    panic!("no walkable tile beside {x},{z}");
}

fn messages(engine: &mut Engine, client: &mut HarnessClient, ticks: usize, seen: &mut Vec<String>) {
    for _ in 0..ticks {
        life::set(
            engine.harness_player_mut(client.pid).unwrap(),
            99 * life::SCALE,
        );
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        let packets = client.packets();
        seen.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        seen.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
}

fn said_in(seen: &[String], needle: &str) -> bool {
    seen.iter().any(|m| m.contains(needle))
}

/// The xp of level 99, in tenths.
const XP_99: i32 = 130_344_310;

const FEAR_BASE: (u16, u16) = (47 * 64, 81 * 64);

/// Kills one creature of `name` (at 1 hitpoint) with bare hands; bounded retries.
fn kill_one(engine: &mut Engine, client: &mut HarnessClient, name: &str, seen: &mut Vec<String>) {
    for tick in 0..400 {
        let Some((nid, ..)) = npcs(engine, name).into_iter().next() else {
            return;
        };
        if tick % 8 == 0 {
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
            client.op_npc(2, nid);
        }
        messages(engine, client, 1, seen);
    }
    panic!("{name} would not die; messages {seen:?}");
}

#[test]
fn fear_five_kills_opens_exit() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_fear", 2);
        set_bits(engine, &client, "soulbane2", 5, 1, 1);
        set_bits(engine, &client, "soulbane_unprotected2", 4, 1, 1);
        // The black hole at the east end of the rage room leads into the fear room.
        let exit = id(engine, "loc", "soul_bane_awall_void_exit");
        let (bx, bz) = beside(FEAR_BASE.0 + 29, FEAR_BASE.1 + 44);
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        client.op_loc(1, FEAR_BASE.0 + 30, FEAR_BASE.1 + 44, exit);
        let mut entry = Vec::new();
        messages(engine, &mut client, 12, &mut entry);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            (c.x() - FEAR_BASE.0, c.z() - FEAR_BASE.1),
            (41, 44),
            "in the fear room"
        );
        assert!(said_in(&entry, "Hmmm, no light sources."), "{entry:?}");
        converse(engine, &mut client, &[], 60);
        // The dark hole at 38,45 (hole 5): the reaper is behind hole 5 each time.
        let hole = id(engine, "loc", "soul_bane_fwall_void5");
        let mut seen = Vec::new();
        for round in 1..=5 {
            set_bits(engine, &client, "soulbane", 5, 4, 5);
            set_bits(engine, &client, "soulbane_unprotected", 0, 1, 0);
            life::set(
                engine.harness_player_mut(client.pid).unwrap(),
                99 * life::SCALE,
            );
            let (hx, hz) = beside(FEAR_BASE.0 + 38, FEAR_BASE.1 + 45);
            for _ in 0..10 {
                engine.harness_telejump(client.pid, hx, 0, hz);
                settle(engine, &mut client, 6);
                client.op_loc(1, FEAR_BASE.0 + 38, FEAR_BASE.1 + 45, hole);
                settle(engine, &mut client, 8);
                if !npcs(engine, "soulbane_fear_reaper").is_empty()
                    || bits(engine, &client, "soulbane", 18, 5) >= round
                {
                    break;
                }
            }
            // The player's own auto-retaliation can kill a fresh reaper before the poll sees it.
            if bits(engine, &client, "soulbane", 18, 5) < round {
                assert_eq!(
                    npcs(engine, "soulbane_fear_reaper").len(),
                    1,
                    "round {round}: a reaper came out"
                );
                kill_one(engine, &mut client, "soulbane_fear_reaper", &mut seen);
            }
            messages(engine, &mut client, 6, &mut seen);
            assert_eq!(
                bits(engine, &client, "soulbane", 18, 5),
                round,
                "kill tally"
            );
        }
        // The kill messages can land inside settle() when the player kills the reaper unprompted,
        // so the end state is asserted instead of the text.
        assert_eq!(
            bits(engine, &client, "soulbane2", 9, 1),
            1,
            "a hole became the exit"
        );
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 3, "fear room done");
    });
}

const CONF: [&str; 5] = [
    "soulbane_confu_creeper",
    "soulbane_confu_creeper_fake1",
    "soulbane_confu_creeper_fake2",
    "soulbane_confu_creeper_fake3",
    "soulbane_confu_creeper_fake4",
];

#[test]
fn confusion_fake_zero_damage_and_real_kill_removes_door() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_conf", 3);
        set_bits(engine, &client, "soulbane2", 9, 1, 1);
        let exit = id(engine, "loc", "soulbane_fwall_exit_multi");
        let (bx, bz) = beside(FEAR_BASE.0 + 38, FEAR_BASE.1 + 51);
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        client.op_loc(1, FEAR_BASE.0 + 38, FEAR_BASE.1 + 51, exit);
        settle(engine, &mut client, 14);
        for c in CONF {
            assert_eq!(npcs(engine, c).len(), 1, "{c} in the confusion room");
        }
        // A fake beast takes 0 damage, says so, and goes away on the eighth hit.
        let mut seen = Vec::new();
        let (fid, ..) = npcs(engine, CONF[1])[0];
        set_bits(engine, &client, "soulbane_unprotected", 13, 4, 6);
        for tick in 0..400 {
            if npcs(engine, CONF[1]).is_empty() {
                break;
            }
            if tick % 8 == 0 {
                client.op_npc(2, fid);
            }
            messages(engine, &mut client, 1, &mut seen);
        }
        assert!(
            seen.iter().any(|m| m == "Is this creature even real?"),
            "{seen:?}"
        );
        assert!(
            seen.iter().any(|m| m == "The creature wasn't even real."),
            "{seen:?}"
        );
        assert!(npcs(engine, CONF[1]).is_empty(), "the fake vanished");
        // Killing the real one: hallucination line, a door vanishes, all five are back.
        // One kill only: the real beast is back at once, so wait for the first door to go.
        let (rid, ..) = npcs(engine, CONF[0])[0];
        engine.get_npc_mut(rid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        for tick in 0..400 {
            if bits(engine, &client, "soulbane", 13, 5) != 0 {
                break;
            }
            if tick % 8 == 0 {
                if let Some((nid, ..)) = npcs(engine, CONF[0]).into_iter().next() {
                    engine.get_npc_mut(nid).unwrap().npc.stats.levels
                        [NpcStat::Hitpoints as usize] = 1;
                    client.op_npc(2, nid);
                }
            }
            messages(engine, &mut client, 1, &mut seen);
        }
        settle(engine, &mut client, 6);
        assert!(
            seen.iter()
                .any(|m| m == "Those other monsters were just hallucinations!"),
            "{seen:?}"
        );
        assert_eq!(
            bits(engine, &client, "soulbane", 13, 5).count_ones(),
            1,
            "one door gone"
        );
        for c in CONF {
            assert_eq!(npcs(engine, c).len(), 1, "{c} respawned");
        }
        // The fifth real kill opens the last door.
        set_bits(engine, &client, "soulbane", 13, 4, 15);
        kill_one(engine, &mut client, CONF[0], &mut seen);
        messages(engine, &mut client, 6, &mut seen);
        assert_eq!(bits(engine, &client, "soulbane", 13, 5), 31);
        assert_eq!(
            bits(engine, &client, "soulbane2", 10, 1),
            1,
            "the last door is open"
        );
        let scene = converse(engine, &mut client, &[], 300);
        says(&scene, &["Leave me... But I don't want to"]);
        assert!(said_in(&seen, "Aha! The exit is now clear!"), "{seen:?}");
        assert_eq!(
            bits(engine, &client, "soulbane", 0, 5),
            4,
            "confusion room done"
        );
        // The confusion exit leads into the hope room.
        settle(engine, &mut client, 6);
        let c = rift_top(engine, &client);
        assert_eq!(
            (c.0 - FEAR_BASE.0, c.1 - FEAR_BASE.1),
            (13, 26),
            "in the hope room"
        );
        // (Tolna's Voice arrives while the dialogue is being read; the stage 4 rope loop below asserts that line.)
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 4, "curroom: hope");
    });
}

// ---- Part 1: narration, exits and re-entry (transcript wayback 2016-04-30) ----

fn rift_top(engine: &Engine, client: &HarnessClient) -> (u16, u16, u8) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

/// Climbs down the tied rope at the rift; returns the messages seen.
fn rope_in(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    set_bits(engine, client, "soulbane2", 11, 1, 1);
    let rift = id(engine, "loc", "soulbane_falloff2_rope_multi");
    let (rx, rz): (u16, u16) = (51 * 64 + 46, 53 * 64 + 60);
    let at = [(-1i16, 0i16), (1, 0), (0, -1), (0, 1), (-2, 0), (0, -2)]
        .into_iter()
        .map(|(dx, dz)| (rx.wrapping_add_signed(dx), rz.wrapping_add_signed(dz)))
        .find(|&(x, z)| walkable(x, 0, z))
        .expect("a tile beside the rift");
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    settle(engine, client, 3);
    client.op_loc(1, rx, rz, rift);
    let mut seen = Vec::new();
    messages(engine, client, 12, &mut seen);
    seen
}

fn leave(engine: &mut Engine, client: &mut HarnessClient, name: &str, x: u16, z: u16) {
    let exit = id(engine, "loc", name);
    let (bx, bz) = beside(FEAR_BASE.0 + x, FEAR_BASE.1 + z);
    engine.harness_telejump(client.pid, bx, 0, bz);
    settle(engine, client, 3);
    client.op_loc(1, FEAR_BASE.0 + x, FEAR_BASE.1 + z, exit);
    settle(engine, client, 12);
    assert_eq!(
        rift_top(engine, client),
        (51 * 64 + 46, 53 * 64 + 59, 0),
        "back at the rift top"
    );
}

#[test]
fn rooms_one_to_three_in_order() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_rooms", 1);
        // Rage: Tolna's Voice on entry, and the room's exit returns to the rift top.
        let seen = rope_in(engine, &mut client);
        assert!(
            seen.iter().any(|m| m.starts_with(
                "Tolna's Voice: Why should I, Tolna, be trapped in such a wretched place?"
            )),
            "{seen:?}"
        );
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 1, "curroom: rage");
        leave(engine, &mut client, "soul_bane_awall_void_small", 7, 61);
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 0);
        // Rage done: the rope now leads to the fear room.
        set_bits(engine, &client, "soulbane", 0, 5, 2);
        set_bits(engine, &client, "soulbane2", 5, 1, 1);
        set_bits(engine, &client, "soulbane_unprotected2", 4, 1, 1);
        let seen = rope_in(engine, &mut client);
        assert!(
            seen.iter()
                .any(|m| m.starts_with("Tolna's Voice: It's so quiet and dark.")),
            "{seen:?}"
        );
        let c = rift_top(engine, &client);
        assert_eq!(
            (c.0 - FEAR_BASE.0, c.1 - FEAR_BASE.1),
            (41, 44),
            "re-entered the fear room"
        );
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 2, "curroom: fear");
        converse(engine, &mut client, &[], 60);
        leave(engine, &mut client, "soul_bane_fwall_void_small", 46, 61);
        // Fear done: the rope now leads to the confusion room.
        set_bits(engine, &client, "soulbane", 0, 5, 3);
        let seen = rope_in(engine, &mut client);
        assert!(
            seen.iter()
                .any(|m| m.starts_with("Tolna's Voice: Where am I? How long have I been here?")),
            "{seen:?}"
        );
        let c = rift_top(engine, &client);
        assert_eq!(
            (c.0 - FEAR_BASE.0, c.1 - FEAR_BASE.1),
            (52, 26),
            "re-entered the confusion room"
        );
        assert_eq!(
            bits(engine, &client, "soulbane", 9, 4),
            3,
            "curroom: confusion"
        );
        leave(engine, &mut client, "soul_bane_cwall_void_small", 52, 27);
        // Confusion done (4) and bridge built (5): the rope leads to the hope room.
        for stage in [4, 5] {
            set_bits(engine, &client, "soulbane", 0, 5, stage);
            let seen = rope_in(engine, &mut client);
            let c = rift_top(engine, &client);
            assert_eq!(
                (c.0 - FEAR_BASE.0, c.1 - FEAR_BASE.1),
                (13, 26),
                "re-entered the hope room at stage {stage}"
            );
            assert_eq!(bits(engine, &client, "soulbane", 9, 4), 4, "curroom: hope");
            let voiced = seen
                .iter()
                .any(|m| m.starts_with("Tolna's Voice: What's the point?"));
            assert_eq!(voiced, stage == 4, "{seen:?}");
            leave(engine, &mut client, "soul_bane_hwall_void_small", 13, 27);
        }
    });
}

/// Kills the hopeless creatures (at 1 hitpoint) until none of any size is left; bounded. They are
/// aggressive and the room is single combat, so only the one that has the player can be attacked:
/// each is tried in turn, whatever its size. Returns the kills by size, largest first.
fn kill_hopeless(
    engine: &mut Engine,
    client: &mut HarnessClient,
    seen: &mut Vec<String>,
) -> [usize; 3] {
    const SIZES: [&str; 3] = [
        "soulbane_hope_monst3",
        "soulbane_hope_monst2",
        "soulbane_hope_monst1",
    ];
    let count = |engine: &Engine| SIZES.map(|name| npcs(engine, name).len());
    // Fifteen kills, most attacks refused while another creature has the player: a new player's
    // rare hits did not always make it in time.
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in [0, 2] {
        player.stats.levels[stat] = 99;
        player.stats.base_levels[stat] = 99;
        player.stats.xp[stat] = XP_99;
    }
    // What the levels are worth in a fight is worked out on a click on a combat style.
    let weak = var(engine, client, "com_maxhit");
    client.if_button(1, com("combat_side:button1"), 0xFFFF, TypeId::NULL);
    messages(engine, client, 3, seen);
    let strong = var(engine, client, "com_maxhit");
    assert!(strong > weak, "the levels count: {weak} to {strong}");
    let mut kills = [0; 3];
    let mut before = count(engine);
    for tick in 0..2000 {
        if before == [0; 3] {
            return kills;
        }
        if tick % 8 == 0 {
            let list: Vec<_> = SIZES.iter().flat_map(|name| npcs(engine, name)).collect();
            let (nid, ..) = list[tick / 8 % list.len()];
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
            client.op_npc(2, nid);
        }
        messages(engine, client, 1, seen);
        let now = count(engine);
        for size in 0..3 {
            if now[size] >= before[size] {
                continue;
            }
            kills[size] += before[size] - now[size];
            if size < 2 {
                assert_eq!(
                    now[size + 1],
                    before[size + 1] + 1,
                    "a kill leaves the next smaller creature: {before:?} to {now:?}"
                );
            }
        }
        before = now;
    }
    panic!("the creatures would not die: {before:?} left; messages {seen:?}");
}

#[test]
fn hope_room_three_kills_each_then_the_bridge() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_hope", 4);
        let mut seen = rope_in(engine, &mut client);
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 4, "curroom: hope");
        assert_eq!(
            npcs(engine, "soulbane_hope_monst3").len(),
            5,
            "five full-size creatures"
        );
        // No bridge yet: the exit at 12,4 does nothing.
        let exit = id(engine, "loc", "soul_bane_hwall_void_exit");
        let (bx, bz) = beside(FEAR_BASE.0 + 12, FEAR_BASE.1 + 5);
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        client.op_loc(1, FEAR_BASE.0 + 12, FEAR_BASE.1 + 4, exit);
        settle(engine, &mut client, 8);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.y(),
            0,
            "still in the hope room"
        );
        assert_eq!(bits(engine, &client, "soulbane", 23, 1), 0, "no bridge yet");
        assert_eq!(
            kill_hopeless(engine, &mut client, &mut seen),
            [5, 5, 5],
            "five creatures, each killed three times"
        );
        messages(engine, &mut client, 10, &mut seen);
        let t = converse(engine, &mut client, &[], 60);
        assert!(
            said_in(&seen, "A bridge of hope!")
                || t.said("A bridge of hope! Tolna should feel that help is at hand by now!"),
            "{seen:?} {:?}",
            t.texts
        );
        assert!(
            npcs(engine, "soulbane_hope_monst1").is_empty(),
            "the creatures are gone for good"
        );
        assert_eq!(bits(engine, &client, "soulbane", 24, 4), 5, "five finished");
        assert_eq!(
            bits(engine, &client, "soulbane", 23, 1),
            1,
            "bridge appeared"
        );
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 5, "hope done");
        // Crossing the bridge leads to the Tolna room (l46_81 level 1).
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        client.op_loc(1, FEAR_BASE.0 + 12, FEAR_BASE.1 + 4, exit);
        settle(engine, &mut client, 12);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            (c.x(), c.z(), c.y()),
            (46 * 64 + 24, 81 * 64 + 28, 1),
            "in Tolna's room"
        );
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 5, "curroom: tolna");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Kills one Tolna head (at 1 hitpoint) from a tile beside it; bounded retries.
fn kill_head(engine: &mut Engine, client: &mut HarnessClient, name: &str, seen: &mut Vec<String>) {
    for tick in 0..400 {
        let Some((nid, x, z, level)) = npcs(engine, name).into_iter().next() else {
            return;
        };
        if tick % 8 == 0 {
            let at = (-1i16..=3)
                .flat_map(|dx| (-1i16..=3).map(move |dz| (dx, dz)))
                .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
                .find(|&(tx, tz)| walkable(tx, level, tz) && (tx, tz) != (x, z))
                .expect("a tile beside the head");
            engine.harness_telejump(client.pid, at.0, level, at.1);
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
            client.op_npc(2, nid);
        }
        messages(engine, client, 1, seen);
    }
    panic!("{name} would not die; messages {seen:?}");
}

#[test]
fn tolna_room_cutscene_three_heads_then_human_tolna() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_tolna", 5);
        set_bits(engine, &client, "soulbane", 23, 1, 1);
        set_bits(engine, &client, "soulbane", 24, 4, 5);
        let mut seen = rope_in(engine, &mut client);
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 4, "curroom: hope");
        // Crossing the bridge: Brana and Tolna talk, then the three heads stand.
        let exit = id(engine, "loc", "soul_bane_hwall_void_exit");
        let (bx, bz) = beside(FEAR_BASE.0 + 12, FEAR_BASE.1 + 5);
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        client.op_loc(1, FEAR_BASE.0 + 12, FEAR_BASE.1 + 4, exit);
        let t = converse(engine, &mut client, &[], 400);
        says(
            &t,
            &[
                "Son! Is that you? Please speak to me! Tolna?",
                "Why should I speak to you? Besides, I'm no longer the boy you once knew.",
                "Your father isn't lying.",
                "Hah! If that's the way you think, then you shall both die!",
            ],
        );
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 5, "curroom: tolna");
        assert_eq!(
            bits(engine, &client, "soulbane2", 12, 1),
            1,
            "the cutscene is seen"
        );
        for h in [
            "soulbane_final_tolna1",
            "soulbane_final_tolna2",
            "soulbane_final_tolna3",
        ] {
            assert_eq!(npcs(engine, h).len(), 1, "{h} stands in the room");
        }
        for (i, h) in [
            "soulbane_final_tolna1",
            "soulbane_final_tolna2",
            "soulbane_final_tolna3",
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                bits(engine, &client, "soulbane", 0, 5),
                5,
                "still hope done before the last head"
            );
            kill_head(engine, &mut client, h, &mut seen);
            assert_eq!(
                bits(engine, &client, "soulbane", 28 + i as u32, 1),
                1,
                "head {} dead",
                i + 1
            );
        }
        let t = converse(engine, &mut client, &[], 400);
        says(
            &t,
            &[
                "Sorry? What happened?",
                "Oh yeah. I was looking for the legacy of a civilisation that used to live down here.",
                "Thank you so much, I truly owe you for your help.",
                "I'm just glad I could help!",
            ],
        );
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 6, "Tolna defeated");
        assert_eq!(
            npcs(engine, "soulbane_tolna").len(),
            1,
            "Tolna is human again"
        );
        // Talking to him returns the player to the surface, where he waits.
        let (nid, tx, tz, tl) = npcs(engine, "soulbane_tolna").into_iter().next().unwrap();
        let at = (-2i16..=2)
            .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
            .map(|(dx, dz)| (tx.wrapping_add_signed(dx), tz.wrapping_add_signed(dz)))
            .find(|&(x, z)| walkable(x, tl, z) && (x, z) != (tx, tz))
            .expect("a tile beside Tolna");
        engine.harness_telejump(client.pid, at.0, tl, at.1);
        settle(engine, &mut client, 3);
        client.op_npc(1, nid);
        settle(engine, &mut client, 12);
        assert_eq!(
            rift_top(engine, &client),
            (51 * 64 + 46, 53 * 64 + 59, 0),
            "back at the rift top"
        );
        assert_eq!(
            bits(engine, &client, "soulbane", 31, 1),
            1,
            "Tolna is at the surface"
        );
        assert_eq!(bits(engine, &client, "soulbane", 9, 4), 0, "no room");
        assert!(engine.script_errors.take().is_empty());
    });
}

const DEFENCE: usize = 1;
const HITPOINTS: usize = 3;

fn xp_of(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

/// Back at the surface: the "Back at surface" transcript, then 1 quest point,
/// 500 Defence and Constitution xp and 500 coins (the scroll of bTdKskMTWCg).
#[test]
fn surface_tolna_finishes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_surface", 6 | i32::MIN);
        let qp = var(engine, &client, "qp");
        let defence = xp_of(engine, &client, DEFENCE);
        let hitpoints = xp_of(engine, &client, HITPOINTS);
        let t = talk_near(engine, &mut client, "soulbane_tolna_multi", &[]);
        says(
            &t,
            &[
                "Hello Tolna.",
                "What exactly happened to you down there?",
                "At least we have a warning. Did you manage to retrieve anything?",
                "Thanks. So what are you going to do now?",
                "You're welcome to go down there and practice fighting any time.",
                "You have completed A Soul's Bane!",
            ],
        );
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 13, "complete");
        assert_eq!(var(engine, &client, "qp"), qp + 1);
        assert_eq!(xp_of(engine, &client, DEFENCE) - defence, 5000);
        assert_eq!(xp_of(engine, &client, HITPOINTS) - hitpoints, 5000);
        assert_eq!(held(engine, &client, "coins"), 500);
        // Launa is gone once the quest is done.
        assert_eq!(bits(engine, &client, "soulbane2", 0, 1), 1);
        // Once only. No line after completion is sourced, so this click opens no box.
        let (nid, ..) = npcs(engine, "soulbane_tolna_multi")[0];
        talk_to(&mut client, nid);
        settle(engine, &mut client, 5);
        assert_eq!(held(engine, &client, "coins"), 500);
        assert_eq!(var(engine, &client, "qp"), qp + 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// After the quest the rope leads to the Dungeon of Tolna, and its creatures drop nothing.
#[test]
fn after_the_quest_the_rift_is_the_dungeon_of_tolna() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_after", 13 | i32::MIN);
        rope_in(engine, &mut client);
        assert_eq!(
            rift_top(engine, &client),
            (51 * 64 + 33, 153 * 64 + 30, 0),
            "beside the rope up"
        );
        let (nid, x, z, level) = npcs(engine, "soulbane_bear")
            .into_iter()
            .next()
            .expect("a dungeon bear");
        let at = [(-1i16, 0i16), (1, 0), (0, -1), (0, 1), (2, 0), (0, 2)]
            .into_iter()
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .find(|&(x, z)| walkable(x, level, z))
            .expect("a tile beside the bear");
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, &mut client, 2);
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        client.op_npc(2, nid);
        let mut seen = Vec::new();
        let mut died_at = (x, z);
        for _ in 0..100 {
            match npcs(engine, "soulbane_bear")
                .into_iter()
                .find(|n| n.0 == nid)
            {
                Some((_, x, z, _)) => died_at = (x, z),
                None => break,
            }
            messages(engine, &mut client, 1, &mut seen);
        }
        messages(engine, &mut client, 3, &mut seen);
        let bones = id(engine, "obj", "bones");
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        let dropped = engine
            .zones
            .zone(died_at.0, level, died_at.1)
            .is_some_and(|zone| {
                zone.visible_objs(me, engine.clock)
                    .any(|o| o.id() == bones && o.is_at(died_at.0, died_at.1))
            });
        assert!(!dropped, "no drop");
        assert!(engine.script_errors.take().is_empty());
    });
}

// ---- The whole quest, as a player plays it ----

/// Every piece of the rift the map places (l51_53) is named "Rift" with op Enter; a player
/// clicks whichever is in view, not only the one piece that shows the tied rope (46,60).
#[test]
fn rope_on_any_rift_piece_then_enter() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_piece", 1);
        let rope = *engine.cache.objs.debugnames.get("rope").expect("rope");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine.harness_telejump(client.pid, 51 * 64 + 45, 0, 53 * 64 + 60);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, rope, 1);
        settle(engine, &mut client, 3);
        let tie_on = id(engine, "loc", "soulbane_falloff8");
        client.op_loc_t(51 * 64 + 46, 53 * 64 + 59, tie_on, BACKPACK, 0, rope);
        settle(engine, &mut client, 30);
        assert_eq!(
            bits(engine, &client, "soulbane2", 11, 1),
            1,
            "rope tied from another piece"
        );
        assert_eq!(held(engine, &client, "rope"), 0);
        let enter = id(engine, "loc", "soulbane_falloff_10");
        client.op_loc(1, 51 * 64 + 47, 53 * 64 + 61, enter);
        settle(engine, &mut client, 30);
        let c = rift_top(engine, &client);
        assert_eq!((c.0 >> 6, c.1 >> 6, c.2), (47, 81, 0), "in the rage room");
    });
}

const RAGE_ROOM: (u16, u16) = (47 * 64, 81 * 64);

/// Clicks the placed loc from wherever the player stands (no teleport): the player has to
/// walk there. Returns once the player has been moved to another map square or level, or
/// after `ticks`.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    base: (u16, u16),
    at: (u16, u16),
    ticks: usize,
    seen: &mut Vec<String>,
) {
    let loc = id(engine, "loc", name);
    client.op_loc(1, base.0 + at.0, base.1 + at.1, loc);
    messages(engine, client, ticks, seen);
}

fn local(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = rift_top(engine, client);
    (c.0 - RAGE_ROOM.0, c.1 - RAGE_ROOM.1)
}

fn talk_on(engine: &mut Engine, client: &mut HarnessClient, npc: &str) -> Conversation {
    let (nid, ..) = npcs(engine, npc)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    client.op_npc(1, nid);
    let talk = converse(engine, client, &[], 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// From the first talk with Launa to the reward through the real triggers: no stage, varbit
/// or position is set by hand between them; only the rope is put in the pack and the
/// creatures are brought down to 1 hitpoint.
#[test]
fn whole_quest_from_launa_to_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "sb_whole", 0);
        let rope = *engine.cache.objs.debugnames.get("rope").expect("rope");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, rope, 1);
        let qp = var(engine, &client, "qp");
        let mut seen = Vec::new();
        talk_near(
            engine,
            &mut client,
            "soulbane_launa_multi",
            &["Accept quest"],
        );
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 1, "started");

        // The rope on the rift, then down.
        let tie_on = id(engine, "loc", "soulbane_falloff8");
        client.op_loc_t(51 * 64 + 46, 53 * 64 + 59, tie_on, BACKPACK, 0, rope);
        messages(engine, &mut client, 15, &mut seen);
        assert_eq!(bits(engine, &client, "soulbane2", 11, 1), 1, "rope tied");
        click(
            engine,
            &mut client,
            "soulbane_falloff_10",
            (51 * 64, 53 * 64),
            (47, 61),
            15,
            &mut seen,
        );
        assert_eq!(local(engine, &client), (5, 58), "in the rage room");

        // Rage. The rack's option box is read by `converse`, so nothing drains packets first.
        let rack = id(engine, "loc", "soulbane_rack_multi");
        client.op_loc(1, RAGE_ROOM.0 + 4, RAGE_ROOM.1 + 59, rack);
        let t = converse(engine, &mut client, &["Anger sword"], 300);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        settle(engine, &mut client, 4);
        wield(engine, &mut client, "soulbane_anger_swordq");
        for kill in 1..=10 {
            slay(engine, &mut client, "angry_unicorn", kill);
        }
        converse(engine, &mut client, &[], 300);
        messages(engine, &mut client, 10, &mut seen);
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 2, "rage done");
        click(
            engine,
            &mut client,
            "soul_bane_awall_void_exit",
            RAGE_ROOM,
            (30, 44),
            90,
            &mut seen,
        );
        assert_eq!(
            local(engine, &client),
            (41, 44),
            "walked out into the fear room"
        );
        converse(engine, &mut client, &[], 60);

        // Fear: look inside the holes until five reapers are dead.
        let holes: [(&str, (u16, u16)); 6] = [
            ("soul_bane_fwall_void", (57, 61)),
            ("soul_bane_fwall_void2", (60, 43)),
            ("soul_bane_fwall_void3", (55, 35)),
            ("soul_bane_fwall_void4", (44, 35)),
            ("soul_bane_fwall_void5", (38, 45)),
            ("soul_bane_fwall_void6", (38, 55)),
        ];
        for round in 1..=5 {
            for _ in 0..3 {
                for (hole, at) in holes {
                    if bits(engine, &client, "soulbane", 18, 5) >= round {
                        break;
                    }
                    click(engine, &mut client, hole, RAGE_ROOM, at, 60, &mut seen);
                    if !npcs(engine, "soulbane_fear_reaper").is_empty() {
                        kill_one(engine, &mut client, "soulbane_fear_reaper", &mut seen);
                        messages(engine, &mut client, 6, &mut seen);
                    }
                }
            }
            assert_eq!(
                bits(engine, &client, "soulbane", 18, 5),
                round,
                "reaper {round}"
            );
        }
        converse(engine, &mut client, &[], 60);
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 3, "fear done");
        click(
            engine,
            &mut client,
            "soulbane_fwall_exit_multi",
            RAGE_ROOM,
            (38, 51),
            90,
            &mut seen,
        );
        assert_eq!(
            local(engine, &client),
            (52, 26),
            "walked out into the confusion room"
        );
        converse(engine, &mut client, &[], 60);

        // Confusion: the real beast five times.
        for door in 1..=5 {
            for tick in 0..400 {
                if bits(engine, &client, "soulbane", 13, 5).count_ones() >= door {
                    break;
                }
                if tick % 8 == 0 {
                    if let Some((nid, ..)) = npcs(engine, CONF[0]).into_iter().next() {
                        engine.get_npc_mut(nid).unwrap().npc.stats.levels
                            [NpcStat::Hitpoints as usize] = 1;
                        client.op_npc(2, nid);
                    }
                }
                messages(engine, &mut client, 1, &mut seen);
            }
            assert_eq!(
                bits(engine, &client, "soulbane", 13, 5).count_ones(),
                door,
                "door {door}"
            );
        }
        messages(engine, &mut client, 6, &mut seen);
        converse(engine, &mut client, &[], 300);
        messages(engine, &mut client, 10, &mut seen);
        converse(engine, &mut client, &[], 60);
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 4, "confusion done");
        assert_eq!(
            local(engine, &client),
            (13, 26),
            "led on into the hope room"
        );

        // Hope: three kills each, then walk the bridge.
        assert_eq!(kill_hopeless(engine, &mut client, &mut seen), [5, 5, 5]);
        messages(engine, &mut client, 10, &mut seen);
        converse(engine, &mut client, &[], 60);
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 5, "hope done");
        click(
            engine,
            &mut client,
            "soul_bane_hwall_void_exit",
            RAGE_ROOM,
            (12, 4),
            90,
            &mut seen,
        );
        assert_eq!(
            rift_top(engine, &client),
            (46 * 64 + 24, 81 * 64 + 28, 1),
            "over the bridge to Tolna"
        );

        // Tolna: the three heads, then the man himself.
        converse(engine, &mut client, &[], 400);
        messages(engine, &mut client, 6, &mut seen);
        for h in [
            "soulbane_final_tolna1",
            "soulbane_final_tolna2",
            "soulbane_final_tolna3",
        ] {
            kill_one(engine, &mut client, h, &mut seen);
        }
        messages(engine, &mut client, 6, &mut seen);
        converse(engine, &mut client, &[], 400);
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 6, "Tolna defeated");
        // He says nothing as he takes the player up (no transcript line). `converse` sends nothing
        // while no box opens, which would idle the client out, so tick with `messages` instead.
        let (tolna, ..) = npcs(engine, "soulbane_tolna")[0];
        client.op_npc(1, tolna);
        messages(engine, &mut client, 20, &mut seen);
        assert_eq!(
            rift_top(engine, &client),
            (51 * 64 + 46, 53 * 64 + 59, 0),
            "back at the surface"
        );

        // The reward, walking from the rift to Tolna.
        let defence = xp_of(engine, &client, DEFENCE);
        let hitpoints = xp_of(engine, &client, HITPOINTS);
        let t = talk_on(engine, &mut client, "soulbane_tolna_multi");
        assert_eq!(xp_of(engine, &client, DEFENCE) - defence, 5000);
        assert_eq!(xp_of(engine, &client, HITPOINTS) - hitpoints, 5000);
        says(&t, &["You have completed A Soul's Bane!"]);
        assert_eq!(bits(engine, &client, "soulbane", 0, 5), 13, "complete");
        assert_eq!(var(engine, &client, "qp"), qp + 1);
        assert_eq!(held(engine, &client, "coins"), 500);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "no script errors"
        );
    });
}

// ---- 2011 combat facts (runescape.wiki, May 2011 revisions) ----

fn hp_of(engine: &mut Engine, nid: Nid) -> u16 {
    engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize]
}

/// Life points from the 2011 bestiary: Hopeless 260 (4290938), Confusion beast 280 (4290847).
#[test]
fn creatures_have_their_2011_life_points() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_lp", 4);
        rope_in(engine, &mut client);
        let (nid, ..) = npcs(engine, "soulbane_hope_monst3")[0];
        assert_eq!(hp_of(engine, nid), 260);
        set_bits(engine, &client, "soulbane", 0, 5, 3);
        leave(engine, &mut client, "soul_bane_hwall_void_small", 13, 27);
        rope_in(engine, &mut client);
        let (nid, ..) = npcs(engine, CONF[0])[0];
        assert_eq!(hp_of(engine, nid), 280);
    });
}

/// "Experience is still given" for hits on a hallucination (4277708).
#[test]
fn a_hit_on_a_hallucination_gives_xp() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_fakexp", 3);
        rope_in(engine, &mut client);
        converse(engine, &mut client, &[], 60);
        let (fid, ..) = npcs(engine, CONF[1])[0];
        let before = xp_of(engine, &client, HITPOINTS);
        let mut seen = Vec::new();
        for tick in 0..300 {
            if xp_of(engine, &client, HITPOINTS) > before {
                break;
            }
            if tick % 8 == 0 {
                // Keep the fake from vanishing on its eighth hit.
                set_bits(engine, &client, "soulbane_unprotected", 13, 4, 0);
                client.op_npc(2, fid);
            }
            messages(engine, &mut client, 1, &mut seen);
        }
        assert_eq!(hp_of(engine, fid), 280, "the hallucination takes no damage");
        assert!(xp_of(engine, &client, HITPOINTS) > before, "{seen:?}");
    });
}

/// Each time the player eats, the hopeless creature fought heals 75% of its current life
/// points (4290938).
#[test]
fn eating_heals_the_hopeless_creature() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sb_eat", 4);
        rope_in(engine, &mut client);
        converse(engine, &mut client, &[], 60);
        let food = id(engine, "obj", "lobster");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let obj = *engine.cache.objs.debugnames.get("lobster").unwrap();
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, obj, 1);
        let (nid, ..) = npcs(engine, "soulbane_hope_monst3")[0];
        let mut seen = Vec::new();
        client.op_npc(2, nid);
        messages(engine, &mut client, 12, &mut seen);
        // Any of the five may have attacked first, and that one is the one being fought.
        let all: Vec<Nid> = npcs(engine, "soulbane_hope_monst3")
            .iter()
            .map(|n| n.0)
            .collect();
        for &nid in &all {
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 100;
        }
        client.if_button(1, BACKPACK, 0, food);
        messages(engine, &mut client, 1, &mut seen);
        assert_eq!(held(engine, &client, "lobster"), 0, "eaten");
        let hps: Vec<_> = all.iter().map(|&nid| hp_of(engine, nid)).collect();
        let hp = *hps.iter().max().unwrap();
        // 175, less at most one hit of the player's own in that tick.
        assert!(hp > 110, "healed: {hps:?}; {seen:?}");
        // One that is not in the fight does not heal: it has at most the point that time gives.
        let least = *hps.iter().min().unwrap();
        assert!(least <= 101, "not all of them: {hps:?}");
    });
}
