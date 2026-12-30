//! The Path of Glouphrie at 647 (`quests/quest_path_glouphrie`): the start, Golrie, King Bolren after
//! the device and Gianne jnr. Dialogue is the wiki transcript's (oldid 6944735).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const STARTED: i32 = 1;
const GOLRIE_TOLD: i32 = 2;
const DEVICE_FIXED: i32 = 3;
const WATCHER_DEAD: i32 = 4;
const GIANNE: i32 = 5;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// `pog_var1`: the quest `pog_main` is bits 0-8.
fn var1(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "pog_var1");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var1(engine, client) & 511
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str, var1: i32, ready: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "pog_var1", var1);
    if ready {
        set_var(engine, &client, "treequest", 9);
        set_var(engine, &client, "waterfall_quest", 10);
        set_var(engine, &client, "eyeglo_var1", 60);
        for stat in [2usize, 4, 16, 17, 18] {
            engine.harness_add_xp(client.pid, stat, 14_000_000);
        }
        settle(engine, &mut client, 20);
    }
    client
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

/// Talks to a spawned npc from each walkable tile near it in turn, until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", npc);
    for attempt in 0..16usize {
        let (nid, x, z, level) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == want)
            .map(|n| {
                let c = n.npc.pathing.coord;
                (n.npc.uid.nid(), c.x(), c.z(), c.y())
            })
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r), (r, -r), (-r, r)])
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        let mut first: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.tick();
            first.extend(
                settexts(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t)
                    .filter(|t| !t.starts_with("Congratulations!") && !t.starts_with("You have now reached") && t != "Gnome King"),
            );
            if !first.is_empty() {
                break;
            }
        }
        if !first.is_empty() {
            let more = converse(engine, client, choices, 400);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            let mut t = more;
            first.append(&mut t.texts);
            t.texts = first;
            return t;
        }
    }
    panic!("{npc} was never reached");
}

fn said(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "the transcript has {line:?}; got {:?}", t.texts);
    }
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}


/// King Bolren, told the watcher is evil, sends the player to look for an anti-illusion device.
#[test]
fn bolren_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_start", 0, true);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["Ah, you've met Dumpling.", "just ask around."]);
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Without the requirements King Bolren talks as he always did and nothing starts.
#[test]
fn bolren_will_not_start_it_unprepared() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_unready", 0, false);
        let _ = talk_near(engine, &mut client, "king_bolren", &["I'll leave you to it then."]);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

/// Golrie points the player at the storeroom.
#[test]
fn golrie_sends_the_player_to_the_storeroom() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_golrie", STARTED, true);
        let t = talk_near(engine, &mut client, "golrie_waterfall_quest", &[]);
        said(&t, &["Oh, no. I'm just toying with them.", "Oh, certainly."]);
        assert_eq!(stage(engine, &client), GOLRIE_TOLD);
        no_errors(engine);
    });
}

/// With the creature unmasked Bolren asks for it to be killed; once dead he points to Gianne jnr.
#[test]
fn bolren_after_the_device() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_fixed", DEVICE_FIXED, true);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["That creature is not what it seems.", "Please get rid of it"]);
        assert_eq!(stage(engine, &client), DEVICE_FIXED);
        set_var(engine, &client, "pog_var1", WATCHER_DEAD);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["I apologise for not believing you.", "Aluft Gianne jnr."]);
        assert_eq!(stage(engine, &client), GIANNE);
        no_errors(engine);
    });
}

/// Gianne jnr. gives the coordinates of Longramble.
#[test]
fn gianne_gives_the_coordinates() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_gianne", GIANNE, true);
        let t = talk_near(engine, &mut client, "gianne_jnr", &[]);
        said(&t, &["2 degrees, 7 minutes south; 3 degrees, 7 minutes west.", "tangled toads' legs"]);
        no_errors(engine);
    });
}

const BACKPACK: i32 = 149 << 16;
const MACHINE: i32 = 613 << 16;
const MACHINE_SIDE: i32 = 602 << 16;

/// `mX_Z` local tile to absolute.
const fn at(square_x: u16, square_z: u16, x: u16, z: u16) -> (u16, u16) {
    (square_x * 64 + x, square_z * 64 + z)
}

const fn room(x: u16, z: u16) -> (u16, u16) {
    at(31, 86, x, z)
}

const fn falls(x: u16, z: u16) -> (u16, u16) {
    at(39, 149, x, z)
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn inv(engine: &Engine) -> u16 {
    *engine.cache.invs.debugnames.get("inv").unwrap()
}

fn give(engine: &mut Engine, client: &HarnessClient, name: &str) {
    let o = id(engine, "obj", name);
    let inv = inv(engine);
    let held = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    let free = (0..28).find(|&s| held.get(s).is_none()).expect("a free slot");
    held.set(free, o, 1);
}

fn slot_of(engine: &Engine, client: &HarnessClient, obj: TypeId) -> u16 {
    let inv = inv(engine);
    let player = engine.harness_player(client.pid).unwrap();
    let held = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| held.has_at(s, obj))
        .expect("the obj is held")
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    let inv = inv(engine);
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(o) as u32
}

/// Ticks until `done`, collecting the chat; dialogue boxes are clicked through.
fn until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    what: &str,
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) -> Vec<String> {
    let mut chat = Vec::new();
    for _ in 0..80 {
        engine.tick();
        chat.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, m)| m),
        );
        if done(engine, client) {
            return chat;
        }
    }
    panic!("{what}: at {:?}, chat {chat:?}", coord(engine, client));
}

/// Walks there with the client's own walk click.
fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) {
    client.move_gameclick(to.0, to.1);
    until(engine, client, &format!("walking to {to:?}"), |e, c| coord(e, c) == to);
}

fn op_loc(engine: &Engine, client: &mut HarnessClient, op: u8, (x, z): (u16, u16), loc: &str) {
    let loc = id(engine, "loc", loc);
    client.op_loc(op, x, z, loc);
}

fn use_on_loc(
    engine: &Engine,
    client: &mut HarnessClient,
    obj: &str,
    (x, z): (u16, u16),
    loc: &str,
) {
    let loc = id(engine, "loc", loc);
    let obj = id(engine, "obj", obj);
    let slot = slot_of(engine, client, obj);
    client.op_loc_t(x, z, loc, BACKPACK, slot, obj);
}

fn npc_nid(engine: &Engine, npc: &str, near: (u16, u16)) -> rs_entity::Nid {
    let want = id(engine, "npc", npc);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let c = n.npc.pathing.coord;
            c.x().abs_diff(near.0) + c.z().abs_diff(near.1)
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{npc} is spawned"))
}

fn npc_at(engine: &Engine, nid: rs_entity::Nid) -> (u16, u16) {
    let c = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.nid() == nid)
        .expect("the npc")
        .npc
        .pathing
        .coord;
    (c.x(), c.z())
}

/// Pushes the monolith standing at `home` from the tile `from`.
fn push(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    home: (u16, u16),
    from: (u16, u16),
) {
    walk(engine, client, from);
    let nid = npc_nid(engine, npc, home);
    assert_eq!(npc_at(engine, nid), home, "the monolith is home");
    client.op_npc(1, nid);
    until(engine, client, &format!("pushing the monolith at {home:?}"), |e, _| {
        npc_at(e, nid) != home
    });
}

fn items(engine: &Engine, client: &HarnessClient) -> usize {
    let inv = inv(engine);
    let player = engine.harness_player(client.pid).unwrap();
    let held = player.invs.get(&inv).unwrap();
    (0..28).filter(|&s| held.get(s).is_some()).count()
}

/// Opens a chest and searches it until it gives something.
fn loot(
    engine: &mut Engine,
    client: &mut HarnessClient,
    tile: (u16, u16),
    closed: &str,
    open: &str,
) {
    let before = items(engine, client);
    op_loc(engine, client, 1, tile, closed);
    settle(engine, client, 20);
    op_loc(engine, client, 1, tile, open);
    until(engine, client, &format!("searching {closed} at {tile:?}"), |e, c| {
        items(e, c) > before
    });
}

/// The whole of the built quest through its own triggers: nothing sets a stage, and the storeroom's
/// tunnels, gate, chests and device are walked to.
#[test]
fn played_through() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pg_played", 0, true);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["just ask around."]);
        assert_eq!(stage(engine, &client), STARTED);

        // Golrie, behind his gate under the waterfall (the journey there is moved).
        engine.harness_telejump(client.pid, falls(50, 29).0, 0, falls(50, 29).1);
        settle(engine, &mut client, 5);
        op_loc(engine, &mut client, 1, falls(52, 29), "golrie_crate_waterfall_quest");
        until(engine, &mut client, "the gate key", |e, c| {
            held(e, c, "golrie_key_waterfall_quest") > 0
        });
        use_on_loc(
            engine,
            &mut client,
            "golrie_key_waterfall_quest",
            falls(19, 39),
            "golrie_gate_waterfall_quest",
        );
        settle(engine, &mut client, 30);
        let nid = npc_nid(engine, "golrie_waterfall_quest", falls(19, 45));
        talk_to(&mut client, nid);
        settle(engine, &mut client, 8);
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(stage(engine, &client), GOLRIE_TOLD);
        settle(engine, &mut client, 5);

        // Into the storeroom.
        op_loc(engine, &mut client, 1, falls(48, 35), "pog_cave_wall_entrance_golrie_waterfall");
        until(engine, &mut client, "crawling in", |e, c| coord(e, c) == room(37, 18));

        push(engine, &mut client, "pog_golrie_crate_2x2", room(36, 21), room(36, 20));
        loot(engine, &mut client, room(39, 25), "pog_chest_closed", "pog_chest_open");
        push(engine, &mut client, "pog_golrie_crate_2x2", room(35, 29), room(35, 28));
        push(engine, &mut client, "pog_golrie_crate_2x2", room(35, 32), room(34, 32));
        loot(engine, &mut client, room(41, 29), "pog_chest_closed", "pog_chest_open");
        loot(engine, &mut client, room(36, 38), "pog_chest_closed", "pog_chest_open");
        loot(
            engine,
            &mut client,
            room(33, 37),
            "pog_golrie_small_chest",
            "pog_golrie_small_openchest",
        );
        push(engine, &mut client, "pog_golrie_crate_1x1", room(39, 33), room(39, 34));
        loot(
            engine,
            &mut client,
            room(37, 34),
            "pog_golrie_big_chest",
            "pog_golrie_big_openchest",
        );

        // The saw's own source is The Eyes of Glouphrie's unbuilt end.
        give(engine, &client, "eyeglo_crystal_saw");
        use_on_loc(engine, &mut client, "eyeglo_crystal_saw", room(41, 32), "pog_singing_bowl");
        until(engine, &mut client, "a crystal seed", |e, c| {
            held(e, c, "crystal_seed_old_small") > 0
        });
        op_loc(engine, &mut client, 3, room(41, 32), "pog_singing_bowl");
        until(engine, &mut client, "the chime", |e, c| held(e, c, "pog_crystal_chime") > 0);

        op_loc(engine, &mut client, 1, room(30, 31), "pog_gate_door");
        until(engine, &mut client, "the strongroom", |e, c| coord(e, c) == room(29, 31));

        op_loc(engine, &mut client, 1, room(22, 32), "pog_gnome_machine_02");
        settle(engine, &mut client, 20);
        solve(engine, &mut client);
        settle(engine, &mut client, 5);
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(stage(engine, &client), DEVICE_FIXED);

        // Back to the village (moved) to unmask and kill the watcher.
        let village = at(39, 49, 46, 32);
        engine.harness_telejump(client.pid, village.0, 0, village.1);
        settle(engine, &mut client, 5);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["Please get rid of it"]);
        let watcher = npc_nid(engine, "pog_watcher", village);
        client.op_npc(2, watcher);
        until(engine, &mut client, "killing the watcher", |e, c| stage(e, c) == WATCHER_DEAD);
        settle(engine, &mut client, 10);
        let t = talk_near(engine, &mut client, "king_bolren", &[]);
        said(&t, &["Aluft Gianne jnr."]);
        assert_eq!(stage(engine, &client), GIANNE);
        let t = talk_near(engine, &mut client, "gianne_jnr", &[]);
        said(&t, &["tangled toads' legs"]);
        no_errors(engine);
    });
}

/// Puts a token of each value the two panes ask for on Yewnock's device and operates it.
fn solve(engine: &mut Engine, client: &mut HarnessClient) {
    let v = var1(engine, client);
    let (left, right) = ((v >> 18) & 63, (v >> 24) & 63);
    let answer: Vec<(&str, i32)> = tokens(left, 1)
        .into_iter()
        .map(|t| (t, 20))
        .chain(tokens(right, 2).into_iter().map(|t| (t, 21)))
        .collect();
    for (name, button) in answer {
        let obj = id(engine, "obj", name);
        let slot = slot_of(engine, client, obj);
        client.if_button(1, MACHINE_SIDE, slot, obj);
        settle(engine, client, 2);
        client.if_button(1, MACHINE | button, u16::MAX, TypeId::NULL);
        settle(engine, client, 2);
    }
    client.if_button(1, MACHINE | 4, u16::MAX, TypeId::NULL);
    settle(engine, client, 2);
}

/// The port's own answers (`~pog_token_single` for one token, `~pog_token_pair` for two).
fn tokens(total: i32, count: i32) -> Vec<&'static str> {
    match (total, count) {
        (8, 1) => vec!["eyeglo_orange_square"],
        (10, 1) => vec!["eyeglo_orange_pentagon"],
        (12, 1) => vec!["eyeglo_yellow_square"],
        (15, 1) => vec!["eyeglo_yellow_pentagon"],
        (18, 1) => vec!["eyeglo_indigo_triangle"],
        (20, 1) => vec!["eyeglo_green_pentagon"],
        (8, _) => vec!["eyeglo_red_triangle", "eyeglo_red_pentagon"],
        (10, _) => vec!["eyeglo_red_square", "eyeglo_orange_triangle"],
        (12, _) => vec!["eyeglo_red_pentagon", "eyeglo_violet_circle"],
        (15, _) => vec!["eyeglo_orange_triangle", "eyeglo_yellow_triangle"],
        (18, _) => vec!["eyeglo_green_triangle", "eyeglo_orange_triangle"],
        (20, _) => vec!["eyeglo_yellow_pentagon", "eyeglo_red_pentagon"],
        _ => panic!("no puzzle totals {total}"),
    }
}
