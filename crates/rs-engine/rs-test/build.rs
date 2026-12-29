use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

fn main() {
    rs_ver::compile_target_revision();
    suites();
}

/// Writes `$OUT_DIR/members_suites.rs`: a `mod` for every file in
/// `tests/members/` but `main.rs`, so a new suite is a new file and nothing
/// else, and two branches adding suites never touch the same line.
fn suites() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("tests/members");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let stem = name.strip_suffix(".rs")?;
            (stem != "main").then(|| stem.to_string())
        })
        .collect();
    names.sort();
    let mut out = String::new();
    for name in names {
        let path = dir.join(format!("{name}.rs"));
        writeln!(
            out,
            "#[path = {:?}]\nmod {name};",
            path.display().to_string()
        )
        .unwrap();
    }
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("members_suites.rs"),
        out,
    )
    .unwrap();
}
