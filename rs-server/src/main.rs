use crate::tui::log_layer::{self, LogBuffer, TuiLogLayer};
#[cfg(since_647)]
use anyhow::Error;
use anyhow::{Context, Result, anyhow, bail};
use clap::{ArgAction, Parser, Subcommand, ValueEnum, value_parser};
use futures_util::SinkExt;
use futures_util::StreamExt;
use mpsc::{UnboundedReceiver, unbounded_channel};
#[cfg(debug_assertions)]
use notify::{RecursiveMode, Watcher, recommended_watcher};
#[cfg(since_647)]
use rand::random;
use rs_crypto::rsa::{RsaKey, load_rsa_key};
use rs_db::{Db, DbConfig, LoginDevice, require_secret};
#[cfg(since_647)]
use rs_db::{Passwords, WorldEndpoint};
#[cfg(since_647)]
use rs_engine::prepare_schema;
#[cfg(since_647)]
use rs_engine::social::lobby_world;
use rs_engine::watch::QUEUE;
use rs_engine::{
    CycleResult, DbClientConfig, DbRequest, DbResponse, Engine, EtherInbound, EtherOutbound,
    EtherRegistration, LoginRequest, MAX_PLAYING_PER_IP, TickStats, db_client_task,
    ether_client_task, init_collision, replay_task, with_engine,
};
#[cfg(before_647)]
use rs_lobby as _;
#[cfg(since_647)]
use rs_lobby::{LobbyConfig, LobbyEngine};
use rs_pack::cache::CacheStore;
#[cfg(since_530)]
use rs_pack::cache::map::XteaKeyStore;
use rs_pack::cache::script::ScriptProvider;
#[cfg(since_647)]
use rs_pack::startup::LobbyAssets;
#[cfg(since_530)]
use rs_pack::startup::{InterfaceLayout, PackResult};
use rs_pack::{CONTENT_DIR, PACK_CACHE_DIR, PACK_DIR, pack_all};
#[cfg(since_530)]
use rs_protocol::js5::Js5Cache;
#[cfg(all(since_530, before_647))]
use rs_protocol::world_list::WorldEntry;
use rs_util::net::limit_address;
use rs_util::os::{disable_huge_pages, raise_open_files, raise_thread_priority, shutdown_signal};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, IsTerminal};
use std::mem::{replace, take};
use std::net::{IpAddr, SocketAddr};
use std::path::{self, Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::thread::{self, Builder as ThreadBuilder};
#[cfg(debug_assertions)]
use std::time::Instant;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::runtime::Builder as RuntimeBuilder;
use tokio::signal::ctrl_c;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::{JoinHandle, spawn_blocking, yield_now};
use tokio::time::{self, Duration, Instant as TokioInstant, Interval, sleep};
use tokio::{select, spawn};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tracing::{Level, debug, error, info, warn};
use tracing_subscriber::fmt::{self, MakeWriter};
use tracing_subscriber::prelude::__tracing_subscriber_SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};
use watch::{Receiver, Sender, channel};

use crossterm::execute;
use crossterm::terminal::{LeaveAlternateScreen, disable_raw_mode};
use libmimalloc_sys::mi_option_t;
use mimalloc::MiMalloc;
use std::ffi::c_long;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use time::MissedTickBehavior;

mod admin;
mod device;
mod http;
#[cfg(before_530)]
mod jaggrab;
mod metrics;
mod recovery;
mod socket;
pub mod tui;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn release_freed_memory() {
    unsafe { libmimalloc_sys::mi_collect(true) };
}

/// mimalloc's `mi_option_purge_delay`; libmimalloc-sys has no constant for it.
const PURGE_DELAY: mi_option_t = 15;

/// Makes mimalloc give freed pages back to the OS at once, for the boot. The
/// pack and the map load free hundreds of MB, and with the usual delay about
/// 10 MB of it is never given back. Returns the delay to restore.
fn purge_freed_at_once() -> c_long {
    let delay = unsafe { libmimalloc_sys::mi_option_get(PURGE_DELAY) };
    unsafe { libmimalloc_sys::mi_option_set(PURGE_DELAY, 0) };
    delay
}

/// Puts the delay back once booted, so the churn of every tick isn't
/// decommitted and committed again.
fn restore_purge_delay(delay: c_long) {
    unsafe { libmimalloc_sys::mi_option_set(PURGE_DELAY, delay) };
}

/// Game connections (TCP or WebSocket, lobby ones included) one address may
/// hold at once, unless `--max-connections-per-ip` says otherwise: twice the
/// playing sessions it may hold, so a reconnect's old and new socket can
/// briefly coexist per playing session. That is 4 in debug builds and 2 in
/// release by default.
const CONNECTIONS_PER_PLAYING: usize = 2;

const MAX_GAME_CONNECTIONS: usize = 8192;

/// Cache downloads (JS5) are limited apart from logins: a fresh client's
/// downloads run for minutes, and mustn't turn its own login away.
#[cfg(debug_assertions)]
const MAX_JS5_PER_IP: usize = 8;
#[cfg(not(debug_assertions))]
const MAX_JS5_PER_IP: usize = 4;
/// JS5 connections an address in `--trusted-ips` may hold: room for a
/// play-test machine's web clients, each of which keeps its own open.
const MAX_JS5_PER_TRUSTED_IP: usize = 16;
const MAX_JS5_CONNECTIONS: usize = 8192;

const MAX_HTTP_PER_IP: usize = 16;
const MAX_HTTP_CONNECTIONS: usize = 8192;
/// Where each process keeps the JS5 groups it serves.
#[cfg(since_530)]
const JS5_DIR: &str = "data/js5";

const MAX_JAGGRAB_PER_IP: usize = 8;
const MAX_JAGGRAB_CONNECTIONS: usize = 2048;

struct GuardCounts {
    per_ip: HashMap<IpAddr, usize>,
    total: usize,
    served: u64,
}

#[derive(Clone)]
pub struct ConnectionGuard {
    counts: Arc<Mutex<GuardCounts>>,
    max_per_ip: usize,
    max_total: usize,
    /// Addresses (by [`limit_address`]) held to `max_per_trusted_ip` instead.
    trusted: Arc<HashSet<IpAddr>>,
    max_per_trusted_ip: usize,
}

#[derive(Clone)]
pub struct ConnectionGuards {
    pub game: ConnectionGuard,
    pub js5: ConnectionGuard,
    pub http: ConnectionGuard,
    pub jaggrab: ConnectionGuard,
}

impl ConnectionGuards {
    /// The guards, letting one address hold `game_per_ip` game connections; the
    /// `trusted` addresses may hold [`MAX_JS5_PER_TRUSTED_IP`] cache connections each.
    fn new(game_per_ip: usize, trusted: &[IpAddr]) -> Self {
        if !trusted.is_empty() {
            info!(
                "Cache connections per address: {MAX_JS5_PER_IP}, {MAX_JS5_PER_TRUSTED_IP} for {} trusted",
                trusted.len()
            );
        }
        Self {
            game: ConnectionGuard::new(game_per_ip, MAX_GAME_CONNECTIONS),
            js5: ConnectionGuard::new(MAX_JS5_PER_IP, MAX_JS5_CONNECTIONS)
                .trusting(trusted, MAX_JS5_PER_TRUSTED_IP),
            http: ConnectionGuard::new(MAX_HTTP_PER_IP, MAX_HTTP_CONNECTIONS),
            jaggrab: ConnectionGuard::new(MAX_JAGGRAB_PER_IP, MAX_JAGGRAB_CONNECTIONS),
        }
    }
}

impl ConnectionGuard {
    fn new(max_per_ip: usize, max_total: usize) -> Self {
        Self {
            counts: Arc::new(Mutex::new(GuardCounts {
                per_ip: HashMap::new(),
                total: 0,
                served: 0,
            })),
            max_per_ip,
            max_total,
            trusted: Arc::default(),
            max_per_trusted_ip: max_per_ip,
        }
    }

    /// Lets each of `ips` (an IPv6 one with the rest of its /64) hold
    /// `max_per_ip` connections instead.
    fn trusting(mut self, ips: &[IpAddr], max_per_ip: usize) -> Self {
        self.trusted = Arc::new(ips.iter().map(|&ip| limit_address(ip)).collect());
        self.max_per_trusted_ip = max_per_ip;
        self
    }

    fn active(&self) -> usize {
        self.counts.lock().unwrap().total
    }

    fn served(&self) -> u64 {
        self.counts.lock().unwrap().served
    }

    fn try_acquire(&self, ip: IpAddr) -> Option<ConnectionPermit> {
        let ip = limit_address(ip);
        let mut counts = self.counts.lock().unwrap();
        if counts.total >= self.max_total {
            return None;
        }
        let max_per_ip = if self.trusted.contains(&ip) {
            self.max_per_trusted_ip
        } else {
            self.max_per_ip
        };
        let count = counts.per_ip.entry(ip).or_insert(0);
        if *count >= max_per_ip {
            return None;
        }
        *count += 1;
        counts.total += 1;
        counts.served += 1;
        Some(ConnectionPermit {
            ip,
            counts: self.counts.clone(),
        })
    }
}

pub struct ConnectionPermit {
    ip: IpAddr,
    counts: Arc<Mutex<GuardCounts>>,
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        let mut counts = self.counts.lock().unwrap();
        counts.total -= 1;
        let count = counts.per_ip.get_mut(&self.ip).unwrap();
        *count -= 1;
        if *count == 0 {
            counts.per_ip.remove(&self.ip);
        }
    }
}

struct ShutdownGuard;

impl Drop for ShutdownGuard {
    fn drop(&mut self) {
        restore_terminal_and_sidecar();
    }
}

static SIDECAR_PID: AtomicU32 = AtomicU32::new(0);

fn restore_terminal_and_sidecar() {
    shutdown_sidecar();
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen);
}

fn graceful_exit(code: i32) -> ! {
    restore_terminal_and_sidecar();
    process::exit(code);
}

/// Secrets read at startup. Each comes from its flag or environment variable;
/// only debug builds fall back to the local development values.
struct Secrets {
    db_pass: String,
    pepper: String,
    cookie: String,
    admin: String,
}

impl Secrets {
    fn resolve(args: &Args, lobby: bool) -> Result<Self> {
        Ok(Self {
            db_pass: db_pass(args)?,
            pepper: require_secret(args.pepper.clone(), "RS_PEPPER", "localhost")
                .map_err(|e| anyhow!(e))?,
            cookie: require_secret(args.cookie.clone(), "RS_COOKIE", "rs_secret")
                .map_err(|e| anyhow!(e))?,
            admin: if lobby {
                String::new()
            } else {
                require_secret(args.admin_secret.clone(), "RS_ADMIN_SECRET", "rs_admin")
                    .map_err(|e| anyhow!(e))?
            },
        })
    }
}

fn db_pass(args: &Args) -> Result<String> {
    require_secret(args.db_pass.clone(), "RS_DB_PASS", "password").map_err(|e| anyhow!(e))
}

fn db_config(args: &Args, pass: String) -> DbConfig {
    DbConfig {
        host: args.db_host.clone(),
        port: args.db_port,
        name: args.db_name.clone(),
        user: args.db_user.clone(),
        pass,
    }
}

/// How to launch the ether sidecar, and the environment its
/// `config/runtime.exs` reads.
#[derive(Clone)]
struct EtherEnv {
    release: Option<PathBuf>,
    node_host: String,
    cluster: String,
    auto_migrate: bool,
    db: DbConfig,
}

#[cfg(windows)]
const RELEASE_SCRIPT: &str = "rs_ether.bat";
#[cfg(not(windows))]
const RELEASE_SCRIPT: &str = "rs_ether";

impl EtherEnv {
    fn new(args: &Args, db: DbConfig) -> Result<Self> {
        let release = match &args.ether_release {
            Some(root) => {
                let root = path::absolute(root)?;
                let script = root.join("bin").join(RELEASE_SCRIPT);
                if !script.is_file() {
                    bail!("--ether-release: {} not found", script.display());
                }
                Some(root)
            }
            None => None,
        };
        Ok(Self {
            release,
            node_host: args.node_host.clone(),
            cluster: args.cluster.clone(),
            auto_migrate: args.auto_migrate,
            db,
        })
    }

    /// `mix <args>` in rs-ether/, for running ether from source.
    fn mix(&self, args: &[&str]) -> Command {
        let mut cmd = elixir_tool("mix");
        cmd.args(args).current_dir("rs-ether");
        self.with_env(cmd)
    }

    /// `bin/rs_ether <args>` from the built release.
    fn release(&self, root: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(root.join("bin").join(RELEASE_SCRIPT));
        cmd.args(args);
        self.with_env(cmd)
    }

    fn with_env(&self, mut cmd: Command) -> Command {
        cmd.env("RS_NODE_HOST", &self.node_host)
            .env("RS_CLUSTER_HOSTS", &self.cluster)
            .env(
                "RS_AUTO_MIGRATE",
                if self.auto_migrate { "true" } else { "false" },
            )
            .env("RS_DB_HOST", &self.db.host)
            .env("RS_DB_PORT", self.db.port.to_string())
            .env("RS_DB_NAME", &self.db.name)
            .env("RS_DB_USER", &self.db.user)
            .env("RS_DB_PASS", &self.db.pass)
            .stdin(Stdio::null());
        cmd
    }

    /// The command that runs this world's ether node until it's killed.
    fn run(
        &self,
        node_id: u8,
        lobby: bool,
        ether_port: u16,
        node_name: &str,
        cookie: &str,
    ) -> Command {
        let mut cmd = match &self.release {
            Some(root) => {
                let mut cmd = self.release(root, &["start"]);
                cmd.env("RELEASE_DISTRIBUTION", "name")
                    .env("RELEASE_NODE", node_name)
                    .env("RELEASE_COOKIE", cookie);
                cmd
            }
            None => {
                let mut cmd = elixir_tool("elixir");
                cmd.args(["--name", node_name, "--cookie", cookie])
                    .args(["-S", "mix", "run", "--no-halt"])
                    .current_dir("rs-ether");
                self.with_env(cmd)
            }
        };
        cmd.env("RS_LOBBY", lobby.to_string())
            .env("RS_NODE_ID", node_id.to_string())
            .env("RS_ETHER_PORT", ether_port.to_string());
        cmd
    }

    /// The command that applies ether's pending Ecto migrations and exits.
    fn migrate(&self) -> Command {
        match &self.release {
            Some(root) => self.release(root, &["eval", "RsEther.Release.migrate()"]),
            None => self.mix(&["ecto.migrate"]),
        }
    }
}

/// A command for one of Elixir's tool scripts. On Windows those are `.bat`
/// wrappers, which only resolve through `cmd`.
fn elixir_tool(program: &str) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/c", program]);
        cmd
    }
    #[cfg(not(windows))]
    {
        Command::new(program)
    }
}

/// Server revision, taken from the `REV` build env var (see `.cargo/config.toml`).
pub const REVISION: &str = env!("REV");

/// Command line arguments
#[derive(Parser, Debug)]
#[command(name = "rs-server")]
#[command(about = "RuneScape Private Server")]
struct Args {
    #[arg(long, default_value = "0.0.0.0")]
    host: String,
    #[arg(long)]
    http_port: Option<u16>,
    #[arg(long)]
    tcp_port: Option<u16>,
    #[arg(long)]
    jaggrab_port: Option<u16>,
    #[cfg(before_647)]
    #[arg(long, default_value = ".keys/classic/private.pem")]
    private_key: PathBuf,
    /// Rev-647 signs the JS5 master index over a 65-byte plaintext, which
    /// needs a wider modulus than the 512-bit `.keys/classic/private.pem` — and that
    /// pair is embedded in the committed pre-647 clients, so 647 gets its own
    /// 2048-bit pair (matched by the RSA-patched vanilla 647 client).
    #[cfg(since_647)]
    #[arg(long, default_value = ".keys/js5/private.pem")]
    private_key: PathBuf,
    #[arg(long, default_value_t = true, action = ArgAction::Set)]
    members: bool,
    #[arg(long, default_value = "1")]
    multi_xp: u8,
    #[cfg(before_647)]
    #[arg(long, default_value = "true")]
    client_pathfinder: bool,
    #[cfg(since_647)]
    #[arg(long, default_value = "false")]
    client_pathfinder: bool,
    #[arg(long, action = ArgAction::Set)]
    staff_isolation: Option<bool>,
    #[arg(long, default_value_t = 1, value_parser = value_parser!(u8).range(1..=64),
        help = "Search threads per world; 1 runs on the engine thread")]
    pathfinder_threads: u8,
    #[arg(long, value_parser = value_parser!(u16).range(0..600),
        help = "Align ticks to this millisecond offset within the 600 ms cycle")]
    tick_offset_ms: Option<u16>,
    #[arg(long, default_value = "false")]
    no_tui: bool,
    #[arg(long, default_value = "true", action = ArgAction::Set)]
    verify: bool,
    #[arg(long, default_value_t = cfg!(debug_assertions), action = ArgAction::Set)]
    pack_cache: bool,
    #[arg(long, default_value = "false")]
    jaggrab_only: bool,
    #[arg(long)]
    real_ip_header: Option<String>,
    /// Addresses, comma-separated, that may hold more cache (JS5)
    /// connections than the public limit: a play-test machine running
    /// several web clients. An IPv6 address covers its /64.
    #[arg(long, env = "RS_TRUSTED_IPS", value_delimiter = ',')]
    trusted_ips: Vec<IpAddr>,
    #[arg(long, env = "RS_SITE_ORIGIN")]
    site_origin: Option<String>,
    #[cfg(since_647)]
    #[arg(long, env = "RS_WORLD_ADDRESS", default_value = "127.0.0.1", value_parser = public_host,
        help = "Public host of the world serving the client and cache")]
    world_address: String,
    #[cfg(since_530)]
    #[arg(long, env = "RS_WORLD_LOCATION", default_value = "RuneScape", value_parser = world_list_text,
        help = "Location of this world in the world list")]
    world_location: String,
    #[cfg(since_530)]
    #[arg(long, env = "RS_WORLD_COUNTRY", default_value_t = 225, value_parser = value_parser!(u16).range(0..=32767),
        help = "Client country number for this world's flag in the world list, such as 225 United States, 77 United Kingdom or 38 Canada")]
    world_country: u16,
    #[cfg(since_530)]
    #[arg(long, env = "RS_WORLD_ACTIVITY", value_parser = world_list_text,
        help = "Activity of this world in the world list")]
    world_activity: Option<String>,
    #[cfg(since_647)]
    #[arg(long, env = "RS_LOBBY_ADDRESS", default_value = "127.0.0.1", value_parser = public_host,
        help = "Public host where the client connects to the lobby")]
    lobby_address: String,
    #[cfg(since_647)]
    #[arg(long, env = "RS_LOBBY_ID", default_value_t = 1001, value_parser = value_parser!(u16).range(1..=15535),
        help = "Client lobby number. The lobby listens on 40000 plus this number")]
    lobby_id: u16,
    #[cfg(since_647)]
    #[arg(
        long,
        env = "RS_LOBBY_HTTP",
        default_value = "127.0.0.1:8380",
        help = "The lobby's HTTP listener, where this world forwards the web client's /lobby WebSocket"
    )]
    lobby_http: String,
    #[cfg(since_647)]
    #[arg(long, env = "RS_DIRECT_WORLD_LOGIN", default_value_t = cfg!(debug_assertions), action = ArgAction::Set,
        help = "Permit a fresh world login without a lobby visit")]
    direct_world_login: bool,
    #[cfg(since_647)]
    #[arg(long, env = "RS_LOBBY_CAPACITY", default_value_t = MAX_GAME_CONNECTIONS as u16, value_parser = value_parser!(u16).range(1..=8192))]
    lobby_capacity: u16,
    #[arg(long, default_value = "10")]
    node_id: u8,
    #[arg(long)]
    metrics_port: Option<u16>,
    #[arg(long, default_value = "127.0.0.1")]
    metrics_host: String,
    #[arg(long)]
    admin_port: Option<u16>,
    #[arg(long, default_value = "127.0.0.1")]
    admin_host: String,
    #[arg(long, env = "RS_ADMIN_SECRET", hide_env_values = true)]
    admin_secret: Option<String>,
    #[arg(long, value_enum, default_value_t = LogFormat::Text)]
    log_format: LogFormat,
    #[arg(long)]
    log_file: Option<PathBuf>,
    #[arg(long)]
    no_log_file: bool,
    #[arg(long)]
    ether_port: Option<u16>,
    #[arg(long, env = "RS_DB_HOST", default_value = "localhost")]
    db_host: String,
    #[arg(long, env = "RS_DB_PORT", default_value = "5432")]
    db_port: u16,
    #[arg(long, env = "RS_DB_NAME", default_value = "postgres")]
    db_name: String,
    #[arg(long, env = "RS_DB_USER", default_value = "postgres")]
    db_user: String,
    #[arg(long, env = "RS_DB_PASS", hide_env_values = true)]
    db_pass: Option<String>,
    #[arg(long, env = "RS_PEPPER", hide_env_values = true)]
    pepper: Option<String>,
    #[arg(long, env = "RS_COOKIE", hide_env_values = true)]
    cookie: Option<String>,
    #[arg(long, env = "RS_NODE_HOST", default_value = "127.0.0.1")]
    node_host: String,
    #[arg(long, env = "RS_CLUSTER_HOSTS", default_value = "")]
    cluster: String,
    #[arg(long, env = "RS_ETHER_RELEASE")]
    ether_release: Option<PathBuf>,
    #[arg(long, default_value_t = cfg!(debug_assertions), action = ArgAction::Set)]
    auto_register: bool,
    #[arg(long, default_value_t = cfg!(debug_assertions), action = ArgAction::Set)]
    auto_migrate: bool,
    /// Refuses a login while another account is online from the same
    /// browser. On by default in release builds.
    #[arg(long, env = "RS_BLOCK_MULTILOG", default_value_t = !cfg!(debug_assertions), action = ArgAction::Set)]
    block_multilog: bool,
    #[arg(long, env = "RS_REPLAY_DAYS", default_value_t = 7)]
    replay_days: u32,
    /// Playing sessions (distinct accounts) one address may hold across all
    /// worlds and lobbies. Give every world and lobby of a cluster the same
    /// number. Defaults to 2 in debug builds and 1 in release.
    #[arg(long, env = "RS_MAX_PLAYING_PER_IP", default_value_t = MAX_PLAYING_PER_IP,
        value_parser = value_parser!(u8).range(1..))]
    max_playing_per_ip: u8,
    /// Game connections (TCP or WebSocket, lobby ones included) one address
    /// may hold at once on this server. Defaults to twice
    /// --max-playing-per-ip.
    #[arg(long, env = "RS_MAX_CONNECTIONS_PER_IP",
        value_parser = value_parser!(u16).range(1..=MAX_GAME_CONNECTIONS as i64))]
    max_connections_per_ip: Option<u16>,
    #[command(subcommand)]
    command: Option<Cmd>,
}

impl Args {
    /// The game connections one address may hold: `--max-connections-per-ip`,
    /// else [`CONNECTIONS_PER_PLAYING`] per playing session.
    fn connections_per_ip(&self) -> usize {
        self.max_connections_per_ip.map_or(
            CONNECTIONS_PER_PLAYING * usize::from(self.max_playing_per_ip),
            usize::from,
        )
    }

    /// Logs the per-address limits this server enforces.
    fn log_address_limits(&self) {
        let (playing, connections) = (self.max_playing_per_ip, self.connections_per_ip());
        info!("Per-address limits: {playing} playing, {connections} game connections");
        if connections < usize::from(playing) {
            warn!(
                "--max-connections-per-ip {connections} is below --max-playing-per-ip {playing}, so an address can't connect all the players it may have playing"
            );
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum LogFormat {
    Text,
    Json,
}

/// A log output in `format`; `time` only applies to text (JSON lines always
/// carry a timestamp).
fn fmt_layer<S, W>(
    format: LogFormat,
    writer: W,
    ansi: bool,
    time: bool,
) -> Box<dyn Layer<S> + Send + Sync>
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    let layer = fmt::layer().with_writer(writer);
    match format {
        LogFormat::Text if time => layer.with_ansi(ansi).boxed(),
        LogFormat::Text => layer.with_ansi(ansi).without_time().boxed(),
        LogFormat::Json => layer.json().flatten_event(true).boxed(),
    }
}

#[derive(Subcommand, Debug)]
enum Cmd {
    Migrate,
    /// Run a standalone lobby with its own Ether node.
    #[cfg(since_647)]
    Lobby,
}

/// Held for writing while a debug reload replaces the cache in place, and
/// for reading by the network tasks, so none of them sees it half-replaced.
static CACHE_SWAP: RwLock<()> = RwLock::new(());

/// The cache the network tasks serve from. A debug reload replaces it in
/// place, so nothing borrowed from it may outlive a [`read`](Self::read).
#[derive(Clone, Copy)]
#[cfg(before_647)]
pub struct SharedCache(&'static CacheStore);

#[cfg(before_647)]
impl SharedCache {
    pub fn read<R>(self, f: impl FnOnce(&CacheStore) -> R) -> R {
        let _swap = CACHE_SWAP.read().unwrap_or_else(PoisonError::into_inner);
        f(self.0)
    }
}

#[cfg(since_530)]
#[derive(Clone)]
enum Js5Service {
    World(Arc<RwLock<Js5Cache>>),
    #[cfg(since_647)]
    Lobby(Arc<[i32]>),
}

#[derive(Clone)]
pub struct ServerIO {
    #[cfg(before_647)]
    cache: SharedCache,
    #[cfg(since_530)]
    content: Js5Service,
    /// This world's `/jav_config.ws`; the lobby has none.
    jav_config: Option<Arc<str>>,
    rsa: &'static RsaKey,
    new_player_tx: UnboundedSender<LoginRequest>,
    #[cfg(all(since_530, before_647))]
    tick_stats: Receiver<TickStats>,
    #[cfg(all(since_530, before_647))]
    world: &'static WorldEntry,
}

#[tokio::main]
async fn main() -> Result<()> {
    disable_huge_pages();
    raise_open_files();
    let _shutdown_guard = ShutdownGuard;
    let args = Args::parse();

    // Honor RUST_LOG if set; otherwise default to INFO globally but
    // silence the chatty save + protocol logs and sqlx's per-statement
    // logs and migration NOTICEs.
    let make_filter = || {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new(
                "info,\
                     rs_engine::player_save=warn,\
                     rs_protocol=warn,\
                     sqlx=warn,\
                     runec=warn",
            )
        })
    };

    if let Some(Cmd::Migrate) = args.command {
        tracing_subscriber::fmt()
            .without_time()
            .with_env_filter(make_filter())
            .init();
        return migrate(&args).await;
    }
    #[cfg(since_647)]
    let lobby = matches!(args.command, Some(Cmd::Lobby));
    #[cfg(before_647)]
    let lobby = false;
    let secrets = Secrets::resolve(&args, lobby)?;

    // File appender - `--log-file`, overwritten each run (no rotation; log
    // volume per session is bounded). Held in `_log_guard` for the lifetime
    // of `main` so the background writer thread keeps draining until shutdown.
    let (file_layer, _log_guard) = if args.no_log_file {
        (None, None)
    } else {
        let path = args.log_file.as_deref().unwrap_or_else(|| {
            Path::new(if lobby {
                "rs-lobby.log"
            } else {
                "rs-server.log"
            })
        });
        let log_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .with_context(|| format!("opening {}", path.display()))?;
        let (file_writer, guard) = tracing_appender::non_blocking(log_file);
        let layer = fmt_layer(args.log_format, file_writer, false, true).with_filter(make_filter());
        (Some(layer), Some(guard))
    };

    let registry = tracing_subscriber::registry().with(file_layer);

    // The TUI requires a real terminal - auto-fall-back to headless when
    // stdout is e.g. piped, redirected, or running under IntelliJ's Run
    // tool window (which doesn't interpret cursor/raw-mode escapes).
    let tty = io::stdout().is_terminal();
    let use_tui = !lobby && !args.no_tui && tty;

    if !use_tui {
        let stdout_layer =
            fmt_layer(args.log_format, io::stdout, true, false).with_filter(make_filter());
        registry.with(stdout_layer).init();
        let _ = Level::INFO;

        #[cfg(since_647)]
        if lobby {
            return serve_lobby(args, secrets).await;
        }
        if !args.no_tui && !tty {
            info!(
                "stdout is not a TTY - falling back to headless mode (use a real terminal for the TUI dashboard)"
            );
        }
        info!("Running headless");

        let (stats_tx, _stats_rx) = channel(TickStats::default());
        let (_trigger_tx, trigger_rx) = unbounded_channel::<()>();
        let (shutdown_tx, shutdown_rx) = unbounded_channel::<()>();
        spawn(async move {
            let signal = shutdown_signal().await;
            info!("{signal} -- saving every player and shutting down ({signal} again to force)");
            let _ = shutdown_tx.send(());
            shutdown_signal().await;
            warn!("Forced exit -- players since their last save are not saved");
            graceful_exit(130);
        });
        let guards = ConnectionGuards::new(args.connections_per_ip(), &args.trusted_ips);
        bootstrap(args, secrets, stats_tx, trigger_rx, shutdown_rx, guards).await
    } else {
        let log_buf = log_layer::new_buffer();
        let tui_layer = TuiLogLayer::new(log_buf.clone()).with_filter(make_filter());
        registry.with(tui_layer).init();

        run_with_tui(args, secrets, log_buf).await
    }
}

#[cfg(since_530)]
fn world_list_text(text: &str) -> Result<String, String> {
    if (2..=40).contains(&text.chars().count()) && !text.chars().any(char::is_control) {
        Ok(text.to_owned())
    } else {
        Err("expected 2 to 40 characters and no control characters".into())
    }
}

#[cfg(since_647)]
fn public_host(host: &str) -> Result<String, String> {
    if host.parse::<IpAddr>().is_ok()
        || (host.len() <= 253
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && !label.starts_with('-')
                    && !label.ends_with('-')
            }))
    {
        Ok(host.to_owned())
    } else {
        Err("expected a public IP address or DNS name".into())
    }
}

/// Where the lobby's links open: `--site-origin`, checked as a world checks
/// it, with the same warning when it can't be used.
#[cfg(since_647)]
fn lobby_site_origin(origins: Option<&str>) -> Option<String> {
    let origins = origins?;
    let origin = rs_engine::link_origin(origins);
    if origin.is_none() {
        warn!(
            "--site-origin {origins:?}: lobby links need an http or https origin of at most 200 characters, so they open nothing"
        );
    }
    origin
}

#[cfg(since_647)]
async fn serve_lobby(args: Args, secrets: Secrets) -> Result<()> {
    let tcp = 40000 + args.lobby_id;
    if args.tcp_port.is_some_and(|p| p != tcp) {
        bail!(
            "the client connects to lobby {} at TCP port {tcp}",
            args.lobby_id
        );
    }
    let http = args.http_port.unwrap_or(8370 + u16::from(args.node_id));
    let db = Db::connect(&db_config(&args, secrets.db_pass.clone()), 4).await?;
    prepare_schema(&db, args.auto_migrate)
        .await
        .map_err(Error::msg)?;
    let rsa = Box::leak(Box::new(load_rsa_key(&args.private_key)?));
    device::init(&fs::read(&args.private_key)?);
    let assets = LobbyAssets::load(
        Path::new(CONTENT_DIR),
        Path::new(PACK_DIR),
        args.pack_cache.then_some(Path::new(PACK_CACHE_DIR)),
        args.verify,
    )?;
    let content = Js5Service::Lobby(Arc::clone(&assets.archive_crcs));
    let (ether, outbound) = unbounded_channel();
    let (inbound, ether_rx) = unbounded_channel();
    let (new_player_tx, rx) = unbounded_channel();
    let mut engine = LobbyEngine::start(
        LobbyConfig {
            id: args.node_id,
            instance: random(),
            revision: REVISION.parse()?,
            capacity: usize::from(args.lobby_capacity),
            auto_register: args.auto_register,
            block_multilog: args.block_multilog,
            max_playing_per_ip: args.max_playing_per_ip,
            passwords: Arc::new(Passwords::new(&secrets.pepper)),
            site_origin: lobby_site_origin(args.site_origin.as_deref()),
        },
        db,
        assets,
        ether,
        ether_rx,
        rx,
    )
    .await?;
    let registration = EtherRegistration {
        node_id: args.node_id,
        lobby: true,
        world: lobby_world(args.lobby_id),
        members: false,
    };
    if let Err(err) = start_ether(&args, &secrets, registration, outbound, inbound) {
        engine.shutdown().await?;
        return Err(err);
    }
    let state = ServerIO {
        rsa,
        content,
        jav_config: None,
        new_player_tx,
    };
    let guards = ConnectionGuards::new(args.connections_per_ip(), &args.trusted_ips);
    args.log_address_limits();
    info!(
        "Lobby {} (revision {}) listening on {}:{tcp}, WebSocket port {http}, capacity {}",
        args.lobby_id, REVISION, args.host, args.lobby_capacity
    );
    let result = select! {
        result = engine.run() => result,
        result = socket::serve(args.host.clone(), tcp, state.clone(), guards.game.clone(), guards.js5.clone()) => result,
        () = http::serve(args.host, http, state,
            guards.game, guards.js5, guards.http, false, args.real_ip_header.map(|v| &*Box::leak(v.into_boxed_str())),
            args.site_origin.map(|v| &*Box::leak(v.into_boxed_str()))) => Err(anyhow!("lobby HTTP listener stopped")),
        _ = shutdown_signal() => Ok(()),
    };
    engine.shutdown().await?;
    result
}

fn start_ether(
    args: &Args,
    secrets: &Secrets,
    registration: EtherRegistration,
    outbound_rx: UnboundedReceiver<EtherOutbound>,
    inbound_tx: UnboundedSender<EtherInbound>,
) -> Result<oneshot::Receiver<()>> {
    let EtherRegistration { node_id, lobby, .. } = registration;
    let ether_port = args
        .ether_port
        .unwrap_or((if lobby { 5300 } else { 5000 }) + u16::from(node_id));

    let role = if lobby { "lobby" } else { "world" };
    let node_name = format!("{role}{}@{}", node_id, args.node_host);
    let ether = EtherEnv::new(args, db_config(args, secrets.db_pass.clone()))?;
    let cookie = secrets.cookie.clone();
    spawn(async move {
        if ether.release.is_none() {
            if !cfg!(debug_assertions) {
                warn!("Running ether from source with mix; use --ether-release in production");
            }
            let prepare = ether.clone();
            if let Err(e) = spawn_blocking(move || prepare_ether_sidecar(&prepare)).await {
                error!("Ether preparation failed: {e}");
                return;
            }
        }
        supervise_ether_sidecar(ether, node_id, lobby, ether_port, node_name, cookie).await;
    });

    let (ready_tx, ready_rx) = oneshot::channel();
    spawn(ether_client_task(
        ether_port,
        registration,
        outbound_rx,
        inbound_tx,
        ready_tx,
    ));
    Ok(ready_rx)
}

/// Run the TUI dashboard. The server bootstraps immediately as a sibling
/// task; the TUI just renders state. Hot-reload (`c`) is debug-only - the
/// key is hidden and the channel ignored in release builds.
async fn run_with_tui(args: Args, secrets: Secrets, log_buf: LogBuffer) -> Result<()> {
    let (handles, sinks) = tui::make_channels();
    let tui::TuiHandles {
        stats_tx,
        trigger_rx,
    } = handles;

    let guards = ConnectionGuards::new(args.connections_per_ip(), &args.trusted_ips);
    let tui_guards = guards.clone();
    let (shutdown_tx, shutdown_rx) = unbounded_channel::<()>();

    // Bootstrap right away in the background - the TUI shows "loading" until
    // the first tick lands, then "RUNNING".
    let mut bootstrap_task = spawn(async move {
        if let Err(e) = bootstrap(args, secrets, stats_tx, trigger_rx, shutdown_rx, guards).await {
            error!("server bootstrap failed: {e:#}");
        }
    });

    // Foreground: render loop. Returns when the user presses `q`.
    let result = tui::run(log_buf, sinks, tui_guards).await;

    // Shut down like a reboot: every player is logged out and saved, and the
    // tick loop exits the process once the saves are flushed. Nothing to
    // save if the world never started.
    if ENGINE_RUNNING.load(Ordering::Acquire) {
        let _ = shutdown_tx.send(());
        println!("Saving every player and shutting down... (Ctrl+C to force)");
        select! {
            _ = ctrl_c() => {
                println!("Forced exit -- players since their last save are not saved");
            }
            _ = &mut bootstrap_task => {}
        }
    }

    bootstrap_task.abort();
    shutdown_sidecar();
    result
}

/// Set once the tick loop is running, i.e. once there can be players to save.
static ENGINE_RUNNING: AtomicBool = AtomicBool::new(false);

/// Run the full server startup sequence and accept-loop. Used by both the
/// headless (`--no-tui`) and TUI paths.
async fn bootstrap(
    args: Args,
    secrets: Secrets,
    stats_tx: Sender<TickStats>,
    trigger_rx: UnboundedReceiver<()>,
    shutdown_rx: UnboundedReceiver<()>,
    guards: ConnectionGuards,
) -> Result<()> {
    let host = args.host.clone();
    let http = args.http_port.unwrap_or(8070 + args.node_id as u16);
    #[cfg(before_530)]
    let tcp = args.tcp_port.unwrap_or(43584 + args.node_id as u16);
    #[cfg(since_530)]
    let tcp = args.tcp_port.unwrap_or(39991 + args.node_id as u16);
    #[cfg(since_530)]
    if !(40001..=55535).contains(&tcp) {
        bail!("the standalone client needs --tcp-port between 40001 and 55535");
    }
    #[cfg(since_530)]
    let world = tcp - 40000;
    // Clients from 530 fetch the cache over JS5, not JAGGRAB.
    #[cfg(before_530)]
    let jaggrab = args.jaggrab_port.unwrap_or(tcp + 1);

    info!("RuneScape Private Server (Rev {}) starting", REVISION);
    info!("Host: {}", host);
    info!("Node ID: {}", args.node_id);
    info!("HTTP Port: {}", http);
    info!("TCP Port: {}", tcp);
    info!("RSA: {:?}", args.private_key);

    // Subscribed before the engine starts, so the metrics see every tick.
    let metrics_stats = stats_tx.subscribe();
    let admin_stats = stats_tx.subscribe();
    #[cfg(all(since_530, before_647))]
    let world_list_stats = stats_tx.subscribe();

    let purge_delay = purge_freed_at_once();
    // Before the pack churns the heap: see init_collision.
    init_collision();
    info!("Compiling content assets & building cache...");
    let pack_cache = args.pack_cache.then_some(Path::new(PACK_CACHE_DIR));
    #[cfg(since_530)]
    let PackResult {
        store,
        scripts,
        layout,
        cache: js5_cache,
    } = pack_all(
        Path::new(CONTENT_DIR),
        Path::new(PACK_DIR),
        pack_cache,
        args.verify,
        args.members,
    )?;
    #[cfg(since_530)]
    XteaKeyStore::load(&Path::new(CONTENT_DIR).join("keys.json"))?.install_global();
    #[cfg(before_530)]
    let (store, scripts) = pack_all(
        Path::new(CONTENT_DIR),
        Path::new(PACK_DIR),
        pack_cache,
        args.verify,
        args.members,
    )?;
    let cache_ptr_val = Box::into_raw(store) as usize;
    let cache: &'static CacheStore = unsafe { &*(cache_ptr_val as *const CacheStore) };

    #[cfg(all(since_244, before_530))]
    for (archive, files) in cache.ondemand.iter().enumerate() {
        for (file, blob) in files.iter().enumerate() {
            if blob.len() > u16::MAX as usize {
                warn!(
                    "ondemand {}/{} is {} bytes, larger than the u16 wire size field; clients will see it as missing",
                    archive,
                    file,
                    blob.len()
                );
            }
        }
    }

    let rsa_path = Path::new(&args.private_key);
    let rsa: &'static RsaKey = Box::leak(Box::new(load_rsa_key(rsa_path)?));
    // The client page's device check changes with the login key, every deploy.
    device::init(&fs::read(rsa_path)?);

    #[cfg(since_530)]
    let js5 = Js5Cache::new(js5_cache.groups, &js5_cache.tables, rsa, Path::new(JS5_DIR))?;
    #[cfg(since_530)]
    drop(js5_cache.tables);
    #[cfg(since_530)]
    let js5_latest = Arc::new(RwLock::new(js5));

    let (ether_tx, outbound) = unbounded_channel();
    let (inbound, ether_rx) = unbounded_channel();
    let registration = EtherRegistration {
        node_id: args.node_id,
        lobby: false,
        #[cfg(since_647)]
        world,
        #[cfg(since_647)]
        members: args.members,
    };
    start_ether(&args, &secrets, registration, outbound, inbound)?
        .await
        .context("Ether stopped before registration")?;
    let ether_tx = Some(ether_tx);

    let db_settings = db_config(&args, secrets.db_pass);
    let (db_tx, db_rx) = {
        let (req_tx, req_rx) = unbounded_channel::<DbRequest>();
        let (resp_tx, resp_rx) = unbounded_channel::<DbResponse>();
        let config = DbClientConfig {
            #[cfg(since_647)]
            endpoint: Some(WorldEndpoint {
                id: world,
                revision: REVISION.parse()?,
                address: args.world_address.clone(),
                members: args.members,
                location: args.world_location.clone(),
                country: args.world_country,
                activity: args.world_activity.clone(),
            }),
            #[cfg(since_647)]
            direct_login: args.direct_world_login,
            db: db_settings.clone(),
            node_id: args.node_id,
            pepper: secrets.pepper.clone(),
            auto_register: args.auto_register,
            auto_migrate: args.auto_migrate,
            block_multilog: args.block_multilog,
        };
        info!(
            "Multi-logging from one browser: {}",
            if args.block_multilog {
                "refused"
            } else {
                "allowed"
            }
        );
        // Rev-647: the coins obj, which Grand Exchange refunds pay in, known
        // before the database task's first connect applies any leftover
        // save's steps.
        #[cfg(all(since_647, before_742))]
        rs_engine::stockmarket::set_coins(cache);
        spawn(db_client_task(config, req_rx, resp_tx));
        (Some(req_tx), resp_rx)
    };

    // Session recordings, for the staff console's replays.
    let (replay_tx, replay_task) = if args.replay_days > 0 {
        let (tx, rx) = mpsc::channel(QUEUE);
        let task = spawn(replay_task(
            db_settings.clone(),
            args.node_id,
            REVISION,
            args.replay_days,
            rx,
        ));
        (Some(tx), Some(task))
    } else {
        (None, None)
    };

    let (new_player_tx, new_player_rx) = unbounded_channel();
    let (reload_tx, reload_rx) = unbounded_channel();
    let (reload_world_tx, reload_world_rx) = unbounded_channel();

    let (mut engine, clock_rate_rx) = Engine::new(
        args.members,
        args.multi_xp,
        args.client_pathfinder,
        new_player_rx,
        scripts,
        cache,
        cache_ptr_val as *mut CacheStore,
        #[cfg(since_530)]
        layout,
        stats_tx,
        reload_world_tx,
        args.node_id,
        ether_tx,
        ether_rx,
        db_tx,
        db_rx,
    );
    engine.replay_tx = replay_tx;
    #[cfg(since_530)]
    if let Some(origins) = &args.site_origin
        && !engine.set_site_origin(origins)
    {
        warn!(
            "--site-origin {origins:?}: in-game links need an http or https origin of at most 200 characters, so they open nothing"
        );
    }
    engine.set_pathfinder_threads(args.pathfinder_threads as usize)?;
    if let Some(isolation) = args.staff_isolation {
        engine.staff_isolation = isolation;
    }
    info!(
        "Staff isolation: {}",
        if engine.staff_isolation { "on" } else { "off" }
    );
    engine.max_playing_per_ip = args.max_playing_per_ip;
    args.log_address_limits();

    release_freed_memory();
    restore_purge_delay(purge_delay);

    let (admin_tx, admin_rx) = unbounded_channel();
    let tick_offset_ms = args.tick_offset_ms;
    // The tick has a thread and a timer of its own: busy network workers
    // can't hold up a tick, and a tick never holds up a network worker.
    ThreadBuilder::new()
        .name("engine".into())
        .spawn(move || {
            match raise_thread_priority() {
                Ok(()) => info!("Game tick thread runs at top priority"),
                Err(e) => warn!("Game tick thread runs at normal priority: {e}"),
            }
            RuntimeBuilder::new_current_thread()
                .enable_time()
                .build()
                .expect("engine tick runtime")
                .block_on(engine_tick(
                    engine,
                    reload_rx,
                    clock_rate_rx,
                    shutdown_rx,
                    admin_rx,
                    replay_task,
                    tick_offset_ms,
                ));
        })
        .context("couldn't start the engine thread")?;

    let admin_port = args.admin_port.unwrap_or(8270 + args.node_id as u16);
    if admin_port != 0 {
        spawn(admin::serve(
            args.admin_host.clone(),
            admin_port,
            secrets.admin,
            admin_tx,
            args.node_id,
            args.members,
            db_settings,
            secrets.pepper,
            admin_stats,
            guards.game.clone(),
        ));
    }

    #[cfg(debug_assertions)]
    spawn(reload_coordinator(
        args.verify,
        args.members,
        args.pack_cache,
        #[cfg(since_530)]
        rsa,
        #[cfg(since_530)]
        js5_latest.clone(),
        trigger_rx,
        reload_tx,
        reload_world_rx,
    ));
    #[cfg(not(debug_assertions))]
    drop(trigger_rx);

    let server_state = ServerIO {
        #[cfg(before_647)]
        cache: SharedCache(cache),
        #[cfg(since_530)]
        content: Js5Service::World(js5_latest),
        jav_config: Some(
            http::client_config(
                #[cfg(since_647)]
                &args.world_address,
                #[cfg(before_647)]
                "",
                #[cfg(since_530)]
                world,
                #[cfg(before_530)]
                u16::from(args.node_id),
                &args.node_id.to_string(),
                #[cfg(since_647)]
                &args.lobby_address,
                #[cfg(before_647)]
                "",
                #[cfg(since_647)]
                args.lobby_id,
                #[cfg(before_647)]
                0,
                args.members,
            )
            .into(),
        ),
        rsa,
        new_player_tx,
        #[cfg(all(since_530, before_647))]
        tick_stats: world_list_stats,
        #[cfg(all(since_530, before_647))]
        world: Box::leak(Box::new(WorldEntry {
            id: world,
            address: String::new(),
            members: args.members,
            players: 0,
            location: args.world_location.clone(),
            country: args.world_country,
            activity: args.world_activity.clone(),
        })),
    };

    let metrics_port = args.metrics_port.unwrap_or(8170 + args.node_id as u16);
    if metrics_port != 0 {
        spawn(metrics::serve(
            args.metrics_host.clone(),
            metrics_port,
            args.members,
            metrics_stats,
            guards.clone(),
        ));
    }

    let ConnectionGuards {
        game: guard,
        js5: js5_guard,
        http: http_guard,
        jaggrab: jaggrab_guard,
    } = guards;
    // A client from 530 fetches its cache over JS5, not JAGGRAB.
    #[cfg(since_530)]
    drop(jaggrab_guard);

    info!("Accepting HTTP connections on: {}:{}", host, http);
    info!("Webclient available at: http://localhost:{}/", http);
    #[cfg(before_530)]
    if !cache.static_assets.contains_key("/mapview.js") {
        warn!("public/mapview.js is missing: the world map and the console's live map won't load");
    }
    #[cfg(before_530)]
    if args.jaggrab_only {
        info!("--jaggrab-only: cache downloads over HTTP will 404 to force the JAGGRAB fallback");
    }
    #[cfg(since_647)]
    info!(
        "Standalone client: java -cp client.jar client {} live english game0",
        world
    );
    #[cfg(since_647)]
    info!(
        "Client config available at: http://localhost:{}/jav_config.ws",
        http
    );
    #[cfg(since_647)]
    let _ = http::LOBBY_HTTP.set(args.lobby_http.clone());
    spawn(http::serve(
        host.to_string(),
        http,
        server_state.clone(),
        guard.clone(),
        js5_guard.clone(),
        http_guard,
        args.jaggrab_only,
        args.real_ip_header
            .clone()
            .map(|header| &*Box::leak(header.into_boxed_str())),
        args.site_origin
            .clone()
            .map(|origin| &*Box::leak(origin.into_boxed_str())),
    ));

    #[cfg(before_530)]
    {
        info!("Accepting JAGGRAB connections on: {}:{}", host, jaggrab);
        spawn(jaggrab::serve(
            host.to_string(),
            jaggrab,
            server_state.cache,
            jaggrab_guard,
        ));
    }

    info!("Accepting TCP connections on: {}:{}", host, tcp);
    socket::serve(host, tcp, server_state, guard, js5_guard).await
}

/// Fetches ether's dependencies before running it from source. Its schema is
/// migrated by the node itself on boot when --auto-migrate is on.
fn prepare_ether_sidecar(ether: &EtherEnv) {
    let mut steps = vec![["deps.get"]];
    if ether.auto_migrate {
        steps.push(["ecto.create"]);
    }
    for step in steps {
        let status = ether
            .mix(&step)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match status {
            Ok(s) if s.success() => {}
            Ok(s) => warn!("mix {} exited with {}", step.join(" "), s),
            Err(e) => warn!("mix {} failed: {}", step.join(" "), e),
        }
    }
}

/// `rs-server migrate`: the deploy step that brings the shared database up to
/// date before new servers start, so running servers never migrate it under
/// each other.
async fn migrate(args: &Args) -> Result<()> {
    let db_config = db_config(args, db_pass(args)?);
    let db = Db::connect(&db_config, 1)
        .await
        .with_context(|| format!("connecting to {}:{}", db_config.host, db_config.port))?;
    db.migrate().await.context("game migrations failed")?;
    db.close().await;
    info!("Game migrations applied");

    let ether = EtherEnv::new(args, db_config)?;
    if ether.release.is_none() {
        prepare_ether_sidecar(&ether);
    }
    let status = ether
        .migrate()
        .status()
        .context("starting ether migrations")?;
    if !status.success() {
        bail!("ether migrations exited with {status}");
    }
    info!("Ether migrations applied");
    Ok(())
}

async fn supervise_ether_sidecar(
    ether: EtherEnv,
    node_id: u8,
    lobby: bool,
    ether_port: u16,
    node_name: String,
    cookie: String,
) {
    let mut backoff = Duration::from_secs(1);
    let max_backoff = Duration::from_secs(30);

    loop {
        let result = ether
            .run(node_id, lobby, ether_port, &node_name, &cookie)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match result {
            Ok(mut child) => {
                let pid = child.id();
                SIDECAR_PID.store(pid, Ordering::Relaxed);
                backoff = Duration::from_secs(30);

                if let Some(stdout) = child.stdout.take() {
                    thread::spawn(move || {
                        let reader = BufReader::new(stdout);
                        for line in reader.lines().map_while(Result::ok) {
                            debug!(target: "ether", "{}", line);
                        }
                    });
                }

                if let Some(stderr) = child.stderr.take() {
                    thread::spawn(move || {
                        let reader = BufReader::new(stderr);
                        for line in reader.lines().map_while(Result::ok) {
                            if line.contains("erroneous line, SKIPPED") {
                                continue;
                            }
                            debug!(target: "ether", "{}", line);
                        }
                    });
                }

                let status = spawn_blocking(move || child.wait()).await;
                SIDECAR_PID.store(0, Ordering::Relaxed);

                match status {
                    Ok(Ok(s)) if s.success() => {
                        info!("Ether sidecar exited cleanly");
                        return;
                    }
                    Ok(Ok(s)) => {
                        warn!(
                            "Ether sidecar exited with {}, restarting in {:?}",
                            s, backoff
                        );
                    }
                    Ok(Err(e)) => {
                        warn!(
                            "Ether sidecar wait error: {}, restarting in {:?}",
                            e, backoff
                        );
                    }
                    Err(e) => {
                        warn!(
                            "Ether sidecar task error: {}, restarting in {:?}",
                            e, backoff
                        );
                    }
                }
            }
            Err(e) => {
                warn!(
                    "Failed to start Ether sidecar: {}, retrying in {:?}",
                    e, backoff
                );
            }
        }

        sleep(backoff).await;
        backoff = (backoff * 2).min(max_backoff);
    }
}

fn shutdown_sidecar() {
    let pid = SIDECAR_PID.swap(0, Ordering::Relaxed);
    if pid != 0 {
        info!("Shutting down Ether sidecar (pid {})", pid);
        kill_ether_sidecar(pid);
    }
}

fn kill_ether_sidecar(pid: u32) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Hot-reload coordinator - watches the `content/` directory for changes and
/// also accepts manual trigger signals (TUI 'c' key). Runs pack_all on a
/// blocking thread and sends the result to the world tick for instant swap.
#[cfg(debug_assertions)]
async fn reload_coordinator(
    verify: bool,
    members: bool,
    pack_cache: bool,
    #[cfg(since_530)] rsa: &'static RsaKey,
    #[cfg(since_530)] js5: Arc<RwLock<Js5Cache>>,
    mut trigger_rx: UnboundedReceiver<()>,
    result_tx: UnboundedSender<Reload>,
    mut reload_world_rx: UnboundedReceiver<()>,
) {
    let (watch_tx, mut watch_rx) = unbounded_channel::<()>();

    // File watcher on a dedicated thread (notify uses blocking I/O).
    let _watcher_thread = thread::spawn(move || {
        let debounce_tx = watch_tx;
        let (notify_tx, notify_rx) = std_mpsc::channel();

        let mut watcher = match recommended_watcher(notify_tx) {
            Ok(w) => w,
            Err(e) => {
                warn!("File watcher failed to start: {e}");
                return;
            }
        };

        let content = Path::new(CONTENT_DIR);
        if let Ok(entries) = fs::read_dir(content) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.file_name().is_some_and(|n| n != "pack") {
                    let _ = watcher.watch(&path, RecursiveMode::Recursive);
                }
            }
        }

        info!(
            "File watcher active on {} (excluding pack/)",
            content.display()
        );

        while notify_rx.recv().is_ok() {
            thread::sleep(Duration::from_millis(300));
            while notify_rx.try_recv().is_ok() {}
            let _ = debounce_tx.send(());
        }
    });

    loop {
        select! {
            Some(_) = trigger_rx.recv() => {}
            Some(_) = watch_rx.recv() => {}
            Some(_) = reload_world_rx.recv() => {}
            else => break,
        }

        info!("Hot-reload: repacking content sources...");
        let start = Instant::now();

        let result = spawn_blocking(move || {
            pack_all(
                Path::new(CONTENT_DIR),
                Path::new(PACK_DIR),
                pack_cache.then_some(Path::new(PACK_CACHE_DIR)),
                verify,
                members,
            )
        })
        .await;

        // Drain any triggers that queued up while packing.
        while trigger_rx.try_recv().is_ok() {}
        while watch_rx.try_recv().is_ok() {}

        match result {
            #[cfg(before_530)]
            Ok(Ok((store, scripts))) => {
                let elapsed = start.elapsed();
                info!(
                    "Hot-reload: pack complete in {:.2}ms, sending to world tick",
                    elapsed.as_secs_f64() * 1000.0
                );
                let _ = result_tx.send((store, scripts));
            }
            // Clients that connect from now on fetch the new cache; ones
            // already connected keep the one their index came from.
            #[cfg(since_530)]
            Ok(Ok(PackResult {
                store,
                scripts,
                layout,
                cache,
            })) => {
                match Js5Cache::new(cache.groups, &cache.tables, rsa, Path::new(JS5_DIR)) {
                    Ok(cache) => *js5.write().unwrap_or_else(PoisonError::into_inner) = cache,
                    Err(e) => error!("Hot-reload: the new JS5 cache failed: {e:#}"),
                }
                let elapsed = start.elapsed();
                info!(
                    "Hot-reload: pack complete in {:.2}ms, sending to world tick",
                    elapsed.as_secs_f64() * 1000.0
                );
                let _ = result_tx.send((store, scripts, layout));
            }
            Ok(Err(e)) => error!("Hot-reload pack failed: {e:#}"),
            Err(e) => error!("Hot-reload task panicked: {e}"),
        }
    }
}

/// Starts a reboot-style shutdown on request (Ctrl+C, SIGTERM, the TUI's `q`): every
/// player is logged out and saved, then the tick loop exits the process.
fn begin_shutdown(engine: &mut Engine) {
    if engine.is_pending_shutdown() || engine.is_shutdown() {
        return;
    }
    info!("Shutdown requested -- logging every player out with a save");
    with_engine(engine, |engine| engine.reboot_timer(0));
}

/// Runs an admin API request on the engine, between ticks.
fn run_admin_job(engine: &mut Engine, job: admin::EngineJob) {
    with_engine(engine, job);
}

/// Lets the recording task store what it was sent, for a few seconds at
/// most (a fatal stop can leave recordings open, and the task waiting).
async fn finish_recordings(task: Option<JoinHandle<()>>) {
    if let Some(task) = task {
        info!("Storing session recordings...");
        let _ = time::timeout(Duration::from_secs(10), task).await;
    }
}

/// What a hot reload swaps in on the engine thread, between ticks.
#[cfg(before_530)]
type Reload = (Box<CacheStore>, ScriptProvider);
#[cfg(since_530)]
type Reload = (Box<CacheStore>, ScriptProvider, InterfaceLayout);

fn apply_reload(engine: &mut Engine, reload: Reload) {
    #[cfg(before_530)]
    let (store, scripts) = reload;
    #[cfg(since_530)]
    let (store, scripts, layout) = reload;
    let _swap = CACHE_SWAP.write().unwrap_or_else(PoisonError::into_inner);
    with_engine(engine, |engine| {
        engine.reload_assets(
            store,
            scripts,
            #[cfg(since_530)]
            layout,
        );
    });
    release_freed_memory();
}

fn tick_interval(clock_ms: u64, offset_ms: Option<u16>) -> Interval {
    let period = Duration::from_millis(clock_ms);
    let mut interval = if let Some(offset) = offset_ms {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let phase = (elapsed.as_millis() % clock_ms as u128) as u64;
        let offset = offset as u64 % clock_ms;
        let delay = if offset >= phase {
            offset - phase
        } else {
            clock_ms - (phase - offset)
        };
        time::interval_at(TokioInstant::now() + Duration::from_millis(delay), period)
    } else {
        time::interval(period)
    };
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
    interval
}

/// World tick loop, on the engine thread - runs Engine::cycle() every 600ms.
///
/// Also wakes immediately when a hot-reload result arrives to swap the
/// CacheStore + scripts between ticks, or when a shutdown is requested.
async fn engine_tick(
    mut engine: Engine,
    mut reload_rx: UnboundedReceiver<Reload>,
    mut clock_rate_rx: Receiver<u64>,
    mut shutdown_rx: UnboundedReceiver<()>,
    mut admin_rx: UnboundedReceiver<admin::EngineJob>,
    mut replay_task: Option<JoinHandle<()>>,
    tick_offset_ms: Option<u16>,
) {
    ENGINE_RUNNING.store(true, Ordering::Release);
    let mut clock_ms: u64 = 600;
    let mut interval = tick_interval(clock_ms, tick_offset_ms);
    loop {
        if clock_ms == 0 {
            yield_now().await;
            if shutdown_rx.try_recv().is_ok() {
                begin_shutdown(&mut engine);
            }
            while let Ok(job) = admin_rx.try_recv() {
                run_admin_job(&mut engine, job);
            }
            while let Ok(reload) = reload_rx.try_recv() {
                apply_reload(&mut engine, reload);
            }
            if clock_rate_rx.has_changed().unwrap_or(false) {
                clock_ms = *clock_rate_rx.borrow_and_update();
                if clock_ms != 0 {
                    interval = tick_interval(clock_ms, tick_offset_ms);
                    info!("Engine clock rate changed to {}ms", clock_ms);
                }
            }
        } else {
            // A tick that's due goes first, ahead of any admin jobs queued.
            select! {
                biased;
                _ = interval.tick() => {}
                Some(()) = shutdown_rx.recv() => {
                    begin_shutdown(&mut engine);
                    continue;
                }
                Some(job) = admin_rx.recv() => {
                    run_admin_job(&mut engine, job);
                    continue;
                }
                Some(reload) = reload_rx.recv() => {
                    apply_reload(&mut engine, reload);
                    continue;
                }
                Ok(()) = clock_rate_rx.changed() => {
                    clock_ms = *clock_rate_rx.borrow_and_update();
                    if clock_ms != 0 {
                        interval = tick_interval(clock_ms, tick_offset_ms);
                    }
                    info!("Engine clock rate changed to {}ms", clock_ms);
                    continue;
                }
            }
        }

        match engine.cycle() {
            CycleResult::Continue => {}
            CycleResult::Fatal => {
                error!("Engine shutting down due to fatal phase panic");
                engine.ether_tx = None;
                engine.db_tx = None;
                engine.replay_tx = None;
                info!("Waiting for database saves to complete...");
                while engine.db_rx.recv().await.is_some() {}
                finish_recordings(replay_task.take()).await;
                info!("All saves flushed -- shutting down");
                graceful_exit(1);
            }
            CycleResult::Shutdown => {
                info!("Reboot complete -- taking the world offline");
                engine.ether_tx = None;
                engine.db_tx = None;
                engine.replay_tx = None;
                info!("Waiting for database saves to complete...");
                while engine.db_rx.recv().await.is_some() {}
                finish_recordings(replay_task.take()).await;
                if admin::STAY_DOWN.load(Ordering::Relaxed) {
                    info!("All saves flushed -- server offline until started again");
                    graceful_exit(admin::STAY_DOWN_EXIT);
                }
                info!("All saves flushed -- server offline");
                graceful_exit(0);
            }
        }
    }
}

pub struct Socket {
    socket_type: SocketType,
    read_buf: Vec<u8>,
    pub addr: SocketAddr,
    pub server_io: ServerIO,
    pub guard: ConnectionGuard,
    pub js5_guard: ConnectionGuard,
    /// What the client said about its device (the web client's browser).
    pub device: LoginDevice,
}

enum SocketType {
    Tcp(TcpStream),
    // without box, the enum becomes 328 bytes
    // so we reduce the size of WebSocket to 8 bytes
    // at the cost of an extra heap allocation on the socket.
    WebSocket(Box<WebSocketStream<TcpStream>>),
}

impl Socket {
    pub fn from_tcp(
        stream: TcpStream,
        addr: SocketAddr,
        server_io: ServerIO,
        guard: ConnectionGuard,
        js5_guard: ConnectionGuard,
    ) -> Self {
        Self {
            socket_type: SocketType::Tcp(stream),
            read_buf: Vec::new(),
            addr,
            server_io,
            guard,
            js5_guard,
            device: LoginDevice::default(),
        }
    }

    pub fn from_ws(
        stream: WebSocketStream<TcpStream>,
        addr: SocketAddr,
        server_state: ServerIO,
        guard: ConnectionGuard,
        js5_guard: ConnectionGuard,
    ) -> Self {
        Self {
            socket_type: SocketType::WebSocket(Box::new(stream)),
            read_buf: Vec::new(),
            addr,
            server_io: server_state,
            guard,
            js5_guard,
            device: LoginDevice::default(),
        }
    }

    pub async fn read(&mut self) -> Result<Option<Vec<u8>>> {
        if !self.read_buf.is_empty() {
            return Ok(Some(take(&mut self.read_buf)));
        }
        self.read_transport().await
    }

    pub async fn read_exact(&mut self, len: usize) -> Result<Vec<u8>> {
        while self.read_buf.len() < len {
            let Some(bytes) = self.read_transport().await? else {
                bail!("{}: connection closed", self.addr);
            };
            self.read_buf.extend_from_slice(&bytes);
        }
        let remaining = self.read_buf.split_off(len);
        Ok(replace(&mut self.read_buf, remaining))
    }

    async fn read_transport(&mut self) -> Result<Option<Vec<u8>>> {
        match &mut self.socket_type {
            SocketType::Tcp(stream) => {
                let mut buf = vec![0u8; 512];
                let n = stream.read(&mut buf).await?;
                if n == 0 {
                    Ok(None)
                } else {
                    buf.truncate(n);
                    Ok(Some(buf))
                }
            }
            SocketType::WebSocket(ws) => match ws.next().await {
                Some(Ok(Message::Binary(data))) => Ok(Some(data.into())),
                Some(Ok(Message::Close(_))) | None => Ok(None),
                Some(Err(e)) => Err(e.into()),
                _ => Ok(Some(vec![])),
            },
        }
    }

    pub async fn write(&mut self, data: &[u8]) -> Result<()> {
        match &mut self.socket_type {
            SocketType::Tcp(stream) => {
                stream.write_all(data).await?;
            }
            SocketType::WebSocket(ws) => {
                ws.send(Message::Binary(data.to_vec().into())).await?;
            }
        }
        Ok(())
    }

    pub async fn write_owned(&mut self, data: Vec<u8>) -> Result<Option<Vec<u8>>> {
        match &mut self.socket_type {
            SocketType::Tcp(stream) => {
                stream.write_all(&data).await?;
                Ok(Some(data))
            }
            SocketType::WebSocket(ws) => {
                ws.send(Message::Binary(data.into())).await?;
                Ok(None)
            }
        }
    }

    pub async fn flush(&mut self) -> Result<()> {
        match &mut self.socket_type {
            SocketType::Tcp(stream) => {
                stream.flush().await?;
            }
            SocketType::WebSocket(ws) => {
                ws.flush().await?;
            }
        }
        Ok(())
    }

    pub async fn close(&mut self) -> Result<()> {
        match &mut self.socket_type {
            SocketType::Tcp(stream) => {
                stream.shutdown().await?;
            }
            SocketType::WebSocket(ws) => {
                // Named explicitly: plain `ws.close()` resolves to either this or
                // `SinkExt::close` on the Box, depending on which futures-sink
                // features the rest of the build happens to enable.
                WebSocketStream::close(ws, None).await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusted_addresses_may_open_more_cache_connections() {
        let args = Args::try_parse_from(["rs-server", "--trusted-ips", "203.0.113.7,2001:db8::1"])
            .unwrap();
        let js5 = ConnectionGuards::new(args.connections_per_ip(), &args.trusted_ips).js5;

        let public: IpAddr = "198.51.100.1".parse().unwrap();
        let permits: Vec<_> = (0..MAX_JS5_PER_IP)
            .map(|_| js5.try_acquire(public).unwrap())
            .collect();
        assert!(js5.try_acquire(public).is_none(), "the public limit holds");
        drop(permits);
        assert!(js5.try_acquire(public).is_some(), "closing frees a place");

        for trusted in ["203.0.113.7", "2001:db8::2"] {
            let ip: IpAddr = trusted.parse().unwrap();
            let permits: Vec<_> = (0..MAX_JS5_PER_TRUSTED_IP)
                .map(|_| js5.try_acquire(ip).expect(trusted))
                .collect();
            assert!(js5.try_acquire(ip).is_none(), "{trusted} has a limit too");
            drop(permits);
        }
    }

    #[test]
    fn no_trusted_addresses_keeps_the_public_limit() {
        let args = Args::try_parse_from(["rs-server"]).unwrap();
        assert!(args.trusted_ips.is_empty());
        let guards = ConnectionGuards::new(args.connections_per_ip(), &args.trusted_ips);
        let ip: IpAddr = "203.0.113.7".parse().unwrap();
        let _permits: Vec<_> = (0..MAX_JS5_PER_IP)
            .map(|_| guards.js5.try_acquire(ip).unwrap())
            .collect();
        assert!(guards.js5.try_acquire(ip).is_none());
        assert!(guards.game.trusted.is_empty());
    }

    #[test]
    fn a_bad_trusted_address_is_refused() {
        assert!(Args::try_parse_from(["rs-server", "--trusted-ips", "not-an-ip"]).is_err());
    }

    #[test]
    fn the_on_by_default_switches_can_be_turned_off() {
        let args = Args::try_parse_from(["rs-server"]).unwrap();
        assert!(args.members && args.verify);

        let args =
            Args::try_parse_from(["rs-server", "--members", "false", "--verify", "false"]).unwrap();
        assert!(!args.members && !args.verify);
    }

    #[test]
    fn client_pathfinder_stays_a_plain_flag() {
        assert_eq!(
            Args::try_parse_from(["rs-server"])
                .unwrap()
                .client_pathfinder,
            cfg!(before_647)
        );
        assert!(
            Args::try_parse_from(["rs-server", "--client-pathfinder"])
                .unwrap()
                .client_pathfinder
        );
    }

    fn parse(flags: &[&str]) -> Result<Args, clap::Error> {
        Args::try_parse_from(["rs-server"].iter().chain(flags))
    }

    /// Takes every game connection `guards` lets 203.0.113.7 have.
    fn connect_all(guards: &ConnectionGuards) -> Vec<ConnectionPermit> {
        let ip = "203.0.113.7".parse().unwrap();
        std::iter::from_fn(|| guards.game.try_acquire(ip))
            .take(MAX_GAME_CONNECTIONS)
            .collect()
    }

    #[test]
    fn address_limits_default_to_the_build_numbers() {
        let args = parse(&[]).unwrap();
        let (playing, connections) = if cfg!(debug_assertions) {
            (2, 4)
        } else {
            (1, 2)
        };
        assert_eq!(args.max_playing_per_ip, playing);
        assert_eq!(args.connections_per_ip(), connections);
        let guards = ConnectionGuards::new(args.connections_per_ip(), &args.trusted_ips);
        assert_eq!(connect_all(&guards).len(), connections);
    }

    #[test]
    fn address_limits_can_be_raised_for_test_bots() {
        let args = parse(&["--max-playing-per-ip", "3"]).unwrap();
        assert_eq!(args.max_playing_per_ip, 3);
        assert_eq!(args.connections_per_ip(), 6, "two sockets per player");
        let guards = ConnectionGuards::new(args.connections_per_ip(), &args.trusted_ips);
        let held = connect_all(&guards);
        assert_eq!(held.len(), 6);
        let other = "198.51.100.1".parse().unwrap();
        assert!(
            guards.game.try_acquire(other).is_some(),
            "another address keeps its own count"
        );
        drop(held);
        assert_eq!(connect_all(&guards).len(), 6, "closing frees the slots");

        let args = parse(&["--max-playing-per-ip", "3", "--max-connections-per-ip", "5"]).unwrap();
        assert_eq!((args.max_playing_per_ip, args.connections_per_ip()), (3, 5));
    }

    #[test]
    fn address_limits_refuse_zero_and_out_of_range_values() {
        for flags in [
            ["--max-playing-per-ip", "0"],
            ["--max-playing-per-ip", "256"],
            ["--max-playing-per-ip", "two"],
            ["--max-connections-per-ip", "0"],
            ["--max-connections-per-ip", "8193"],
        ] {
            assert!(parse(&flags).is_err(), "{flags:?} is refused");
        }
    }

    #[test]
    fn no_tui_stays_a_plain_flag() {
        assert!(!Args::try_parse_from(["rs-server"]).unwrap().no_tui);
        assert!(
            Args::try_parse_from(["rs-server", "--no-tui"])
                .unwrap()
                .no_tui
        );
    }
}
