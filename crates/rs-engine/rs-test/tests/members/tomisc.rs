//! Throne of Miscellania at 2011: Lost City 289 `quest_misc` on the 647 cache, with the 2011
//! wiki's differences (Throne of Miscellania, oldid=557853). The whole quest is played from the
//! door guard to the reward through the placed npcs and locs, once for each partner; no stage,
//! affection or approval value is set by hand. `heroquest` = 15 is the only precondition set.

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// The tiles beside an npc or a patch that are tried in turn.
const NEAR: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

/// `[emote]` buttons of tab 464.
const CHEER: i32 = 9;
const DANCE: i32 = 14;
const BLOW_KISS: i32 = 19;

fn obj(engine: &Engine, name: &str) -> TypeId {
    TypeId::from(engine.cache.objs.get_by_debugname(name).expect(name).id)
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn give(engine: &mut Engine, client: &HarnessClient, name: &str, n: u32) {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let inv = player.invs.get_mut(&inv).unwrap();
    let slot = (0..28)
        .find(|&s| inv.get(s).is_none())
        .expect("a free slot");
    inv.set(slot, o, n);
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> (u16, TypeId) {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let invs = &engine.harness_player(client.pid).unwrap().invs;
    let slot = (0..28)
        .find(|&s| invs.get(&inv).unwrap().get(s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("{name} is held"));
    (slot, o)
}

fn quest(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine
        .cache
        .varps
        .get_by_debugname("misc_quest")
        .unwrap()
        .id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn varbit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).expect(name);
    let v = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int();
    let mask = (1i64 << (bit.end_bit - bit.start_bit + 1)) - 1;
    ((v >> bit.start_bit) as i64 & mask) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn npc(engine: &Engine, name: &str) -> (Nid, u8, u16, u16) {
    let want = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.y(), c.x(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn beside(
    engine: &mut Engine,
    client: &mut HarnessClient,
    level: u8,
    x: u16,
    z: u16,
    off: (i32, i32),
) {
    let x = (i32::from(x) + off.0) as u16;
    let z = (i32::from(z) + off.1) as u16;
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// Talks to an npc from beside it and answers its boxes with `choices`.
fn talk(engine: &mut Engine, client: &mut HarnessClient, name: &str, choices: &[&str]) {
    let errors = counters::get(&COUNTERS.script_errors);
    for off in NEAR {
        let (nid, level, x, z) = npc(engine, name);
        beside(engine, client, level, x, z, off);
        talk_to(client, nid);
        let said = converse(engine, client, choices, 400).texts;
        settle(engine, client, 10);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "talk {name}"
        );
        if !said.is_empty() {
            return;
        }
    }
    panic!("{name} said nothing");
}

/// Uses a held item on an npc.
fn hand(engine: &mut Engine, client: &mut HarnessClient, item: &str, name: &str) {
    let errors = counters::get(&COUNTERS.script_errors);
    let before = held(engine, client, item);
    for off in NEAR {
        let (nid, level, x, z) = npc(engine, name);
        beside(engine, client, level, x, z, off);
        let (slot, o) = slot_of(engine, client, item);
        client.op_npc_t(nid, BACKPACK, slot, o);
        converse(engine, client, &["Yes"], 400);
        settle(engine, client, 10);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "{item} on {name}"
        );
        if held(engine, client, item) < before {
            return;
        }
    }
    panic!("{name} did not take {item}");
}

fn emote(engine: &mut Engine, client: &mut HarnessClient, button: i32, partner: &str) {
    let errors = counters::get(&COUNTERS.script_errors);
    let (_, level, x, z) = npc(engine, partner);
    beside(engine, client, level, x, z, (0, -1));
    client.if_button(1, (464 << 16) | button, 0xFFFF, TypeId::NULL);
    converse(engine, client, &[], 100);
    settle(engine, client, 10);
    assert_eq!(
        counters::get(&COUNTERS.script_errors),
        errors,
        "emote {button}"
    );
}

struct Partner {
    npc: &'static str,
    female: bool,
    gift: &'static str,
    first_emote: i32,
    stages: [[&'static [&'static str]; 3]; 3],
}

const ASTRID: Partner = Partner {
    npc: "misc_princess_astrid",
    female: false,
    gift: "shortbow",
    first_emote: DANCE,
    stages: [
        [
            &["Archery is a noble art!"],
            &["Hahahaha!"],
            &["He's been very helpful."],
        ],
        [
            &["I'm quite fond of it myself."],
            &["That sounds like a good idea."],
            &["What happened next?"],
        ],
        [
            &["And what a great bard he makes!"],
            &["I suppose you don't have much opportunity to."],
            &["It's a lovely little country."],
        ],
    ],
};

const BRAND: Partner = Partner {
    npc: "misc_prince_brand",
    female: true,
    gift: "cake",
    first_emote: CHEER,
    stages: [
        [
            &["Be still, my heart."],
            &["They don't understand your poetry as I do."],
            &["You will be the greatest bard!"],
        ],
        [
            &["A much nobler pursuit, to be sure."],
            &["How inspiring!"],
            &["How poetic."],
        ],
        [
            &["That was lovely. I'm touched!"],
            &["I wouldn't presume to have the skill..."],
            &["I'm glad to hear it."],
        ],
    ],
};

/// Courts the partner from the first proposal to the ring.
fn court(engine: &mut Engine, client: &mut HarnessClient, p: &Partner) {
    let affection = |e: &Engine, c: &HarnessClient| varbit(e, c, "misc_affection");
    talk(engine, client, p.npc, &[]);
    assert_eq!(affection(engine, client), 10, "proposal");
    for (stage, talks) in p.stages.iter().enumerate() {
        let base = 10 * (stage as i32 + 1);
        for (i, choices) in talks.iter().enumerate() {
            talk(engine, client, p.npc, choices);
            assert_eq!(
                affection(engine, client),
                base + i as i32 + 1,
                "stage {stage} talk {i}"
            );
        }
        match stage {
            0 => {
                hand(engine, client, "flowers_waterfall_quest_red", p.npc);
                emote(engine, client, p.first_emote, p.npc);
                assert_eq!(affection(engine, client), 15, "flowers and emote");
                talk(engine, client, p.npc, &[]);
                assert_eq!(affection(engine, client), 20);
            }
            1 => {
                hand(engine, client, p.gift, p.npc);
                assert_eq!(affection(engine, client), 24, "gift");
                talk(engine, client, p.npc, &[]);
                assert_eq!(affection(engine, client), 30);
            }
            _ => {
                emote(engine, client, BLOW_KISS, p.npc);
                assert_eq!(affection(engine, client), 34, "blow kiss");
                hand(engine, client, "gold_ring", p.npc);
                assert_eq!(affection(engine, client), 40);
            }
        }
    }
}

/// Buys a rake and rakes the two patches until the King's 75% approval is reached.
fn win_approval(engine: &mut Engine, client: &mut HarnessClient) {
    talk(
        engine,
        client,
        "misc_gardener",
        &["What do you have for sale?", "I'd like a rake, please."],
    );
    assert_eq!(held(engine, client, "rake"), 1, "bought a rake");
    let errors = counters::get(&COUNTERS.script_errors);
    for _ in 0..100 {
        for (name, x, z) in [
            ("misc_herb_multiloc", 2526, 3848),
            ("misc_flax_multiloc", 2524, 3852),
        ] {
            let lid = engine.cache.locs.get_by_debugname(name).expect(name).id;
            for off in NEAR {
                let before = varbit(engine, client, "misc_approval");
                beside(engine, client, 0, x, z, off);
                client.op_loc(1, x, z, lid);
                settle(engine, client, 60);
                if varbit(engine, client, "misc_approval") > before {
                    break;
                }
            }
        }
        if varbit(engine, client, "misc_approval") >= 95 {
            assert_eq!(counters::get(&COUNTERS.script_errors), errors, "raking");
            return;
        }
    }
    panic!("approval is {}", varbit(engine, client, "misc_approval"));
}

fn play(username: &'static str, p: &'static Partner) {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning(username).expect("login");
        settle(engine, &mut client, 10);
        {
            let hero = engine.cache.varps.get_by_debugname("heroquest").unwrap().id;
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.vars.set(hero.g2(), VarValue::Int(15));
            for skill in 0..player.stats.levels.len() {
                player.stats.levels[skill] = 99;
                player.stats.base_levels[skill] = 99;
                player.stats.xp[skill] = 13_034_431;
            }
            if p.female {
                player.gender = 1;
                // A woman's default kits, as the character design gives them.
                player.body = [45, -1, 56, 61, 68, 72, 79];
            }
        }
        for (item, n) in [
            ("flowers_waterfall_quest_red", 1),
            (p.gift, 1),
            ("gold_ring", 1),
            ("iron_bar", 1),
            ("logs", 1),
            ("coins", 100),
        ] {
            give(engine, &client, item, n);
        }

        talk(engine, &mut client, "misc_ulby_doorguard", &[]);
        talk(
            engine,
            &mut client,
            "misc_king_vargas",
            &["If I may be so bold..."],
        );
        assert_eq!(quest(engine, &client), 10);
        court(engine, &mut client, p);

        talk(engine, &mut client, "misc_queen_sigrid", &[]);
        assert_eq!(quest(engine, &client), 20);
        talk(engine, &mut client, "misc_king_vargas", &[]);
        assert_eq!(quest(engine, &client), 30);
        talk(engine, &mut client, "misc_queen_sigrid", &[]);
        assert_eq!(quest(engine, &client), 40);
        talk(engine, &mut client, "misc_prince_brand", &[]);
        assert_eq!(quest(engine, &client), 50);
        assert_eq!(held(engine, &client, "misc_awful_anthem"), 1);

        let mut client = engine.harness_relog(client.pid, username).expect("relog");
        settle(engine, &mut client, 10);
        assert_eq!(quest(engine, &client), 50, "the stage is saved");
        assert_eq!(
            varbit(engine, &client, "misc_affection"),
            40,
            "the engagement is saved"
        );

        talk(engine, &mut client, "misc_advisor_ghrim", &[]);
        assert_eq!(quest(engine, &client), 60);
        talk(engine, &mut client, "misc_queen_sigrid", &[]);
        assert_eq!(quest(engine, &client), 70);
        assert_eq!(held(engine, &client, "misc_treaty"), 1);
        talk(engine, &mut client, "misc_king_vargas", &[]);
        assert_eq!(quest(engine, &client), 80);
        talk(
            engine,
            &mut client,
            "misc_smithy",
            &["I have a slightly strange request..."],
        );
        assert_eq!(held(engine, &client, "misc_giant_nib"), 1);
        let (s1, o1) = slot_of(engine, &client, "misc_giant_nib");
        let (s2, o2) = slot_of(engine, &client, "logs");
        client.if_button_t(BACKPACK, s1, o1, BACKPACK, s2, o2);
        settle(engine, &mut client, 5);
        assert_eq!(held(engine, &client, "misc_giant_pen"), 1);
        talk(engine, &mut client, "misc_king_vargas", &[]);
        assert_eq!(quest(engine, &client), 90);

        win_approval(engine, &mut client);
        let errors = counters::get(&COUNTERS.script_errors);
        talk(engine, &mut client, "misc_king_vargas", &[]);
        settle(engine, &mut client, 5);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "reward");
        assert_eq!(quest(engine, &client), 100);
        assert_eq!(varbit(engine, &client, "misc_coffers"), 10_000);
    });
}

#[test]
fn the_quest_plays_to_the_reward_with_princess_astrid() {
    play("misc_astrid", &ASTRID);
}

#[test]
fn the_quest_plays_to_the_reward_with_prince_brand() {
    play("misc_brand", &BRAND);
}
