//! Behaviours ported from Lost City's later combat work (content/289), with
//! 2011's salve amulet figures. The checks are in `lc_combat_tests.rs2`.
#![cfg(all(since_647, before_742))]

use rs_test::runner;

fn label(name: &'static str) {
    runner::on_loaded_engine(move |engine| {
        let result = runner::run_label(engine, name);
        assert!(
            result.passed,
            "{name}: {:?} {:?}",
            result.error, result.assertions
        );
    });
}

macro_rules! labels {
    ($($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                label(stringify!($name));
            }
        )*
    };
}

labels!(
    test_the_salve_amulet_adds_melee_damage_to_the_undead,
    test_the_enchanted_salve_amulet_adds_a_fifth,
    test_the_salve_amulet_does_nothing_to_the_living,
    test_the_salve_amulet_adds_accuracy_against_the_undead,
    test_the_salve_amulet_gives_a_hand_cast_spell_nothing,
    test_another_players_haunted_mine_ghost_is_refused,
    test_the_haunted_mine_ghost_answers_to_its_raiser,
    test_nothing_is_dropped_in_koscheis_arena,
    test_rapid_restore_ends_with_the_other_prayers,
);
