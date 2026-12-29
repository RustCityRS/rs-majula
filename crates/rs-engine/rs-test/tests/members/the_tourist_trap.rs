//! The Tourist Trap (desertrescue), talked through as the client does: Irena
//! starts it when asked and the offer is accepted, then pays out two skill
//! rewards of 4650 experience each and finishes it (2 quest points).
//! Source: rs-majula-spec 647/quests/the_tourist_trap.toml.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const AGILITY: usize = 16;
const FLETCHING: usize = 9;

fn visitor(engine: &mut Engine, stage: i32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("tourist").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let irena = engine.cache.npcs.get_by_debugname("tourtrap_qip_irena_multi_sad").unwrap().id;
    let (nid, x, z, level) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == irena)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
                n.npc.pathing.coord.y(),
            )
        })
        .expect("Irena is spawned");
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    level,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a walkable tile beside Irena");
    engine.harness_telejump(client.pid, sx, level, sz);
    let varp = engine.cache.varps.get_by_debugname("desertrescue").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(stage));
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    let _ = TypeId::new(0);
    (client, nid)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("desertrescue").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

#[test]
fn irena_gives_the_quest_when_the_offer_is_accepted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "What's the matter?",
                "Is there a reward if I get her back?",
                "Okay Irena, calm down. I'll get your daughter back for you.",
            ],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("She was wearing a red silk scarf when she left."),
            "said {:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 1, "Tourist Trap started");
    });
}

#[test]
fn irena_pays_two_skill_rewards_and_finishes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 27);
        let before_fletching = engine.harness_player(client.pid).unwrap().stats.xp[FLETCHING];
        let before_agility = engine.harness_player(client.pid).unwrap().stats.xp[AGILITY];
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Fletching.", "Agility."], 120);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(stage(engine, &client), 30, "complete; said {:?}", talk.texts);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(
            player.stats.xp[FLETCHING] - before_fletching,
            46500,
            "4650 Fletching xp, in tenths"
        );
        assert_eq!(
            player.stats.xp[AGILITY] - before_agility,
            46500,
            "4650 Agility xp, in tenths"
        );
    });
}
