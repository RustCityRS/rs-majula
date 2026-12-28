//! The Great Brain Robbery at 647 (rs-majula-spec 647/quests/brain_quest.toml): Brother Tranquility's
//! linear pitch and return menu, the statue and the broken stairs, the gas ward and the ending.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_pack::types::NpcStat;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn varp_id(engine: &Engine, name: &str) -> rs_ver::TypeId {
    engine.cache.varps.get_by_debugname(name).expect(name).id
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = varp_id(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = varp_id(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    client.packets();
    client
}

fn jump(engine: &mut Engine, client: &mut HarnessClient, x: u16, level: u8, z: u16) {
    engine.harness_telejump(client.pid, x, level, z);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// Ticks given to reading a scene out. An op that opens no box waits all of them with the client
/// silent, and the engine drops a client that sends nothing for 100 ticks.
const READ_TICKS: usize = 70;

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let id = engine.cache.npcs.get_by_debugname(npc).expect(npc).id;
    let (nid, at) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    jump(engine, client, at.x(), at.y(), at.z() - 1);
    talk_to(client, nid);
    converse(engine, client, choices, READ_TICKS)
}

/// `brain_crate` and `brain_barrel_setup`: three bits each of `brain_extra_var`.
fn crate_state(engine: &Engine, client: &HarnessClient) -> i32 {
    (varp(engine, client, "brain_extra_var") >> 12) & 7
}

fn barrel_setup(engine: &Engine, client: &HarnessClient) -> i32 {
    (varp(engine, client, "brain_extra_var") >> 20) & 7
}

/// An op on a placed loc, then the chat and boxes it shows.
fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let loc = engine.cache.locs.get_by_debugname(loc).expect(loc).id;
    client.op_loc(op, x, z, loc);
    converse(engine, client, &[], READ_TICKS)
}

fn tells(talk: &Conversation, line: &str) {
    assert!(
        talk.messages.iter().any(|m| m == line),
        "{line:?}; chat {:?} (texts {:?})",
        talk.messages,
        talk.texts
    );
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let obj = engine.cache.objs.get_by_debugname(name).expect(name).id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, obj, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let obj = engine.cache.objs.get_by_debugname(name).expect(name).id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj) as i32
}

#[test]
fn brain_quest_pitch_starts_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        for name in ["brain_quest_var", "brain_extra_var", "brain_extra_var_2"] {
            let id = varp_id(engine, name);
            let scope = engine.cache.varps.get_by_id(id).expect(name).scope;
            assert!(scope == VarPlayerScope::Perm, "{name} is saved");
        }
        let mut client = login(engine, "brain_2011");
        set_varp(engine, &client, "brain_quest_var", 0);
        let talk = talk(engine, &mut client, "brain_tranquility", &[]);
        assert!(
            talk.said("Is there any part of your problem you can tell me?"),
            "{:?}",
            talk.texts
        );
        assert!(talk.unanswered.is_none(), "no menu: {:?}", talk.unanswered);
        assert_eq!(
            varp(engine, &client, "brain_quest_var"),
            10,
            "started: {:?}",
            talk.texts
        );
        assert_eq!(coord(engine, &client), (3785, 0, 2826), "Harmony landing");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_return_visit_refusal() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_return");
        set_varp(engine, &client, "brain_quest_var", 0);
        set_varp(engine, &client, "brain_extra_var", 1);
        let talk = talk(
            engine,
            &mut client,
            "brain_tranquility",
            &["Oh, what a pity."],
        );
        assert!(talk.said("...polish my runestones."), "{:?}", talk.texts);
        assert_eq!(varp(engine, &client, "brain_quest_var"), 0);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_statue_and_broken_stairs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_cavern");
        set_varp(engine, &client, "brain_quest_var", 10);
        jump(engine, &mut client, 3795, 0, 2846);
        let statue = (3795, 2844);
        let pull = use_loc(engine, &mut client, 1, "brain_statue_saradomin", statue);
        tells(
            &pull,
            "You pull the statue, revealing the hole underneath...",
        );
        let down = use_loc(engine, &mut client, 1, "brain_statue_saradomin", statue);
        tells(&down, "You climb down into a dank, cramped cavern.");
        assert_eq!(coord(engine, &client), (3785, 0, 9254));

        jump(engine, &mut client, 3828, 1, 9254);
        let stairs = (3829, 9254);
        let bare = use_loc(
            engine,
            &mut client,
            1,
            "brain_underwater_stairs_multi",
            stairs,
        );
        tells(
            &bare,
            "You need a hammer, 10 nails and 4 normal planks to repair the broken stairs.",
        );
        give(engine, &client, 0, "hammer", 1);
        give(engine, &client, 1, "nails", 10);
        for slot in 2..6 {
            give(engine, &client, slot, "woodplank", 1);
        }
        let repair = use_loc(
            engine,
            &mut client,
            1,
            "brain_underwater_stairs_multi",
            stairs,
        );
        tells(&repair, "You repair the steps.");
        assert_eq!(
            (
                held(engine, &client, "nails"),
                held(engine, &client, "woodplank")
            ),
            (0, 0)
        );
        use_loc(
            engine,
            &mut client,
            2,
            "brain_underwater_stairs_multi",
            stairs,
        );
        assert_eq!(
            coord(engine, &client),
            (3828, 0, 9254),
            "down the repaired stairs"
        );
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_gas_ward_talk_keeps_the_statue_bits() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_ward");
        set_varp(engine, &client, "brain_quest_var", 50);
        set_varp(engine, &client, "brain_extra_var_2", 2 << 6);
        let talk = talk(
            engine,
            &mut client,
            "brain_island_tranquility",
            &["Not right now, thanks."],
        );
        assert!(talk.said("you are not a brain surgeon"), "{:?}", talk.texts);
        assert_eq!(varp(engine, &client, "brain_extra_var_2"), (2 << 6) | 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

#[test]
fn brain_quest_ending_shows_the_recorded_scroll() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_ending");
        set_varp(engine, &client, "brain_quest_var", 120);
        let talk = talk(engine, &mut client, "brain_island_tranquility", &[]);
        assert!(
            talk.said("Here is a lamp blessed by Saradomin."),
            "{:?}",
            talk.texts
        );
        assert!(talk.said("2000 Construction XP and"), "{:?}", talk.texts);
        assert_eq!(varp(engine, &client, "brain_quest_var"), 130);
        assert_eq!(held(engine, &client, "brain_blessed_lamp"), 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

/// Clicks the floor at (x, z) until the player stands there on `level`.
fn walk(engine: &mut Engine, client: &mut HarnessClient, x: u16, level: u8, z: u16) {
    for _ in 0..8 {
        client.move_gameclick(x, z);
        for _ in 0..40 {
            engine.tick();
        }
        client.packets();
        if coord(engine, client) == (x, level, z) {
            return;
        }
    }
    assert_eq!(coord(engine, client), (x, level, z), "walked");
}

/// Harmony's landing is inside the windmill: out by its door, on foot to the beached ship, up its
/// ladder to the keg, and back to the monastery's front door.
#[test]
fn brain_quest_keg_walked_from_the_landing_blows_the_door() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_keg");
        set_varp(engine, &client, "brain_quest_var", 80);
        jump(engine, &mut client, 3785, 0, 2826);

        walk(engine, &mut client, 3786, 0, 2822);
        use_loc(
            engine,
            &mut client,
            1,
            "brain_mill_doubledoorl",
            (3786, 2822),
        );
        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(
            coord(engine, &client),
            (3786, 0, 2821),
            "out of the windmill"
        );

        walk(engine, &mut client, 3803, 0, 2873);
        use_loc(
            engine,
            &mut client,
            1,
            "brain_boat_loc_ladder_bottom",
            (3802, 2873),
        );
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(
            coord(engine, &client),
            (3803, 1, 2873),
            "up the ship's ladder"
        );

        walk(engine, &mut client, 3800, 1, 2873);
        let deck = engine
            .cache
            .objs
            .get_by_debugname("brain_deck_gun_powder_barrel")
            .unwrap()
            .id;
        client.op_obj(3, 3799, 2873, deck);
        for _ in 0..8 {
            engine.tick();
        }
        client.packets();
        assert_eq!(
            held(engine, &client, "brain_inv_gun_powder_barrel"),
            1,
            "keg taken"
        );

        walk(engine, &mut client, 3803, 1, 2873);
        use_loc(
            engine,
            &mut client,
            1,
            "brain_boat_loc_ladder_top",
            (3802, 2873),
        );
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(
            coord(engine, &client),
            (3803, 0, 2873),
            "down the ship's ladder"
        );

        walk(engine, &mut client, 3804, 0, 2844);
        let door = engine
            .cache
            .locs
            .get_by_debugname("brain_mon_entrance_door_multi")
            .unwrap()
            .id;
        let keg = engine
            .cache
            .objs
            .get_by_debugname("brain_inv_gun_powder_barrel")
            .unwrap()
            .id;
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        let pack = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap();
        let slot = (0..28u16)
            .find(|&s| pack.get(s).map(|i| i.obj) == Some(keg))
            .expect("keg in the backpack");
        client.op_loc_t(3805, 2844, door, BACKPACK, slot, keg);
        let wedge = converse(engine, &mut client, &[], 20);
        assert!(wedge.said("You wedge the barrel"), "{:?}", wedge.texts);
        assert_eq!(held(engine, &client, "brain_inv_gun_powder_barrel"), 0);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}

fn obj_id(engine: &Engine, name: &str) -> rs_ver::TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn loc_id(engine: &Engine, name: &str) -> rs_ver::TypeId {
    engine.cache.locs.get_by_debugname(name).expect(name).id
}

/// The backpack slot holding `name`, or the first empty one for `None`.
fn slot_of(engine: &Engine, client: &HarnessClient, name: Option<&str>) -> u16 {
    let obj = name.map(|n| obj_id(engine, n));
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let pack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28u16)
        .find(|&s| pack.get(s).map(|i| i.obj) == obj)
        .unwrap_or_else(|| panic!("no slot for {name:?}"))
}

/// Supplies the player would bring: the next empty slot.
fn bring(engine: &mut Engine, client: &HarnessClient, name: &str, count: u32) {
    let slot = slot_of(engine, client, None);
    give(engine, client, slot, name, count);
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
    client.packets();
}

/// A backpack op on `name`, then its chat and boxes.
fn held_op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let slot = slot_of(engine, client, Some(name));
    let obj = obj_id(engine, name);
    client.if_button(op, BACKPACK, slot, obj);
    converse(engine, client, choices, READ_TICKS)
}

/// `name` used on a placed loc.
fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let slot = slot_of(engine, client, Some(name));
    let (loc, obj) = (loc_id(engine, loc), obj_id(engine, name));
    client.op_loc_t(x, z, loc, BACKPACK, slot, obj);
    converse(engine, client, &[], READ_TICKS)
}

/// Every npc of this type: (nid, coord, hitpoints).
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, (u16, u8, u16), u32)> {
    let id = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (
                n.npc.uid.nid(),
                (c.x(), c.y(), c.z()),
                n.npc.stats.levels[NpcStat::Hitpoints as usize] as u32,
            )
        })
        .collect()
}

/// Talk-to from where the player stands: no teleport.
fn speak(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let nid = npcs(engine, npc)
        .first()
        .unwrap_or_else(|| panic!("{npc} is there"))
        .0;
    talk_to(client, nid);
    converse(engine, client, choices, READ_TICKS)
}

/// Attacks `nid` until it dies; where it died, or `None` if it could not be hurt.
fn kill(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    nid: Nid,
) -> Option<(u16, u8, u16)> {
    client.op_npc(2, nid);
    let mut last = None;
    for _ in 0..600 {
        engine.tick();
        match npcs(engine, name).into_iter().find(|n| n.0 == nid) {
            Some((_, at, hp)) if hp > 0 => last = Some(at),
            _ => {
                ticks(engine, client, 12);
                return last;
            }
        }
    }
    None
}

#[test]
fn brain_quest_spyhole_overhears_the_plan() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_spy");
        set_varp(engine, &client, "brain_quest_var", 10);
        jump(engine, &mut client, 3818, 0, 2843);
        let loc = "brain_mon_secret_room_lower_mid_multi";
        let talk = use_loc(engine, &mut client, 1, loc, (3817, 2844));
        assert_eq!(
            varp(engine, &client, "brain_quest_var"),
            20,
            "{:?}",
            talk.texts
        );
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

#[test]
fn brain_quest_whistle_brings_rufus() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_whistle");
        set_varp(engine, &client, "brain_quest_var", 60);
        set_varp(engine, &client, "brain_extra_var", 4 << 12);
        bring(engine, &client, "ring_of_charos", 1);
        bring(engine, &client, "brain_inv_silver_whistle", 1);
        jump(engine, &mut client, 3548, 2, 3555);
        held_op(engine, &mut client, 2, "ring_of_charos", &[]);
        held_op(engine, &mut client, 1, "brain_inv_silver_whistle", &[]);
        assert_eq!(crate_state(engine, &client), 5);
        assert_eq!(held(engine, &client, "brain_inv_shipping_order"), 1);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

/// From the first talk to the reward through the quest's own triggers, no stage set by hand.
/// Long journeys are jumped. `fenk_quest` = 8 and the ring are Creature of Fenkenstrain's end
/// state (#386).
#[test]
fn brain_quest_played_through() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "brain_through");
        set_varp(engine, &client, "brain_quest_var", 0);
        set_varp(engine, &client, "fenk_quest", 8);
        for stat in 0..4 {
            engine.harness_add_xp(client.pid, stat, 130_344_310);
        }
        macro_rules! stage {
            ($n:expr) => {
                assert_eq!(
                    varp(engine, &client, "brain_quest_var"),
                    $n,
                    "stage at {:?}",
                    coord(engine, &client)
                )
            };
        }

        talk(engine, &mut client, "brain_tranquility", &[]);
        stage!(10);
        speak(engine, &mut client, "brain_island_tranquility", &[]);

        // Out of the windmill, the statue, the cavern, the stairs, the secret room.
        walk(engine, &mut client, 3786, 0, 2822);
        use_loc(
            engine,
            &mut client,
            1,
            "brain_mill_doubledoorl",
            (3786, 2822),
        );
        ticks(engine, &mut client, 5);
        walk(engine, &mut client, 3795, 0, 2846);
        let statue = "brain_statue_saradomin";
        use_loc(engine, &mut client, 1, statue, (3795, 2844));
        use_loc(engine, &mut client, 1, statue, (3795, 2844));
        assert_eq!(coord(engine, &client), (3785, 0, 9254), "cavern");
        let flight = "brain_underwater_falloff_stairs";
        use_loc(engine, &mut client, 1, flight, (3788, 9254));
        assert_eq!(coord(engine, &client), (3787, 1, 9254), "upper cavern");
        walk(engine, &mut client, 3828, 1, 9254);
        bring(engine, &client, "hammer", 1);
        bring(engine, &client, "nails", 100);
        for _ in 0..4 {
            bring(engine, &client, "woodplank", 1);
        }
        let stairs = "brain_underwater_stairs_multi";
        use_loc(engine, &mut client, 1, stairs, (3829, 9254));
        use_loc(engine, &mut client, 2, stairs, (3829, 9254));
        assert_eq!(coord(engine, &client), (3828, 0, 9254), "stairs");
        let ladder = "brain_underwater_ladder_secret_room";
        use_loc(engine, &mut client, 1, ladder, (3831, 9254));
        assert_eq!(coord(engine, &client), (3818, 0, 2843), "secret room");
        let spyhole = "brain_mon_secret_room_lower_mid_multi";
        use_loc(engine, &mut client, 1, spyhole, (3817, 2844));
        stage!(20);

        // Told the monks; the prayer book from Edgeville; back to Harmony.
        jump(engine, &mut client, 3785, 0, 2826);
        speak(engine, &mut client, "brain_island_tranquility", &[]);
        stage!(30);
        jump(engine, &mut client, 3050, 0, 3483);
        use_loc(engine, &mut client, 1, "bookcase_30817", (3049, 3483));
        held_op(engine, &mut client, 1, "brain_inv_saradomin_book", &[]);
        bring(engine, &client, "blessedstar", 1);
        held_op(engine, &mut client, 2, "blessedstar", &[]);
        talk(engine, &mut client, "brain_tranquility", &[]);
        stage!(40);
        held_op(
            engine,
            &mut client,
            2,
            "brain_inv_saradomin_book",
            &["Not right now, thanks."],
        );
        stage!(50);

        // The doctor in his tower, and Rufus.
        jump(engine, &mut client, 3548, 2, 3555);
        speak(engine, &mut client, "fenk_fenkenstrain_in_tower", &[]);
        stage!(60);
        bring(engine, &client, "ring_of_charos", 1);
        held_op(engine, &mut client, 2, "ring_of_charos", &[]);
        talk(
            engine,
            &mut client,
            "werewolfshopkeeper1",
            &["Talk about the meat shipment"],
        );
        assert_eq!(crate_state(engine, &client), 1, "Rufus");

        // The crate: built, a false bottom, ten wooden cats, the whistle, the order.
        jump(engine, &mut client, 3548, 2, 3555);
        let crate_at = (3550, 3554);
        use_loc(engine, &mut client, 1, "brain_fenk_crate", crate_at);
        assert_eq!(crate_state(engine, &client), 2, "built");
        for _ in 0..4 {
            bring(engine, &client, "woodplank", 1);
        }
        use_loc(engine, &mut client, 1, "brain_fenk_crate", crate_at);
        assert_eq!(crate_state(engine, &client), 3, "false bottom");
        for _ in 0..10 {
            bring(engine, &client, "fur", 1);
            bring(engine, &client, "woodplank", 1);
            let plank = slot_of(engine, &client, Some("woodplank"));
            let fur = slot_of(engine, &client, Some("fur"));
            let (p, f) = (obj_id(engine, "woodplank"), obj_id(engine, "fur"));
            client.if_button_t(BACKPACK, plank, p, BACKPACK, fur, f);
            ticks(engine, &mut client, 3);
        }
        use_loc(engine, &mut client, 1, "brain_fenk_crate", crate_at);
        assert_eq!(crate_state(engine, &client), 4, "cats");
        held_op(engine, &mut client, 1, "brain_inv_silver_whistle", &[]);
        assert_eq!(crate_state(engine, &client), 5, "Rufus came");
        use_on_loc(
            engine,
            &mut client,
            "brain_inv_shipping_order",
            "brain_fenk_crate",
            crate_at,
        );
        stage!(70);

        // Down the granary ladder to the doctor, up again.
        jump(engine, &mut client, 3785, 0, 2826);
        let down = "brain_granery_basement_ladder_top";
        let up = "brain_granery_basement_ladder_bottom";
        use_loc(engine, &mut client, 1, down, (3789, 2826));
        speak(engine, &mut client, "brain_island_fenkenstrain", &[]);
        stage!(80);
        use_loc(engine, &mut client, 1, up, (3789, 9226));

        // The keg and the fuse off the ship, and the front door.
        jump(engine, &mut client, 3803, 0, 2873);
        let boat_up = "brain_boat_loc_ladder_bottom";
        use_loc(engine, &mut client, 1, boat_up, (3802, 2873));
        ticks(engine, &mut client, 3);
        assert_eq!(coord(engine, &client), (3803, 1, 2873), "aboard");
        use_loc(engine, &mut client, 1, "brain_boat_locker", (3791, 2873));
        assert_eq!(held(engine, &client, "brain_fuse"), 1, "fuse");
        walk(engine, &mut client, 3800, 1, 2873);
        let deck = obj_id(engine, "brain_deck_gun_powder_barrel");
        client.op_obj(3, 3799, 2873, deck);
        ticks(engine, &mut client, 8);
        walk(engine, &mut client, 3803, 1, 2873);
        let boat_down = "brain_boat_loc_ladder_top";
        use_loc(engine, &mut client, 1, boat_down, (3802, 2873));
        ticks(engine, &mut client, 3);
        walk(engine, &mut client, 3804, 0, 2844);
        let door = "brain_mon_entrance_door_multi";
        let at = (3805, 2844);
        use_on_loc(engine, &mut client, "brain_inv_gun_powder_barrel", door, at);
        use_on_loc(engine, &mut client, "brain_fuse", door, at);
        bring(engine, &client, "tinderbox", 1);
        use_on_loc(engine, &mut client, "tinderbox", door, at);
        assert_eq!(barrel_setup(engine, &client), 4, "blown");
        use_loc(engine, &mut client, 1, door, at);
        assert_eq!(coord(engine, &client), (3806, 0, 2844), "through the hole");

        // Sorebones for the operation's tools, picked up where they die.
        let want = [
            ("brain_inv_cranial_clamp", 1),
            ("brain_inv_tongs", 1),
            ("brain_inv_bell_jar", 3),
            ("brain_inv_skull_staple", 30),
        ];
        let mut kills = 0;
        for _ in 0..3000 {
            if want.iter().all(|&(o, n)| held(engine, &client, o) >= n) {
                break;
            }
            let prey = ["brain_sawbones_1", "brain_sawbones_2"]
                .into_iter()
                .flat_map(|name| npcs(engine, name).into_iter().map(move |n| (name, n)))
                .filter(|(_, n)| n.2 > 0 && n.1.1 == 0 && n.1.2 < 2880)
                .min_by_key(|(_, n)| n.1.0.abs_diff(3810) + n.1.2.abs_diff(2844));
            let Some((name, (nid, at, _))) = prey else {
                ticks(engine, &mut client, 5);
                continue;
            };
            jump(engine, &mut client, at.0, 0, at.2);
            let Some(at) = kill(engine, &mut client, name, nid) else {
                continue;
            };
            kills += 1;
            for (o, n) in want {
                if held(engine, &client, o) < n {
                    let obj = obj_id(engine, o);
                    client.op_obj(3, at.0, at.2, obj);
                    ticks(engine, &mut client, 6);
                }
            }
        }
        for (o, n) in want {
            assert!(held(engine, &client, o) >= n, "{o} after {kills} kills");
        }

        // Out by the hole, to the doctor, and Brother Tranquility after the operation.
        jump(engine, &mut client, 3806, 0, 2844);
        use_loc(engine, &mut client, 1, door, at);
        assert_eq!(coord(engine, &client), (3804, 0, 2844), "out again");
        jump(engine, &mut client, 3785, 0, 2826);
        use_loc(engine, &mut client, 1, down, (3789, 2826));
        speak(engine, &mut client, "brain_island_fenkenstrain", &[]);
        stage!(100);
        use_loc(engine, &mut client, 1, up, (3789, 9226));
        speak(engine, &mut client, "brain_island_tranquility", &[]);
        stage!(110);

        // Mi-Gor: confronted, left (as by a teleport), confronted again, and the Barrelchest.
        for attempt in 0..2 {
            jump(engine, &mut client, 3804, 0, 2844);
            use_loc(engine, &mut client, 1, door, at);
            assert_eq!(npcs(engine, "brain_mi_gor").len(), 1, "Mi-Gor, {attempt}");
            walk(engine, &mut client, 3810, 0, 2844);
            let scene = speak(engine, &mut client, "brain_mi_gor", &[]);
            assert!(scene.said("Annihilate that man!"), "{:?}", scene.texts);
            assert!(npcs(engine, "brain_mi_gor").is_empty(), "Mi-Gor left");
            if attempt == 0 {
                jump(engine, &mut client, 3785, 0, 2826);
                ticks(engine, &mut client, 20);
            }
        }
        for (nid, _, _) in npcs(engine, "brain_barrel_chest") {
            if varp(engine, &client, "brain_quest_var") == 110 {
                kill(engine, &mut client, "brain_barrel_chest", nid);
                converse(engine, &mut client, &[], 20);
            }
        }
        stage!(120);

        jump(engine, &mut client, 3785, 0, 2826);
        speak(engine, &mut client, "brain_island_tranquility", &[]);
        stage!(130);
        assert_eq!(held(engine, &client, "brain_blessed_lamp"), 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors"
        );
    });
}
