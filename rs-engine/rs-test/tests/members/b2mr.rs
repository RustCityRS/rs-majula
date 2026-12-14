//! Back to my Roots at 647: the dialogue and stage chain from Horacio's start to the sealed pot,
//! and the rewards' items. Stages are the values of varbit roots_quest (bits 0-7 of varp roots);
//! the cache's multilocs fix their set (0, 1, 5, 10 ... 65), which event is which stage is ours.
//! Lines from the wiki transcript (runescape.wiki Transcript:Back_to_my_Roots, revision
//! 12215016 of 2014-12-29, the earliest; rs-majula-spec 647/quests/b2mr.toml).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

/// interface 178, quest_intro, and its Yes button (startyes_layer).
const QUEST_INTRO: u16 = 178;
const START_YES: i32 = (178 << 16) | 73;

static TURN: Mutex<()> = Mutex::new(());

fn varp(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let id = varp(engine, "roots");
    engine.harness_player(client.pid).unwrap().vars.get(id.g2()).as_int() & 0xff
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let id = varp(engine, "roots");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

/// Sets varpbit `name` in its varp.
fn set_bit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let (base, start, end) = {
        let bit = engine
            .cache
            .varpbits
            .get_by_debugname(name)
            .unwrap_or_else(|| panic!("no varpbit {name}"));
        (bit.basevar, u32::from(bit.start_bit), u32::from(bit.end_bit))
    };
    let mask = (u32::MAX >> (31 - (end - start))) << start;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let now = player.vars.get(base).as_int() as u32;
    let next = (now & !mask) | (((value as u32) << start) & mask);
    player.vars.set(base, VarValue::Int(next as i32));
}

fn beside(engine: &Engine, name: &str) -> (u16, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
    let (nid, nx, y, nz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(y, nx, nz, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                nx.wrapping_add_signed(dx as i16),
                nz.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a tile beside {name}"));
    (nid, sx, y, sz)
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    answers: &[&str],
) -> Conversation {
    let (nid, x, y, z) = beside(engine, npc);
    engine.harness_telejump(client.pid, x, y, z);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    let before = rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors);
    talk_to(client, nid);
    let said = converse(engine, client, answers, 400);
    let errors = rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors) - before;
    if let Some(pl) = engine.harness_player(client.pid) {
        let open: Vec<u16> = (0..700u16).filter(|i| pl.is_interface_open(*i)).collect();
        let n = engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.nid() == nid).map(|n| (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()));
        eprintln!("DIAG state active_script {} delayed {} protect {}", pl.state.active_script.is_some(), pl.state.delayed, pl.state.protect);
        eprintln!("DIAG {npc}: player {:?} npc {:?} open {:?} from ({x},{y})", (pl.pathing.coord.x(), pl.pathing.coord.z()), n, open);
    }
    eprintln!("DIAG packets {:?} messages {:?}", said.packets.iter().rev().take(14).map(|(o, d)| (*o, d.len())).collect::<Vec<_>>(), said.messages);
    assert_eq!(errors, 0, "script errors talking to {npc}; {:?}", said.texts);
    said
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn holds(engine: &Engine, client: &HarnessClient, name: &str) -> bool {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id.into())
        > 0
}

fn expect(c: &Conversation, lines: &[&str]) {
    assert_eq!(c.unanswered, None, "{:?}", c.texts);
    for line in lines {
        assert!(c.said(line), "the transcript has {line:?}; {:?}", c.texts);
    }
}

#[test]
fn back_to_my_roots_from_start_to_sealed_pot() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("b2mr_2011").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }

        // Without the requirements, Horacio does not offer the quest.
        let early = talk(
            engine,
            &mut client,
            "horacio",
            &["So... who are you?", "Do you need any help?"],
        );
        assert_eq!(stage(engine, &client), 0, "{:?}", early.texts);

        // The requirements: quests at their complete values, then the levels.
        for (name, value) in [
            ("priestperil", 60),
            ("prieststart", 5),
            ("totemquest", 5),
            ("zanaris", 6),
            ("runemysteries", 6),
            ("junglepotion", 12),
            ("zombiequeen", 15),
            ("druidquest", 4),
            ("druidspirit", 110),
            ("varplayer_416", 285),
        ] {
            let id = varp(engine, name);
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .vars
                .set(id.g2(), VarValue::Int(value));
        }
        set_bit(engine, &client, "fairy_farmers_quest", 90);
        set_bit(engine, &client, "handsand_quest", 160);
        for stat in [16usize, 19, 18, 8] {
            // Agility, Farming, Slayer, Woodcutting.
            let level = [55, 53, 59, 72][[16usize, 19, 18, 8].iter().position(|&s| s == stat).unwrap()];
            let stats = &mut engine.harness_player_mut(client.pid).unwrap().stats;
            stats.levels[stat] = level;
            stats.base_levels[stat] = level;
        }

        let opening = talk(
            engine,
            &mut client,
            "horacio",
            &["So... who are you?", "Do you need any help?"],
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO),
            "2011's quest-start window opens; {:?}",
            opening.texts
        );
        assert_eq!(stage(engine, &client), 0, "not started before Yes");
        client.if_button(1, START_YES, 0xFFFF, TypeId::NULL);
        let started = converse(engine, &mut client, &[], 120);
        assert!(
            engine.harness_player(client.pid).is_some(),
            "player gone after Yes; {:?} {:?} {:?}",
            started.texts,
            started.messages,
            engine.script_errors.take()
        );
        assert_eq!(stage(engine, &client), 1, "Horacio starts the quest");

        let again = talk(engine, &mut client, "horacio", &[]);
        expect(&again, &["How goes the hunt, brave gardener?"]);

        let cromperty = talk(engine, &mut client, "ardounge_wizard", &["Talk about Back to my Roots"]);
        expect(
            &cromperty,
            &["Horacio tells me that you may have something that could help me preserve a vine cutting?"],
        );
        assert_eq!(stage(engine, &client), 5, "Cromperty sends you to the RPDT");

        let rpdt = talk(engine, &mut client, "rpdt_employee", &[]);
        expect(&rpdt, &["It's stinkin' up the place."]);
        assert_eq!(stage(engine, &client), 20, "the package is there to open");

        // The package opened and the hand taken (the loc op); Cromperty is told.
        set_stage(engine, &client, 25);
        let parcel = talk(engine, &mut client, "ardounge_wizard", &["Talk about Back to my Roots"]);
        expect(&parcel, &["It's a pot lid.", "Okay, okay, I'll make your pot lid."]);
        assert_eq!(stage(engine, &client), 30);

        // The pot lid made, then Cromperty sends you to Garth.
        let lid = obj(engine, "potlid");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, lid.into(), 1);
        let garth = talk(engine, &mut client, "ardounge_wizard", &["Talk about Back to my Roots"]);
        expect(&garth, &["Ah, brilliant, I see you have completed a fine work of art."]);
        assert_eq!(stage(engine, &client), 35);

        let first = talk(engine, &mut client, "garth", &["Talk about the Back to my Roots quest."]);
        expect(&first, &["Root cuttings are very fragile"]);
        assert_eq!(stage(engine, &client), 40, "the maze opens");

        // The sealed pot in the pack; Garth sends you to Horacio, who has you plant it.
        let pot = obj(engine, "roots_sealed_pot");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(1, pot, 1);
        set_stage(engine, &client, 45);
        let done = talk(engine, &mut client, "garth", &["Talk about the Back to my Roots quest."]);
        expect(&done, &["Yes, it was a case of trowel and error."]);
        let report = talk(engine, &mut client, "horacio", &[]);
        expect(&report, &["Guess what? I got you a cutting"]);
        assert_eq!(stage(engine, &client), 50);
        assert!(holds(engine, &client, "roots_sealed_pot"));
        assert_eq!(engine.script_errors.take().len(), 0);
    });
}
