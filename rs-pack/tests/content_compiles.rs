//! Compile and lint every revision listed in `rs_ver::REVS`.
//! The compiler generates script IDs and bytecode in memory.
//! Trigger headers and arity have separate tests.

use std::path::{Path, PathBuf};

/// Reject a compile that silently found no scripts.
const MIN_DAT_BYTES: usize = 100_000;

const MIN_IDX_BYTES: usize = 1_000;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("rs-pack sits directly under the repo root")
        .to_path_buf()
}

#[test]
fn every_revision_compiles_and_lints() {
    let root = repo_root();
    let mut failures = Vec::new();

    for rev in rs_ver::REVS {
        let content = root.join("content").join(rev);
        let scripts = content.join("scripts");
        let pack = content.join("pack");
        assert!(
            scripts.is_dir(),
            "revision {rev} is listed in rs_ver::REVS but {} does not exist",
            scripts.display()
        );

        match runec::compile_memory(&scripts, Some(&pack), true) {
            Ok((dat, idx)) => {
                if dat.len() < MIN_DAT_BYTES || idx.len() < MIN_IDX_BYTES {
                    failures.push(format!(
                        "{rev}: compiled, but suspiciously small -- script.dat {} bytes, \
                         script.idx {} bytes. The scripts directory is probably not being read.",
                        dat.len(),
                        idx.len()
                    ));
                }
                // `load_scripts` and `PackId` are the build revision's: before 530 `PackId` is
                // u16, and 742's `65535=loc_65535` overflows it. Check only this build's content.
                if *rev == env!("REV") {
                    component_scripts_resolve_to_themselves(rev, &dat, &idx, &pack, &mut failures);
                }
            }
            Err(e) => failures.push(format!("{rev}: {e}")),
        }
    }

    assert!(
        failures.is_empty(),
        "content failed to compile or lint:\n  {}",
        failures.join("\n  ")
    );
}

/// Every component trigger's script (`[if_button1,interface:component]`) is the one a click on
/// its component runs, though the compiler's lookup keys keep only 6 bits of the interface
/// (`ame_rewards:accept`, 202:26, and `glidermap:desert_button`, 138:26, share one).
fn component_scripts_resolve_to_themselves(
    rev: &str,
    dat: &[u8],
    idx: &[u8],
    pack: &Path,
    failures: &mut Vec<String>,
) {
    let scripts = match rs_pack::load_scripts(dat, idx, pack) {
        Ok(scripts) => scripts,
        Err(e) => {
            failures.push(format!("{rev}: {e}"));
            return;
        }
    };
    for (&(trigger, com), &id) in &scripts.components {
        let ran = scripts
            .get_by_trigger(trigger, Some(com), None)
            .map(|s| s.id);
        if ran != Some(id) {
            let name = |id: i32| scripts.get_by_id(id).map(|s| s.info.name.to_string());
            failures.push(format!(
                "{rev}: a click on {}:{} runs {:?}, not {:?}",
                com >> 16,
                com & 0xffff,
                ran.and_then(name),
                name(id)
            ));
        }
    }
}
