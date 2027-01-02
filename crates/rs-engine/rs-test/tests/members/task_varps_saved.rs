//! 2011's Task System keeps its progress across logins.
//!
//! A player's save keeps only the varps whose scope is perm
//! (`player_save::extract_profile`). Cache 786 knows no scope, so the varps
//! that hold each task's done bit (`tasks/scripts/task_done.rs2`) and the
//! task tab's state (`task_system.rs2`) loaded as temp: On the Run (varbit
//! 8522, in varp 1956) and every other task came back undone at each login.

#![cfg(all(since_647, before_742))]

use rs_pack::cache::varp::VarPlayerScope;
use rs_test::runner;

#[test]
fn every_task_varp_is_saved() {
    runner::on_loaded_engine(|engine| {
        let mut temp = Vec::new();
        for name in [
            "atfal_task2",
            "atjun_tasks_1",
            "atjun_tasks_2",
            "atjun_tasks_3",
            "atvar_task1",
            "atvar_task2",
            "atvar_task3",
            "tutorial4_tasks",
            "atlum_task1",
            "atlum_task2",
            "atlum_task3",
            "crcs_perm",
            "atfrem_basevar1",
            "atfrem_basevar2",
            "atfal_task1",
            "atseer_task1",
            "atseer_task2",
            "atseer_task3",
            "atar_tasks_1",
            "atar_tasks_2",
            "atar_tasks_3",
            "atar_tasks_4",
            "atlum_task4",
            "atseer_task4",
            // Run, Rest and the other Lumbridge/Draynor beginner tasks.
            "task_list_1",
            "task_list_2",
            // The total done, the set shown, the pin and the tab's six slots.
            "varplayer_1958",
            "varplayer_1960",
            "varplayer_1963",
            "varplayer_1964",
            "varplayer_1965",
        ] {
            let varp = engine
                .cache
                .varps
                .get_by_debugname(name)
                .unwrap_or_else(|| panic!("{name} is not registered"));
            if varp.scope != VarPlayerScope::Perm {
                temp.push(name);
            }
        }
        assert!(temp.is_empty(), "task varps a save would drop: {temp:?}");
    });
}
