//! Cooking from 289, with 2011's amount.
//!
//! 289 cooks one raw item per use. 2011 asks how many first, in the make-X
//! dialogue with the verb Cook ("How many would you like to cook?"), when
//! more than one is held (2011 wiki, Cooking), and cooks that many, one every
//! four ticks (the wording and the rate are void-634's Cooking). The case uses
//! three raw shrimps on Lumbridge castle's cook-o-matic (loc 114) as the
//! client does (OPLOCT), picks All (skillmulti2010_numbers com8, IF_BUTTON1)
//! and the shrimps (RESUME_PAUSEBUTTON on skillmulti2010 com14), and sees all
//! three cooked or burnt. The player has done Cook's Assistant, which the
//! castle's range asks for.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
#[cfg(since_647)]
use rs_pack::cache::VarValue;
#[cfg(since_647)]
use rs_test::names::BACKPACK;
use rs_test::names::com;
use rs_test::runner;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls};
use std::fs;
use std::sync::Mutex;

#[cfg(since_647)]
const COOKING: usize = 7;

/// `%cookquest` and 289's `^cook_complete`.
#[cfg(since_647)]
const COOKQUEST: u16 = 29;
#[cfg(since_647)]
const COOK_COMPLETE: i32 = 2;

#[cfg(since_647)]
fn all() -> i32 {
    com("skillmulti2010_numbers:all")
}

#[cfg(since_647)]
fn first_item() -> i32 {
    com("skillmulti2010:a")
}

#[cfg(since_647)]
const NONE: i32 = 0xFFFF;

/// Lumbridge castle's cook-o-matic (289's `cooking_range`), 1x2.
#[cfg(since_647)]
const RANGE: (u16, u16, u16) = (114, 3212, 3215);

#[cfg(since_647)]
fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

#[cfg(since_647)]
fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

#[cfg(since_647)]
#[test]
fn three_shrimps_on_a_range_in_one_go() {
    runner::on_loaded_engine(|engine| {
        let raw = obj(engine, "raw_shrimp");
        let cooked = obj(engine, "shrimp");
        let burnt = obj(engine, "burntfish1");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;

        engine.harness_reset();
        let mut client = engine.harness_login_returning("cook").expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, 3211, 0, 3214);
        let player = engine.harness_player_mut(client.pid).unwrap();
        // The castle's range is the Cook's: 289 lets a player use it only
        // after Cook's Assistant.
        player.vars.set(COOKQUEST, VarValue::Int(COOK_COMPLETE));
        let backpack = player.invs.get_mut(&inv).unwrap();
        for slot in 0..3 {
            backpack.set(slot, raw, 1);
        }
        let xp = player.stats.xp[COOKING];
        engine.cycle();
        client.packets();

        let (loc, x, z) = RANGE;
        client.op_loc_t(x, z, TypeId::from_int(loc as i32), BACKPACK, 0, raw);
        let said = ticks(engine, &mut client, 6);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            player.is_interface_open(905),
            "2011 asks how many; the game said {said:?}"
        );

        client.if_button(1, all(), NONE as u16, TypeId::NULL);
        let said = ticks(engine, &mut client, 1);
        assert!(said.is_empty(), "All said {said:?}");
        client.resume_pausebutton(first_item(), NONE as u16);

        let said = ticks(engine, &mut client, 20);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(
            backpack.total(raw),
            0,
            "all three cooked; the game said {said:?}"
        );
        let (done, lost) = (backpack.total(cooked), backpack.total(burnt));
        assert_eq!(done + lost, 3, "the game said {said:?}");
        assert_eq!(
            said.iter().filter(|m| m.contains("on the stove")).count(),
            3,
            "one cook message a shrimp; the game said {said:?}"
        );
        assert_eq!(
            said.iter()
                .filter(|m| *m == "The shrimps are now nicely cooked.")
                .count() as u32,
            done
        );
        assert_eq!(player.stats.xp[COOKING] - xp, 300 * done as i32);
    });
}

/// The Cooking Guild's door (`chefdoor`, 0_49_53_7_51). 2011 moved it a
/// square south of 289's, onto the street's side of its wall: the guild is
/// north (its Head chef, range and tables), so the door's own square is
/// outside.
const CHEFDOOR: (u16, u16) = (3143, 3443);
/// npc_chat3, the Head chef's three lines, and its "Click here to continue".
const NPC_CHAT_3: u16 = 243;
fn npc_chat_3_continue() -> i32 {
    com("npcchat3:npcchat3next")
}

/// `chefdoor` in `loc.pack`.
const CHEFDOOR_LOC: i32 = 2712;

fn open_chefdoor(client: &mut HarnessClient) {
    client.op_loc(1, CHEFDOOR.0, CHEFDOOR.1, TypeId::from_int(CHEFDOOR_LOC));
}

/// A cook below 32 at `(x, z)`, the welcome sent.
fn guild_guest(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, x, 0, z);
    engine.cycle();
    client.packets();
    forget_calls();
    client
}

/// From the street below level 32, 289's refusal: the Head chef speaks
/// (289's `~chatnpc_specific`, an npc the player has not clicked) and his
/// line waits for "Click here to continue", then closes on it. The cook
/// stays outside.
/// The guild's door is one wall in rs-pathfinder's collision map, a process
/// static every engine in this test binary shares: one door test's open door
/// moved the other's walk to it, and its refusal never came. They take turns.
static CHEFDOOR_TURN: Mutex<()> = Mutex::new(());

#[test]
fn the_guild_door_turns_away_a_cook_below_32() {
    let _turn = runner::take_turn(&CHEFDOOR_TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = guild_guest(engine, "guildguest", 3143, 3441);
        open_chefdoor(&mut client);
        let mut open = false;
        for _ in 0..10 {
            engine.cycle();
            client.packets();
            if engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(NPC_CHAT_3)
            {
                open = true;
                break;
            }
        }
        assert!(open, "the Head chef's line");
        assert_eq!(
            calls_for("mes"),
            ["You need a cooking level of 32 to enter the Chef's Guild."]
        );
        engine.cycle();
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.state.active_script.is_some(), "waiting for continue");
        assert!(player.pathing.coord.z() < 3444, "still outside");

        client.resume_pausebutton(npc_chat_3_continue(), 0xFFFF);
        engine.cycle();
        engine.cycle();
        let player = engine.harness_player(client.pid).unwrap();
        assert!(!player.is_interface_open(NPC_CHAT_3), "closed on continue");
        assert!(player.state.active_script.is_none(), "and done");
    });
}

/// Leaving needs nothing: from inside, the door opens for anyone and they
/// step out onto the street.
#[test]
fn the_guild_door_lets_anyone_out() {
    let _turn = runner::take_turn(&CHEFDOOR_TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = guild_guest(engine, "guildleaver", 3143, 3445);
        open_chefdoor(&mut client);
        for _ in 0..10 {
            engine.cycle();
            client.packets();
        }
        assert!(calls_for("mes").is_empty(), "no refusal");
        let player = engine.harness_player(client.pid).unwrap();
        assert!(!player.is_interface_open(NPC_CHAT_3), "no Head chef");
        assert!(player.pathing.coord.z() <= CHEFDOOR.1, "out on the street");
    });
}

/// The PR's 289 keeps the Cooks' Guild's head chef within 3 of his spawn
/// (`maxrange=3`, beside `wanderrange=3`), and files its cooked chicken, meat
/// and ugthanki meat under a new `meat` category.
#[test]
fn the_head_chef_and_cooked_meats_take_289s_configs() {
    runner::on_loaded_engine(|engine| {
        let chef = engine.cache.npcs.get_by_debugname("head_chef").unwrap().id;
        let chef = engine.cache.npcs.get_by_id(chef).unwrap();
        assert_eq!((chef.wanderrange, chef.maxrange), (3, 3));
        let meat: u16 = fs::read_to_string(format!(
            "{}/../../{}/pack/category.pack",
            env!("CARGO_MANIFEST_DIR"),
            rs_pack::CONTENT_DIR
        ))
        .unwrap()
        .lines()
        .find_map(|l| l.strip_suffix("=meat")?.parse().ok())
        .expect("meat is in category.pack");
        for name in ["cooked_chicken", "cooked_meat", "cooked_ugthanki_meat"] {
            let obj = engine.cache.objs.get_by_debugname(name).expect(name).id;
            let category = engine.cache.objs.get_by_id(obj).and_then(|o| o.category);
            assert_eq!(category, Some(TypeId::new(meat)), "{name}");
        }
    });
}

/// Varrock's `range_24284`, the same "Range" as `range_24283` without its `cooking_oven` category: the
/// Blue Moon Inn's ("Blue Moon Inn" rev 522437: "There is a range ... inside that can be used for
/// cooking") and the one upstairs at the Varrock Swordshop ("Range" rev 549067: "In the upstairs
/// apartment section of the Varrock Swordshop"). Level, the range's tile, and a tile inside its
/// room to stand on: the inn's is a small kitchen by the cellar ladder, behind barrels and walls.
#[cfg(since_647)]
type VarrockRange = (u8, u16, u16, (u16, u16), &'static str);

#[cfg(since_647)]
const VARROCK_RANGES: [VarrockRange; 2] = [
    (0, 3229, 3402, (3229, 3401), "the Blue Moon Inn"),
    (
        1,
        3202,
        3401,
        (3203, 3401),
        "upstairs at the Varrock Swordshop",
    ),
];

/// Three raw shrimps used on each of Varrock's `range_24284`s all cook (or burn), as on any range.
#[cfg(since_647)]
#[test]
fn varrock_s_blue_moon_inn_and_sword_shop_ranges_cook() {
    runner::on_loaded_engine(|engine| {
        let raw = obj(engine, "raw_shrimp");
        let cooked = obj(engine, "shrimp");
        let burnt = obj(engine, "burntfish1");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let range = engine
            .cache
            .locs
            .get_by_debugname("range_24284")
            .unwrap()
            .id;
        for (level, x, z, (sx, sz), place) in VARROCK_RANGES {
            engine.harness_reset();
            let mut client = engine
                .harness_login_returning("varrockcook")
                .expect("login");
            engine.cycle();
            assert!(
                !rsmod::is_flagged(sx, sz, level, 0x100 | 0x200000),
                "{place}: {sx},{sz} is walkable"
            );
            engine.harness_telejump(client.pid, sx, level, sz);
            let player = engine.harness_player_mut(client.pid).unwrap();
            let backpack = player.invs.get_mut(&inv).unwrap();
            for slot in 0..3 {
                backpack.set(slot, raw, 1);
            }
            for _ in 0..3 {
                engine.cycle();
            }
            client.packets();

            client.op_loc_t(x, z, range, BACKPACK, 0, raw);
            let said = ticks(engine, &mut client, 8);
            let player = engine.harness_player(client.pid).unwrap();
            assert!(
                player.is_interface_open(905),
                "{place}: 2011 asks how many; the game said {said:?}"
            );
            client.if_button(1, all(), NONE as u16, TypeId::NULL);
            ticks(engine, &mut client, 1);
            client.resume_pausebutton(first_item(), NONE as u16);

            let said = ticks(engine, &mut client, 20);
            let player = engine.harness_player(client.pid).unwrap();
            let backpack = player.invs.get(&inv).unwrap();
            assert_eq!(backpack.total(raw), 0, "{place}: the game said {said:?}");
            assert_eq!(
                backpack.total(cooked) + backpack.total(burnt),
                3,
                "{place}: the game said {said:?}"
            );
        }
    });
}

/// 2011's crayfish cook at Cooking 1 for 30 xp, and a crayfish heals 20 life points (2011 wiki,
/// "Crayfish" rev 526978, 2011-05-01). Its own cooking table says it stops burning at 29, so a
/// level-29 cook never burns one: one raw crayfish on Lumbridge castle's range comes out cooked.
#[cfg(since_647)]
#[test]
fn a_raw_crayfish_cooks_and_a_crayfish_heals_20() {
    runner::on_loaded_engine(|engine| {
        let raw = obj(engine, "raw_crayfish");
        let cooked = obj(engine, "crayfish");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;

        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("crayfish_cook")
            .expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, 3211, 0, 3214);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(COOKQUEST, VarValue::Int(COOK_COMPLETE));
        player.invs.get_mut(&inv).unwrap().set(0, raw, 1);
        player.stats.levels[COOKING] = 29;
        player.stats.base_levels[COOKING] = 29;
        let xp = player.stats.xp[COOKING];
        engine.cycle();
        client.packets();
        let _ = engine.script_errors.take();

        let (loc, x, z) = RANGE;
        client.op_loc_t(x, z, TypeId::from_int(loc as i32), BACKPACK, 0, raw);
        let said = ticks(engine, &mut client, 10);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(raw), 0, "the game said {said:?}");
        assert_eq!(backpack.total(cooked), 1, "cooked; the game said {said:?}");
        assert_eq!(player.stats.xp[COOKING] - xp, 300, "30 Cooking xp");
        assert!(
            said.iter()
                .any(|m| m == "You successfully cook some crayfish."),
            "{said:?}"
        );

        // Eat it: 50 life points become 70.
        rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 50);
        engine.cycle();
        client.packets();
        client.if_button(1, BACKPACK, 0, cooked);
        let said = ticks(engine, &mut client, 3);
        assert_eq!(rs_test::life::get(engine, client.pid), 70, "{said:?}");
        assert!(
            said.iter().any(|m| m == "You eat the crayfish."),
            "{said:?}"
        );
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.invs.get(&inv).unwrap().total(cooked), 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// One backpack slot `from` used on slot `to` (IF_BUTTONT, backpack on backpack).
#[cfg(all(since_647, before_742))]
fn use_on(client: &mut HarnessClient, from: (u16, TypeId), to: (u16, TypeId)) {
    client.if_button_t(BACKPACK, from.0, from.1, BACKPACK, to.0, to.1);
}

/// Cooking xp in tenths for one action, against 2011 wiki "Cooking" revid
/// 526447 (2011-05-18): lava eel 30; pineapple pizza 195 in all, so the
/// topping step is 195 - 143 (plain pizza) = 52; drunk dragon 160 (paid when
/// warmed on the range); fruit blast 50 and blurberry special 180 (paid when
/// the last ingredient goes in).
#[cfg(since_647)]
#[cfg(before_742)]
#[test]
fn cooking_xp_matches_the_2011_wiki() {
    runner::on_loaded_engine(|engine| {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mixes = [
            ("pineapple_chunks", "plain_pizza", "pineapple_pizza", 520),
            ("lemon_slices", "unfinished_fruit_blast1", "fruit_blast", 500),
            ("equa_leaves", "unfinished_blurberry_special4", "blurberry_special", 1800),
        ];
        for (n, (ing, base, product, tenths)) in mixes.into_iter().enumerate() {
            let (ing_id, base_id) = (obj(engine, ing), obj(engine, base));
            let product_id = obj(engine, product);
            engine.harness_reset();
            let mut client = engine.harness_login_returning(&format!("mix{n}")).expect("login");
            engine.cycle();
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[COOKING] = 99;
            let backpack = player.invs.get_mut(&inv).unwrap();
            backpack.set(0, ing_id, 1);
            backpack.set(1, base_id, 1);
            let xp = player.stats.xp[COOKING];
            engine.cycle();
            client.packets();
            use_on(&mut client, (0, ing_id), (1, base_id));
            let said = ticks(engine, &mut client, 3);
            let player = engine.harness_player(client.pid).unwrap();
            assert_eq!(player.invs.get(&inv).unwrap().total(product_id), 1, "{product}: the game said {said:?}");
            assert_eq!(player.stats.xp[COOKING] - xp, tenths, "{product} xp; the game said {said:?}");
        }

        let ranged = [("raw_lava_eel", "lava_eel", 300), ("unfinished_drunk_dragon3", "drunk_dragon", 1600)];
        for (n, (raw, cooked, tenths)) in ranged.into_iter().enumerate() {
            let (raw_id, cooked_id) = (obj(engine, raw), obj(engine, cooked));
            engine.harness_reset();
            let mut client = engine.harness_login_returning(&format!("range{n}")).expect("login");
            engine.cycle();
            engine.harness_telejump(client.pid, 3211, 0, 3214);
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.vars.set(COOKQUEST, VarValue::Int(COOK_COMPLETE));
            player.stats.levels[COOKING] = 99;
            player.invs.get_mut(&inv).unwrap().set(0, raw_id, 1);
            let xp = player.stats.xp[COOKING];
            engine.cycle();
            client.packets();
            let (loc, x, z) = RANGE;
            client.op_loc_t(x, z, TypeId::from_int(loc as i32), BACKPACK, 0, raw_id);
            let said = ticks(engine, &mut client, 12);
            let player = engine.harness_player(client.pid).unwrap();
            assert_eq!(player.invs.get(&inv).unwrap().total(cooked_id), 1, "{cooked}: the game said {said:?}");
            assert_eq!(player.stats.xp[COOKING] - xp, tenths, "{cooked} xp; the game said {said:?}");
        }
    });
}
