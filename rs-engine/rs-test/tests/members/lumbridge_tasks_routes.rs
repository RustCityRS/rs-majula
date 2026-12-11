//! The routes a player takes to Lumbridge and Draynor task triggers: they start some tiles away and
//! walk (op_loc / op_npc path to the target), instead of being telejumped beside it as
//! lumbridge_tasks.rs does. "Master of All I Survey" passed there and still missed in game.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::converse;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn login(engine: &mut Engine, name: &str, x: u16, level: u8, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    engine.harness_telejump(client.pid, x, level, z);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    client
}

fn said_over(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn completed(said: &[String], task: &str) -> bool {
    rs_test::talk::completed(said, task)
}

/// Tower Power (76): from the ground floor, Climb-up the ground stairs (12536), then Climb-up
/// (op 2) the middle stairs (12537), each walked to from a few tiles away.
#[test]
fn walking_up_the_wizards_tower_stairs_completes_tower_power() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "route_tower", 3105, 0, 3159);
        client.op_loc(1, 3103, 3159, TypeId::from_int(12536));
        let first = said_over(engine, &mut client, 25);
        client.op_loc(2, 3103, 3159, TypeId::from_int(12537));
        let said = said_over(engine, &mut client, 25);
        assert!(completed(&said, "Tower Power"), "{first:?} {said:?}");
    });
}

/// The same, with the middle stairs' default op 1 (Climb up or down?) answered Climb up.
#[test]
fn the_middle_stairs_choice_dialogue_completes_tower_power() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "route_tower2", 3105, 0, 3159);
        client.op_loc(1, 3103, 3159, TypeId::from_int(12536));
        said_over(engine, &mut client, 25);
        client.op_loc(1, 3103, 3159, TypeId::from_int(12537));
        let talk = converse(engine, &mut client, &["Climb up."], 60);
        let mut said = talk.messages;
        said.extend(said_over(engine, &mut client, 10));
        assert!(completed(&said, "Tower Power"), "{said:?}");
    });
}

/// Passing Out (71): Open the toll gate from Lumbridge's side or Al Kharid's, the guard beside it
/// asked about the toll.
fn gate(name: &'static str, from: (u16, u16), loc: i32, at: (u16, u16)) {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(move |engine| {
        let mut client = login(engine, name, from.0, 0, from.1);
        client.op_loc(1, at.0, at.1, TypeId::from_int(loc));
        let talk = converse(
            engine,
            &mut client,
            &["No thank you, I'll walk around."],
            80,
        );
        let mut said = talk.messages;
        said.extend(said_over(engine, &mut client, 6));
        assert!(completed(&said, "Passing Out"), "{said:?}");
    });
}

#[test]
fn opening_the_toll_gate_from_lumbridge_completes_passing_out() {
    gate("route_gate_w", (3260, 3228), 35549, (3268, 3227));
}

#[test]
fn opening_the_toll_gate_from_al_kharid_completes_passing_out() {
    gate("route_gate_e", (3276, 3228), 35551, (3268, 3228));
}

/// Money Down the Drayn (98): the Bank op (3) and the Talk-to dialogue's bank option on Draynor's
/// bankers.
#[test]
fn a_draynor_banker_s_bank_op_completes_money_down_the_drayn() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "route_banker", 3092, 0, 3245);
        let id = engine.cache.npcs.get_by_debugname("banker1").unwrap().id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| {
                n.npc.uid.id() == id
                    && n.npc.pathing.coord.x() == 3090
                    && n.npc.pathing.coord.z() == 3245
            })
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("a Draynor banker");
        eprintln!("banker {nid:?}");
        let nid = nid.0;
        client.op_npc(3, nid);
        let said = said_over(engine, &mut client, 20);
        assert!(completed(&said, "Money Down the Drayn"), "{said:?}");
    });
}

#[test]
fn talking_to_a_draynor_banker_completes_money_down_the_drayn() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "route_banker2", 3092, 0, 3245);
        let id = engine.cache.npcs.get_by_debugname("banker1").unwrap().id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| {
                n.npc.uid.id() == id
                    && n.npc.pathing.coord.x() == 3090
                    && n.npc.pathing.coord.z() == 3245
            })
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("a Draynor banker");
        eprintln!("banker {nid:?}");
        let nid = nid.0;
        client.op_npc(1, nid);
        let talk = converse(
            engine,
            &mut client,
            &["I'd like to access my bank account, please."],
            80,
        );
        let mut said = talk.messages;
        said.extend(said_over(engine, &mut client, 10));
        assert!(completed(&said, "Money Down the Drayn"), "{said:?}");
    });
}
