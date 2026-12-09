//! Loads one engine for the whole run and drives each test label through it.

use rs_engine::{Engine, TickStats};
use rs_pack::cache::CacheStore;
use rs_pack::cache::script::ScriptProvider;
use rs_vm::ops::test::{self, AssertionResult};
use rs_vm::state::ScriptState;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tracing::info;

/// A test that has not finished after this many ticks has hung.
const MAX_TICKS: u32 = 1000;

/// The outcome of one test label.
#[derive(Debug)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub duration: Duration,
    pub assertions: Vec<AssertionResult>,
    pub error: Option<String>,
}

/// The revision's content directory, e.g. `content/647`.
pub fn content_dir() -> PathBuf {
    PathBuf::from(rs_pack::CONTENT_DIR)
}

/// Packs the content, compiles its scripts *with* their `#testscript`
/// sections, and starts an engine on the result with the test commands
/// registered.
///
/// Paths are relative to the workspace root, as they are for the server.
pub fn load_engine() -> anyhow::Result<Engine> {
    load_engine_inner(cfg!(debug_assertions), true, true)
}

/// [`load_engine`] for a free-to-play world when `members` is false, as World 1 runs
/// (`--members false`).
pub fn load_world(members: bool) -> anyhow::Result<Engine> {
    load_engine_inner(cfg!(debug_assertions), true, members)
}

pub fn load_engine_cached() -> anyhow::Result<Engine> {
    load_engine_inner(true, false, true)
}

fn load_engine_inner(
    pack_cache: bool,
    compile_tests: bool,
    members: bool,
) -> anyhow::Result<Engine> {
    // A slow script's debug warning would land in the tests' chat.
    rs_vm::vm::set_cpu_time_warnings(false);
    let content = content_dir();
    let pack = PathBuf::from(rs_pack::PACK_DIR);

    let rs_pack::startup::PackResult {
        store,
        layout,
        scripts,
        ..
    } = rs_pack::pack_all(
        &content,
        &pack,
        pack_cache.then_some(Path::new(rs_pack::PACK_CACHE_DIR)),
        false,
        true,
    )?;

    rs_pack::cache::map::XteaKeyStore::load(&content.join("keys.json"))?.install_global();
    let cache_ptr = Box::into_raw(store);
    // The engine and every script borrow the cache for the process lifetime,
    // exactly as the server's does.
    let cache: &'static CacheStore = unsafe { &*cache_ptr };

    let scripts = if compile_tests {
        let (dat, idx) =
            runec::compile_memory_with_tests(&content.join("scripts"), Some(&pack), false, true)
                .map_err(|e| anyhow::anyhow!("compile with tests: {e}"))?;
        let scripts = ScriptProvider::from_bytes(&dat, &idx).with_component_keys(&pack);
        info!("compiled {} scripts with tests", scripts.count());
        scripts
    } else {
        scripts
    };

    let (_login_tx, login_rx) = mpsc::unbounded_channel();
    let (stats_tx, _stats_rx) = watch::channel(TickStats::default());
    let (reload_tx, _reload_rx) = mpsc::unbounded_channel();
    let (_ether_tx, ether_rx) = mpsc::unbounded_channel();
    let (_db_tx, db_rx) = mpsc::unbounded_channel();
    let (mut engine, _clock) = Engine::new(
        members, 1, false, login_rx, scripts, cache, cache_ptr, layout, stats_tx, reload_tx, 10,
        None, ether_rx, None, db_rx,
    );
    engine.harness_enable_tests();
    // RS_TEST_SEED starts the engine's random elsewhere, to check a test leans on no one roll.
    if let Some(seed) = std::env::var("RS_TEST_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
    {
        engine.random = rs_util::random::JavaRandom::new(seed);
    }
    Ok(engine)
}

/// Loads an engine from the workspace's content and runs `f` on it.
///
/// For tests: the working directory moves to the workspace root first, since
/// the content, pack and cache paths are relative to it, and `f` runs on a
/// thread with room for the engine's map and player arrays.
pub fn on_loaded_engine<R: EngineOutput>(f: impl FnOnce(&mut Engine) -> R + Send + 'static) -> R {
    on_loaded_world(true, f)
}

/// What a test's engine closure may hand back: a forked test passes it back
/// to the test as bytes.
pub trait EngineOutput: Send + 'static {
    fn encode(&self) -> Vec<u8>;
    fn decode(bytes: &[u8]) -> Self;
}

impl EngineOutput for () {
    fn encode(&self) -> Vec<u8> {
        Vec::new()
    }

    fn decode(_: &[u8]) -> Self {}
}

impl EngineOutput for bool {
    fn encode(&self) -> Vec<u8> {
        vec![u8::from(*self)]
    }

    fn decode(bytes: &[u8]) -> Self {
        bytes.first() == Some(&1)
    }
}

/// How each test gets its world, from `RS_TEST_ENGINE`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EngineMode {
    /// One world loaded per test binary and never run; each test runs in a
    /// forked copy of it, so it starts from the world exactly as loaded, as
    /// `Fresh` does, without loading it again. The default on unix.
    Fork,
    /// A world loaded for each test. The default elsewhere, and the way to run
    /// a test under a debugger.
    Fresh,
    /// One world for the whole binary, each test after the first starting from
    /// `harness_reset`, which keeps what earlier tests did to npcs and locs.
    Shared,
}

fn engine_mode() -> EngineMode {
    if std::env::var("RS_TEST_SHARED_ENGINE").is_ok_and(|v| !v.is_empty() && v != "0") {
        return EngineMode::Shared;
    }
    match std::env::var("RS_TEST_ENGINE").as_deref() {
        Ok("fresh") => EngineMode::Fresh,
        Ok("shared") => EngineMode::Shared,
        Ok("fork") => EngineMode::Fork,
        Ok(other) if !other.is_empty() => {
            panic!("RS_TEST_ENGINE={other}: expected fork, fresh or shared")
        }
        _ if cfg!(unix) => EngineMode::Fork,
        _ => EngineMode::Fresh,
    }
}

/// [`on_loaded_engine`] on a members' world, or on a free-to-play one when `members` is false.
///
/// The collision map is the process's, so a test binary keeps to one kind of world: a free
/// world loaded after a members' one in the same process would find the members' areas the
/// members' world allocated still there. So tests/members/ and tests/free/ are two
/// binaries, and a suite that runs on both worlds is a module of each.
pub fn on_loaded_world<R: EngineOutput>(
    members: bool,
    f: impl FnOnce(&mut Engine) -> R + Send + 'static,
) -> R {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("workspace root");
    // rs-pathfinder's collision map and pathfinder are process statics whose
    // first mutable touch is unsynchronized (once_cell `Lazy::force_mut`): two
    // tests loading engines at once raced it, and the loser panicked "Lazy
    // instance has previously been poisoned". One pathfind here, once, before
    // any engine loads, initializes both.
    static PATHFINDER: std::sync::Once = std::sync::Once::new();
    PATHFINDER.call_once(|| {
        rsmod::find_route(
            0,
            0,
            0,
            0,
            0,
            1,
            1,
            1,
            0,
            -1,
            false,
            0,
            1,
            CollisionType::Normal,
            false,
        );
    });
    let mode = engine_mode();
    #[cfg(unix)]
    if mode == EngineMode::Fork {
        return fork::run(members, f);
    }
    // Those statics are shared by every engine in the process, and the
    // initializing pathfind above does not stop two engines touching them at
    // once: CI still poisoned them with two tests of one binary running
    // (equip, doors). Engines take turns. A test that panicked leaves the
    // lock poisoned; the next one carries on.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if mode != EngineMode::Shared {
        return std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let mut engine = load_world(members).expect("load engine");
                f(&mut engine)
            })
            .expect("spawn engine thread")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    }
    // RS_TEST_ENGINE=shared: one engine for the whole test binary, on one
    // thread. Each test starts from harness_reset, which empties the world of
    // players and queues but keeps what tests did to npcs and locs (a damaged
    // cow, a felled oak, an emptied stall, an opened coffin), so a test that
    // depends on one fails after another test changed it.
    // A world a test left mid-panic, or one the reset itself cannot clear, is
    // not handed on: the next test gets a freshly loaded engine.
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let job: EngineJob = Box::new(move |engine: &mut Engine| {
        let reset =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.harness_reset()));
        if reset.is_err() {
            *engine = load_world(members).expect("load engine");
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(engine)));
        if result.is_err() {
            *engine = load_world(members).expect("load engine");
        }
        let _ = done_tx.send(result);
    });
    engine_thread(members)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .send(job)
        .expect("the shared engine thread is running");
    match done_rx.recv() {
        Ok(Ok(result)) => result,
        // Re-raised with its message: the engine thread's own panic output
        // went to whichever test started that thread.
        Ok(Err(panic)) => panic!("{}", panic_message(&*panic)),
        Err(_) => panic!("the shared engine thread stopped"),
    }
}

/// Takes a test binary's turn lock, which its tests hold because they share
/// rs-pathfinder's process-static collision map. A forked test has the map of
/// its own process, so under `RS_TEST_ENGINE=fork` no turn is taken and the
/// binary's tests run side by side.
pub fn take_turn(
    turn: &'static std::sync::Mutex<()>,
) -> Option<std::sync::MutexGuard<'static, ()>> {
    (engine_mode() != EngineMode::Fork || cfg!(not(unix)))
        .then(|| turn.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

/// A caught panic's message, as `panic!` was given it.
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "a panic with no message".to_string())
}

type EngineJob = Box<dyn FnOnce(&mut Engine) + Send>;

/// The thread that owns the test binary's engine, started (and the engine
/// loaded, a members' world or not as `members` says) by the first test that
/// asks for it. A binary keeps to one kind of world (see [`on_loaded_world`]).
fn engine_thread(members: bool) -> &'static std::sync::Mutex<std::sync::mpsc::Sender<EngineJob>> {
    static SENDER: std::sync::OnceLock<(
        bool,
        std::sync::Mutex<std::sync::mpsc::Sender<EngineJob>>,
    )> = std::sync::OnceLock::new();
    let (loaded, sender) = SENDER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<EngineJob>();
        std::thread::Builder::new()
            .name("engine".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let mut engine = load_world(members).expect("load engine");
                for job in rx {
                    job(&mut engine);
                }
            })
            .expect("spawn the engine thread");
        (members, std::sync::Mutex::new(tx))
    });
    assert_eq!(
        *loaded, members,
        "a test binary keeps to one kind of world (members or free); see on_loaded_world"
    );
    sender
}

/// `RS_TEST_ENGINE=fork`: the engine thread holds the world as loaded and runs
/// no test on it. For each test it forks; the child, a copy-on-write copy of
/// the process with only the engine thread in it, runs the test on its copy of
/// the world and exits, and the world the next test is forked from is the one
/// loaded. Children run side by side, one per test thread.
#[cfg(unix)]
mod fork {
    use super::{EngineJob, EngineOutput, engine_thread, panic_message};
    use rs_engine::Engine;
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::fd::AsRawFd;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A child that ran its test to the end, panic or not, writes this first.
    const PASSED: u8 = 0;
    const PANICKED: u8 = 1;

    /// An unlinked file in the temp directory: the child writes to it, and the
    /// parent reads it once the child has exited.
    fn scratch() -> File {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "rs-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("create a scratch file for a forked test");
        let _ = std::fs::remove_file(&path);
        file
    }

    pub(super) fn run<R: EngineOutput>(
        members: bool,
        f: impl FnOnce(&mut Engine) -> R + Send + 'static,
    ) -> R {
        let mut output = scratch();
        let mut result = scratch();
        let (child_output, child_result) = (
            output.try_clone().expect("share the output file"),
            result.try_clone().expect("share the result file"),
        );
        let (pid_tx, pid_rx) = std::sync::mpsc::channel();
        let job: EngineJob = Box::new(move |engine: &mut Engine| {
            // Another thread holding stdout or stderr's lock at the fork
            // would leave it held for good in the child. Take both first.
            let out = std::io::stdout();
            let err = std::io::stderr();
            let out_lock = out.lock();
            let err_lock = err.lock();
            let _ = out.lock().flush();
            // SAFETY: the child runs only this thread's code to its end and
            // leaves by `_exit`: no other thread's locks are needed but the
            // two taken above, and no atexit handler or destructor of the
            // parent's runs twice.
            let pid = unsafe { libc::fork() };
            if pid == 0 {
                drop((out_lock, err_lock));
                child(engine, f, &child_output, child_result);
            }
            drop((out_lock, err_lock));
            let _ = pid_tx.send(pid);
        });
        engine_thread(members)
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .send(job)
            .expect("the engine thread is running");
        let pid = pid_rx.recv().expect("the engine thread forked");
        assert!(pid > 0, "fork: {}", std::io::Error::last_os_error());
        let mut status = 0;
        // SAFETY: waits on this test's own child.
        while unsafe { libc::waitpid(pid, &mut status, 0) } < 0 {
            let error = std::io::Error::last_os_error();
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::Interrupted,
                "waitpid: {error}"
            );
        }
        // What the child printed goes through this thread, so the harness
        // shows it with this test as it shows a test's own output.
        let mut printed = Vec::new();
        output.seek(SeekFrom::Start(0)).expect("rewind the output");
        output.read_to_end(&mut printed).expect("read the output");
        print!("{}", String::from_utf8_lossy(&printed));
        let mut bytes = Vec::new();
        result.seek(SeekFrom::Start(0)).expect("rewind the result");
        result.read_to_end(&mut bytes).expect("read the result");
        match bytes.split_first() {
            Some((&PASSED, rest)) => R::decode(rest),
            Some((&PANICKED, message)) => panic!("{}", String::from_utf8_lossy(message)),
            _ if libc::WIFSIGNALED(status) => panic!(
                "the test's process was killed by signal {}",
                libc::WTERMSIG(status)
            ),
            _ => panic!(
                "the test's process exited ({}) without a result",
                libc::WEXITSTATUS(status)
            ),
        }
    }

    fn child<R: EngineOutput>(
        engine: &mut Engine,
        f: impl FnOnce(&mut Engine) -> R,
        output: &File,
        mut result: File,
    ) -> ! {
        // SAFETY: points this process's stdout and stderr at the output file.
        unsafe {
            libc::dup2(output.as_raw_fd(), 1);
            libc::dup2(output.as_raw_fd(), 2);
        }
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(engine)));
        let mut bytes = Vec::new();
        match outcome {
            Ok(value) => {
                bytes.push(PASSED);
                bytes.extend(value.encode());
            }
            Err(panic) => {
                bytes.push(PANICKED);
                bytes.extend(panic_message(&*panic).into_bytes());
            }
        }
        let _ = result.write_all(&bytes);
        let _ = std::io::stdout().flush();
        // SAFETY: leaves without running the parent's exit handlers.
        unsafe { libc::_exit(0) }
    }
}

/// Every test label under `scripts_dir`, sorted, optionally narrowed to
/// those whose name contains `filter`.
///
/// A test label is a `[label,...]` header below the file's `#testscript`
/// line; labels above it are production code.
pub fn discover_labels(scripts_dir: &Path, filter: Option<&str>) -> Vec<String> {
    let files = runec::sources::script_files(scripts_dir, "rs2").unwrap_or_default();
    let mut labels = Vec::new();
    for path in files {
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let start = if source.starts_with("#testscript") {
            0
        } else if let Some(pos) = source.find("\n#testscript") {
            pos
        } else {
            continue;
        };
        for line in source[start..].lines() {
            let Some(rest) = line.trim().strip_prefix("[label,") else {
                continue;
            };
            let Some(end) = rest.find(']') else {
                continue;
            };
            let name = &rest[..end];
            if filter.is_none_or(|f| name.contains(f)) {
                labels.push(name.to_string());
            }
        }
    }
    labels.sort();
    labels
}

/// Runs one test label on a freshly reset world.
///
/// The label enters the world queue with no delay, as a scheduled world
/// script does, and the engine ticks until it finishes. So `test_tick`,
/// `wait_for` and any `p_delay` a trigger takes see production timing.
///
/// A test fails when an assertion fails, when it runs no assertions at all
/// (that is almost always a script that errored out before reaching them),
/// or when it is still running after [`MAX_TICKS`]. `expect_fail` inverts
/// the assertion verdict but not the other two.
pub fn run_label(engine: &mut Engine, name: &str) -> TestResult {
    let start = Instant::now();
    let fail = |error: String| TestResult {
        name: name.to_string(),
        passed: false,
        duration: start.elapsed(),
        assertions: test::take_results(),
        error: Some(error),
    };

    engine.harness_reset();
    test::clear();

    let Some(script) = engine
        .scripts
        .get_by_name(&format!("[label,{name}]"))
        .cloned()
    else {
        return fail(format!("label {name} is not in the compiled scripts"));
    };
    let label = script.id;
    engine.enqueue_world_script(ScriptState::init(script, None, None, None), 0);

    // Until the label itself is off the world queue: content queues world scripts of its
    // own (an npc's timer that takes a `world_delay`), and those never run dry.
    let mut ticks = 0;
    while engine
        .world_queue
        .iter()
        .any(|queued| queued.root_script_id == label)
    {
        if ticks >= MAX_TICKS {
            return fail(format!("still running after {MAX_TICKS} ticks"));
        }
        if engine.cycle() == rs_engine::CycleResult::Fatal {
            return fail("an engine phase panicked".into());
        }
        ticks += 1;
    }

    let assertions = test::take_results();
    let failed = assertions.iter().any(|a| !a.passed);
    let error = assertions
        .is_empty()
        .then(|| "ran no assertions; the script likely errored before reaching them".to_string());
    let passed = error.is_none() && failed == test::is_expect_fail();
    TestResult {
        name: name.to_string(),
        passed,
        duration: start.elapsed(),
        assertions,
        error,
    }
}

/// Prints one line per test, the failing assertions under each failure, and
/// a summary. Returns whether every test passed.
pub fn report(results: &[TestResult]) -> bool {
    let mut failed = 0;
    for r in results {
        if r.passed {
            println!("  PASS  {} ({:?})", r.name, r.duration);
            continue;
        }
        failed += 1;
        println!("  FAIL  {} ({:?})", r.name, r.duration);
        if let Some(e) = &r.error {
            println!("        {e}");
        }
        for a in r.assertions.iter().filter(|a| !a.passed) {
            println!("        pc {}: {}", a.pc, a.message);
        }
    }
    println!(
        "\n{} passed, {failed} failed, {} total",
        results.len() - failed,
        results.len()
    );
    failed == 0
}
