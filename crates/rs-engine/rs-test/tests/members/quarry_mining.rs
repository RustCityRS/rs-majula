//! A chisel on a block of granite (rocks of the Kharidian quarry).
//!
//! Granite 535172 (2011-05-07): a 2 kg block chisels into four 500 g blocks, a
//! 5 kg block into two 2 kg and two 500 g blocks, one block at a time, and not
//! without room for every piece. Mining the rocks is not built: no source for
//! the success rate or the size odds.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;

fn obj(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
        .g2()
}

/// Uses the obj `used` in its slot on the obj `target` in its (IF_BUTTONT).
fn use_on(client: &mut HarnessClient, used: (u16, u16), target: (u16, u16)) {
    client.if_button_t(
        BACKPACK,
        used.1,
        TypeId::from_int(used.0 as i32),
        BACKPACK,
        target.1,
        TypeId::from_int(target.0 as i32),
    );
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient) {
    for _ in 0..3 {
        engine.tick();
        client.packets();
    }
}

#[test]
fn a_chisel_splits_granite() {
    runner::on_loaded_engine(|engine| {
        let chisel = obj(engine, "chisel");
        let tiny = obj(engine, "enakh_granite_tiny");
        let small = obj(engine, "enakh_granite_small");
        let medium = obj(engine, "enakh_granite_medium");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;

        engine.harness_reset();
        let mut client = engine.harness_login_returning("mason").expect("login");
        engine.tick();
        let pid = client.pid;
        let player = engine.harness_player_mut(pid).unwrap();
        let backpack = player.invs.get_mut(&inv).unwrap();
        backpack.set(0, TypeId::new(chisel), 1);
        backpack.set(1, TypeId::new(medium), 1);
        ticks(engine, &mut client);
        let count = |engine: &mut Engine, o: u16| {
            let player = engine.harness_player(pid).unwrap();
            player
                .invs
                .get(&inv)
                .unwrap()
                .total(TypeId::new(o))
        };
        let slot_of = |engine: &mut Engine, o: u16| {
            let player = engine.harness_player(pid).unwrap();
            let backpack = player.invs.get(&inv).unwrap();
            (0..28u16)
                .find(|&s| backpack.get(s).is_some_and(|i| i.obj == TypeId::new(o)))
                .expect("held")
        };

        // The chisel on the 5 kg block.
        use_on(&mut client, (chisel, 0), (medium, 1));
        engine.harness_inputs();
        // The animation mask is cleared at the end of a tick: read it first.
        let split = engine.cache.seqs.get_by_debugname("seq_11146").unwrap().id;
        let player = engine.harness_player(pid).unwrap();
        assert_eq!(player.info.anim_id, Some(split), "splitting");
        ticks(engine, &mut client);
        assert_eq!(count(engine, medium), 0);
        assert_eq!(count(engine, small), 2);
        assert_eq!(count(engine, tiny), 2);

        // A 2 kg block on the chisel.
        let slot = slot_of(engine, small);
        use_on(&mut client, (small, slot), (chisel, 0));
        ticks(engine, &mut client);
        assert_eq!(count(engine, small), 1, "one block at a time");
        assert_eq!(count(engine, tiny), 6);

        // Two free slots are not room for four 500 g blocks (three more).
        let filler = TypeId::new(obj(engine, "bronze_dagger"));
        let player = engine.harness_player_mut(pid).unwrap();
        let backpack = player.invs.get_mut(&inv).unwrap();
        let free: Vec<u16> = (0..28u16).filter(|&s| backpack.get(s).is_none()).collect();
        for &s in &free[2..] {
            backpack.set(s, filler, 1);
        }
        ticks(engine, &mut client);
        let slot = slot_of(engine, small);
        use_on(&mut client, (chisel, 0), (small, slot));
        ticks(engine, &mut client);
        assert_eq!(count(engine, small), 1);
        assert_eq!(count(engine, tiny), 6);
    });
}
