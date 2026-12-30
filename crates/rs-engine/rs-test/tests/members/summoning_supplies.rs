//! Summoning supplies at 2011: drinking the Summoning potion, opening Spirit shard packs and
//! buying the Summoning cape from Pikkupstix's shop. Sources are on the scripts
//! (`skill_animallore/scripts/lore_supplies.rs2`).

// 647 only: the Summoning scripts live in content/647 alone; content/742 has none.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com, iface};
use rs_test::runner;
use rs_util::Nid;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const ANIMALLORE: usize = 23;
const WOLF_COMPLETE: i32 = 110;

fn obj(engine: &Engine, name: &str) -> TypeId {
    let found = engine.cache.objs.get_by_debugname(name).map(|t| t.id);
    found.unwrap_or_else(|| panic!("no obj {name}"))
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        out.extend(client.packets());
    }
    HarnessClient::game_messages(&out)
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

fn login(engine: &mut Engine, name: &str, level: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let wolf = engine
        .cache
        .varps
        .get_by_debugname("wolf_var")
        .expect("wolf_var");
    let wolf = wolf.id.g2();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(wolf, VarValue::Int(WOLF_COMPLETE << 1));
    player.stats.base_levels[ANIMALLORE] = level;
    player.stats.levels[ANIMALLORE] = level;
    player.stats.base_levels[ATTACK] = 1;
    backpack(engine, &client).clear();
    client
}

fn backpack<'a>(engine: &'a mut Engine, client: &HarnessClient) -> &'a mut rs_inv::Inventory {
    let inv = engine.cache.invs.get_by_debugname("inv").expect("inv").id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).expect("backpack")
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = obj(engine, name);
    backpack(engine, client).set(slot, o, count);
}

fn total(engine: &mut Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = obj(engine, name);
    backpack(engine, client).total(o)
}

/// An op on the backpack slot that holds `name` at `slot`.
fn held_op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    slot: u16,
    name: &str,
) -> Vec<String> {
    let o = obj(engine, name);
    client.if_button(op, BACKPACK, slot, o);
    settle(engine, client, 3)
}

fn points(engine: &Engine, client: &HarnessClient) -> u16 {
    let player = engine.harness_player(client.pid).unwrap();
    player.stats.levels[ANIMALLORE]
}

fn no_script_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn a_dose_restores_a_quarter_of_the_level_plus_seven_and_some_special() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "lore_drinker", 50);
        let special = engine.cache.varps.get_by_debugname("lore_spell_points");
        let special = special.expect("lore_spell_points").id.g2();
        let set = |engine: &mut Engine, client: &HarnessClient, level: u16, spec: i32| {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[ANIMALLORE] = level;
            player.vars.set(special, VarValue::Int(spec));
        };
        let spec = |engine: &Engine, client: &HarnessClient| {
            let player = engine.harness_player(client.pid).unwrap();
            player.vars.get(special).as_int()
        };
        give(engine, &client, 0, "lore_potion_4", 1);

        set(engine, &client, 10, 20);
        let said = held_op(engine, &mut client, 1, 0, "lore_potion_4");
        assert_eq!(total(engine, &client, "lore_potion_3"), 1, "{said:?}");
        assert_eq!(points(engine, &client), 29, "10 + 50 / 4 + 7");
        assert_eq!(spec(engine, &client), 29, "15% of 60");
        assert_eq!(said, ["You have 3 doses of potion left."]);

        // Never above the level, and the special bar never above 60.
        set(engine, &client, 45, 58);
        held_op(engine, &mut client, 1, 0, "lore_potion_3");
        assert_eq!(points(engine, &client), 50);
        assert_eq!(spec(engine, &client), 60);

        held_op(engine, &mut client, 1, 0, "lore_potion_2");
        let said = held_op(engine, &mut client, 1, 0, "lore_potion_1");
        assert_eq!(said, ["You have finished your potion."]);
        assert_eq!(total(engine, &client, "vial_empty"), 1);
        no_script_errors(engine);
    });
}

#[test]
fn a_shard_pack_opens_into_five_thousand_shards() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "lore_opener", 1);
        give(engine, &client, 0, "lore_spirit_shard_pack", 3);
        held_op(engine, &mut client, 1, 0, "lore_spirit_shard_pack");
        assert_eq!(total(engine, &client, "lore_spirit_shard_pack"), 2);
        assert_eq!(total(engine, &client, "lore_spirit_shard"), 5000);
        held_op(engine, &mut client, 2, 0, "lore_spirit_shard_pack");
        assert_eq!(total(engine, &client, "lore_spirit_shard_pack"), 0);
        assert_eq!(total(engine, &client, "lore_spirit_shard"), 15000);

        // A shard stack never passes the largest a slot holds.
        backpack(engine, &client).clear();
        give(engine, &client, 0, "lore_spirit_shard_pack", 3);
        give(
            engine,
            &client,
            1,
            "lore_spirit_shard",
            2_147_483_647 - 7000,
        );
        held_op(engine, &mut client, 2, 0, "lore_spirit_shard_pack");
        assert_eq!(total(engine, &client, "lore_spirit_shard_pack"), 2);
        assert_eq!(
            total(engine, &client, "lore_spirit_shard"),
            2_147_483_647 - 2000
        );
        no_script_errors(engine);
    });
}

/// Trade Pikkupstix, then Buy 1 on the shop's cape.
fn buy_cape(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let keeper = engine
        .cache
        .npcs
        .get_by_debugname("wolf_druid_piccupstix_2");
    let keeper = keeper.expect("Pikkupstix").id;
    let (nid, x, z): (Nid, u16, u16) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == keeper)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .expect("Pikkupstix spawned");
    engine.harness_telejump(client.pid, x, 0, z - 1);
    settle(engine, client, 3);
    client.op_npc(3, nid);
    let is_open = |engine: &Engine, client: &HarnessClient| {
        let player = engine.harness_player(client.pid).unwrap();
        player.is_interface_open(iface("shop_template"))
    };
    for _ in 0..30 {
        settle(engine, client, 1);
        if is_open(engine, client) {
            break;
        }
    }
    settle(engine, client, 1);
    assert!(is_open(engine, client), "the shop");
    let shop = engine
        .cache
        .invs
        .get_by_debugname("lore_summoning_supplies");
    let shop = shop.expect("the shop").id;
    let cape = obj(engine, "skillcape_summoning");
    let stock = engine
        .harness_player(client.pid)
        .and_then(|p| p.invs.get(&shop))
        .or_else(|| engine.invs.get(&shop))
        .expect("the shop's stock");
    let slot = (0..stock.capacity as u16)
        .find(|&s| stock.has_at(s, cape))
        .expect("the shop stocks the cape");
    // Six of the grid's children to a slot; op2 is Buy 1.
    client.if_button(2, com("shop_template:main"), slot * 6, cape);
    settle(engine, client, 3)
}

#[test]
fn pikkupstix_sells_the_cape_and_hood_at_99() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "lore_master", 99);
        give(engine, &client, 0, "coins", 200_000);
        let said = buy_cape(engine, &mut client);
        assert_eq!(total(engine, &client, "skillcape_summoning"), 1, "{said:?}");
        assert_eq!(total(engine, &client, "skillcape_summoning_hood"), 1);
        assert_eq!(total(engine, &client, "coins"), 101_000);

        // A second 99 gives the trimmed cape.
        backpack(engine, &client).clear();
        give(engine, &client, 0, "coins", 99_000);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[ATTACK] = 99;
        let said = buy_cape(engine, &mut client);
        let trimmed = total(engine, &client, "skillcape_summoning_trimmed");
        let plain = total(engine, &client, "skillcape_summoning");
        assert_eq!(trimmed, 1, "second buy, {plain} plain: {said:?}");
        assert_eq!(total(engine, &client, "skillcape_summoning_hood"), 1);
        assert_eq!(total(engine, &client, "coins"), 0);
        no_script_errors(engine);
    });
}

#[test]
fn the_cape_is_refused_at_98() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "lore_nearly", 98);
        give(engine, &client, 0, "coins", 200_000);
        let said = buy_cape(engine, &mut client);
        assert_eq!(total(engine, &client, "skillcape_summoning"), 0, "{said:?}");
        assert_eq!(total(engine, &client, "coins"), 200_000);
        no_script_errors(engine);
    });
}
