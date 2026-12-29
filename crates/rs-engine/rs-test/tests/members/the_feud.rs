//! The Feud at 647 (`quests/quest_feud`): Ali Morrisane's offer in Al Kharid and the
//! quest's end, talked through as the client does. The lines are the transcript's
//! (runescape.wiki Transcript:The Feud, rev 9602129); the reward is the wiki's
//! (rev 557266, 2011-05-18): 1 quest point, 500 coins, 15,000 Thieving xp.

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

const THIEVING: usize = 17;

fn visitor(engine: &mut Engine, stage: i32) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning("feud_helper").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let ali = engine.cache.npcs.get_by_debugname("feud_ali_m").expect("npc").id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == ali)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
        .expect("Ali M is spawned");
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
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .expect("a walkable tile beside Ali M");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let varp = main_var(engine);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(stage));
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn main_var(engine: &Engine) -> TypeId {
    engine.cache.varps.get_by_debugname("main_feud_var").unwrap().id
}

/// `feud_var`, bits 0-5 of `main_feud_var`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(main_var(engine).g2())
        .as_int();
    v & 0x3f
}

fn carried(engine: &Engine, client: &HarnessClient, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(id) as i64
}

#[test]
fn ali_m_offers_the_quest_and_it_starts() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["I'd like to help you but......", "I'll find you your help."],
            90,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("Good day and welcome back to Al Kharid."), "{:?}", talk.texts);
        assert!(talk.said("My name is Ali Morrisane - the greatest salesman in the world."), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 1, "The Feud started");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn ali_m_declined_leaves_the_quest_unstarted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["I'd like to help you but......", "No, I'm really too busy."],
            90,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn the_realisation_pays_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 21);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[THIEVING];
        talk_to(&mut client, nid);
        let _ = converse(engine, &mut client, &[], 120);
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(stage(engine, &client), 28, "The Feud complete");
        assert_eq!(carried(engine, &client, "coins"), 500);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[THIEVING] - xp;
        assert_eq!(gained, 150000, "15,000 Thieving xp (tenths)");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// TEMPORARY probe: where the town's locs stand.
#[test]
fn zz_probe() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut out = String::from("PROBE");
        for name in [
            "feud_insidestairs_base", "feud_insidestairs_top", "feud_outsidestairs_base",
            "feud_outsidestairs_top", "feud_ladder", "feud_laddertop_norim", "feud_cactus_row",
            "feud_closed_door_left", "feud_closed_door_right", "feud_mayors_desk", "feud_mayors_bed",
            "feud_mayors_picture", "feud_money_bowl", "feud_foodtrough", "feud_foodtrough2",
            "feud_poison_beer_table",
        ] {
            let Some(id) = engine.cache.locs.get_by_debugname(name).map(|l| l.id) else {
                out += &format!(" NOID:{name}");
                continue;
            };
            for level in 0..3u8 {
                for x in 3328..3392u16 {
                    for z in 2944..3008u16 {
                        if let Some(l) = engine.zones.zone(x, level, z).and_then(|zn| zn.get_loc(x, z, id)) {
                            out += &format!(" {name}@{level}:{}:{}a{}s{:?}", x - 3328, z - 2944, l.angle(), l.shape());
                        }
                    }
                }
            }
        }
        for level in 0..2u8 {
            out += &format!(" MAP{level}");
            for z in (2944..3008u16).rev() {
                out.push('/');
                for x in 3328..3392u16 {
                    out.push(if rsmod::is_flagged(x, z, level, 0x100 | 0x200000) {
                        '#'
                    } else if rsmod::is_flagged(x, z, level, 0xff) {
                        'w'
                    } else {
                        '.'
                    });
                }
            }
        }
        panic!("{out}");
    });
}
