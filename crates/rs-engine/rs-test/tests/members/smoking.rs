//! Smoking Kills (2011-05-23): Sumona's start, her again and her hand-in, talked through as the
//! client does. Lines are the oldest runescape.wiki transcript's (revid 10313136, 2014-03-23);
//! no 2011 transcript exists. Stages 10 and 250 are the cache's quest config 80; the rest are ours.

#![cfg(since_530)]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, settexts, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;

/// A player beside Sumona, with the quest at `stage` and `objs` (name, count) carried.
fn visitor(engine: &mut Engine, stage: i32, objs: &[(&str, u32)]) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("smoking_helper")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let sumona = engine
        .cache
        .npcs
        .get_by_debugname("smki_sumona")
        .expect("npc sumona")
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == sumona)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("Sumona is spawned");
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a walkable tile beside Sumona");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let varp = engine
        .cache
        .varps
        .get_by_debugname("smki_1")
        .unwrap()
        .id;
    // Sumona's multinpc shows her only at ics_little_var 26 (Icthlarin's Little Helper done; cache 786).
    let ics = engine
        .cache
        .varps
        .get_by_debugname("main_ics_var")
        .unwrap()
        .id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u32)> = objs
        .iter()
        .map(|(o, n)| (engine.cache.objs.get_by_debugname(o).unwrap().id, *n))
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(varp.g2(), VarValue::Int(stage));
    player.vars.set(ics.g2(), VarValue::Int(26));
    let backpack = player.invs.get_mut(&inv).unwrap();
    let mut slot = 0u16;
    for (id, n) in ids {
        for _ in 0..n {
            backpack.set(slot, id, 1);
            slot += 1;
        }
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine
        .cache
        .varps
        .get_by_debugname("smki_1")
        .unwrap()
        .id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
        & 0xff
}

fn carried(engine: &Engine, client: &HarnessClient, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id) as i64
}


#[test]
fn sumona_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Certainly. I can help."],
            90,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        for line in [
            "Hello, there. I have a strange feeling that you are important. Have you any idea why this might be?",
            "Great! All you need to do is to jump down the well in the centre of Pollnivneach and save my sister. Get to it.",
        ] {
            assert!(talk.said(line), "transcript has {line:?}; set {:?}", talk.texts);
        }
        assert_eq!(stage(engine, &client), 10, "Smoking Kills started");
    });
}

#[test]
fn sumona_waits_while_the_sister_is_down_the_well() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 20, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("No news. My sister is still rapped in the bowels of the earth, awaiting your rescue."),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 20);
    });
}

#[test]
fn sumona_rewards_a_rescue() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 200, &[]);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
        talk_to(&mut client, nid);
        let mut talk = converse(engine, &mut client, &[], 60);
        for _ in 0..6 {
            engine.tick();
            let packets = client.packets();
            talk.texts
                .extend(settexts(&packets).into_iter().map(|(_, t)| t));
        }
        for line in [
            "Oh, I was more heartbroken than you can ever comprehend.",
            "You have completed Smoking Kills!",
        ] {
            assert!(talk.said(line), "transcript has {line:?}; set {:?}", talk.texts);
        }
        assert_eq!(stage(engine, &client), 250, "Smoking Kills complete");
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER] - xp;
        assert_eq!(gained, 50000, "5,000 Slayer xp (tenths)");
    });
}
