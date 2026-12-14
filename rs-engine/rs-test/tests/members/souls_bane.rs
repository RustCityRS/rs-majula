//! A Soul's Bane at 647 (`quests/quest_souls_bane`): Launa's start and the quest-list wiring.
//! Dialogue is the wiki transcript (oldid 517232).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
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
        engine.cycle();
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

fn npcs(engine: &Engine, name: &str) -> Vec<(u16, u16, u16, u8)> {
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
            engine.cycle();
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
            "soulbane_launa_young",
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
            "soulbane_launa_young",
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
        let t = talk_near(engine, &mut client, "soulbane_launa_young", &[]);
        says(&t, &["Go into the rift beside me and find my husband and son!"]);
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
        assert_eq!((c.x() >> 6, c.z() >> 6, c.y()), (47, 81, 0), "in the rage room");
    });
}
