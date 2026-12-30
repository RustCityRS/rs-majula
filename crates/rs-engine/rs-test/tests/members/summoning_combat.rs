//! Summoning's familiars in combat at 2011: a combat familiar fights what its owner fights in a
//! multi-combat area and stays out of it elsewhere; the Attack button and Call Follower set it on
//! a foe; the foe fights back and can kill it; its hits pay its owner xp; no player attacks it.
//!
//! Sources are the script's (`skill_animallore/scripts/lore_combat.rs2`): the 2011 wiki
//! (Summoning 20 May 2011, Multicombat area 30 Apr 2011, Summoning/Starting 22 Apr 2011,
//! Summoning screen 26 Mar 2011, each familiar's own page) and cache 786's paired familiar npcs.
//! Per-familiar values are `lore_familiar`'s, read from the cache.

// 647 only: the Summoning scripts live in content/647 alone; content/742 has none.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::interaction::InteractionTarget;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com, iface};
use rs_test::runner;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const ANIMALLORE: usize = 23;
/// Wolf Whistle's quest var at its end.
const WOLF_COMPLETE: i32 = 110;
const XP_99: i32 = 130_344_310;
/// Falador castle's courtyard: open ground in a multi-combat square, with level-21 guards
/// (`guard1`).
const FALADOR_GATE: (u16, u16) = (2966, 3399);
/// The cow field east of Lumbridge castle: single-combat.
const COW_FIELD: (u16, u16) = (3259, 3276);
/// npc mode `opnpc2`.
const OPNPC2: u8 = 38;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = id(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// `ticks` cycles, keeping the client alive and the player out of the idle logout.
fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for i in 0..ticks {
        if i % 40 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
            let clock = engine.clock;
            if let Some(player) = engine.harness_player_mut(client.pid) {
                player.last_active = clock;
            }
        }
        engine.tick();
        out.extend(client.packets());
    }
    out
}

/// The player's familiar's nid, found by `follower_uid`'s slot (its type may change).
fn familiar(engine: &Engine, client: &HarnessClient) -> Option<Nid> {
    familiar_of(engine, client.pid)
}

fn familiar_of(engine: &Engine, pid: Pid) -> Option<Nid> {
    let v = id(engine, "varp", "follower_uid");
    let uid = engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    if uid <= 0 {
        return None;
    }
    let nid = Nid::from_uid(uid);
    engine.get_npc(nid).map(|_| nid)
}

fn hp(engine: &Engine, nid: Nid) -> u16 {
    engine
        .get_npc(nid)
        .map_or(0, |n| n.npc.stats.levels[NpcStat::Hitpoints as usize])
}

/// The npc `nid` is attacking (its `opnpc2` target), if any.
fn attacking(engine: &Engine, nid: Nid) -> Option<Nid> {
    let npc = &engine.get_npc(nid)?.npc;
    match (&npc.interaction.target, npc.interaction.target_op) {
        (Some(InteractionTarget::Npc { nid }), Some(OPNPC2)) => Some(*nid),
        _ => None,
    }
}

/// A strong player who has done Wolf Whistle, at 99 Summoning and 99 in every combat stat (combat
/// level 126, so no monster takes them on), with the special move bar full, at (`x`, `z`).
fn summoner(engine: &mut Engine, name: &str, at: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, "wolf_var", WOLF_COMPLETE << 1);
    {
        let p = engine.harness_player_mut(client.pid).unwrap();
        for stat in [0, 1, 2, 3, 4, 5, 6, ANIMALLORE] {
            p.stats.base_levels[stat] = 99;
            p.stats.levels[stat] = 99;
        }
        p.stats.xp[ANIMALLORE] = XP_99;
        p.combat_level = 126;
        life::set(p, 990);
    }
    set_varp(engine, &client, "lore_spell_points", 60);
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    // Past the single-combat check's eight ticks from `%lastcombat` (0 for a new player).
    settle(engine, &mut client, 10);
    client
}

/// Gives `pouch` in slot 0 and summons it (iop4, the backpack's button 7); the familiar's nid.
fn summon(engine: &mut Engine, client: &mut HarnessClient, pouch: &str) -> Nid {
    give(engine, client, 0, pouch, 1);
    let o = id(engine, "obj", pouch);
    client.if_button(7, BACKPACK, 0, o);
    let packets = settle(engine, client, 3);
    familiar(engine, client).unwrap_or_else(|| panic!("{pouch} summoned: {:?}", messages(&packets)))
}

/// The living npc of type `name` nearest `near`, within 10 tiles.
fn npc_near(engine: &Engine, name: &str, near: (u16, u16)) -> Nid {
    let t = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == t)
        .filter(|n| n.npc.stats.levels[NpcStat::Hitpoints as usize] > 0)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (
                n.npc.uid.nid(),
                c.y(),
                c.x().abs_diff(near.0).max(c.z().abs_diff(near.1)),
            )
        })
        .filter(|&(_, y, d)| y == 0 && d <= 10)
        .min_by_key(|&(_, _, d)| d)
        .map(|(nid, _, _)| nid)
        .unwrap_or_else(|| panic!("no {name} near {near:?}"))
}

/// The guard lasts the case: the strong owner's fists would kill it in a few hits.
fn sturdy(engine: &mut Engine, nid: Nid) -> Nid {
    let n = engine.get_npc_mut(nid).unwrap();
    n.npc.stats.levels[NpcStat::Hitpoints as usize] = 30_000;
    nid
}

/// Advances the engine until `done`, at most `ticks`; whether it came.
fn until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    ticks: usize,
    mut done: impl FnMut(&Engine) -> bool,
) -> bool {
    for _ in 0..ticks {
        if done(engine) {
            return true;
        }
        settle(engine, client, 1);
    }
    done(engine)
}

/// 2011's: the 2011 wiki's Summoning (20 May 2011): "Familiars will only fight in multi-combat
/// areas"; it is "possible to safespot with Ranged or Magic, and still have your familiar fight",
/// so the owner's attack is what sets it on.
#[test]
fn a_combat_familiar_fights_what_its_owner_attacks_in_a_multi_combat_area() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lorecb1", FALADOR_GATE);
        let wolf = summon(engine, &mut client, "lore_wolf");
        assert_eq!(hp(engine, wolf), 150, "the 2011 wiki's 150 life points");
        let guard = sturdy(engine, npc_near(engine, "guard1", FALADOR_GATE));
        client.op_npc(2, guard);
        assert!(
            until(engine, &mut client, 30, |e| attacking(e, wolf)
                == Some(guard)),
            "the wolf attacks the guard its owner attacks"
        );
        no_script_errors(engine, "the wolf's attack");
    });
}

/// 2011's: the 2011 wiki's Multicombat area (30 Apr 2011): "Multicombat is also required for a
/// Summoning familiar to assist in combat"; Summoning/Starting (22 Apr 2011): "the most common
/// reason why familiars won't fight is because you are not in a multi-combat area".
#[test]
fn in_a_single_combat_area_the_familiar_stays_out_of_the_fight() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lorecb2", COW_FIELD);
        let wolf = summon(engine, &mut client, "lore_wolf");
        let cow = npc_near(engine, "cow_12362", COW_FIELD);
        client.op_npc(2, cow);
        settle(engine, &mut client, 12);
        assert_eq!(
            attacking(engine, wolf),
            None,
            "no fight for the wolf in single combat"
        );
        no_script_errors(engine, "single combat");
    });
}

/// 2011's: the familiar's hits pay its owner combat xp in the familiar's own style (the 2011
/// wiki's Summoning, history, 31 Mar 2008: "combat familiars now gave combat experience"; Granite
/// crab (21 May 2011): "provides defence experience when it deals damage").
#[test]
fn a_familiars_hits_pay_its_owner_xp_in_its_style() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lorecb3", FALADOR_GATE);
        let crab = summon(engine, &mut client, "lore_rock_crab");
        let guard = sturdy(engine, npc_near(engine, "guard1", FALADOR_GATE));
        let pid = client.pid;
        let defence = engine.harness_player(pid).unwrap().stats.xp[DEFENCE];
        let attack = engine.harness_player(client.pid).unwrap().stats.xp[ATTACK];
        // The Attack button, not the owner's own attack: the owner's melee would stand between
        // the two in the gate, where the crab could not reach the guard.
        client.op_npc_t(
            guard,
            com("lore_stats_side:attack_button"),
            0xFFFF,
            TypeId::NULL,
        );
        assert!(until(engine, &mut client, 30, |e| attacking(e, crab)
            == Some(guard)));
        // Defence xp is the crab's alone; the owner does not fight.
        let paid = until(engine, &mut client, 120, |e| {
            e.harness_player(pid).unwrap().stats.xp[DEFENCE] > defence
        });
        let errors = engine.script_errors.take();
        let (cc, gc) = (
            engine.get_npc(crab).map(|n| n.npc.pathing.coord),
            engine.get_npc(guard).map(|n| n.npc.pathing.coord),
        );
        assert!(
            paid,
            "the crab's hits pay Defence xp: crab {cc:?} attacking {:?}, guard {gc:?} hp {} attacking {:?}; {errors:?}",
            attacking(engine, crab),
            hp(engine, guard),
            attacking(engine, guard)
        );
        assert!(engine.harness_player(client.pid).unwrap().stats.xp[ATTACK] >= attack);
        no_script_errors(engine, "the crab's xp");
    });
}

/// 2011's: the 2011 wiki's Summoning screen (26 Mar 2011): the Attack button "Allows familiar to
/// attack a target in a Multi-combat area"; Summoning/Starting (22 Apr 2011): an enemy attacked
/// by a familiar turns on it ("if you use a scroll attack on an enemy the enemy will switch
/// aggression to you, and not the familiar"); Beast of Burden (17 Apr 2011): a familiar can die.
#[test]
fn the_attack_button_sets_the_familiar_on_a_foe_that_fights_back_and_can_kill_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lorecb4", FALADOR_GATE);
        let pid = client.pid;
        let wolf = summon(engine, &mut client, "lore_wolf");
        let guard = sturdy(engine, npc_near(engine, "guard1", FALADOR_GATE));
        client.op_npc_t(
            guard,
            com("lore_stats_side:attack_button"),
            0xFFFF,
            TypeId::NULL,
        );
        assert!(
            until(engine, &mut client, 30, |e| attacking(e, wolf)
                == Some(guard)),
            "the Attack button sends the wolf at the guard"
        );
        assert!(
            until(engine, &mut client, 30, |e| attacking(e, guard)
                == Some(wolf)),
            "the guard fights back at the wolf"
        );
        // One life point left: the guard's next landed hit kills it.
        engine.get_npc_mut(wolf).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        // Every 20 ticks: where the two stand, their levels, and whom they attack.
        let mut fight = Vec::new();
        for _ in 0..15 {
            if until(engine, &mut client, 20, |e| familiar_of(e, pid).is_none()) {
                break;
            }
            fight.push([guard, wolf].map(|n| {
                engine.get_npc(n).map(|a| {
                    let at = a.npc.pathing.coord;
                    let levels = a.npc.stats.levels;
                    ((at.x(), at.z()), levels, attacking(engine, n))
                })
            }));
        }
        assert!(
            familiar_of(engine, pid).is_none(),
            "the wolf dies: {fight:?}"
        );
        settle(engine, &mut client, 3);
        assert_eq!(
            varp(engine, &client, "follower_obj"),
            -1,
            "the familiar is gone"
        );
        assert!(
            !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(iface("lore_stats_side")),
            "Follower Details shuts"
        );
        no_script_errors(engine, "the wolf's death");
    });
}

/// 2011's: the 2011 wiki's Summoning/Starting (22 Apr 2011): "While in combat when called it will
/// engage in the fight provided it is a multi-way combat zone."
#[test]
fn call_follower_in_a_fight_sets_the_familiar_on_the_owners_foe() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lorecb5", FALADOR_GATE);
        let wolf = summon(engine, &mut client, "lore_wolf");
        let guard = sturdy(engine, npc_near(engine, "guard1", FALADOR_GATE));
        client.op_npc(2, guard);
        assert!(until(engine, &mut client, 30, |e| attacking(e, wolf)
            == Some(guard)));
        // The wolf called off: following again.
        {
            let n = engine.get_npc_mut(wolf).unwrap();
            n.npc.interaction.target = None;
            n.npc.interaction.target_op = None;
        }
        client.if_button(
            1,
            com("lore_stats_side:call_animal_button"),
            0xFFFF,
            TypeId::NULL,
        );
        assert!(
            until(engine, &mut client, 5, |e| attacking(e, wolf)
                == Some(guard)),
            "the call sends the wolf at the guard"
        );
        no_script_errors(engine, "the call");
    });
}

/// 2011's: the 2011 wiki's Summoning/Starting (22 Apr 2011): "Certain familiars are non-combat,
/// others will only fight to defend themselves"; Pack yak (21 May 2011): "a Pack yak will fight
/// only when attacked"; cache 786: the beaver has no combat form.
#[test]
fn non_combat_and_defend_only_familiars_do_not_join_their_owners_fight() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for pouch in ["lore_beaver", "lore_pack_yak"] {
            let mut client = summoner(engine, "lorecb6", FALADOR_GATE);
            let f = summon(engine, &mut client, pouch);
            let guard = sturdy(engine, npc_near(engine, "guard1", FALADOR_GATE));
            client.op_npc(2, guard);
            settle(engine, &mut client, 12);
            assert_eq!(attacking(engine, f), None, "{pouch} stays out of the fight");
            no_script_errors(engine, pouch);
            engine.harness_reset();
        }
    });
}

/// No player attacks a familiar, its owner included: the familiar is its cache 786 npc without
/// Attack (its combat form is not used).
#[test]
fn no_player_attacks_a_familiar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lorecb7", FALADOR_GATE);
        let wolf = summon(engine, &mut client, "lore_wolf");
        settle(engine, &mut client, 2);
        client.op_npc(2, wolf);
        settle(engine, &mut client, 8);
        assert_eq!(hp(engine, wolf), 150, "no Attack on a familiar");
        no_script_errors(engine, "attacking a familiar");
    });
}

/// A familiar killed while its owner has a window open goes at once, with the window left open: it
/// does not regenerate and walk on behind the window, and what it carries still falls.
#[test]
fn a_familiar_killed_while_a_box_is_open_does_not_stand_up_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lorecb9", FALADOR_GATE);
        let pid = client.pid;
        let wolf = summon(engine, &mut client, "lore_wolf");
        let wolf = sturdy(engine, wolf);
        // The spirit wolf carries nothing in play; a load put in its inv here goes through the
        // same drop as a beast of burden's.
        let lore_bob = id(engine, "inv", "lore_bob");
        let coal = id(engine, "obj", "coal");
        engine
            .harness_player_mut(pid)
            .unwrap()
            .invs
            .entry(lore_bob)
            .or_insert_with(|| rs_inv::Inventory::new(30))
            .set(0, coal, 1);
        let guard = sturdy(engine, npc_near(engine, "guard1", FALADOR_GATE));
        client.op_npc_t(
            guard,
            com("lore_stats_side:attack_button"),
            0xFFFF,
            TypeId::NULL,
        );
        // The combat stats have no experience, so the wolf's first hits level one up.
        assert!(
            until(engine, &mut client, 600, |e| !e
                .harness_player(pid)
                .unwrap()
                .can_access()),
            "a level-up box opens"
        );
        assert!(
            until(engine, &mut client, 30, |e| attacking(e, guard)
                == Some(wolf)),
            "the guard fights the wolf"
        );
        engine.get_npc_mut(wolf).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        assert!(
            until(engine, &mut client, 300, |e| e.get_npc(wolf).is_none()),
            "the dead wolf goes while the box is still open"
        );
        assert!(
            !engine.harness_player(pid).unwrap().can_access(),
            "the box is left open"
        );
        assert_eq!(
            varp(engine, &client, "follower_obj"),
            -1,
            "the familiar is cleared"
        );
        let held = engine
            .harness_player(pid)
            .unwrap()
            .invs
            .get(&lore_bob)
            .and_then(|i| i.get(0));
        assert!(held.is_none(), "the load is dropped");
        no_script_errors(engine, "a death behind a box");
    });
}
