//! Barbarian Training's pyre ships at 647 (`skill_firemaking/scripts/pyre_ships.rs2`): a ship
//! built at a pyre site on Otto's lake lays a barbarian's bones to rest. Levels and XP: RuneScape
//! Wiki, Template:Pyre ships, 2011-02-16; messages: Barbarian Training footage.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::Engine;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::server::messages;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;
const PRAYER: usize = 5;
const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
/// The first pyre site (`brut_burned_ground`, map l39_54).
const SITE: (u16, u16) = (39 * 64 + 7, 54 * 64 + 42);
const RESTED: &str = "The ancient barbarian is laid to rest. Your future prayer training is blessed, \
     as his spirit ascends to a glorious afterlife. Spirits drop an object into your pack.";

fn obj(engine: &Engine, name: &str) -> TypeId {
    *engine.cache.objs.debugnames.get(name).unwrap_or_else(|| panic!("no obj {name}"))
}

/// A varbit of `brut_base_1`.
fn bits(engine: &Engine, client: &HarnessClient, start: u32, width: u32) -> i32 {
    let v = engine.cache.varps.debugnames["brut_base_1"];
    let base = engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int();
    (base >> start) & ((1 << width) - 1)
}

fn set_taught(engine: &mut Engine, client: &HarnessClient) {
    let v = engine.cache.varps.debugnames["brut_base_1"];
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v.g2(), VarValue::Int(3 << 4));
}

fn set_level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[stat] = level;
    player.stats.base_levels[stat] = level;
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut chat = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        chat.extend(messages(&client.packets()).into_iter().map(|m| m.2));
    }
    chat
}

/// A taught barbarian with every stat the pyre and its spirits ask.
fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_taught(engine, &client);
    for stat in 0..=12 {
        set_level(engine, &client, stat, 99);
    }
    let player = engine.harness_player_mut(client.pid).unwrap();
    rs_test::life::set(player, 99 * rs_test::life::SCALE);
    client
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj(engine, name);
    let inv = engine.cache.invs.debugnames["inv"];
    let bag = engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap();
    bag.set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj(engine, name);
    let inv = engine.cache.invs.debugnames["inv"];
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

/// Clicks `Construct` on the pyre site and runs long enough for the ship to burn.
fn construct(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let site = engine.cache.locs.debugnames["brut_burned_ground"];
    engine.harness_telejump(client.pid, SITE.0, 0, SITE.1 + 2);
    settle(engine, client, 3);
    client.op_loc(1, SITE.0, SITE.1, site);
    settle(engine, client, 25)
}

fn supplies(engine: &mut Engine, client: &HarnessClient, log: &str, bones: &str) {
    give(engine, client, 0, log);
    give(engine, client, 1, bones);
    give(engine, client, 2, "tinderbox");
    give(engine, client, 3, "rune_axe");
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn ferocious(engine: &Engine) -> Option<Nid> {
    let want = engine.cache.npcs.debugnames["brut_angry_spirit_bad"];
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
}

#[test]
fn chewed_bones_lay_a_barbarian_to_rest_and_bless_burials() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "py_chewed");
        supplies(engine, &client, "magic_logs", "brut_barbarian_bones");
        let (craft, fire) = (xp(engine, &client, CRAFTING), xp(engine, &client, FIREMAKING));
        let chat = construct(engine, &mut client);
        assert!(chat.iter().any(|m| m == RESTED), "{chat:?}");
        assert_eq!(xp(engine, &client, CRAFTING) - craft, 759);
        assert_eq!(xp(engine, &client, FIREMAKING) - fire, 3038);
        assert_eq!(held(engine, &client, "magic_logs"), 0);
        assert_eq!(held(engine, &client, "brut_barbarian_bones"), 0);
        assert_eq!(bits(engine, &client, 17, 2), 1, "brut_craft_ship");
        assert_eq!(bits(engine, &client, 21, 8), 5, "brut_prayer_total");

        // A burial before the link fades pays three times over.
        give(engine, &client, 10, "bones");
        let before = xp(engine, &client, PRAYER);
        let bones = obj(engine, "bones");
        client.if_button(1, BACKPACK, 10, bones);
        settle(engine, &mut client, 5);
        assert_eq!(xp(engine, &client, PRAYER) - before, 3 * 45);
        assert_eq!(bits(engine, &client, 21, 8), 4);
        no_errors(engine);
    });
}

#[test]
fn a_skeleton_gives_mangled_bones_and_their_spirit_attacks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "py_mangled");
        let skeleton = engine.cache.locs.debugnames["brut_skel_floor1"];
        let (x, z) = (27 * 64 + 29, 83 * 64 + 41);
        for _ in 0..40 {
            if held(engine, &client, "brut_barbarian_bones_bad") > 0 {
                break;
            }
            engine.harness_telejump(client.pid, x, 0, z);
            settle(engine, &mut client, 2);
            client.op_loc(1, x, z, skeleton);
            settle(engine, &mut client, 6);
        }
        assert_eq!(held(engine, &client, "brut_barbarian_bones_bad"), 1);
        no_errors(engine);

        give(engine, &client, 4, "logs");
        give(engine, &client, 2, "tinderbox");
        give(engine, &client, 3, "rune_axe");
        construct(engine, &mut client);
        assert_eq!(held(engine, &client, "brut_barbarian_bones_bad"), 0);
        assert_eq!(bits(engine, &client, 21, 8), 0, "no blessing");
        let nid = ferocious(engine).expect("the ferocious spirit rose");
        let player = engine.harness_player_mut(client.pid).unwrap();
        rs_test::life::set(player, 99 * rs_test::life::SCALE);

        // It dies to the player's blows.
        client.op_npc(2, nid);
        for tick in 0..900 {
            if ferocious(engine).is_none() {
                break;
            }
            settle(engine, &mut client, 1);
            let player = engine.harness_player_mut(client.pid).unwrap();
            rs_test::life::set(player, 99 * rs_test::life::SCALE);
            if tick % 20 == 19 && ferocious(engine).is_some() {
                client.op_npc(2, nid);
            }
        }
        assert!(ferocious(engine).is_none(), "the spirit is killed");
        no_errors(engine);
    });
}

#[test]
fn magic_logs_need_the_level_and_a_busy_spot_refuses() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "py_refused");
        set_level(engine, &client, CRAFTING, 84);
        supplies(engine, &client, "magic_logs", "brut_barbarian_bones");
        let chat = construct(engine, &mut client);
        let line = "You need at least 85 skill in Crafting and Firemaking to use magic logs on a pyre.";
        assert!(chat.iter().any(|m| m == line), "{chat:?}");
        assert_eq!(held(engine, &client, "magic_logs"), 1);

        set_level(engine, &client, CRAFTING, 99);
        let site = engine.cache.locs.debugnames["brut_burned_ground"];
        client.op_loc(1, SITE.0, SITE.1, site);
        settle(engine, &mut client, 5);
        client.op_loc(1, SITE.0, SITE.1, site);
        // The click breaks into the building; the boat it left still holds the spot.
        give(engine, &client, 0, "magic_logs");
        give(engine, &client, 1, "brut_barbarian_bones");
        let chat = settle(engine, &mut client, 3);
        let busy = "You must wait until the spot is not in use.";
        assert!(chat.iter().any(|m| m == busy), "{chat:?}");
        no_errors(engine);
    });
}
