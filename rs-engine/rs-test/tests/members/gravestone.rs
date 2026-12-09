//! 2011's gravestones at 647: a death outside the Wilderness puts a gravestone where the
//! player died, and what it drops stays under it, the owner's alone, until it collapses,
//! owner logged in or not (`gravestone_tests.rs2`, with the engine's hold on a private obj
//! under a standing gravestone, `core/objs.rs`).

#![cfg(all(since_647, before_742))]

use rs_test::runner;

#[test]
fn the_gravestone_labels_pass() {
    let passed = runner::on_loaded_engine(|engine| {
        let path = runner::content_dir().join("scripts/_test/scripts/player/gravestone_tests.rs2");
        let source = std::fs::read_to_string(path).expect("tests");
        let names: Vec<String> = source
            .lines()
            .filter_map(|l| {
                let rest = l.trim().strip_prefix("[label,")?;
                Some(rest[..rest.find(']')?].to_owned())
            })
            .collect();
        assert!(names.len() >= 10, "found {} labels", names.len());
        let results: Vec<_> = names
            .iter()
            .map(|n| {
                let result = runner::run_label(engine, n);
                for error in engine.script_errors.take() {
                    println!("  script error in {n}: {error:?}");
                }
                result
            })
            .collect();
        runner::report(&results)
    });
    assert!(
        passed,
        "some gravestone labels failed; see the report above"
    );
}
