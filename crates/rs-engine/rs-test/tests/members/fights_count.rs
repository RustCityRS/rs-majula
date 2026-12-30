//! Fights whose end is written to the player from the npc's death script. That
//! script has no protected access to the player, so it has to take it or queue
//! the change: without that the script stopped with an error and the kill never
//! counted (`protected_writes_647` in rs-pack finds such scripts).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_entity::player::StaffModLevel;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The train's ladder in Another Slice of H.A.M.'s tunnel.
const LADDER: (u16, u16) = (39 * 64 + 48, 86 * 64 + 5);

fn varp(engine: &Engine, name: &str) -> u16 {
    let varp = engine.cache.varps.get_by_debugname(name);
    varp.unwrap_or_else(|| panic!("no varp {name}")).id.g2()
}

fn get(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    player.vars.get(v).as_int()
}

fn set(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v, VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn errors() -> u64 {
    counters::get(&COUNTERS.script_errors)
}

fn nids(engine: &Engine, name: &str) -> Vec<Nid> {
    let want = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    let npcs = engine.npc_list.npcs.iter().flatten();
    npcs.filter(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .collect()
}

/// Runs a staff command as this player, who is staff only for that long.
fn staff_cheat(engine: &mut Engine, client: &mut HarnessClient, cheat: &str) {
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Maintainer;
    client.client_cheat(cheat);
    settle(engine, client, 2);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Normal;
}

/// A strong player on open ground in Lumbridge.
fn fighter(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    for stat in ["attack", "strength", "defence"] {
        staff_cheat(engine, &mut client, &format!("setstat {stat} 99"));
    }
    let player = engine.harness_player(client.pid).unwrap();
    assert_eq!(player.stats.levels[..3], [99; 3], "a strong player");
    client
}

/// Adds the npc beside the player.
fn add(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let before = nids(engine, name);
    staff_cheat(engine, client, &format!("npcadd {name}"));
    let mut new = nids(engine, name);
    new.retain(|n| !before.contains(n));
    *new.first().unwrap_or_else(|| panic!("{name} is added"))
}

/// Fights the npc, a hit from beaten, until `done`. Its Defence is lowered to 1 as well, so that
/// the end does not hang on the dice: the Phoenix's Defence of 191 took most of an unarmed
/// fighter's hits. The bound is only there to end a fight that never comes: it is well past the few
/// swings one takes, and short of the 500 ticks an added npc lasts. Panics with what the player was
/// told.
fn fight(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) -> Vec<String> {
    let npc = engine.get_npc_mut(nid).unwrap();
    for stat in [NpcStat::Hitpoints, NpcStat::Defence] {
        npc.npc.stats.levels[stat as usize] = 1;
    }
    let mut log = Vec::new();
    for tick in 0..450 {
        if done(engine, client) {
            return log;
        }
        client.send(ClientProt::NoTimeout, &[]);
        if tick % 15 == 0 && engine.get_npc(nid).is_some() {
            client.op_npc(2, nid);
        }
        let player = engine.harness_player_mut(client.pid);
        life::set(player.expect("still in the game"), 99 * life::SCALE);
        engine.tick();
        for (_, m) in HarnessClient::game_messages(&client.packets()) {
            log.push(m);
        }
    }
    panic!("the kill did not count: {log:?}");
}

/// Adds the npc, beats it, and expects the bits `mask` of the varp to become `want` and no script
/// to have stopped.
fn counts(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    (varp, mask, want): (&str, i32, i32),
) -> Vec<String> {
    let before = errors();
    let nid = add(engine, client, name);
    let log = fight(engine, client, nid, |e, c| get(e, c, varp) & mask == want);
    settle(engine, client, 10);
    assert_eq!(errors(), before, "{name}: a script stopped");
    log
}

#[test]
fn the_feuds_two_leaders_leave() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "fight_feud");
        // main_feud_var: the stage in bits 0 to 5, the leaders shown in bits 6 and 9.
        set(engine, &client, "main_feud_var", 16 | 1 << 6);
        let shown = 63 | 1 << 6 | 1 << 9;
        let menaphite = ("main_feud_var", shown, 17);
        counts(engine, &mut client, "feud_menap_toughguy", menaphite);
        set(engine, &client, "main_feud_var", 18 | 1 << 9);
        let bandit = ("main_feud_var", shown, 19);
        counts(engine, &mut client, "feud_bandit_toughguy", bandit);
    });
}

#[test]
fn the_phoenix_is_beaten_for_the_day() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "fight_phoenix");
        let quills = |engine: &Engine, client: &HarnessClient| {
            let quill = engine.cache.objs.get_by_debugname("lore_phoenix_pinion");
            let quill = quill.unwrap().id;
            let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let player = engine.harness_player(client.pid).unwrap();
            player.invs.get(&backpack).unwrap().total(quill)
        };
        let before = errors();
        let phoenix = add(engine, &mut client, "phoenix_bossphoenix");
        // phoenix_last_completed, bits 8 to 29: the day, which closes the lair until the next.
        fight(engine, &mut client, phoenix, |e, c| {
            get(e, c, "phoenix_main_var") >> 8 != 0
        });
        settle(engine, &mut client, 10);
        assert_eq!(quills(engine, &client), 5);
        assert_eq!(errors(), before, "a script stopped");
    });
}

#[test]
fn a_black_knights_death_reaches_lord_daquarius() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "fight_knight");
        // Savant (7), with Lord Daquarius's hint (bit 14).
        set(engine, &client, "quest_wanted", 7 | 1 << 14);
        let dead = ("quest_wanted2", 1 << 24, 1 << 24);
        let log = counts(engine, &mut client, "black_knight", dead);
        assert!(log.iter().any(|m| m.contains("leave my men be")), "{log:?}");
    });
}

#[test]
fn veldaban_sends_the_player_to_the_cannoneer_again_until_he_falls() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "fight_cannon");
        // At the tower (11), but the chaos dwarf is gone.
        set(engine, &client, "giantdwarf_main", 50);
        set(engine, &client, "ra3_base", 11);
        let before = errors();
        let veldaban = nids(engine, "dwarf_city_black_guard_leader")[0];
        let at = engine.get_npc(veldaban).unwrap().npc.pathing.coord;
        let (x, z) = rs_test::world::beside(at.y(), at.x(), at.z()).expect("a tile beside him");
        engine.harness_telejump(client.pid, x, at.y(), z);
        settle(engine, &mut client, 3);
        talk_to(&mut client, veldaban);
        let t = converse(engine, &mut client, &["I'm ready."], 100);
        assert!(t.said("Get to it, soldier"), "{:?}", t.texts);
        assert!(t.said("Are you ready"), "he asks first: {:?}", t.texts);
        let dwarf = nids(engine, "ra3_arquebusier_part1");
        assert_eq!(dwarf.len(), 1, "the chaos dwarf is at the tower");
        fight(engine, &mut client, dwarf[0], |e, c| {
            get(e, c, "ra3_base") & 0xffff == 12
        });
        settle(engine, &mut client, 10);
        assert_eq!(errors(), before, "a script stopped");
    });
}

#[test]
fn sigmund_speaks_and_protects_himself() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "fight_sigmund");
        set(engine, &client, "slice_base", 9);
        // Up the train's ladder.
        let before = errors();
        let ladder = engine.cache.locs.get_by_debugname("slice_ladder_train");
        let ladder = ladder.unwrap().id;
        let (x, z) = LADDER;
        for (dx, dz) in [(0i16, 1i16), (1, 0), (0, -1), (-1, 0)] {
            let (px, pz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
            if rsmod::is_flagged(px, pz, 0, 0x100 | 0x200000)
                || !nids(engine, "slice_sigmund_showdown").is_empty()
            {
                continue;
            }
            engine.harness_telejump(client.pid, px, 0, pz);
            settle(engine, &mut client, 3);
            client.op_loc(1, x, z, ladder);
            settle(engine, &mut client, 6);
        }
        let sigmund = *nids(engine, "slice_sigmund_showdown")
            .first()
            .expect("Sigmund waits up the ladder");
        let mut said = false;
        for tick in 0..200 {
            if said && !nids(engine, "slice_sigmund_melee").is_empty() {
                break;
            }
            client.send(ClientProt::NoTimeout, &[]);
            if tick % 15 == 0 && engine.get_npc(sigmund).is_some() {
                client.op_npc(2, sigmund);
            }
            let player = engine.harness_player_mut(client.pid);
            life::set(player.expect("still in the game"), 99 * life::SCALE);
            let t = converse(engine, &mut client, &[], 1);
            said |= t.said("no way to overcome my prayers");
        }
        assert!(said, "he speaks at the first hit");
        assert_eq!(nids(engine, "slice_sigmund_melee").len(), 1);
        assert_eq!(errors(), before, "a script stopped");
    });
}

#[test]
fn gadderanks_can_be_fought_again_when_the_wounded_one_is_gone() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = fighter(engine, "fight_gadder");
        // Wounded (280), but not there: he goes after 500 ticks. The blood tithe still stands.
        set(engine, &client, "myreque2_multivar", 280);
        set(engine, &client, "myreque_2_main_var", 1 << 23);
        assert!(nids(engine, "burgh_gadderanks_wounded").is_empty());
        let before = errors();
        let gadderanks = nids(engine, "burgh_gadderanks_multinpc")[0];
        let at = engine.get_npc(gadderanks).unwrap().npc.pathing.coord;
        let (x, z) = rs_test::world::beside(at.y(), at.x(), at.z()).expect("a tile beside him");
        engine.harness_telejump(client.pid, x, at.y(), z);
        settle(engine, &mut client, 3);
        talk_to(&mut client, gadderanks);
        let t = converse(engine, &mut client, &[], 100);
        assert!(t.said("We'll see about that"), "{:?}", t.texts);
        fight(engine, &mut client, gadderanks, |e, _| {
            !nids(e, "burgh_gadderanks_wounded").is_empty()
        });
        settle(engine, &mut client, 5);
        let wounded = nids(engine, "burgh_gadderanks_wounded")[0];
        talk_to(&mut client, wounded);
        let t = converse(engine, &mut client, &[], 200);
        assert!(t.said("Gadderanks dropped this warhammer"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "myreque2_multivar") & 511, 300);
        assert_eq!(errors(), before, "a script stopped");
    });
}
