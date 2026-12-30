//! Garden of Tranquility at 647 (`quests/quest_garden_of_tranquility`): the start,
//! the list, the patches before the start, the Wise Old Man's diplomacy test, the White
//! Tree shoot, the rose seeds and the ring in the Edgeville well.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;
const QUIZ: i32 = 133 << 16;
const FARMING: usize = 19;
const RING_SLOT: u16 = 12;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        "obj" => &engine.cache.objs.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "garden_varp_1");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 63
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = id(engine, "varp", "garden_varp_1");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for tick in 0..ticks {
        // The client's keep-alive: over 100 silent ticks would log the player out.
        if tick % 20 == 19 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, farming: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[FARMING] = farming;
    player.stats.base_levels[FARMING] = farming;
    player.stats.xp[FARMING] = 8_000_000;
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Stands beside the npc (the one on the surface) and starts the talk.
fn approach(engine: &mut Engine, client: &mut HarnessClient, npc: &str) {
    let want = id(engine, "npc", npc);
    let (nid, x, z, level): (Nid, u16, u16, u8) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want && n.npc.pathing.coord.z() < 4000)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let at = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| walkable(ax, level, az))
        .expect("a tile beside the npc");
    engine.harness_telejump(client.pid, at.0, level, at.1);
    settle(engine, client, 2);
    talk_to(client, nid);
}

/// Puts `objs` in the backpack from slot 0.
fn carry(engine: &mut Engine, client: &HarnessClient, objs: &[&str]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<TypeId> = objs.iter().map(|o| id(engine, "obj", o)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, o) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, o, 1);
    }
}

fn wear_ring(engine: &mut Engine, client: &HarnessClient, ring: &str) {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let ring = id(engine, "obj", ring);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&worn).unwrap().set(RING_SLOT, ring, 1);
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(id(engine, "obj", obj)) as i64)
}

/// The texts set over the next few ticks.
fn look(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..4 {
        engine.tick();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, s)| s));
    }
    t
}

/// Clicks `answers` (0 = A) in the open test, then follows what comes after with `choices`.
fn take_test(
    engine: &mut Engine,
    client: &mut HarnessClient,
    answers: [i32; 7],
    choices: &[&str],
) -> Conversation {
    for (n, answer) in answers.into_iter().enumerate() {
        let mut p = ClientPacket::new();
        p.p4(QUIZ | answer).p2_alt3(65535).p2_alt1(65535);
        client.send(ClientProt::IfButton1, &p.finish());
        if n < 6 {
            let t = look(engine, client);
            assert!(t.said(&format!("{}/7", n + 2)), "{n}: {:?}", t.texts);
        }
    }
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

const RIGHT: [i32; 7] = [0, 1, 0, 1, 2, 1, 2];

#[test]
fn ellamaria_starts_the_quest_and_gives_the_list() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_start", 25);
        approach(engine, &mut client, "ellamaria");
        let t = converse(engine, &mut client, &["I would be happy"], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(stage(engine, &client), 10, "{:?}", t.texts);
        assert_eq!(total(engine, &client, "inv", "garden_list"), 1);
        no_errors(engine);
    });
}

#[test]
fn below_farming_25_the_quest_does_not_start() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_low", 24);
        approach(engine, &mut client, "ellamaria");
        let t = converse(engine, &mut client, &["I would be happy"], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(!t.texts.is_empty());
        assert_eq!(stage(engine, &client), 0);
        assert_eq!(total(engine, &client, "inv", "garden_list"), 0);
        no_errors(engine);
    });
}

#[test]
fn reading_the_list_shows_the_items() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_list", 25);
        carry(engine, &client, &["garden_list"]);
        set_stage(engine, &client, 10);
        settle(engine, &mut client, 3);
        let mut p = ClientPacket::new();
        p.p4(BACKPACK)
            .p2_alt3(id(engine, "obj", "garden_list").int())
            .p2_alt1(0);
        client.send(ClientProt::IfButton1, &p.finish());
        let t = look(engine, &mut client);
        assert!(
            t.said("Delphiniums (see Elstan near Falador)"),
            "{:?}",
            t.texts
        );
        assert!(t.said("A statue of a king from outside Lumbridge Castle."));
        no_errors(engine);
    });
}

#[test]
fn a_patch_before_the_start_belongs_to_the_palace() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_patch", 25);
        let loc = id(engine, "loc", "garden_delphinium_patch");
        // The bed is walled in places, so take the first side that reaches one of its tiles.
        let mut found = None;
        for (patch, stand) in [
            ((3227, 3474), (3228, 3474)),
            ((3227, 3474), (3227, 3473)),
            ((3227, 3476), (3228, 3476)),
            ((3225, 3478), (3225, 3479)),
            ((3225, 3475), (3224, 3475)),
        ] {
            engine.harness_telejump(client.pid, stand.0, 0, stand.1);
            settle(engine, &mut client, 3);
            client.op_loc(2, patch.0, patch.1, loc);
            let t = converse(engine, &mut client, &[], 60);
            if !t.messages.iter().any(|m| m == "I can't reach that!") {
                found = Some((patch, t));
                break;
            }
        }
        let (patch, t) = found.expect("a delphinium patch can be reached");
        assert!(
            t.said("property of Varrock palace"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        client.op_loc(1, patch.0, patch.1, loc);
        let t = converse(engine, &mut client, &[], 60);
        assert!(
            t.said("doing with that patch"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        no_errors(engine);
    });
}

#[test]
fn passing_the_diplomacy_test_charms_the_worn_ring() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_pass", 25);
        wear_ring(engine, &client, "ring_of_charos");
        set_stage(engine, &client, 10);
        approach(engine, &mut client, "wom_multi");
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("1/7"), "{:?}", t.texts);
        let t = take_test(engine, &mut client, RIGHT, &["Thanks for your help"]);
        assert!(t.said("Congratulations"), "{:?}", t.texts);
        assert_eq!(total(engine, &client, "worn", "ring_of_charos_unlocked"), 1);
        assert_eq!(total(engine, &client, "worn", "ring_of_charos"), 0);
        assert_eq!(stage(engine, &client), 20);
        no_errors(engine);
    });
}

#[test]
fn a_wrong_answer_leaves_the_ring_and_the_test_can_be_retaken() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_fail", 25);
        carry(engine, &client, &["ring_of_charos"]);
        set_stage(engine, &client, 10);
        approach(engine, &mut client, "wom_multi");
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("1/7"), "{:?}", t.texts);
        let mut wrong = RIGHT;
        wrong[6] = 0;
        take_test(engine, &mut client, wrong, &["Oh well"]);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos"), 1);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos_unlocked"), 0);
        assert_eq!(stage(engine, &client), 17);
        approach(engine, &mut client, "wom_multi");
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("retake"), "{:?}", t.texts);
        take_test(engine, &mut client, RIGHT, &["Thanks for your help"]);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos_unlocked"), 1);
        assert_eq!(total(engine, &client, "inv", "ring_of_charos"), 0);
        no_errors(engine);
    });
}

const ROSE_RED: (u16, u16, u16) = (3048, 3503, 3047);
const ROSE_PINK: (u16, u16, u16) = (3050, 3506, 3050);
const ROSE_WHITE: (u16, u16, u16) = (3055, 3503, 3056);

fn varbits(engine: &Engine, client: &HarnessClient, start: u32) -> i32 {
    let v = id(engine, "varp", "garden_varp_1");
    let value = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    (value >> start) & 3
}

fn empty(engine: &mut Engine, client: &HarnessClient) {
    for inv in ["inv", "worn"] {
        let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        if let Some(i) = player.invs.get_mut(&inv) {
            i.clear();
        }
    }
}

fn slot_of(engine: &Engine, client: &HarnessClient, obj: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let want = id(engine, "obj", obj);
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28)
        .find(|&s| backpack.get(s).is_some_and(|i| i.obj == want))
        .unwrap_or_else(|| panic!("{obj} is not carried"))
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

/// Uses the carried `obj` on the loc from the tile beside it.
fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    at: (u16, u16),
    from: (u16, u16),
) -> Conversation {
    send_use_on_loc(engine, client, obj, loc, at, from);
    talk(engine, client, &[])
}

/// The use alone, for one that opens no box: `talk` would wait out all its
/// ticks in silence and the player would be logged out.
fn send_use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    at: (u16, u16),
    from: (u16, u16),
) {
    engine.harness_telejump(client.pid, from.0, 0, from.1);
    settle(engine, client, 2);
    let slot = slot_of(engine, client, obj);
    let (loc, obj) = (id(engine, "loc", loc), id(engine, "obj", obj));
    client.op_loc_t(at.0, at.1, loc, BACKPACK, slot, obj);
}

fn pick(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    bush: (u16, u16, u16),
    choices: &[&str],
) -> Conversation {
    let (x, z, from) = bush;
    engine.harness_telejump(client.pid, from, 0, z);
    settle(engine, client, 2);
    let loc = id(engine, "loc", loc);
    client.op_loc(1, x, z, loc);
    talk(engine, client, choices)
}

fn use_on_obj(engine: &mut Engine, client: &mut HarnessClient, used: &str, on: &str) {
    let (a, b) = (slot_of(engine, client, used), slot_of(engine, client, on));
    let (used, on) = (id(engine, "obj", used), id(engine, "obj", on));
    client.if_button_t(BACKPACK, a, used, BACKPACK, b, on);
    settle(engine, client, 6);
}

#[test]
fn the_white_tree_shoot_is_potted_watered_and_grows_into_a_sapling() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_tree", 25);
        empty(engine, &client);
        set_stage(engine, &client, 20);
        wear_ring(engine, &client, "ring_of_charos_unlocked");
        carry(
            engine,
            &client,
            &["secateurs", "plantpot_compost", "watering_can_8"],
        );
        let tree = ((3007, 3497), (3006, 3497));
        let t = use_on_loc(
            engine,
            &mut client,
            "secateurs",
            "garden_white_tree_dead",
            tree.0,
            tree.1,
        );
        assert!(t.said("I don't have the heart"), "{:?}", t.texts);
        assert_eq!(total(engine, &client, "inv", "garden_white_tree_shoot"), 0);

        approach(engine, &mut client, "dantaera");
        talk(
            engine,
            &mut client,
            &["[Charm] I think", "[Charm] A secret", "[Charm] Unless"],
        );
        assert_eq!(varbits(engine, &client, 27), 1);

        use_on_loc(
            engine,
            &mut client,
            "secateurs",
            "garden_white_tree_dead",
            tree.0,
            tree.1,
        );
        assert_eq!(total(engine, &client, "inv", "garden_white_tree_shoot"), 1);

        use_on_obj(
            engine,
            &mut client,
            "garden_white_tree_shoot",
            "plantpot_compost",
        );
        assert_eq!(
            total(engine, &client, "inv", "garden_white_tree_plantpot_shoot"),
            1
        );
        use_on_obj(
            engine,
            &mut client,
            "watering_can_8",
            "garden_white_tree_plantpot_shoot",
        );
        assert_eq!(total(engine, &client, "inv", "watering_can_7"), 1);
        assert_eq!(
            total(
                engine,
                &client,
                "inv",
                "garden_white_tree_plantpot_shoot_watered"
            ),
            1
        );
        settle(engine, &mut client, 320);
        assert_eq!(
            total(engine, &client, "inv", "garden_white_tree_plantpot_sapling"),
            1
        );
        no_errors(engine);
    });
}

#[test]
fn the_ring_goes_down_the_well_for_the_rose_seeds_and_is_fished_back() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gar_well", 25);
        empty(engine, &client);
        set_stage(engine, &client, 20);
        wear_ring(engine, &client, "ring_of_charos_unlocked");
        approach(engine, &mut client, "brother_althric");
        talk(engine, &mut client, &["[Charm] These are"]);
        assert_eq!(varbits(engine, &client, 29), 1);
        let t = pick(engine, &mut client, "garden_roses_red", ROSE_RED, &[]);
        assert!(t.said("You still have not"), "{:?}", t.texts);

        empty(engine, &client);
        carry(engine, &client, &["ring_of_charos_unlocked"]);
        let well = ((3083, 3500), (3082, 3500));
        use_on_loc(
            engine,
            &mut client,
            "ring_of_charos_unlocked",
            "well_26945",
            well.0,
            well.1,
        );
        assert_eq!(total(engine, &client, "inv", "ring_of_charos_unlocked"), 0);

        pick(engine, &mut client, "garden_roses_red", ROSE_RED, &[]);
        assert_eq!(varbits(engine, &client, 29), 2);
        for (loc, bush, seed) in [
            ("garden_roses_red", ROSE_RED, "garden_rosebush_seed_red"),
            ("garden_roses_pink", ROSE_PINK, "garden_rosebush_seed_pink"),
            (
                "garden_roses_white",
                ROSE_WHITE,
                "garden_rosebush_seed_white",
            ),
        ] {
            pick(engine, &mut client, loc, bush, &[]);
            assert_eq!(total(engine, &client, "inv", seed), 4, "{seed}");
        }

        empty(engine, &client);
        carry(engine, &client, &["fishing_rod"]);
        for _ in 0..30 {
            use_on_loc(
                engine,
                &mut client,
                "fishing_rod",
                "well_26945",
                well.0,
                well.1,
            );
            settle(engine, &mut client, 30);
            if total(engine, &client, "inv", "ring_of_charos_unlocked") > 0 {
                break;
            }
        }
        assert_eq!(total(engine, &client, "inv", "ring_of_charos_unlocked"), 1);
        no_errors(engine);
    });
}

/// A patch loc's origin tile in the map square whose south-west corner is `sw`.
fn patch_at(engine: &Engine, name: &str, sw: (u16, u16)) -> (u16, u16) {
    let loc = id(engine, "loc", name);
    (sw.0..sw.0 + 64)
        .flat_map(|x| (sw.1..sw.1 + 64).map(move |z| (x, z)))
        .find(|&(x, z)| {
            engine
                .zones
                .zone(x, 0, z)
                .is_some_and(|zone| zone.get_loc(x, z, loc).is_some())
        })
        .unwrap_or_else(|| panic!("no {name} near {sw:?}"))
}

fn beside(at: (u16, u16)) -> (u16, u16) {
    [(-1i16, 0i16), (0, -1), (1, 0), (0, 1)]
        .into_iter()
        .map(|(dx, dz)| (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz)))
        .find(|&(x, z)| walkable(x, 0, z))
        .expect("a tile beside the patch")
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

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// The five-minute cycle of date_minutes now.
fn cycle_now() -> i32 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    (since.as_secs() / 300) as i32
}

/// Puts `num` of `obj` in backpack `slot`.
fn hold(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str, num: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = id(engine, "obj", obj);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, obj, num);
}

/// A patch: its loc, its map square, the varp holding its varbit and the bit it starts at.
struct Patch {
    loc: &'static str,
    square: (u16, u16),
    varp: &'static str,
    shift: u32,
}

const LYRA_PATCH: Patch = Patch {
    loc: "farming_veg_patch_7",
    square: (3584, 3520),
    varp: "farming_varp_4",
    shift: 16,
};
const KRAGEN_PATCH: Patch = Patch {
    loc: "farming_veg_patch_5",
    square: (2624, 3328),
    varp: "farming_varp_4",
    shift: 0,
};
const ELSTAN_PATCH: Patch = Patch {
    loc: "farming_flower_patch_1",
    square: (3008, 3264),
    varp: "farming_varp_7",
    shift: 0,
};

fn patch_value(engine: &Engine, client: &HarnessClient, patch: &Patch) -> i32 {
    (var(engine, client, patch.varp) >> patch.shift) & 0xff
}

/// Sets the patch to `value` with the growth clock `ago` cycles back.
fn set_patch(engine: &mut Engine, client: &HarnessClient, patch: &Patch, value: i32, ago: i32) {
    set_var(engine, client, "farming_growth_cycle", cycle_now() - ago);
    let rest = var(engine, client, patch.varp) & !(0xff << patch.shift);
    set_var(engine, client, patch.varp, rest | (value << patch.shift));
}

/// Plants `seed` with the dibber in the weeded patch.
fn plant(engine: &mut Engine, client: &mut HarnessClient, patch: &Patch, seed: &str) {
    empty(engine, client);
    hold(engine, client, 0, "dibber", 1);
    hold(engine, client, 1, seed, 3);
    set_patch(engine, client, patch, 3, 0);
    let at = patch_at(engine, patch.loc, patch.square);
    send_use_on_loc(engine, client, seed, patch.loc, at, beside(at));
    settle(engine, client, 10);
    assert_ne!(patch_value(engine, client, patch), 3, "{seed} is planted");
}

/// Lets the last growth stage pass by the growth timer. The crop may catch a
/// disease instead, so it tries again; returns the messages of the go that grew.
fn ripen(engine: &mut Engine, client: &mut HarnessClient, patch: &Patch, full: i32) -> Vec<String> {
    for _ in 0..10 {
        set_patch(engine, client, patch, full - 1, 2);
        let mut messages = Vec::new();
        for tick in 0..110 {
            if tick % 20 == 19 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            messages.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, m)| m),
            );
        }
        if patch_value(engine, client, patch) == full {
            return messages;
        }
    }
    panic!("the crop never grew");
}

fn gatherer(engine: &mut Engine, name: &str) -> HarnessClient {
    let client = login(engine, name, 25);
    empty(engine, &client);
    set_stage(engine, &client, 20);
    wear_ring(engine, &client, "ring_of_charos_unlocked");
    client
}

fn said(t: &Conversation, needle: &str) {
    assert!(t.said(needle), "{needle}: {:?}", t.texts);
}

#[test]
fn lyra_gives_orchid_seeds_for_a_patch_of_onions() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "gar_lyra");
        approach(engine, &mut client, "lyra");
        let t = talk(
            engine,
            &mut client,
            &[
                "[Charm] If you tell",
                "[Charm] Yes, I was",
                "[Charm] Times must",
                "[Charm] Whatever",
                "[Charm] And what",
                "[Charm] If not yours",
                "[Charm] How can",
                "That's a deal",
            ],
        );
        said(&t, "You must grow onions");
        assert_eq!(varbits(engine, &client, 17), 1);

        plant(engine, &mut client, &LYRA_PATCH, "onion_seed");
        assert_eq!(varbits(engine, &client, 19) & 1, 1);
        approach(engine, &mut client, "lyra");
        said(
            &talk(engine, &mut client, &[]),
            "I need you to grow some onions",
        );

        let messages = ripen(engine, &mut client, &LYRA_PATCH, 17);
        assert!(
            messages
                .iter()
                .any(|m| m.contains("the onions that I planted for Lyra")),
            "{messages:?}"
        );

        // One free space: the pink seeds, and the yellow ones on the floor.
        empty(engine, &client);
        for slot in 0..27 {
            hold(engine, &client, slot, "dibber", 1);
        }
        approach(engine, &mut client, "lyra");
        let t = talk(engine, &mut client, &[]);
        said(&t, "you have demonstrated");
        said(&t, "Lyra gives you some orchid seeds.");
        assert_eq!(total(engine, &client, "inv", "garden_orchid_pink_seed"), 3);
        assert_eq!(
            total(engine, &client, "inv", "garden_orchid_yellow_seed"),
            0
        );
        assert_eq!(varbits(engine, &client, 17), 2);

        // Lost: both again.
        empty(engine, &client);
        approach(engine, &mut client, "lyra");
        said(&talk(engine, &mut client, &[]), "more orchid seeds");
        assert_eq!(total(engine, &client, "inv", "garden_orchid_pink_seed"), 3);
        assert_eq!(
            total(engine, &client, "inv", "garden_orchid_yellow_seed"),
            3
        );
        no_errors(engine);
    });
}

#[test]
fn kragen_gives_snowdrop_seeds_for_a_patch_of_cabbages() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "gar_kragen");
        approach(engine, &mut client, "kragen");
        let t = talk(
            engine,
            &mut client,
            &[
                "[Charm] You seem",
                "[Charm] I don't like",
                "[Charm] So what ails",
                "[Charm] Well, is there",
                "[Charm] So what can",
                "That's a deal",
            ],
        );
        said(&t, "how about cabbages");
        assert_eq!(varbits(engine, &client, 21), 1);

        plant(engine, &mut client, &KRAGEN_PATCH, "cabbage_seed");
        assert_eq!(varbits(engine, &client, 23) & 1, 1);
        // Paying him to watch them: refused.
        approach(engine, &mut client, "kragen");
        talk(engine, &mut client, &[]);
        let want = id(engine, "npc", "kragen");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("kragen is spawned");
        client.op_npc(3, nid);
        said(&talk(engine, &mut client, &[]), "I won't look after them");

        ripen(engine, &mut client, &KRAGEN_PATCH, 24);
        empty(engine, &client);
        approach(engine, &mut client, "kragen");
        let t = talk(engine, &mut client, &[]);
        said(&t, "what fine farming prowess");
        said(&t, "Kragen gives you some snowdrop seeds.");
        assert_eq!(total(engine, &client, "inv", "garden_snowdrop_seed"), 4);
        assert_eq!(varbits(engine, &client, 21), 2);
        no_errors(engine);
    });
}

#[test]
fn elstan_gives_delphinium_seeds_for_marigolds_grown_in_his_patch() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "gar_elstan");
        approach(engine, &mut client, "elstan");
        let t = talk(
            engine,
            &mut client,
            &[
                "[Charm] That is why",
                "[Charm] Not just",
                "[Charm] Oh no",
                "[Charm] Millions",
                "Okay, I'll grow",
            ],
        );
        said(&t, "I need some marigolds");

        carry(engine, &client, &["marigold"]);
        approach(engine, &mut client, "elstan");
        said(
            &talk(engine, &mut client, &[]),
            "I didn't see you growing any marigolds",
        );
        assert_eq!(total(engine, &client, "inv", "marigold"), 1);

        plant(engine, &mut client, &ELSTAN_PATCH, "marigold_seed");
        ripen(engine, &mut client, &ELSTAN_PATCH, 12);
        empty(engine, &client);
        let at = patch_at(engine, ELSTAN_PATCH.loc, ELSTAN_PATCH.square);
        let from = beside(at);
        engine.harness_telejump(client.pid, from.0, 0, from.1);
        settle(engine, &mut client, 2);
        let patch = id(engine, "loc", ELSTAN_PATCH.loc);
        client.op_loc(1, at.0, at.1, patch);
        settle(engine, &mut client, 10);
        assert_eq!(total(engine, &client, "inv", "marigold"), 1);

        approach(engine, &mut client, "elstan");
        let t = talk(engine, &mut client, &[]);
        said(&t, "Lyra will surely be mine");
        said(&t, "Elstan gives you some delphinium seeds.");
        assert_eq!(total(engine, &client, "inv", "marigold"), 0);
        assert_eq!(total(engine, &client, "inv", "garden_delphinium_seed"), 4);
        no_errors(engine);
    });
}

/// The messages of the next `ticks` ticks.
fn heard(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut messages = Vec::new();
    for tick in 0..ticks {
        if tick % 20 == 19 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        messages.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    messages
}

/// A field of garden_varp_2.
fn plot(engine: &Engine, client: &HarnessClient, shift: u32, mask: i32) -> i32 {
    (var(engine, client, "garden_varp_2") >> shift) & mask
}

/// Uses `obj` on the loc in `square` and returns what the game said.
fn use_at(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    square: (u16, u16),
) -> String {
    let at = patch_at(engine, loc, square);
    send_use_on_loc(engine, client, obj, loc, at, beside(at));
    heard(engine, client, 12).join("|")
}

fn square_of(engine: &Engine, npc: &str) -> (u16, u16) {
    let want = id(engine, "npc", npc);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (c.x() & !63, c.z() & !63)
        })
        .unwrap_or_else(|| panic!("{npc} is spawned"))
}

#[test]
fn the_garden_varps_are_saved() {
    runner::on_loaded_engine(|engine| {
        for name in ["garden_varp_1", "garden_varp_2"] {
            let varp = engine.cache.varps.get_by_debugname(name).unwrap();
            assert!(
                varp.scope == rs_pack::cache::varp::VarPlayerScope::Perm,
                "{name} is saved"
            );
            assert!(varp.transmit, "{name} reaches the client");
        }
    });
}

#[test]
fn bernalds_vines_are_cured_with_alains_strong_plant_cure() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = gatherer(engine, "gar_bernald");
        approach(engine, &mut client, "bernald");
        let t = talk(engine, &mut client, &["[Charm] But it is", "I accept"]);
        said(&t, "cure my vines");
        assert_eq!(plot(engine, &client, 28, 7), 1);

        let square = square_of(engine, "bernald");
        hold(engine, &client, 0, "plant_cure", 1);
        hold(engine, &client, 1, "plant_cure", 1);
        let m = use_at(
            engine,
            &mut client,
            "plant_cure",
            "garden_burthorpe_vines",
            square,
        );
        assert!(m.contains("doesn't seem to make any difference"), "{m}");
        assert_eq!(total(engine, &client, "inv", "vial_empty"), 1);

        approach(engine, &mut client, "bernald");
        said(&talk(engine, &mut client, &[]), "Alain");
        approach(engine, &mut client, "alain");
        let t = talk(engine, &mut client, &["Are you sure"]);
        said(&t, "crumbled rune essence");

        hold(engine, &client, 2, "chisel", 1);
        hold(engine, &client, 3, "blankrune", 1);
        hold(engine, &client, 4, "pestle_and_mortar", 1);
        use_on_obj(engine, &mut client, "chisel", "blankrune");
        assert_eq!(total(engine, &client, "inv", "rune_shards"), 1);
        use_on_obj(engine, &mut client, "pestle_and_mortar", "rune_shards");
        assert_eq!(total(engine, &client, "inv", "rune_dust"), 1);
        use_on_obj(engine, &mut client, "rune_dust", "plant_cure");
        assert_eq!(total(engine, &client, "inv", "plant_cure_strong"), 1);
        hold(engine, &client, 5, "hammer", 1);
        hold(engine, &client, 6, "blankrune_high", 1);
        use_on_obj(engine, &mut client, "hammer", "blankrune_high");
        assert_eq!(total(engine, &client, "inv", "rune_shards"), 1);

        let m = use_at(
            engine,
            &mut client,
            "plant_cure_strong",
            "garden_burthorpe_vines",
            square,
        );
        assert!(m.contains("new-found life"), "{m}");
        assert_eq!(plot(engine, &client, 28, 7), 4);

        approach(engine, &mut client, "bernald");
        said(
            &talk(engine, &mut client, &[]),
            "Bernald gives you some Burthorpe Vine seeds.",
        );
        assert_eq!(total(engine, &client, "inv", "garden_vine_seed"), 4);
        assert_eq!(plot(engine, &client, 28, 7), 5);
        approach(engine, &mut client, "bernald");
        said(&talk(engine, &mut client, &[]), "grapes coming along");

        empty(engine, &client);
        approach(engine, &mut client, "bernald");
        said(
            &talk(engine, &mut client, &[]),
            "What did you do with the ones",
        );
        assert_eq!(total(engine, &client, "inv", "garden_vine_seed"), 4);
        no_errors(engine);
    });
}

/// Plants `obj` in the Queen's garden bed `loc`, whose varbit is `(shift, mask)`. A wall
/// can cut a bed off from one side, so it tries every side of its tiles.
fn plant_bed(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (shift, mask): (u32, i32),
) {
    let id_loc = id(engine, "loc", loc);
    let tiles: Vec<(u16, u16)> = (3200..3264)
        .flat_map(|x| (3456..3520).map(move |z| (x, z)))
        .filter(|&(x, z)| {
            engine
                .zones
                .zone(x, 0, z)
                .is_some_and(|zone| zone.get_loc(x, z, id_loc).is_some())
        })
        .collect();
    let mut tries = Vec::new();
    for &at in &tiles {
        for (dx, dz) in [(-1i16, 0i16), (0, -1), (1, 0), (0, 1)] {
            let from = (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz));
            if !walkable(from.0, 0, from.1) {
                continue;
            }
            send_use_on_loc(engine, client, obj, loc, at, from);
            tries.push((at, from, heard(engine, client, 12)));
            if plot(engine, client, shift, mask) >= 4 {
                return;
            }
        }
    }
    panic!("{obj} is not planted: {tiles:?} {tries:?}");
}

#[test]
fn every_patch_and_pot_in_the_queens_garden_is_planted_and_grows() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        const GARDEN: (u16, u16) = (3200, 3456);
        // loc, seed, how many, shift, mask, grown
        const BEDS: [(&str, &str, u32, u32, i32, i32); 8] = [
            (
                "garden_rosebush_patch_red",
                "garden_rosebush_seed_red",
                4,
                0,
                7,
                7,
            ),
            (
                "garden_rosebush_patch_white",
                "garden_rosebush_seed_white",
                4,
                3,
                7,
                7,
            ),
            (
                "garden_rosebush_patch_pink",
                "garden_rosebush_seed_pink",
                4,
                6,
                7,
                7,
            ),
            (
                "garden_delphinium_patch",
                "garden_delphinium_seed",
                4,
                9,
                7,
                7,
            ),
            ("garden_snowdrop_patch", "garden_snowdrop_seed", 4, 12, 7, 7),
            (
                "garden_orchid_pink_patch",
                "garden_orchid_pink_seed",
                3,
                15,
                7,
                7,
            ),
            (
                "garden_orchid_yellow_patch",
                "garden_orchid_yellow_seed",
                3,
                22,
                7,
                7,
            ),
            ("garden_vine_patch", "garden_vine_seed", 4, 25, 7, 7),
        ];
        let mut client = gatherer(engine, "gar_plant");

        hold(engine, &client, 0, "rake", 1);
        let at = patch_at(engine, "garden_rosebush_patch_red", GARDEN);
        let from = beside(at);
        engine.harness_telejump(client.pid, from.0, 0, from.1);
        settle(engine, &mut client, 2);
        let red = id(engine, "loc", "garden_rosebush_patch_red");
        client.op_loc(1, at.0, at.1, red);
        heard(engine, &mut client, 30);
        assert_eq!(plot(engine, &client, 0, 7), 3, "raked");
        assert_eq!(total(engine, &client, "inv", "weeds"), 3);

        // Every other bed weeded.
        let weeded = 3 | 3 << 3 | 3 << 6 | 3 << 9 | 3 << 12 | 3 << 18 | 3 << 25;
        let vines = var(engine, &client, "garden_varp_2") & (7 << 28);
        set_var(engine, &client, "garden_varp_2", weeded | vines);

        empty(engine, &client);
        hold(engine, &client, 0, "dibber", 1);
        hold(engine, &client, 1, "garden_orchid_pink_seed", 3);
        let pot = "garden_orchid_pink_patch";
        let m = use_at(engine, &mut client, "garden_orchid_pink_seed", pot, GARDEN);
        assert!(m.contains("needs some compost"), "{m}");
        let m = use_at(
            engine,
            &mut client,
            "garden_orchid_pink_seed",
            "garden_vine_patch",
            GARDEN,
        );
        assert!(m.contains("can't be planted in this patch"), "{m}");
        hold(engine, &client, 2, "plantpot_compost", 1);
        let m = use_at(engine, &mut client, "plantpot_compost", pot, GARDEN);
        assert!(m.contains("compost rather than soil"), "{m}");
        hold(engine, &client, 3, "watering_can_8", 1);
        let m = use_at(
            engine,
            &mut client,
            "watering_can_8",
            "garden_vine_patch",
            GARDEN,
        );
        assert!(m.contains("don't really need watering"), "{m}");
        hold(engine, &client, 4, "bucket_compost", 1);
        let m = use_at(
            engine,
            &mut client,
            "bucket_compost",
            "garden_vine_patch",
            GARDEN,
        );
        assert!(m.contains("doesn't really need treating"), "{m}");
        for pot in ["garden_orchid_pink_patch", "garden_orchid_yellow_patch"] {
            hold(engine, &client, 4, "bucket_compost", 1);
            use_at(engine, &mut client, "bucket_compost", pot, GARDEN);
        }
        assert_eq!(plot(engine, &client, 15, 7), 1, "compost in the pot");
        assert_eq!(total(engine, &client, "inv", "bucket_empty"), 1);

        let m = use_at(
            engine,
            &mut client,
            "garden_orchid_pink_seed",
            "farming_veg_patch_5",
            (2624, 3328),
        );
        assert!(
            m.contains("only plant those in the Varrock Palace garden"),
            "{m}"
        );

        for (loc, seed, num, shift, mask, _) in BEDS {
            empty(engine, &client);
            hold(engine, &client, 0, "dibber", 1);
            hold(engine, &client, 1, seed, num);
            plant_bed(engine, &mut client, seed, loc, (shift, mask));
            assert_eq!(total(engine, &client, "inv", seed), 0, "{seed}");
        }

        empty(engine, &client);
        hold(engine, &client, 0, "spade", 1);
        hold(engine, &client, 1, "garden_white_tree_plantpot_sapling", 1);
        plant_bed(
            engine,
            &mut client,
            "garden_white_tree_plantpot_sapling",
            "garden_white_tree_patch",
            (18, 15),
        );
        assert_eq!(total(engine, &client, "inv", "plantpot_empty"), 1);

        // Four stages of 100 ticks; 500 ticks without input would log the player out.
        heard(engine, &mut client, 420);
        for (loc, _, _, shift, mask, grown) in BEDS {
            assert_eq!(plot(engine, &client, shift, mask), grown, "{loc}");
        }
        assert_eq!(plot(engine, &client, 18, 15), 8, "the White Tree");

        // Planted seeds are not lost ones: Lyra gives no more.
        empty(engine, &client);
        set_stage(engine, &client, 20 | 2 << 17);
        approach(engine, &mut client, "lyra");
        converse(engine, &mut client, &[], 100);
        assert_eq!(total(engine, &client, "inv", "garden_orchid_pink_seed"), 0);
        no_errors(engine);
    });
}
