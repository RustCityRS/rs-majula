//! Horror from the Deep at 647 (`quests/quest_horror`): 289's quest on cache 786. Larrissa
//! (`horror_girlfriend_prequest`, spawn 0,39,56 / 12,51 = 2508,3635) starts it when asked
//! "With what?" and the quest is accepted. Spec: rs-majula-spec 647/quests/horror_from_deep.toml.

#![cfg(all(since_647, before_742))]

use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

#[test]
fn larrissa_starts_horror_from_the_deep() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("horror_hero").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        let id = engine
            .cache
            .npcs
            .get_by_debugname("horror_girlfriend_prequest")
            .unwrap()
            .id;
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == TypeId::new(id.g2()))
            .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
            .expect("Larrissa is spawned");
        engine.harness_telejump(client.pid, x, 0, z.wrapping_sub(1));
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["With what?", "But how can I help?", "Okay, I'll help!"],
            60,
        );
        // The conversation ends on the follow-up menu once the quest has begun.
        assert_eq!(
            talk.unanswered.as_deref(),
            Some(
                &[
                    "Where is your cousin?".to_string(),
                    "How can I fix the bridge?".to_string(),
                    "I'll see what I can do".to_string(),
                ][..]
            ),
            "the menu after accepting"
        );
        let varp = engine.cache.varps.get_by_debugname("deephorror").unwrap().id;
        let raw = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(varp.g2())
            .as_int();
        let _ = VarValue::Int(0);
        assert_eq!(raw & 0x7ff, 1, "horrorquest started; said {:?}", talk.texts);
    });
}
