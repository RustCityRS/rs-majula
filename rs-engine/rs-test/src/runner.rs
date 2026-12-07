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
    Ok(load_owned_engine()?.leak())
}

/// [`load_engine`] for a free-to-play world when `members` is false, as World 1 runs
/// (`--members false`).
pub fn load_world(members: bool) -> anyhow::Result<Engine> {
    Ok(load_owned_world(members)?.leak())
}

pub fn load_engine_cached() -> anyhow::Result<Engine> {
    Ok(load_engine_inner(true, false, true)?.leak())
}

/// [`load_engine`], but the cache is freed with the engine, for test binaries that
/// load one engine per test: leaked, each load kept its whole cache to the end of
/// the run.
pub fn load_owned_engine() -> anyhow::Result<OwnedEngine> {
    load_owned_world(true)
}

/// [`load_owned_engine`] for a free-to-play world when `members` is false, as World 1 runs
/// (`--members false`).
pub fn load_owned_world(members: bool) -> anyhow::Result<OwnedEngine> {
    load_engine_inner(cfg!(debug_assertions), true, members)
}

/// An engine and the cache it borrows, dropped together: the engine first, then
/// the cache. Nothing else keeps a reference into a test engine's cache.
pub struct OwnedEngine {
    engine: std::mem::ManuallyDrop<Engine>,
    cache_ptr: *mut CacheStore,
}

impl OwnedEngine {
    /// The engine, its cache leaked for the rest of the process.
    pub fn leak(self) -> Engine {
        let mut this = std::mem::ManuallyDrop::new(self);
        // SAFETY: `this` is never dropped, so the engine is taken out once.
        unsafe { std::mem::ManuallyDrop::take(&mut this.engine) }
    }
}

impl std::ops::Deref for OwnedEngine {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        &self.engine
    }
}

impl std::ops::DerefMut for OwnedEngine {
    fn deref_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }
}

impl Drop for OwnedEngine {
    fn drop(&mut self) {
        // SAFETY: the engine and everything it owns hold the only references
        // into the cache, and they are gone before the cache is freed. The
        // cache came from `Box::into_raw` in `load_engine_inner`.
        unsafe {
            std::mem::ManuallyDrop::drop(&mut self.engine);
            drop(Box::from_raw(self.cache_ptr));
        }
    }
}

fn load_engine_inner(
    pack_cache: bool,
    compile_tests: bool,
    members: bool,
) -> anyhow::Result<OwnedEngine> {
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
        let scripts = ScriptProvider::from_bytes(&dat, &idx);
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
    Ok(OwnedEngine {
        engine: std::mem::ManuallyDrop::new(engine),
        cache_ptr,
    })
}

/// Loads an engine from the workspace's content and runs `f` on it.
///
/// For tests: the working directory moves to the workspace root first, since
/// the content, pack and cache paths are relative to it, and `f` runs on a
/// thread with room for the engine's map and player arrays.
pub fn on_loaded_engine<R: Send + 'static>(f: impl FnOnce(&mut Engine) -> R + Send + 'static) -> R {
    on_loaded_world(true, f)
}

/// [`on_loaded_engine`] on a members' world, or on a free-to-play one when `members` is false.
///
/// The collision map is the process's, so a test binary keeps to one kind of world: a free
/// world loaded after a members' one in the same process would find the members' areas the
/// members' world allocated still there. A suite's free-world variant is its own binary
/// (`ufoundations_free.rs`, `random_events_free.rs`).
pub fn on_loaded_world<R: Send + 'static>(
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
    // Those statics are shared by every engine in the process, and the
    // initializing pathfind above does not stop two engines touching them at
    // once: CI still poisoned them with two tests of one binary running
    // (equip, doors). Engines take turns. A test that panicked leaves the
    // lock poisoned; the next one carries on.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let shared = std::env::var("RS_TEST_SHARED_ENGINE").is_ok_and(|v| !v.is_empty() && v != "0");
    if !shared {
        return std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let mut engine = load_owned_world(members).expect("load engine");
                f(&mut engine)
            })
            .expect("spawn engine thread")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    }
    // RS_TEST_SHARED_ENGINE=1: one engine for the whole test binary, on one
    // thread, for fast local runs. Loading it is most of a test's time (every
    // script compiled, every map square and npc), and the binary's tests take
    // turns anyway. Each test starts from harness_reset, which empties the
    // world of players and queues but keeps what tests did to npcs and locs
    // (a damaged cow, a felled oak, an emptied stall, an opened coffin), so a
    // test that depends on one fails after another test changed it: CI and
    // the default load a fresh engine per test.
    // A world a test left mid-panic, or one the reset itself cannot clear, is
    // not handed on: the next test gets a freshly loaded engine.
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let job: EngineJob = Box::new(move |engine: &mut OwnedEngine| {
        let reset =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.harness_reset()));
        if reset.is_err() {
            *engine = load_owned_world(members).expect("load engine");
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(engine)));
        if result.is_err() {
            *engine = load_owned_world(members).expect("load engine");
        }
        let _ = done_tx.send(result);
    });
    shared_engine(members)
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

/// A caught panic's message, as `panic!` was given it.
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "a panic with no message".to_string())
}

type EngineJob = Box<dyn FnOnce(&mut OwnedEngine) + Send>;

/// The thread that owns the test binary's engine, started (and the engine
/// loaded, a members' world or not as `members` says) by the first test that
/// asks for it. A binary keeps to one kind of world (see [`on_loaded_world`]).
fn shared_engine(members: bool) -> &'static std::sync::Mutex<std::sync::mpsc::Sender<EngineJob>> {
    static SENDER: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<EngineJob>>> =
        std::sync::OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<EngineJob>();
        std::thread::Builder::new()
            .name("shared-engine".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let mut engine = load_owned_world(members).expect("load engine");
                for job in rx {
                    job(&mut engine);
                }
            })
            .expect("spawn the shared engine thread");
        std::sync::Mutex::new(tx)
    })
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
