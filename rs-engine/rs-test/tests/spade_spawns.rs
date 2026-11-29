//! Free-to-play spade spawns: the 2011 wiki (Spade, 2011-05-05, rev 554534) has spades lying in
//! Falador's estate agent's building and on the top floor of Varrock's general store. Both are
//! 289's spawns (maps/o46_52.jm2, o50_53.jm2); the wiki names no tile.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SPADES: [(&str, u16, u8, u16); 2] = [
    ("falador estate agent", 2981, 0, 3369),
    ("varrock general store, upstairs", 3218, 1, 3412),
];

/// A walkable tile beside (x, z), one step away.
fn next_to(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x},{z}"))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.cycle();
        client.packets();
    }
}

#[test]
fn spades_lie_in_falador_and_varrock() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let spade = engine.cache.objs.get_by_debugname("spade").unwrap().id;
        for (place, x, level, z) in SPADES {
            assert!(
                engine
                    .zones
                    .zone(x, level, z)
                    .is_some_and(|zone| zone.get_obj(x, z, spade, None).is_some()),
                "a spade lies in the {place} ({x},{level},{z})"
            );
            engine.harness_reset();
            let mut client = engine
                .harness_login_returning(&format!("spade{x}"))
                .expect("login");
            engine.cycle();
            let (bx, bz) = next_to(x, level, z);
            engine.harness_telejump(client.pid, bx, level, bz);
            ticks(engine, &mut client, 3);
            client.op_obj(3, x, z, spade);
            ticks(engine, &mut client, 6);
            let held = engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&inv)
                .unwrap()
                .total(spade);
            assert_eq!(held, 1, "the {place}'s spade is taken");
            assert!(engine.script_errors.take().is_empty(), "{place}");
        }
    });
}
