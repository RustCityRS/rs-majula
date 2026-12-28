//! Spec rule 2: an npc's attack, defend and death animations are on its model's
//! skeleton. Npcs without their own params fought with the param defaults
//! (human_unarmedpunch / human_unarmed_def / human_death), which are on the
//! human skeleton and wreck any other body. The picks are void-634's or a
//! sibling npc's on the same skeleton (docs/spec/647/review/npc-skeleton-anims.csv),
//! not 2011 facts.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_pack::ParamValue;
use rs_test::runner;
use rs_ver::TypeId;
use std::collections::HashMap;
use std::fs;

fn pack_id(kind: &str, name: &str) -> i32 {
    let path = format!(
        "{}/../../../{}/pack/{kind}.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    let ids: HashMap<String, i32> = fs::read_to_string(&path)
        .expect(&path)
        .lines()
        .filter_map(|l| l.split_once('='))
        .filter_map(|(id, n)| Some((n.to_string(), id.parse().ok()?)))
        .collect();
    *ids.get(name)
        .unwrap_or_else(|| panic!("{name} is not in {kind}.pack"))
}

fn param(engine: &Engine, npc: &str, name: &str) -> Option<i32> {
    let params = engine
        .cache
        .npcs
        .get_by_id(TypeId::new(pack_id("npc", npc) as u16))
        .and_then(|n| n.params.as_deref())?;
    match params.get(&TypeId::from_int(pack_id("param", name))) {
        Some(ParamValue::Int(v)) => Some(*v),
        _ => None,
    }
}

#[cfg(before_742)]
#[test]
fn npcs_fight_with_anims_from_their_own_skeleton() {
    runner::on_loaded_engine(|engine| {
        #[rustfmt::skip]
        let rows = [
            // aberrant spectre: void-634's ids
            ("slayer_abberant_spectre_1", "attack_anim", "seq_9466"),
            ("slayer_abberant_spectre_1", "death_anim", "seq_9467"),
            ("slayer_abberant_spectre_1", "defend_anim", "seq_9468"),
            // a skeleton and a dungeoneering-era skeleton looter
            ("skeleton_6764", "attack_anim", "skeleton_attack"),
            ("skeleton_looter", "attack_anim", "skeleton_attack"),
            ("skeleton_looter", "defend_anim", "skeleton_update_defend"),
            ("skeleton_looter", "death_anim", "skeleton_update_death"),
            // a random-event zombie, a smoke devil
            ("rand_oclt_zombie_1", "attack_anim", "zombie_attack"),
            ("rand_oclt_zombie_1", "defend_anim", "zombie_block"),
            ("smokedevil", "death_anim", "dustdevil_death"),
        ];
        for (npc, p, seq) in rows {
            assert_eq!(
                param(engine, npc, p),
                Some(pack_id("seq", seq)),
                "{npc} {p}"
            );
        }
    });
}
