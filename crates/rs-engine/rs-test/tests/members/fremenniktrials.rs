//! The Fremennik Trials at 647 (`quests/quest_viking`): 289's quest on 2011's map. One account
//! plays from Brundt to the Fremennik name through the spawned npcs and the map's locs: the
//! market chain, the seven trials and the seer's house. Only long journeys are moved.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_grid::CoordGrid;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

const LIFE: u16 = 1240;
const BACKPACK: i32 = 149 << 16;
/// `[if_button,seer_combolock:*]`
const COMBOLOCK: i32 = 298 << 16;
const LINK: &str = "Ask about the Merchant's trial";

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

/// Ticks until a chat box is open, without reading the packets: the talk that follows needs the
/// first box's lines, which for a choice box are the choices themselves.
fn opens(engine: &mut Engine, client: &HarnessClient, ticks: usize) -> bool {
    (0..ticks).any(|_| {
        engine.tick();
        let player = engine.harness_player(client.pid).unwrap();
        [
            64, 65, 66, 67, 131, 210, 211, 212, 213, 214, 228, 230, 232, 234, 241, 242, 243, 244,
            519,
        ]
        .into_iter()
        .any(|i| player.is_interface_open(i))
    })
}

/// Talks to an npc that wanders or stands in a cell: from each walkable tile near it in turn,
/// until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    println!("talk_near {npc}");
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
        // A short look first: a talk that never starts must not idle the client out.
        if opens(engine, client, 10) {
            last = converse(engine, client, choices, 300);
            assert!(last.unanswered.is_none(), "{npc}: {:?}", last.unanswered);
            return last;
        }
        last = Conversation::default();
        last.messages = HarnessClient::game_messages(&client.packets())
            .into_iter()
            .map(|(_, m)| m)
            .collect();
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
        // A client that sends nothing is logged out; a real one sends this while it waits.
        client.send(ClientProt::NoTimeout, &[]);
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
    println!("op_loc {loc} {op} {x},{z}");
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
    if opens(engine, client, 12) {
        let t = converse(engine, client, choices, 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        return t;
    }
    Conversation {
        messages: HarnessClient::game_messages(&client.packets())
            .into_iter()
            .map(|(_, m)| m)
            .collect(),
        ..Default::default()
    }
}

/// What the chat is told over `ticks` (an op that opens no box).
fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    t
}

/// Level 99 in every skill (its xp, in tenths) and full life: no level-up box follows a reward,
/// and a fall is survived.
fn seasoned(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn add(engine: &mut Engine, client: &HarnessClient, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().add(o, count, count > 1);
}

/// Empties the backpack, as a player does at the bank before the seer's house and the warrior's
/// ladder.
fn empty(engine: &mut Engine, client: &HarnessClient) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().clear();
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

fn here(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// The waypoints of the server's own path finder from the player to the tile, if it ends there.
fn route(engine: &Engine, client: &HarnessClient, (x, z): (u16, u16)) -> Option<Vec<(u16, u16)>> {
    let (sx, level, sz) = here(engine, client);
    if (sx, sz) == (x, z) {
        return Some(Vec::new());
    }
    let way: Vec<(u16, u16)> = rsmod::find_route(
        level,
        sx,
        sz,
        x,
        z,
        1,
        1,
        1,
        0,
        -1,
        false,
        0,
        25,
        CollisionType::Normal,
        false,
    )
    .iter()
    .map(|&raw| {
        let c = CoordGrid::from(raw);
        (c.x(), c.z())
    })
    .collect();
    (way.last() == Some(&(x, z))).then_some(way)
}

/// Walks there by clicking the floor: walls and shut doors stop it.
fn walk_to(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) {
    let way = route(engine, client, to)
        .unwrap_or_else(|| panic!("a way from {:?} to {to:?}", here(engine, client)));
    for (x, z) in way {
        client.move_gameclick(x, z);
        for tick in 0..60 {
            engine.tick();
            client.packets();
            if coord(engine, client) == (x, z) {
                break;
            }
            if tick % 20 == 19 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert_eq!(coord(engine, client), (x, z), "walked to {to:?}");
    }
}

fn around((x, z): (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    (1i16..=3).flat_map(move |r| {
        [
            (0, -r),
            (-r, 0),
            (r, 0),
            (0, r),
            (-r, -r),
            (r, -r),
            (-r, r),
            (r, r),
        ]
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
    })
}

/// Walks to a tile beside the loc.
fn beside(engine: &mut Engine, client: &mut HarnessClient, loc: (u16, u16)) {
    let level = here(engine, client).1;
    let to = around(loc)
        .filter(|&(x, z)| walkable(x, level, z))
        .find(|&t| route(engine, client, t).is_some())
        .unwrap_or_else(|| panic!("a way to {loc:?} from {:?}", here(engine, client)));
    walk_to(engine, client, to);
}

/// A long journey: put down beside the loc.
fn travel(engine: &mut Engine, client: &mut HarnessClient, loc: (u16, u16), level: u8) {
    let at = around(loc)
        .find(|&(x, z)| walkable(x, level, z))
        .unwrap_or_else(|| panic!("a tile beside {loc:?}"));
    tele(engine, client, at, level);
}

fn op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    n: u8,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    op_loc(engine, client, n, loc, at, &[])
}

/// `OPHELD1` through the backpack's first button.
fn held_op(engine: &mut Engine, client: &mut HarnessClient, obj: &str) {
    println!("held_op {obj}");
    let slot = slot_of(engine, client, obj);
    let o = id(engine, "obj", obj);
    let mut p = ClientPacket::new();
    p.p4(BACKPACK).p2_alt3(o.int()).p2_alt1(slot);
    client.send(ClientProt::IfButton1, &p.finish());
}

/// Uses the backpack obj `used` on the backpack obj `target` (`IF_BUTTONT`).
fn combine(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) {
    let (us, ts) = (
        slot_of(engine, client, used),
        slot_of(engine, client, target),
    );
    let (uo, to) = (id(engine, "obj", used), id(engine, "obj", target));
    let mut p = ClientPacket::new();
    p.p4(BACKPACK)
        .p2_alt1(ts)
        .p2_alt1(us)
        .p2_alt2(uo.int())
        .p4_alt1(BACKPACK)
        .p2(to.int());
    client.send(ClientProt::IfButtonT, &p.finish());
    shown(engine, client, &[]);
}

/// Using an item on a loc: the client's `OPLOCT` with the backpack as the source.
fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    println!("use_on_loc {obj} on {loc}");
    let slot = slot_of(engine, client, obj);
    let mut p = ClientPacket::new();
    p.p2_alt2(id(engine, "obj", obj).int())
        .p2_alt2(slot)
        .p2(z as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(id(engine, "loc", loc).int());
    client.send(ClientProt::OpLocT, &p.finish());
    shown(engine, client, &[])
}

/// Using an item on an npc (`OPNPCT`), from beside it.
fn use_on_npc(engine: &mut Engine, client: &mut HarnessClient, obj: &str, npc: &str) {
    println!("use_on_npc {obj} on {npc}");
    let (nid, x, z, level) = npcs(engine, npc)[0];
    travel(engine, client, (x, z), level);
    let slot = slot_of(engine, client, obj);
    let mut p = ClientPacket::new();
    p.p2_alt2(id(engine, "obj", obj).int())
        .p2_alt2(slot)
        .p2_alt1(nid.int())
        .p4_alt3(BACKPACK)
        .p1_alt2(0);
    client.send(ClientProt::OpNpcT, &p.finish());
    shown(engine, client, &[]);
}

/// Attacks an npc of that name until it is gone or has turned into something else. Its life and
/// defence are cut so the fight is short; the blow that ends it is the player's own.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    println!("kill {name}");
    let nid = npcs(engine, name)[0].0;
    for tick in 0..300 {
        if !npcs(engine, name).iter().any(|n| n.0 == nid) {
            return;
        }
        if let Some(n) = engine.get_npc_mut(nid) {
            let stats = &mut n.npc.stats.levels;
            let life = rs_pack::types::NpcStat::Hitpoints as usize;
            stats[life] = stats[life].min(1);
            stats[rs_pack::types::NpcStat::Defence as usize] = 1;
        }
        if tick % 6 == 0 {
            let mut p = ClientPacket::new();
            p.p1_alt2(0).p2_alt3(nid.int());
            client.send(ClientProt::OpNpc2, &p.finish());
        }
        engine.tick();
        client.packets();
    }
    panic!("{name} never fell; player at {:?}", here(engine, client));
}

fn votes(engine: &Engine, client: &HarnessClient, n: i32) {
    assert_eq!(var(engine, client, "viking"), 1 + n, "{n} votes");
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) {
    talk_near(engine, client, npc, choices);
}

/// Sigmund's chain: out to the cocktail with the second note, then back down it.
fn merchant(engine: &mut Engine, client: &mut HarnessClient) {
    talk(engine, client, "viking_sigmund", &["Yes"]);
    for npc in [
        "viking_sailor",
        "viking_olaf",
        "viking_clothing_shopkeeper",
        "viking_brundt",
        "viking_sigli",
        "viking_weapons_salesman",
        "viking_fisherman1",
        "viking_hallifred",
        "viking_peer",
        "viking_thorvald",
        "viking_reveller_3",
        "viking_longhall_barkeep",
    ] {
        talk(engine, client, npc, &[LINK]);
    }
    add(engine, client, "coins", 5250);
    talk(engine, client, "viking_askelapen", &[LINK, "Yes"]);
    for (npc, gets) in [
        ("viking_longhall_barkeep", "viking_legendary_cocktail"),
        ("viking_reveller_3", "viking_champion_token"),
        ("viking_thorvald", ""),
        ("viking_peer", "viking_weather_forecast"),
        ("viking_hallifred", ""),
        ("viking_fisherman1", ""),
        ("viking_weapons_salesman", ""),
        ("viking_sigli", ""),
        ("viking_brundt", ""),
        ("viking_clothing_shopkeeper", ""),
        ("viking_olaf", ""),
        ("viking_sailor", "viking_rare_flower"),
    ] {
        talk(engine, client, npc, &[LINK]);
        if !gets.is_empty() {
            assert_eq!(held(engine, client, gets), 1, "{npc} gave {gets}");
        }
    }
    talk(engine, client, "viking_sigmund", &[]);
    votes(engine, client, 1);
}

/// Thorvald: unarmed down the ladder, and Koschei's four shapes.
fn warrior(engine: &mut Engine, client: &mut HarnessClient) {
    empty(engine, client);
    talk(engine, client, "viking_thorvald", &["Yes"]);
    travel(engine, client, (2667, 3694), 0);
    op(engine, client, 2, "viking_warrior_ladder_gl", (2667, 3694));
    settle(engine, client, 4);
    assert_eq!(here(engine, client).1, 2, "down the ladder");
    for tick in 0..600 {
        if var(engine, client, "viking") == 3 {
            break;
        }
        let shape = [1, 2, 3, 4]
            .map(|i| format!("viking_enemy{i}"))
            .into_iter()
            .find(|name| !npcs(engine, name).is_empty());
        match shape {
            Some(name) => kill(engine, client, &name),
            None => {
                engine.tick();
                client.packets();
                if tick % 20 == 19 {
                    client.send(ClientProt::NoTimeout, &[]);
                }
            }
        }
    }
    votes(engine, client, 2);
    assert_eq!(held(engine, client, "viking_sword"), 1);
    settle(engine, client, 10);
}

/// Manni: the low-alcohol keg, the workman's firecracker down the drain, and the contest.
fn reveller(engine: &mut Engine, client: &mut HarnessClient) {
    empty(engine, client);
    talk(engine, client, "viking_reveller_3", &["Yes"]);
    add(engine, client, "coins", 250);
    talk(
        engine,
        client,
        "poison_salesman",
        &["Talk about the Fremennik Trials", "Yes"],
    );
    assert_eq!(held(engine, client, "viking_low_alcahol_beerkeg"), 1);
    add(engine, client, "beer", 1);
    use_on_npc(engine, client, "beer", "vt_council_workmen");
    assert_eq!(held(engine, client, "viking_firecracker"), 1);
    add(engine, client, "tinderbox", 1);
    combine(engine, client, "tinderbox", "viking_firecracker");
    assert_eq!(held(engine, client, "viking_firecracker_lit"), 1);
    travel(engine, client, (2663, 3674), 0);
    op(engine, client, 1, "viking_pipe_end_longhall", (2663, 3674));
    settle(engine, client, 4);
    assert_eq!(
        held(engine, client, "viking_firecracker_lit"),
        0,
        "in the pipe"
    );
    let (_, x, z, _) = npcs(engine, "viking_reveller_3")[0];
    travel(engine, client, (x, z), 0);
    walk_to(engine, client, (2660, 3675));
    let keg = id(engine, "obj", "viking_beerkeg");
    let mut p = ClientPacket::new();
    p.p2_alt1(keg.int()).p2_alt2(3676).p1(0).p2(2660);
    client.send(ClientProt::OpObj3, &p.finish());
    shown(engine, client, &[]);
    assert_eq!(held(engine, client, "viking_beerkeg"), 1, "took the keg");
    combine(
        engine,
        client,
        "viking_beerkeg",
        "viking_low_alcahol_beerkeg",
    );
    assert_eq!(
        held(engine, client, "viking_low_alcahol_beerkeg"),
        0,
        "swapped"
    );
    talk(engine, client, "viking_reveller_3", &["Yes"]);
    settle(engine, client, 10);
    shown(engine, client, &[]);
    votes(engine, client, 3);
}

/// Sigli: the talisman leads to the butterfly, the Draugen comes out.
fn hunter(engine: &mut Engine, client: &mut HarnessClient) {
    empty(engine, client);
    talk(
        engine,
        client,
        "viking_sigli",
        &["What's a Draugen?", "Yes"],
    );
    for _ in 0..5 {
        if !npcs(engine, "viking_draugen").is_empty() {
            break;
        }
        held_op(engine, client, "viking_draugen_talisman_uncharged");
        settle(engine, client, 2);
        let (_, x, z, level) = npcs(engine, "viking_draugen_safe")[0];
        travel(engine, client, (x, z), level);
        held_op(engine, client, "viking_draugen_talisman_uncharged");
        settle(engine, client, 2);
    }
    assert!(
        !npcs(engine, "viking_draugen").is_empty(),
        "no Draugen came out: butterfly {:?}, player {:?}",
        npcs(engine, "viking_draugen_safe"),
        here(engine, client)
    );
    kill(engine, client, "viking_draugen");
    settle(engine, client, 6);
    assert_eq!(held(engine, client, "viking_draugen_talisman"), 1);
    talk(engine, client, "viking_sigli", &[]);
    votes(engine, client, 4);
}

/// Swensen: down his ladder and through the seven portals.
fn navigator(engine: &mut Engine, client: &mut HarnessClient) {
    let asked = talk_near(engine, client, "viking_hallifred", &["Yes"]);
    // The ladder is in his house: a tile across a wall from it has no way to its north side.
    let mut said = Vec::new();
    let tiles: Vec<_> = around((2644, 3657))
        .filter(|&(x, z)| walkable(x, 0, z))
        .collect();
    for at in tiles {
        tele(engine, client, at, 0);
        let used = op(engine, client, 1, "vt_mazeladdertopentrance", (2644, 3657));
        settle(engine, client, 6);
        said.push((at, used.messages, used.texts));
        if here(engine, client).2 > 9000 {
            break;
        }
    }
    assert!(
        here(engine, client).2 > 9000,
        "in the maze: at {:?}, tries {said:?}, Swensen said {:?}",
        here(engine, client),
        asked.texts
    );
    for (n, at) in [
        (2631, 10002),
        (2639, 10015),
        (2656, 10004),
        (2665, 10018),
        (2630, 10023),
        (2656, 10037),
        (2666, 10029),
    ]
    .into_iter()
    .enumerate()
    {
        beside(engine, client, at);
        op(engine, client, 1, &format!("vt_mazeportal_{}", n + 1), at);
        settle(engine, client, 5);
    }
    beside(engine, client, (2665, 10037));
    op(engine, client, 1, "vt_mazeladderexit", (2665, 10037));
    settle(engine, client, 6);
    shown(engine, client, &[]);
    votes(engine, client, 5);
}

/// Olaf: the lyre from the tree to the longhall stage.
fn bard(engine: &mut Engine, client: &mut HarnessClient) {
    empty(engine, client);
    talk(engine, client, "viking_olaf", &["Yes"]);
    for (item, n) in [
        ("bronze_axe", 1),
        ("knife", 1),
        ("cabbage", 1),
        ("potato", 1),
        ("onion", 1),
        ("raw_shark", 1),
    ] {
        add(engine, client, item, n);
    }
    travel(engine, client, (2738, 3638), 0);
    op(engine, client, 1, "viking_musical_tree", (2738, 3638));
    settle(engine, client, 10);
    combine(engine, client, "knife", "viking_musical_tree_branch");
    settle(engine, client, 4);
    assert_eq!(held(engine, client, "viking_unstrung_lyre"), 1);
    talk(engine, client, "viking_lalli_troll", &["Other human?"]);
    talk(engine, client, "viking_askelapen", &[]);
    assert_eq!(held(engine, client, "vt_useless_rock"), 1);
    talk(engine, client, "viking_lalli_troll", &[]);
    travel(engine, client, (2772, 3623), 0);
    for item in ["vt_useless_rock", "cabbage", "potato", "onion"] {
        use_on_loc(engine, client, item, "viking_troll_cauldron", (2772, 3623));
    }
    talk(engine, client, "viking_lalli_troll", &[]);
    assert_eq!(held(engine, client, "viking_golden_fleece"), 1);
    travel(engine, client, (2981, 3314), 0);
    use_on_loc(
        engine,
        client,
        "viking_golden_fleece",
        "spinningwheel",
        (2981, 3314),
    );
    settle(engine, client, 6);
    combine(engine, client, "viking_golden_wool", "viking_unstrung_lyre");
    assert_eq!(held(engine, client, "viking_strung_lyre"), 1);
    travel(engine, client, (2626, 3598), 0);
    use_on_loc(
        engine,
        client,
        "raw_shark",
        "viking_lake_shrine_altar",
        (2626, 3598),
    );
    assert_eq!(held(engine, client, "viking_enchanted_strung_lyre"), 1);
    travel(engine, client, (2667, 3683), 0);
    op(
        engine,
        client,
        1,
        "viking_bard_backstage_door",
        (2667, 3683),
    );
    settle(engine, client, 6);
    walk_to(engine, client, (2658, 3683));
    held_op(engine, client, "viking_enchanted_strung_lyre");
    for _ in 0..6 {
        shown(engine, client, &[]);
        watch(engine, client, 10);
    }
    votes(engine, client, 6);
}

/// Peer: the seer's house, in empty handed by one door and out by the other.
fn seer(engine: &mut Engine, client: &mut HarnessClient) {
    empty(engine, client);
    // Yes to the test, then yes to having what is carried or worn sent to the bank.
    talk(engine, client, "viking_peer", &["Yes", "Yes"]);
    // Outside is north of the door; from its own tile the door only offers the way out.
    tele(engine, client, (2631, 3668), 0);
    op_loc(
        engine,
        client,
        1,
        "viking_seers_door1",
        (2631, 3667),
        &["Solve the riddle"],
    );
    let bits = var(engine, client, "viking_bits");
    // `^viking_seerdoor_start..^viking_seerdoor_end` is bits 3..5.
    let riddle = ((bits >> 3) & 7) as usize;
    let clicks = [
        [12, 8, 13, 3],
        [19, 17, 4, 4],
        [11, 8, 5, 4],
        [5, 8, 17, 4],
        [19, 8, 12, 4],
        [22, 8, 13, 3],
    ][riddle];
    let press = |engine: &mut Engine, client: &mut HarnessClient, com: i32| {
        let mut p = ClientPacket::new();
        p.p4(COMBOLOCK | com).p2_alt3(65535).p2_alt1(65535);
        client.send(ClientProt::IfButton1, &p.finish());
        settle(engine, client, 1);
    };
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(298),
        "the combination lock is open (riddle {riddle})"
    );
    for (com, n) in [40, 36, 32, 28].into_iter().zip(clicks) {
        for _ in 0..n {
            press(engine, client, com);
        }
    }
    // `%temp` holds the four letters, five bits each, from bit 1.
    let set = clicks
        .iter()
        .enumerate()
        .fold(0, |t, (i, &n)| t | (n << (5 * i + 1)));
    assert_eq!(var(engine, client, "temp"), set, "riddle {riddle} letters");
    press(engine, client, 1);
    // `^viking_peer_start..` progress moves on when the answer is right.
    assert_ne!(
        var(engine, client, "viking_bits"),
        bits,
        "riddle {riddle} solved"
    );
    shown(engine, client, &[]);
    op(engine, client, 1, "viking_seers_door1", (2631, 3667));
    settle(engine, client, 5);
    assert!(coord(engine, client).1 <= 3667, "in the house");

    // DIAG (temporary)
    let names = [
        "viking_seer_up_ladder",
        "viking_seer_trapdoor_closed",
        "viking_unimountedhead",
        "viking_bullmountedhead",
        "viking_seer_bookcase",
        "viking_cupboardhigh",
        "viking_seer_chest_closed",
        "viking_seer_chest_closed_scales",
        "viking_seers_tap",
        "viking_seers_drain",
        "viking_seer_range",
        "viking_seers_mural",
        "viking_small_table_frozen",
        "viking_seers_door2",
    ]
    .map(|n| (n, id(engine, "loc", n)));
    for level in [0u8, 2] {
        for lx in 2625..2643u16 {
            for lz in 3655..3670u16 {
                let Some(zone) = engine.zones.zone(lx, level, lz) else {
                    continue;
                };
                for loc in zone.locs.iter().filter(|l| l.visible() && l.is_at(lx, lz)) {
                    if let Some((name, _)) = names.iter().find(|n| n.1 == loc.id()) {
                        println!("DIAG {name} {lx},{lz},{level} angle {}", loc.angle() as u8);
                    }
                }
            }
        }
    }

    let up = |engine: &mut Engine, client: &mut HarnessClient| {
        beside(engine, client, (2631, 3663));
        op(engine, client, 1, "viking_seer_up_ladder", (2631, 3663));
        settle(engine, client, 4);
        assert_eq!(here(engine, client).1, 2, "upstairs");
    };
    let down = |engine: &mut Engine, client: &mut HarnessClient| {
        beside(engine, client, (2631, 3663));
        op(engine, client, 1, "viking_seer_trapdoor_open", (2631, 3663));
        settle(engine, client, 4);
        assert_eq!(here(engine, client).1, 0, "downstairs");
    };
    let get = |engine: &mut Engine, client: &mut HarnessClient, loc: &str, at, obj: &str| {
        beside(engine, client, at);
        let c = op(engine, client, 1, loc, at);
        println!(
            "DIAG {loc} from {:?} {:?} {:?}",
            here(engine, client),
            c.texts,
            c.messages
        );
        settle(engine, client, 4);
        assert_eq!(held(engine, client, obj), 1, "{loc} gave {obj}");
    };
    let on = |engine: &mut Engine, client: &mut HarnessClient, obj: &str, loc: &str, at| {
        beside(engine, client, at);
        use_on_loc(engine, client, obj, loc, at);
        settle(engine, client, 4);
    };

    get(
        engine,
        client,
        "viking_unimountedhead",
        (2632, 3660),
        "viking_red_wooden_coin",
    );
    get(
        engine,
        client,
        "viking_bullmountedhead",
        (2634, 3660),
        "viking_uncoloured_wooden_coin",
    );
    up(engine, client);
    get(
        engine,
        client,
        "viking_seer_bookcase",
        (2634, 3665),
        "viking_red_herring",
    );
    beside(engine, client, (2629, 3660));
    op(engine, client, 1, "viking_cupboardhigh", (2629, 3660));
    settle(engine, client, 3);
    op(engine, client, 2, "viking_cupboardopen_high", (2629, 3660));
    settle(engine, client, 3);
    assert_eq!(held(engine, client, "viking_bucket_empty"), 1);
    beside(engine, client, (2635, 3660));
    op(engine, client, 1, "viking_seer_chest_closed", (2635, 3660));
    settle(engine, client, 3);
    op(engine, client, 2, "viking_seer_chest_open", (2635, 3660));
    settle(engine, client, 3);
    assert_eq!(held(engine, client, "viking_jug_empty"), 1);

    let tap = ("viking_seers_tap", (2629, 3661));
    let drain = ("viking_seers_drain", (2629, 3662));
    on(engine, client, "viking_bucket_empty", tap.0, tap.1);
    combine(engine, client, "viking_bucket_5", "viking_jug_empty");
    on(engine, client, "viking_jug_3", drain.0, drain.1);
    combine(engine, client, "viking_bucket_2", "viking_jug_empty");
    on(engine, client, "viking_bucket_empty", tap.0, tap.1);
    combine(engine, client, "viking_bucket_5", "viking_jug_2");
    on(
        engine,
        client,
        "viking_bucket_4",
        "viking_seer_chest_closed_scales",
        (2632, 3665),
    );
    assert_eq!(held(engine, client, "viking_airtight_vase"), 1);

    down(engine, client);
    on(
        engine,
        client,
        "viking_red_herring",
        "viking_seer_range",
        (2629, 3663),
    );
    combine(
        engine,
        client,
        "viking_red_splat",
        "viking_uncoloured_wooden_coin",
    );
    for _ in 0..2 {
        on(
            engine,
            client,
            "viking_red_wooden_coin",
            "viking_seers_mural",
            (2634, 3663),
        );
    }
    if held(engine, client, "viking_vase_lid") == 0 {
        get(
            engine,
            client,
            "viking_seers_mural",
            (2634, 3663),
            "viking_vase_lid",
        );
    }
    up(engine, client);
    combine(engine, client, "viking_bucket_4", "viking_airtight_vase");
    combine(
        engine,
        client,
        "viking_vase_lid",
        "viking_airtight_vase_water",
    );
    on(
        engine,
        client,
        "viking_airtight_vase_with_lid_water",
        "viking_small_table_frozen",
        (2638, 3665),
    );
    assert_eq!(held(engine, client, "viking_key_in_ice"), 1);
    down(engine, client);
    on(
        engine,
        client,
        "viking_key_in_ice",
        "viking_seer_range",
        (2629, 3663),
    );
    assert_eq!(held(engine, client, "viking_key"), 1);
    beside(engine, client, (2636, 3667));
    op(engine, client, 1, "viking_seers_door2", (2636, 3667));
    settle(engine, client, 6);
    shown(engine, client, &[]);
    votes(engine, client, 7);
}

/// From Brundt's first talk to the Fremennik name, no stage set by hand.
#[test]
fn the_trials_play_from_brundt_to_the_fremennik_name() {
    runner::on_loaded_engine(|engine| {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        engine.harness_reset();
        let _ = engine.script_errors.take();
        let mut client = engine.harness_login_returning("fremennik1").expect("login");
        let client = &mut client;
        settle(engine, client, 10);
        seasoned(engine, client);

        talk(
            engine,
            client,
            "viking_brundt",
            &[
                "Do you have any quests?",
                "Yes, I am interested.",
                "I want to become a Fremennik!",
            ],
        );
        votes(engine, client, 0);

        merchant(engine, client);
        warrior(engine, client);
        reveller(engine, client);
        hunter(engine, client);
        navigator(engine, client);
        bard(engine, client);
        seer(engine, client);

        empty(engine, client);
        talk(engine, client, "viking_brundt", &[]);
        for _ in 0..4 {
            shown(engine, client, &[]);
            watch(engine, client, 5);
        }
        assert_eq!(var(engine, client, "viking"), 10, "complete");
        assert_eq!(xp(engine, client, 0), 130_344_310 + 28124, "attack xp");
        no_errors(engine);
    });
}

/// The stage, the trial bits and the god books' permission are saved with the account.
#[test]
fn the_trials_varps_are_saved() {
    runner::on_loaded_engine(|engine| {
        for name in ["viking", "viking_bits", "godbook_multi"] {
            let scope = engine.cache.varps.get_by_debugname(name).map(|v| v.scope);
            assert!(scope == Some(VarPlayerScope::Perm), "{name} is saved");
        }
    });
}
