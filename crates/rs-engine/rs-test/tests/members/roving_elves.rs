//! Roving Elves (647), the start: the fire remains, the quest list's journal, Islwyn and
//! Eluned, then the moss giant's seed, its re-enchantment and the planting in Glarial's chalice
//! room. Coordinates are cache 786's (maps l35_50, n35_49, n39_153 and n40_154).
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const FIRE: (u16, u16) = (2268, 3221);
const ISLWYN: (u16, u16) = (2291, 3147);
const ELUNED: (u16, u16) = (2289, 3145);
/// questlist_roving_elves.
const ROW: u16 = 90;
const JOURNAL: &str = "I have found a recently used fire pit in Isafdar. I wonder who made it, maybe I should look for them.";
const WARM: &str =
    "The firepit is still warm, there must be travellers about. Maybe I should look for them.";

fn varp_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp_id(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp_id(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, eligible: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    if eligible {
        set_varp(engine, &client, "waterfall_quest", 10);
        set_varp(engine, &client, "regicide_quest", 15);
    }
    client
}

/// Moves the player to a walkable tile beside (x, z).
fn stand_by(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    let (x, z) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"));
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

/// Moves the player beside a moss giant, which covers two tiles each way from (x, z).
fn beside_giant(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    let (x, z) = [(-1i16, 0i16), (2, 0), (0, -1), (0, 2)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside the giant at {x}, {z}"));
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

/// Searches the fire remains and returns the game messages.
fn search(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    stand_by(engine, client, FIRE);
    let fire = engine
        .cache
        .locs
        .get_by_debugname("roving_fire_remains")
        .expect("loc roving_fire_remains")
        .id;
    client.op_loc(1, FIRE.0, FIRE.1, fire);
    let mut out = Vec::new();
    for _ in 0..10 {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

/// Talks to the elf of type `name` spawned at `spawn`, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    spawn: (u16, u16),
    choices: &[&str],
) -> Conversation {
    let want = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
    let (nid, at) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), (c.x(), c.z()))
        })
        .min_by_key(|&(_, (x, z))| x.abs_diff(spawn.0) as u32 + z.abs_diff(spawn.1) as u32)
        .unwrap_or_else(|| panic!("{name} is spawned"));
    stand_by(engine, client, at);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 90);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn islwyn(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    talk(engine, client, "roving_bowyer", ISLWYN, choices)
}

fn eluned(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    talk(engine, client, "roving_female_woodelf", ELUNED, &[])
}

/// The text of the journal's first line, opened from the quest list, without its tags.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.if_button(1, com("questlist_v4:quests"), ROW, TypeId::NULL);
    let mut packets = Vec::new();
    for _ in 0..3 {
        engine.tick();
        packets.extend(client.packets());
    }
    let first = com("questjournal_scroll:qj1") as u32;
    let text = settexts(&packets)
        .into_iter()
        .filter(|&(c, _)| c >= first && c < first + 8)
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = String::new();
    let mut tag = false;
    for ch in text.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn without_the_requirements_nothing_starts() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_refused", false);
        let messages = search(engine, &mut client);
        assert!(messages.iter().any(|m| m == WARM), "{messages:?}");
        assert_eq!(varp(engine, &client, "roving_elves_bits"), 0);

        let t = islwyn(engine, &mut client, &[]);
        assert!(t.texts.is_empty(), "{:?}", t.texts);
        let t = eluned(engine, &mut client);
        assert!(t.said("I'm just looking around."), "{:?}", t.texts);
        assert_eq!(varp(engine, &client, "varplayer_402"), 0);
    });
}

#[test]
fn the_fire_islwyn_and_eluned_start_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_start", true);

        // Before the fire is searched Islwyn has nothing to say.
        let t = islwyn(engine, &mut client, &[]);
        assert!(t.texts.is_empty(), "{:?}", t.texts);

        let messages = search(engine, &mut client);
        assert!(messages.iter().any(|m| m == WARM), "{messages:?}");
        assert_eq!(varp(engine, &client, "roving_elves_bits") & 1, 1);
        assert_eq!(varp(engine, &client, "varplayer_402"), 0);
        assert_eq!(journal(engine, &mut client), JOURNAL);

        let t = islwyn(
            engine,
            &mut client,
            &["Tell the truth?", "Maybe I could help."],
        );
        assert!(
            t.said("You should speak with Eluned"),
            "{:?}",
            t.texts
        );
        assert_eq!(varp(engine, &client, "varplayer_402"), 2);

        let t = eluned(engine, &mut client);
        assert!(t.said("I will re-enchant it."), "{:?}", t.texts);
        assert_eq!(varp(engine, &client, "varplayer_402"), 3);

        let t = eluned(engine, &mut client);
        assert!(t.said("Any luck finding the consecration seed?"), "{:?}", t.texts);
        let t = islwyn(engine, &mut client, &[]);
        assert!(t.said("the east lands are no place for my kind"), "{:?}", t.texts);
        assert_eq!(varp(engine, &client, "varplayer_402"), 3);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// The giants' corner of Glarial's tomb.
const GIANTS: (u16, u16) = (2541, 9832);
/// The raised chalice room, two tiles from the chalice.
const CHALICE_ROOM: (u16, u16) = (2603, 9912);
const BACKPACK: i32 = 149 << 16;
/// %varp 1240: the life points, above bit 0.
const LIFE: u16 = 1240;
const ENCHANTED: i32 = 4;
const PLANTED: i32 = 5;

fn obj(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .objs
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn empty_pack(engine: &mut Engine, client: &HarnessClient) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .clear();
}

/// Level 99 in every skill and full life points.
fn seasoned(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    heal(engine, client);
}

fn heal(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

fn life(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(LIFE)
        .as_int()
        >> 1
}

/// The living level-84 moss giants: nid and tile.
fn giants(engine: &Engine) -> Vec<(Nid, (u16, u16))> {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("roving_mossgiant")
        .expect("npc roving_mossgiant")
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .filter(|n| n.npc.stats.levels[NpcStat::Hitpoints as usize] > 0)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), (c.x(), c.z()))
        })
        .collect()
}

/// Stops the tomb's undead hunting: in single combat a player they are hitting cannot attack a
/// giant.
fn calm_the_undead(engine: &mut Engine) {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("roving_mossgiant")
        .expect("npc roving_mossgiant")
        .id;
    for active in engine.npc_list.npcs.iter_mut().flatten() {
        let c = active.npc.pathing.coord;
        if active.npc.uid.id() != want
            && c.x().abs_diff(GIANTS.0) < 40
            && c.z().abs_diff(GIANTS.1) < 40
        {
            active.npc.hunt_range = 0;
        }
    }
}

/// Kills one giant (waiting for a respawn if need be) and takes `loot` from where it fell.
fn kill_giant(engine: &mut Engine, client: &mut HarnessClient, loot: &[&str]) {
    for _ in 0..200 {
        if !giants(engine).is_empty() {
            break;
        }
        client.send(ClientProt::NoTimeout, &[]);
        settle(engine, client, 1);
    }
    let (nid, at) = *giants(engine).first().expect("a giant is spawned");
    beside_giant(engine, client, at);
    // Either giant counts: the other one is aggressive, and a player it is fighting cannot
    // attack the first in single combat.
    let mut fell = at;
    let mut dead = false;
    let mut said = Vec::new();
    for tick in 0..200 {
        heal(engine, client);
        let living = giants(engine);
        for &(n, _) in &living {
            engine.get_npc_mut(n).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        }
        if tick % 8 == 0 && living.iter().any(|g| g.0 == nid) {
            client.op_npc(2, nid);
        }
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
        let after = giants(engine);
        if let Some(&(_, c)) = living.iter().find(|g| after.iter().all(|a| a.0 != g.0)) {
            fell = c;
            dead = true;
            break;
        }
    }
    said.dedup();
    let me = engine.harness_player(client.pid).unwrap().pathing.coord;
    assert!(
        dead,
        "the giant dies: player ({}, {}), giants {:?}, said {said:?}, errors {:?}",
        me.x(),
        me.z(),
        giants(engine),
        engine.script_errors.take()
    );
    // The death animation, then the drop.
    settle(engine, client, 6);
    for name in loot {
        let o = obj(engine, name);
        client.op_obj(3, fell.0, fell.1, o);
        settle(engine, client, 5);
    }
}

/// Plant, the seed's first backpack op.
fn plant(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let seed = obj(engine, "roving_new_consecration_seed");
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let pack = engine.harness_player(client.pid).unwrap();
    let pack = pack.invs.get(&inv).unwrap();
    let slot = (0..28).find(|&s| pack.has_at(s, seed)).expect("the seed is held");
    client.if_button(1, BACKPACK, slot, seed);
    let mut out = Vec::new();
    for _ in 0..10 {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

#[test]
fn the_tombs_moss_giants_attack_and_drop_the_old_seed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_giant", true);
        seasoned(engine, &client);
        calm_the_undead(engine);

        let spawned = giants(engine);
        assert_eq!(spawned.len(), 2, "{spawned:?}");
        for &(nid, (x, z)) in &spawned {
            assert!(!rsmod::is_flagged(x, z, 0, 0x200000), "({x}, {z}) is floor");
            assert!(x.abs_diff(GIANTS.0) < 20 && z.abs_diff(GIANTS.1) < 30);
            let n = engine.get_npc_mut(nid).unwrap();
            assert_eq!(n.npc.stats.levels[NpcStat::Hitpoints as usize], 1200);
        }

        // Aggressive: it comes for a player who does nothing, and hits for up to 140.
        beside_giant(engine, &mut client, spawned[0].1);
        let mut worst = 0;
        for _ in 0..300 {
            heal(engine, &client);
            client.send(ClientProt::NoTimeout, &[]);
            settle(engine, &mut client, 1);
            worst = worst.max(990 - life(engine, &client));
            if worst > 0 {
                break;
            }
        }
        assert!(worst > 0, "the giant hits");
        assert!(worst <= 280, "two hits of 140 at most: {worst}");

        // Off the quest: big bones, never the seed.
        for _ in 0..6 {
            empty_pack(engine, &client);
            kill_giant(engine, &mut client, &["big_bones", "roving_old_consecration_seed"]);
            assert_eq!(held(engine, &client, "big_bones"), 1);
            assert_eq!(held(engine, &client, "roving_old_consecration_seed"), 0);
        }

        set_varp(engine, &client, "varplayer_402", 3);
        let mut kills = 0;
        while held(engine, &client, "roving_old_consecration_seed") == 0 {
            assert!(kills < 80, "the seed drops");
            kills += 1;
            empty_pack(engine, &client);
            kill_giant(engine, &mut client, &["roving_old_consecration_seed"]);
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn eluned_re_enchants_the_seed_and_replaces_a_lost_one() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_enchant", true);
        set_varp(engine, &client, "varplayer_402", 3);
        give(engine, &client, 0, "roving_old_consecration_seed");

        let t = eluned(engine, &mut client);
        for line in [
            "Yes I have it here.",
            "You hand the crystal seed to Eluned.",
            "How odd. I can see her lips moving... But there's no sound.",
            "Eluned hands you an enchanted crystal seed.",
            "close to her remains and she will rest in peace.",
        ] {
            assert!(t.said(line), "{line:?}: {:?}", t.texts);
        }
        assert_eq!(held(engine, &client, "roving_old_consecration_seed"), 0);
        assert_eq!(held(engine, &client, "roving_new_consecration_seed"), 1);
        assert_eq!(varp(engine, &client, "varplayer_402"), ENCHANTED);

        let t = eluned(engine, &mut client);
        assert!(t.said("Have you managed to reconsecrate"), "{:?}", t.texts);
        assert!(t.said("Well I'll go finish the job then."), "{:?}", t.texts);
        let t = islwyn(engine, &mut client, &[]);
        assert!(t.said("I hear you managed to retrieve the crystal seed."), "{:?}", t.texts);

        empty_pack(engine, &client);
        let t = eluned(engine, &mut client);
        assert!(t.said("I lost the crystal seed."), "{:?}", t.texts);
        assert!(t.said("Eluned hands you another enchanted crystal seed."), "{:?}", t.texts);
        assert_eq!(held(engine, &client, "roving_new_consecration_seed"), 1);
        assert_eq!(varp(engine, &client, "varplayer_402"), ENCHANTED);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn the_seed_is_planted_only_in_the_chalice_room() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_plant", true);
        set_varp(engine, &client, "varplayer_402", ENCHANTED);
        give(engine, &client, 0, "roving_new_consecration_seed");
        give(engine, &client, 1, "spade");

        stand_by(engine, &mut client, ELUNED);
        let out = plant(engine, &mut client);
        assert!(
            out.iter().any(|m| m == "This seed may only be planted close to Glarial's remains."),
            "{out:?}"
        );
        assert_eq!(held(engine, &client, "roving_new_consecration_seed"), 1);

        assert!(!rsmod::is_flagged(CHALICE_ROOM.0, CHALICE_ROOM.1, 0, 0x200000));
        engine.harness_telejump(client.pid, CHALICE_ROOM.0, 0, CHALICE_ROOM.1);
        settle(engine, &mut client, 3);
        let out = plant(engine, &mut client);
        for line in [
            "You dig a small hole with your spade.",
            "You drop the crystal seed in the hole.",
        ] {
            assert!(out.iter().any(|m| m == line), "{line:?}: {out:?}");
        }
        assert_eq!(held(engine, &client, "roving_new_consecration_seed"), 0);
        assert_eq!(held(engine, &client, "spade"), 1);
        assert_eq!(varp(engine, &client, "varplayer_402"), PLANTED);
        assert_eq!(varp(engine, &client, "roving_elves_bits") & (1 << 4), 1 << 4);

        let t = eluned(engine, &mut client);
        assert!(t.said("Yes, it's done."), "{:?}", t.texts);
        assert!(t.said("I'd guess he already knows."), "{:?}", t.texts);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

const COMPLETE: i32 = 6;
const STRENGTH: usize = 2;
const BOW: &str = "roving_crystal_bow_200";
const SHIELD: &str = "roving_crystal_shield_200";
const TAKE_BOW: &str = "Shields are for wimps! Give me the bow!";
const TAKE_SHIELD: &str = "I don't like running and hiding behind mushrooms. Shield please!";

fn strength_xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[STRENGTH]
}

/// Clicks Wield on the obj in backpack slot 0 and returns the game messages.
fn wield(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Vec<String> {
    let o = obj(engine, name);
    client.if_button(2, BACKPACK, 0, o);
    let mut out = Vec::new();
    for _ in 0..3 {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

#[test]
fn islwyn_gives_nothing_to_a_full_backpack() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_full", true);
        set_varp(engine, &client, "varplayer_402", PLANTED);
        empty_pack(engine, &client);
        for slot in 0..28 {
            give(engine, &client, slot, "spade");
        }
        let qp = varp(engine, &client, "qp");
        let xp = strength_xp(engine, &client);
        let t = islwyn(engine, &mut client, &[TAKE_BOW]);
        assert!(
            t.said("Oh, you don't have space to take it. Make some room and talk to me again."),
            "{:?}",
            t.texts
        );
        assert_eq!(held(engine, &client, BOW), 0);
        assert_eq!(varp(engine, &client, "varplayer_402"), PLANTED);
        assert_eq!(varp(engine, &client, "qp"), qp);
        assert_eq!(strength_xp(engine, &client), xp);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn islwyn_rewards_the_bow_or_the_shield_and_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, choice, reward, other) in [
            ("rove_bow", TAKE_BOW, BOW, SHIELD),
            ("rove_shield", TAKE_SHIELD, SHIELD, BOW),
        ] {
            let mut client = login(engine, name, true);
            set_varp(engine, &client, "varplayer_402", PLANTED);
            empty_pack(engine, &client);
            let qp = varp(engine, &client, "qp");
            let xp = strength_xp(engine, &client);

            let t = islwyn(engine, &mut client, &[choice]);
            for line in [
                "You have returned! Thank you for all you have done.",
                "Islwyn shows you a crystal bow and a crystal shield.",
                "Revert to seed? What do you mean?",
                "Now which one of these crystal creations would you like?",
                "All right. If you ever need a replacement I can sell you another.",
                "You have completed Roving Elves Quest!",
                "Used elf equipment.",
                "10000 Strength XP",
            ] {
                assert!(t.said(line), "{line:?}: {:?}", t.texts);
            }
            assert_eq!(held(engine, &client, reward), 1);
            assert_eq!(held(engine, &client, other), 0);
            assert_eq!(varp(engine, &client, "varplayer_402"), COMPLETE);
            // The recount also counts the Waterfall Quest (1) and Regicide (3), whose
            // varps login() sets without one.
            let total = qp + 1 + 3 + 1;
            assert_eq!(varp(engine, &client, "qp"), total);
            assert_eq!(strength_xp(engine, &client), xp + 100_000);

            // The Strength level-up box is still open.
            engine.harness_close_modal(client.pid);
            settle(engine, &mut client, 3);
            let t = eluned(engine, &mut client);
            for line in [
                "Hi there.",
                "Hi! I hear you finished consecrating Glarial's tomb. Well done.",
                "It was a worthy deed.",
            ] {
                assert!(t.said(line), "{line:?}: {:?}", t.texts);
            }
            assert_eq!(varp(engine, &client, "qp"), total);
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn crystal_equipment_is_wielded_only_after_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, item) in [("rove_wield_bow", BOW), ("rove_wield_shield", SHIELD)] {
            let mut client = login(engine, name, true);
            seasoned(engine, &client);
            set_varp(engine, &client, "varplayer_402", PLANTED);
            empty_pack(engine, &client);
            give(engine, &client, 0, item);
            let out = wield(engine, &mut client, item);
            assert!(
                out.iter().any(|m| m == "You have not earned the right to wear this yet."),
                "{out:?}"
            );
            assert_eq!(held(engine, &client, item), 1);

            empty_pack(engine, &client);
            islwyn(
                engine,
                &mut client,
                &[if item == BOW { TAKE_BOW } else { TAKE_SHIELD }],
            );
            // Close the completion scroll before using the backpack.
            engine.harness_close_modal(client.pid);
            settle(engine, &mut client, 2);
            assert_eq!(held(engine, &client, item), 1);
            let out = wield(engine, &mut client, item);
            assert_eq!(held(engine, &client, item), 0, "{out:?}");
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Every charge of both is wearable, and the bow takes both hands.
#[test]
fn every_charge_of_the_crystal_bow_and_shield_is_wielded() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_charges", true);
        seasoned(engine, &client);
        set_varp(engine, &client, "varplayer_402", COMPLETE);
        for charge in [
            "new", "1000", "900", "800", "700", "600", "500", "400", "300", "200", "100",
        ] {
            for kind in ["shield", "bow"] {
                let name = format!("roving_crystal_{kind}_{charge}");
                empty_pack(engine, &client);
                give(engine, &client, 0, &name);
                let out = wield(engine, &mut client, &name);
                assert_eq!(held(engine, &client, &name), 0, "{name}: {out:?}");
            }
            // The bow, wielded second, puts the shield back into the backpack.
            let shield = format!("roving_crystal_shield_{charge}");
            assert_eq!(held(engine, &client, &shield), 1, "{shield}");
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

// After the quest: Islwyn's shop, Ilfeen and her book, and the elves' two clearings.

const ILFEEN: (u16, u16) = (2291, 3137);
const MET_BITS: i32 = 0;

fn give_n(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = obj(engine, name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn done(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = login(engine, name, true);
    set_varp(engine, &client, "varplayer_402", COMPLETE);
    set_varp(engine, &client, "roving_elves_bits", MET_BITS);
    empty_pack(engine, &client);
    client
}

fn ilfeen(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    talk(engine, client, "glo3_ilfeen_multi_roving", ILFEEN, choices)
}

#[test]
fn islwyn_sells_new_bows_and_shields() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = done(engine, "rove_shop");
        give_n(engine, &client, 0, "coins", 1_000_000);
        let t = islwyn(
            engine,
            &mut client,
            &["One of your bows, please.", "Pay 900,000 coins?"],
        );
        for line in [
            "Ah, good to see you back. Are you after another bow or one of my shields?",
            "They're 900,000 coins each for new ones.",
            "You hand over 900,000 coins and get a crystal bow in return.",
        ] {
            assert!(t.said(line), "{line:?}: {:?}", t.texts);
        }
        assert_eq!(held(engine, &client, "roving_crystal_bow_new"), 1);
        assert_eq!(held(engine, &client, "coins"), 100_000);

        let t = islwyn(
            engine,
            &mut client,
            &["I'd like to buy a shield.", "Pay 750,000 coins?"],
        );
        assert!(
            t.said("Well sorry, but I can't let it go for anything less."),
            "{:?}",
            t.texts
        );
        assert_eq!(held(engine, &client, "roving_crystal_shield_new"), 0);
        assert_eq!(held(engine, &client, "coins"), 100_000);

        let t = islwyn(engine, &mut client, &["No, I'm just passing by."]);
        assert!(t.said("As well as can be expected."), "{:?}", t.texts);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn ilfeen_gives_the_crystal_book_which_reads() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = done(engine, "rove_book");
        let t = ilfeen(engine, &mut client, &["Crystal singing book."]);
        for line in [
            "He told me that he'd given you some crystal equipment.",
            "Ilfeen hands you a book.",
            "Goodbye, Ilfeen.",
        ] {
            assert!(t.said(line), "{line:?}: {:?}", t.texts);
        }
        assert_eq!(held(engine, &client, "roving_crystal_book"), 1);
        let t = ilfeen(engine, &mut client, &["Nothing, thanks."]);
        assert!(
            t.said("Are you still offering to chant seeds?"),
            "{:?}",
            t.texts
        );

        engine.harness_close_modal(client.pid);
        settle(engine, &mut client, 3);
        let book = obj(engine, "roving_crystal_book");
        client.if_button(1, BACKPACK, 0, book);
        let mut packets = Vec::new();
        for _ in 0..3 {
            engine.tick();
            packets.extend(client.packets());
        }
        let text = settexts(&packets)
            .into_iter()
            .map(|(_, t)| t)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains("Crystal of seren"), "{text}");
        assert!(text.contains("Chapter 1:"), "{text}");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn ilfeen_enchants_seeds_at_a_falling_price() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = done(engine, "rove_chant");
        give_n(engine, &client, 0, "coins", 2_000_000);
        give(engine, &client, 1, "crystal_seed_old");
        let t = ilfeen(
            engine,
            &mut client,
            &["Enchant something.", "Crystal bow", "Pay 900,000 coins?"],
        );
        assert_eq!(held(engine, &client, "roving_crystal_bow_1000"), 1, "{:?}", t.texts);
        assert_eq!(held(engine, &client, "crystal_seed_old"), 0);
        assert_eq!(held(engine, &client, "coins"), 1_100_000);

        // The count is one for bows and shields: a second enchantment, of a shield.
        give(engine, &client, 2, "crystal_seed_old");
        let t = ilfeen(
            engine,
            &mut client,
            &["Enchant something.", "Crystal shield", "Pay 600,000 coins?"],
        );
        assert_eq!(
            held(engine, &client, "roving_crystal_shield_1000"),
            1,
            "{:?}",
            t.texts
        );
        assert_eq!(held(engine, &client, "coins"), 500_000);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn the_elves_move_between_their_two_clearings() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let elves = [
            ("roving_bowyer", [ISLWYN, (2352, 3171)]),
            ("roving_female_woodelf", [ELUNED, (2350, 3169)]),
            ("glo3_ilfeen_multi_roving", [ILFEEN, (2255, 3197)]),
        ];
        for (_, tiles) in elves {
            for (x, z) in tiles {
                assert!(
                    !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000),
                    "{x}, {z} is walkable"
                );
            }
        }
        let mut seen: [std::collections::BTreeSet<(u16, u16)>; 3] = Default::default();
        for _ in 0..900 {
            engine.tick();
            for (i, (name, _)) in elves.iter().enumerate() {
                let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
                for n in engine.npc_list.npcs.iter().flatten() {
                    if n.npc.uid.id() == want {
                        let c = n.npc.pathing.coord;
                        seen[i].insert((c.x(), c.z()));
                    }
                }
            }
        }
        for (i, (name, tiles)) in elves.iter().enumerate() {
            assert_eq!(seen[i], tiles.iter().copied().collect(), "{name}");
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}
