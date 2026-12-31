//! No script writes a player's variable without the access it needs.
//!
//! A varp is protected unless its config has `protect=no`: a script may write
//! it, or a varpbit on it, only with protected access to the player
//! (`p_active_player`). An npc's own triggers (death, `ai_queue`, `ai_timer`),
//! soft timers, closing an interface and a side tab's buttons start without it,
//! and the script stops with "requires protected access!" at the write. A
//! quest's fight that ends in the npc's death script then never counts.
//!
//! The compiler already follows that access for the `p_` commands, through
//! procs, labels, delays, `p_finduid` and the npc's hero, but not for a write.
//! So this test compiles a copy of the scripts with `p_stopaction` in front of
//! every write of a protected variable, and reads the compiler's warnings. It
//! also takes its warnings for a player who may not be there at all
//! (`active_player`).
//!
//! `protected_writes_647.known.tsv` lists the places that stay, each with its
//! reason: the script, the line that writes or leads to the write, and why. The
//! test also fails on a row that no longer applies, so the list only shrinks.
//!
//! The compiler reports one fault for each script and pointer. So each listed
//! line it reports is taken out of the copy and the scripts are compiled again,
//! until no more are: a row excuses its one line, not the rest of its script.
//!
//! Not seen:
//! - what a value holds: access kept in a variable (`$access = p_finduid(uid)`)
//!   is not understood and is reported, though it is right;
//! - the target of a `queue`, `timer` or `softtimer`: each is a script of its
//!   own that starts with its trigger's access;
//! - a player who is there but is not the one meant;
//! - that a script which asks with `p_finduid` and is refused does the work
//!   later: only that it does not write.
//!
//! ```text
//! cargo test -p rs-pack --test protected_writes_647
//! ```

#![cfg(since_647)]

use runec::clientscript;
use runec::lexer::Lexer;
use runec::parser::{Expr, Statement};
use runec::token::Kind;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::subscriber::with_default;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt};

const KNOWN: &str = "tests/protected_writes_647.known.tsv";

/// The compiler's messages, in order.
struct Messages(Arc<Mutex<Vec<String>>>);

impl<S: tracing::Subscriber> Layer<S> for Messages {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        struct Message(String);
        impl Visit for Message {
            fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
                if field.name() == "message" {
                    self.0 = format!("{value:?}");
                }
            }
        }
        let mut message = Message(String::new());
        event.record(&mut message);
        self.0.lock().unwrap().push(message.0);
    }
}

/// The copy of the scripts, gone again when the test ends.
struct Copy(PathBuf);

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Which variables only a script with protected access may write.
struct Protected {
    varps: HashMap<String, bool>,
    base: HashMap<String, String>,
}

impl Protected {
    fn read(paths: &[PathBuf]) -> Self {
        let (mut varps, mut base) = (HashMap::new(), HashMap::new());
        for path in paths {
            let bits = path.extension().is_some_and(|e| e == "varpbit");
            if !bits && path.extension().is_none_or(|e| e != "varp") {
                continue;
            }
            let text = fs::read_to_string(path).unwrap();
            let mut section = "";
            for line in text.lines().map(str::trim) {
                if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                    section = name;
                    if !bits {
                        varps.insert(name.to_string(), true);
                    }
                } else if !bits && line == "protect=no" {
                    varps.insert(section.to_string(), false);
                } else if bits && let Some(var) = line.strip_prefix("basevar=") {
                    base.insert(section.to_string(), var.trim().to_string());
                }
            }
        }
        assert!(varps.len() > 1000 && base.len() > 1000);
        Self { varps, base }
    }

    fn holds(&self, name: &str) -> bool {
        let varp = self.base.get(name).map_or(name, String::as_str);
        self.varps.get(varp) == Some(&true)
    }
}

fn targets(expr: &Expr, protected: &Protected) -> usize {
    match expr {
        Expr::GameVar(name, _) => protected.holds(name.trim_start_matches('.')) as usize,
        Expr::MultiAssign(all, _) => all.iter().map(|t| targets(t, protected)).sum(),
        _ => 0,
    }
}

/// Counts the statements that write a protected variable, by the parser.
fn writes(body: &[Statement], protected: &Protected) -> usize {
    let count = |body: &[Statement]| writes(body, protected);
    body.iter()
        .map(|statement| match statement {
            Statement::Assignment { target, .. } => (targets(target, protected) > 0) as usize,
            Statement::If {
                body,
                else_if,
                else_body,
                ..
            } => {
                count(body)
                    + else_if
                        .iter()
                        .map(|(_, body, _)| count(body))
                        .sum::<usize>()
                    + else_body.as_ref().map_or(0, |body| count(body))
            }
            Statement::While { body, .. } => count(body),
            Statement::Switch { cases, default, .. } => {
                cases.iter().map(|case| count(&case.body)).sum::<usize>()
                    + default.as_ref().map_or(0, |body| count(body))
            }
            _ => 0,
        })
        .sum()
}

/// The compiler's tokens of a script file, without comments: where each starts, and its text.
fn tokens<'a>(source: &'a str, path: &PathBuf) -> Vec<(usize, &'a str)> {
    let (tokens, spans, errors) = Lexer::new(source, path).tokenize_spanned();
    assert!(errors.is_empty(), "{}: does not lex", path.display());
    let mut out: Vec<(usize, &str)> = Vec::new();
    let mut kind_before = Kind::EndOfFile;
    for (token, span) in tokens.iter().zip(spans) {
        if matches!(
            token.kind,
            Kind::SingleLineComment | Kind::MultiLineComment | Kind::EndOfFile
        ) {
            continue;
        }
        // `%name`, `$name` and the second player's `.%name` come in pieces: as one.
        if let Some(last) = out.last_mut()
            && last.0 + last.1.len() == span.start
            && (matches!(last.1, "%" | "$" | ".%" | ".$")
                && matches!(kind_before, Kind::GameVar | Kind::LocalVar)
                || last.1 == "." && token.kind == Kind::GameVar)
        {
            last.1 = &source[last.0..span.end];
            kind_before = token.kind;
            continue;
        }
        kind_before = token.kind;
        out.push((span.start, &source[span]));
    }
    out
}

fn is_var(token: &str) -> bool {
    let token = token.strip_prefix('.').unwrap_or(token);
    token.len() > 1 && (token.starts_with('%') || token.starts_with('$'))
}

/// `source` with `p_stopaction` in front of each write of a protected variable, on the same line,
/// and how many there are.
fn mark(source: &str, path: &PathBuf, protected: &Protected) -> (String, usize) {
    let tokens = tokens(source, path);
    let end = |at: usize| tokens[at].0 + tokens[at].1.len();
    let starts = [";", "{", "}", ")", ":", "]", "else"];
    let joins = ["=", ",", "+", "-", "*", "/", "&", "|", "<", ">", "!", "?"];
    let mut inserts = Vec::new();
    let mut count = 0;
    let mut i = 0;
    while i < tokens.len() {
        let first = i;
        i += 1;
        let begins = first == 0
            || starts.contains(&tokens[first - 1].1)
            || source[end(first - 1)..tokens[first].0].contains('\n')
                && !joins.contains(&tokens[first - 1].1)
                && tokens[first - 1].1 != "(";
        if !begins || !is_var(tokens[first].1) {
            continue;
        }
        let mut names = vec![tokens[first].1];
        let mut at = first + 1;
        while at + 1 < tokens.len() && tokens[at].1 == "," && is_var(tokens[at + 1].1) {
            names.push(tokens[at + 1].1);
            at += 2;
        }
        if tokens.get(at).is_none_or(|t| t.1 != "=") {
            continue;
        }
        // The statement ends at its `;`, or without one at the end of a line.
        let mut depth = 0;
        let mut stop = source.len();
        for next in at + 1..tokens.len() {
            let (start, text) = tokens[next];
            let new_line = source[end(next - 1)..start].contains('\n');
            if depth == 0
                && new_line
                && !joins.contains(&tokens[next - 1].1)
                && !joins.contains(&text)
            {
                stop = end(next - 1);
                break;
            }
            match text {
                "(" => depth += 1,
                ")" => depth -= 1,
                ";" if depth == 0 => {
                    stop = end(next);
                    break;
                }
                _ => {}
            }
        }
        let written = names.iter().find(|name| {
            let name = name.trim_start_matches('.');
            name.strip_prefix('%')
                .is_some_and(|name| protected.holds(name))
        });
        if let Some(name) = written {
            let dot = if name.starts_with('.') { "." } else { "" };
            // In an `if`, so that what follows is still checked on its own.
            inserts.push((
                tokens[first].0,
                format!("if (1 = 1) {{ {dot}p_stopaction; "),
            ));
            inserts.push((stop, " }".to_string()));
            count += 1;
        }
    }
    let mut marked = source.to_string();
    for (at, text) in inserts.iter().rev() {
        marked.insert_str(*at, text);
    }
    (marked, count)
}

/// A warning about a player: the script and the line's text, and where that line is.
struct Fault {
    key: (String, String),
    file: PathBuf,
    line: usize,
    pointer: String,
}

/// The compiler's warnings about a player.
fn reported(messages: &[String], copy: &Path, scripts: &Path) -> Vec<Fault> {
    let mut out = Vec::new();
    for message in messages {
        let mut lines = message.lines();
        let Some(pointer) = lines
            .find(|line| line.contains("Attempt to access "))
            .and_then(|line| line.split("pointer ").nth(1))
            .and_then(|rest| rest.split_whitespace().next())
            .map(|rest| rest.trim_end_matches('.'))
        else {
            continue;
        };
        if !matches!(
            pointer.trim_start_matches('.'),
            "active_player" | "p_active_player"
        ) {
            continue;
        }
        let place = lines
            .find_map(|line| line.trim().strip_prefix("--> "))
            .unwrap_or_else(|| panic!("no place in {message:?}"));
        let mut parts = place.trim().rsplitn(2, ':');
        let line: usize = parts.next().unwrap().parse().expect(place);
        let file = Path::new(parts.next().expect(place));
        let file = file.strip_prefix(copy).expect(place);
        let source = fs::read_to_string(scripts.join(file)).unwrap();
        let above = source.lines().take(line).collect::<Vec<_>>();
        let header = above
            .iter()
            .rev()
            .find(|line| line.starts_with('['))
            .and_then(|line| line.split_inclusive(']').next())
            .expect(place);
        let key = (header.to_string(), above[line - 1].trim().to_string());
        out.push(Fault {
            key,
            file: file.to_path_buf(),
            line,
            pointer: pointer.to_string(),
        });
    }
    out
}

/// Empties line `line` of `file`; a script's header on it stays.
fn take_out(file: &Path, line: usize) {
    let source = fs::read_to_string(file).unwrap();
    let mut lines: Vec<&str> = source.split('\n').collect();
    let header = lines[line - 1]
        .starts_with('[')
        .then(|| lines[line - 1].split_inclusive(']').next())
        .flatten();
    lines[line - 1] = header.unwrap_or("");
    fs::write(file, lines.join("\n")).unwrap();
}

#[test]
fn every_write_of_a_player_s_variable_has_its_access() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/647");
    let scripts = content.join("scripts");
    let name = format!("protected_writes_647_{}", std::process::id());
    let copy = Copy(std::env::temp_dir().join(name));
    let mut paths = Vec::new();
    files(&scripts, &mut paths);
    let protected = Protected::read(&paths);

    let mut marks = 0;
    for path in &paths {
        let to = copy.0.join(path.strip_prefix(&scripts).unwrap());
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        if path.extension().is_none_or(|e| e != "rs2") {
            fs::copy(path, &to).unwrap();
            continue;
        }
        let source = fs::read_to_string(path).unwrap();
        let (marked, count) = mark(&source, path, &protected);
        let file = clientscript::parse(&source, path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let parsed: usize = file
            .scripts
            .iter()
            .map(|s| writes(&s.body, &protected))
            .sum();
        assert_eq!(count, parsed, "{}: writes marked", path.display());
        assert_eq!(source.lines().count(), marked.lines().count());
        fs::write(&to, marked).unwrap();
        marks += count;
    }
    assert!(marks > 3000, "only {marks} writes marked");

    let known = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(KNOWN)).unwrap();
    let mut listed = BTreeSet::new();
    for row in known
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut cells = row.split('\t');
        let (script, line) = (cells.next().unwrap(), cells.next().unwrap_or(""));
        let reason = cells.next().unwrap_or("").trim();
        assert!(!reason.is_empty(), "{KNOWN}: {script} has no reason");
        listed.insert((script.to_string(), line.to_string()));
    }

    // The one line each row excuses, and the faults no row does.
    let mut excused: BTreeMap<(String, String), (PathBuf, usize)> = BTreeMap::new();
    let mut new = BTreeSet::new();
    loop {
        let messages = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry().with(Messages(messages.clone()));
        with_default(subscriber, || {
            runec::compile_memory(&copy.0, Some(&content.join("pack")), false)
                .expect("the marked copy compiles")
        });
        let found = reported(&messages.lock().unwrap(), &copy.0, &scripts);
        // The checker is heard at all: the listed rows stay (see the list).
        assert!(
            !found.is_empty() || !excused.is_empty(),
            "the compiler reported nothing"
        );
        let mut out = BTreeSet::new();
        for fault in found {
            let at = (fault.file, fault.line);
            let row = listed.contains(&fault.key)
                && *excused.entry(fault.key.clone()).or_insert(at.clone()) == at;
            if row {
                out.insert(at);
            } else {
                let ((script, line), pointer) = (fault.key, fault.pointer);
                let (file, number) = (at.0.display(), at.1);
                new.insert(format!("{script} {file}:{number} ({pointer})\n    {line}"));
            }
        }
        // An empty line is not reported, so this ends.
        let mut taken = false;
        for (file, line) in out {
            let file = copy.0.join(file);
            let before = fs::read_to_string(&file).unwrap();
            take_out(&file, line);
            taken |= fs::read_to_string(&file).unwrap() != before;
        }
        if !taken {
            break;
        }
    }
    let new: Vec<String> = new.into_iter().collect();
    assert!(
        new.is_empty(),
        "{} places write a player's protected variable, or use a protected command, without \
         access, or act on a player who may not be there. The script stops there. Take access \
         with p_finduid(uid), or queue() the rest on the player:\n  {}",
        new.len(),
        new.join("\n  ")
    );
    let fixed: Vec<_> = listed
        .iter()
        .filter(|key| !excused.contains_key(*key))
        .collect();
    assert!(
        fixed.is_empty(),
        "these rows no longer apply; remove them from {KNOWN}: {fixed:?}"
    );
}
