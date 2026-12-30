//! No script sends a sound with a repeat count of 0: the 647 client drops it.
//!
//! `queueSynth`, `queueVorbis` and their area forms queue nothing when the
//! count is 0, so the player hears nothing. 289 writes 0 for "once"; 647 has to
//! write 1. A count that is not a number (`$loops` in the sound cheat) is the
//! caller's to choose.
//!
//! ```text
//! cargo test -p rs-pack --test sound_loops_647
//! ```

#![cfg(all(since_647, before_742))]

use std::fs;
use std::path::Path;

/// Each sound command and the place of its repeat count among its arguments.
/// `~sound_area` and `~.sound_area` are procs without one, and are not these.
const COMMANDS: [(&str, usize); 5] = [
    ("sound_synth", 1),
    ("sound_area", 3),
    ("sound_vorbis_area", 3),
    ("sound_vorbis", 1),
    ("sound_speech_volume", 1),
];

/// The arguments of a call whose `(` has just been read.
fn arguments(source: &str) -> Vec<String> {
    let mut args = vec![String::new()];
    let mut depth = 0;
    for c in source.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => break,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                args.push(String::new());
                continue;
            }
            _ => {}
        }
        args.last_mut().unwrap().push(c);
    }
    args
}

fn scan(dir: &Path, silent: &mut Vec<String>, calls: &mut usize) {
    for entry in fs::read_dir(dir).expect("content scripts") {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scan(&path, silent, calls);
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs2") || path.ends_with("engine.rs2") {
            continue;
        }
        // Comments out, line numbers kept.
        let code: String = fs::read_to_string(&path)
            .unwrap()
            .lines()
            .map(|l| format!("{}\n", l.split("//").next().unwrap()))
            .collect();
        for (command, place) in COMMANDS {
            let call = format!("{command}(");
            for (at, _) in code.match_indices(&call) {
                let before = code[..at].strip_suffix('.').unwrap_or(&code[..at]);
                if before
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || "_~$[,".contains(c))
                {
                    continue;
                }
                *calls += 1;
                let args = arguments(&code[at + call.len()..]);
                if args.get(place).is_some_and(|a| a.trim() == "0") {
                    let line = code[..at].matches('\n').count() + 1;
                    silent.push(format!("{}:{line} {command}", path.display()));
                }
            }
        }
    }
}

#[test]
fn no_sound_is_sent_with_no_loops() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647/scripts");
    let (mut silent, mut calls) = (Vec::new(), 0);
    scan(&scripts, &mut silent, &mut calls);
    assert!(calls > 500, "the scan found the sound calls: {calls}");
    silent.sort();
    assert!(
        silent.is_empty(),
        "{} of {calls} sound calls are never heard (loops 0):\n{}",
        silent.len(),
        silent.join("\n")
    );
}
