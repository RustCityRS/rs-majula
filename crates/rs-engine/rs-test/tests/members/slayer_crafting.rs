//! The crafted Slayer rewards: the Slayer helmet, the ring of slaying, broad ammunition,
//! Magic Dart, and what hurts a kurask (May 2011 wiki).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com};
use rs_test::{life, runner, world};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const RANGED: usize = 4;
const MAGIC: usize = 6;
const FLETCHING: usize = 9;
const CRAFTING: usize = 12;
const SLAYER: usize = 18;
const COM_MAGICATTACK: u16 = 50;
/// Smoking Kills finished (250 in bits 0-7) and the three unlocks (bits 18-20) of `smki_1`.
const UNLOCKED: i32 = 250 | 7 << 18;

fn var(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.debugnames.get(name).unwrap().g2()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: u16, value: i32) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(name, VarValue::Int(value));
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut chat = Vec::new();
    for _ in 0..n {
        engine.tick();
        let packets = client.packets();
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    chat
}

/// A member with 99 in every skill used here, both rewards unlocked and `objs` in the backpack.
fn login(engine: &mut Engine, name: &str, objs: &[(&str, u32)]) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    ticks(engine, &mut client, 10);
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [0, 1, 2, 3, RANGED, 5, MAGIC, FLETCHING, CRAFTING, SLAYER] {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    let smki = var(engine, "smki_1");
    set_var(engine, &client, smki, UNLOCKED);
    carry(engine, &client, objs);
    ticks(engine, &mut client, 2);
    client
}

fn id(engine: &Engine, obj: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(obj).expect(obj).id
}

/// Replaces the backpack with `objs`.
fn carry(engine: &mut Engine, client: &HarnessClient, objs: &[(&str, u32)]) {
    let ids: Vec<(TypeId, u32)> = objs.iter().map(|(o, n)| (id(engine, o), *n)).collect();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    for slot in 0..28 {
        backpack.remove(slot, u32::MAX);
    }
    for (slot, (obj, n)) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, obj, n);
    }
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, obj: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(id(engine, obj)))
}

fn count(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    total(engine, client, "inv", obj)
}

fn wear(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str, n: u32) {
    let obj = id(engine, obj);
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&worn).unwrap().set(slot, obj, n);
}

fn slot_of(engine: &Engine, client: &HarnessClient, obj: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let want = id(engine, obj);
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28)
        .find(|&s| backpack.get(s).is_some_and(|o| o.obj == want))
        .unwrap_or_else(|| panic!("{obj} is carried"))
}

/// Uses the backpack's `used` on its `target`.
fn use_on(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) {
    let (us, ts) = (
        slot_of(engine, client, used),
        slot_of(engine, client, target),
    );
    let (u, t) = (id(engine, used), id(engine, target));
    client.if_button_t(BACKPACK, us, u, BACKPACK, ts, t);
    ticks(engine, client, 4);
}

/// Clicks a backpack item's option; the inventory sends ops 1, 2, 3 as buttons 1, 2, 3 and
/// op 4 as button 7.
fn op_held(engine: &mut Engine, client: &mut HarnessClient, button: u8, obj: &str) -> Vec<String> {
    let slot = slot_of(engine, client, obj);
    let obj = id(engine, obj);
    client.if_button(button, BACKPACK, slot, obj);
    ticks(engine, client, 3)
}

fn errors() -> u64 {
    counters::get(&COUNTERS.script_errors)
}

#[test]
fn the_slayer_helmet_is_assembled_and_disassembled() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let parts = [
            "harmless_black_mask",
            "slayer_facemask",
            "wallbeast_spike_helmet",
            "slayer_nosepeg",
            "slayer_earmuffs",
        ];
        let objs: Vec<(&str, u32)> = parts.iter().map(|p| (*p, 1)).collect();
        let mut client = login(engine, "slayer_helm", &objs);
        let before = errors();

        let smki = var(engine, "smki_1");
        set_var(engine, &client, smki, 250);
        use_on(engine, &mut client, "slayer_nosepeg", "slayer_earmuffs");
        assert_eq!(count(engine, &client, "smki_inv_full_slayer_helmet"), 0);

        set_var(engine, &client, smki, UNLOCKED);
        // The facemask on the earmuffs stays the masked earmuffs' own recipe: use another part.
        use_on(engine, &mut client, "slayer_nosepeg", "slayer_earmuffs");
        assert_eq!(count(engine, &client, "smki_inv_full_slayer_helmet"), 1);
        for part in parts {
            assert_eq!(count(engine, &client, part), 0, "{part} is used up");
        }

        let said = op_held(engine, &mut client, 7, "smki_inv_full_slayer_helmet");
        assert!(
            said.iter()
                .any(|m| m == "You disassemble your Slayer headgear."),
            "{said:?}"
        );
        for part in parts {
            assert_eq!(count(engine, &client, part), 1, "{part} is back");
        }
        assert_eq!(errors(), before);
    });
}

#[test]
fn a_ring_of_slaying_is_made_at_a_furnace_and_teleports() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let objs = [("slayer_gem", 1), ("gold_bar", 1), ("ring_mould", 1)];
        let mut client = login(engine, "slayer_ring", &objs);
        let before = errors();
        let (furnace, x, z) = (45310, 3226u16, 3256u16);
        let (sx, sz) = [(0i16, -1i16), (-1, 0), (0, 1), (1, 0), (-1, -1), (1, 1)]
            .into_iter()
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a tile beside the furnace");
        engine.harness_telejump(client.pid, sx, 0, sz);
        ticks(engine, &mut client, 3);
        let slot = slot_of(engine, &client, "gold_bar");
        let bar = id(engine, "gold_bar");
        client.op_loc_t(x, z, TypeId::from_int(furnace), BACKPACK, slot, bar);
        ticks(engine, &mut client, 6);
        client.if_button(1, com("crafting_gold:slayer_ring"), u16::MAX, TypeId::NULL);
        ticks(engine, &mut client, 6);
        assert_eq!(count(engine, &client, "smki_ring_of_slaying_8"), 1);
        assert_eq!(count(engine, &client, "slayer_gem"), 0);
        assert_eq!(count(engine, &client, "gold_bar"), 0);

        // Sumona, the Slayer Tower, the Rellekka caves and Tarn's Lair.
        let places = [(3358, 2993), (3429, 3535), (2794, 3615), (3149, 4649)];
        for (i, (tx, tz)) in places.into_iter().enumerate() {
            engine.harness_telejump(client.pid, 3222, 0, 3218);
            ticks(engine, &mut client, 3);
            let ring = format!("smki_ring_of_slaying_{}", 8 - i);
            op_held(engine, &mut client, 7, &ring);
            let row = ["multi5a", "multi5b", "multi5c", "multi5d"][i];
            client.resume_pausebutton(com(&format!("multi5:{row}")), 0xFFFF);
            ticks(engine, &mut client, 10);
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert!(
                c.x().abs_diff(tx) <= 2 && c.z().abs_diff(tz) <= 2,
                "place {i}: at {} {}",
                c.x(),
                c.z()
            );
            let next = format!("smki_ring_of_slaying_{}", 7 - i);
            assert_eq!(count(engine, &client, &next), 1, "a charge is used");
        }

        carry(engine, &client, &[("smki_ring_of_slaying_1", 1)]);
        engine.harness_telejump(client.pid, 3222, 0, 3218);
        ticks(engine, &mut client, 3);
        op_held(engine, &mut client, 7, "smki_ring_of_slaying_1");
        client.resume_pausebutton(com("multi5:multi5a"), 0xFFFF);
        ticks(engine, &mut client, 10);
        assert_eq!(count(engine, &client, "slayer_gem"), 1, "the gem is left");
        assert_eq!(errors(), before);
    });
}

#[test]
fn broad_arrows_and_bolts_are_fletched_and_wielded() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let objs = [
            ("slayer_broad_arrow_head", 20),
            ("headless_arrow", 20),
            ("xbows_slayer_bolts_unfinished", 12),
            ("feather", 12),
        ];
        let mut client = login(engine, "slayer_broad", &objs);
        let before = errors();
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[FLETCHING];
        use_on(
            engine,
            &mut client,
            "slayer_broad_arrow_head",
            "headless_arrow",
        );
        assert_eq!(count(engine, &client, "slayer_broad_arrows"), 15);
        use_on(engine, &mut client, "feather", "xbows_slayer_bolts_unfinished");
        assert_eq!(count(engine, &client, "xbows_slayer_bolts"), 10);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[FLETCHING] - xp;
        assert_eq!(gained, 15 * 150 + 10 * 30);

        op_held(engine, &mut client, 2, "slayer_broad_arrows");
        assert_eq!(total(engine, &client, "worn", "slayer_broad_arrows"), 15);
        op_held(engine, &mut client, 2, "xbows_slayer_bolts");
        assert_eq!(total(engine, &client, "worn", "xbows_slayer_bolts"), 10);
        assert_eq!(errors(), before);
    });
}

/// A kurask with 1000 hitpoints and a fighter beside it.
fn kurask(engine: &mut Engine, name: &str) -> (HarnessClient, Nid) {
    let want = engine.cache.npcs.get_by_debugname("kurask").unwrap().id;
    let (nid, x, y, z, wx, wz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .find_map(|n| {
            let c = n.npc.pathing.coord;
            world::beside(c.y(), c.x(), c.z())
                .map(|(wx, wz)| (n.npc.uid.nid(), c.x(), c.y(), c.z(), wx, wz))
        })
        .expect("a kurask is spawned");
    let mut client = login(engine, name, &[("mindrune", 400), ("deathrune", 100), ("airrune", 500), ("firerune", 700)]);
    world::calm(engine, x, z, 20);
    engine.harness_telejump(client.pid, wx, y, wz);
    ticks(engine, &mut client, 10);
    let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
    npc.stats.levels[3] = 1000;
    npc.stats.base_levels[3] = 1000;
    (client, nid)
}

/// The hitpoints the kurask loses in `n` attacks of the player's, started by `attack`.
fn damage(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    spell: Option<&str>,
) -> u16 {
    let npc = &mut engine.get_npc_mut(nid).expect("alive").npc;
    npc.stats.levels[3] = 1000;
    let attack = var(engine, "com_magicattack");
    for tick in 0..60 {
        if tick % 6 == 0 {
            life::set(
                engine.harness_player_mut(client.pid).unwrap(),
                99 * life::SCALE,
            );
            match spell {
                Some(spell) => {
                    set_var(engine, client, attack, 100_000_000);
                    client.op_npc_t(nid, com(spell), 0xFFFF, TypeId::NULL);
                }
                None => client.op_npc(2, nid),
            }
        }
        ticks(engine, client, 1);
    }
    let lost = 1000 - engine.get_npc(nid).expect("alive").npc.stats.levels[3];
    // Walk off and let the fight lapse before the next weapon.
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    engine.harness_telejump(client.pid, c.x(), c.y(), c.z());
    ticks(engine, client, 10);
    lost
}

#[test]
fn only_slayer_weapons_and_magic_dart_hurt_a_kurask() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        assert_eq!(COM_MAGICATTACK, var(engine, "com_magicattack"));
        let (mut client, nid) = kurask(engine, "slayer_kurask");
        let before = errors();

        wear(engine, &client, 3, "rune_scimitar", 1);
        assert_eq!(damage(engine, &mut client, nid, None), 0, "a scimitar");
        wear(engine, &client, 3, "slayer_leafbladed_spear", 1);
        assert!(damage(engine, &mut client, nid, None) > 0, "the spear");

        wear(engine, &client, 3, "magic_shortbow", 1);
        wear(engine, &client, 13, "rune_arrow", 500);
        assert_eq!(damage(engine, &mut client, nid, None), 0, "rune arrows");
        wear(engine, &client, 13, "slayer_broad_arrows", 500);
        assert!(damage(engine, &mut client, nid, None) > 0, "broad arrows");

        wear(engine, &client, 3, "slayer_staff", 1);
        assert_eq!(
            damage(engine, &mut client, nid, Some("magic:sb6")),
            0,
            "fire strike"
        );
        let runes = count(engine, &client, "deathrune");
        assert!(
            damage(engine, &mut client, nid, Some("magic:com_56")) > 0,
            "Magic Dart"
        );
        assert!(count(engine, &client, "deathrune") < runes);
        assert_eq!(errors(), before);
    });
}
