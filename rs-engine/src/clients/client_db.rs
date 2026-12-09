use crate::counters::{self, COUNTERS, mod_action_index};
use crate::phases::login::{LOGIN_FAILURE_WINDOW_SECS, MAX_LOGIN_FAILURES};
use crate::save::{
    PlayerProfile, PlayerProfileInv, delete_save_file, load_binary, load_from_file,
    orphan_save_file, save_orphan, save_to_file,
};
use crate::watch::schedule::{MAX_PLAYED, WEEK_MS};
use rs_db::{
    Claim, Db, DbConfig, Error as DbError, LogBatch, LoginAdmission, LoginDevice, ModAction,
    NewPlayer, NewSnapshot, Passwords, PlayedSession, PlayerSave, SaveResult, check_new_password,
    millis, refusal,
};
#[cfg(since_647)]
use rs_db::{LobbyWorld, WorldEndpoint, validate_name};
use rs_grid::CoordGrid;
use rs_protocol::LoginResponse;
use rs_util::base37::{to_raw_username, to_screen_name, to_userhash};
#[cfg(since_647)]
use rs_util::random::JavaRandom;
use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::sync::{Semaphore, oneshot};
use tokio::task::{JoinHandle, JoinSet, spawn_blocking};
use tokio::time::{Duration, sleep, timeout};
use tracing::{error, info, warn};

/// Seconds without a heartbeat after which a world counts as dead and
/// another world may take over the sessions it owns. A dead world's saves
/// are refused once its sessions are taken, so its stale copies can never
/// overwrite the new owner's.
pub const TAKEOVER_AFTER_SECS: i32 = 60;

/// How often the lease task renews this world's heartbeat, on a connection
/// of its own so a backlog of saves and logins can't delay it.
const LEASE_INTERVAL: Duration = Duration::from_secs(5);

/// How long the engine plays on without a confirmed heartbeat before it
/// fences itself (removes every player). Half the takeover time: a world
/// cut off from the database always stops serving its players well before
/// another world may take them over, so a player can never be live in two
/// worlds at once.
pub const DB_FENCE: Duration = Duration::from_secs(30);

const _: () = assert!(DB_FENCE.as_secs() * 2 <= TAKEOVER_AFTER_SECS as u64);

/// Password checks a world runs at once. Each is an argon2 hash, slow by
/// design, on a blocking thread. The cores belong to the game loops, so a
/// flood of guesses gets one.
pub const MAX_AUTH_RUNNING: usize = 1;

/// Logins that may wait for a password check. Past that the world is being
/// flooded with them, and a login is turned away at once
/// ([`AuthResult::Busy`]) rather than left to time out.
pub const MAX_AUTH_WAITING: usize = 32;

/// Settings for [`db_client_task`].
pub struct DbClientConfig {
    #[cfg(since_647)]
    pub endpoint: Option<WorldEndpoint>,
    #[cfg(since_647)]
    pub direct_login: bool,
    pub db: DbConfig,
    pub node_id: u8,
    pub pepper: String,
    pub auto_register: bool,
    pub auto_migrate: bool,
    /// Refuses a login while another account is online, on any world, from
    /// the same browser: one person on two accounts at once.
    pub block_multilog: bool,
}

/// A request sent from the engine to the database client task.
pub enum DbRequest {
    Authenticate {
        login: u32,
        user37: u64,
        /// The name was typed as an email address (has an `@`); see
        /// [`may_auto_register`].
        typed_email: bool,
        password: Box<str>,
        ip: IpAddr,
        uid: Option<i32>,
        device: Box<LoginDevice>,
    },
    Save {
        user37: u64,
        username: String,
        profile: Box<PlayerProfile>,
        binary: Vec<u8>,
        logout: bool,
    },
    Load {
        admission: Option<LoginAdmission>,
        login: u32,
        user37: u64,
    },
    Release {
        user37: u64,
    },
    GrantMembership {
        user37: u64,
    },
    WorldStatus {
        players: u32,
        maintenance: bool,
        online: Vec<u64>,
        held: Vec<u64>,
    },
    Snapshot {
        reporter37: u64,
        offender37: u64,
        reason: u8,
        x: u16,
        z: u16,
        y: u8,
        mute_by: Option<u8>,
    },
    Ban {
        user37: u64,
        hours: i32,
    },
    Moderate {
        moderator37: u64,
        by_level: u8,
        target37: u64,
        action: ModAction,
        reason: Option<String>,
        reply: Option<oneshot::Sender<ModOutcome>>,
    },
    Logs {
        logs: LogBatch,
    },
    EditLoad {
        user37: u64,
        reply: oneshot::Sender<LoadResult>,
    },
    EditStore {
        user37: u64,
        profile: Box<PlayerProfile>,
        /// Who changed the save, and how, for its history.
        note: String,
        reply: oneshot::Sender<SaveOutcome>,
    },
    /// Stores the player's local save file now, as a reconnect would.
    SyncLocal {
        user37: u64,
        reply: oneshot::Sender<SyncOutcome>,
    },
    /// Rev-647 `p_setdisplayname`: validate and claim `display_name` for the
    /// account keyed by `user37`.
    #[cfg(since_647)]
    SetDisplayName {
        user37: u64,
        display_name: String,
    },
    /// Rev-647: the clan the player belongs to, for their client.
    #[cfg(all(since_647, before_742))]
    LoadClan {
        user37: u64,
    },
    /// Rev-647: a change to the player's clan they asked for in Clan Settings.
    #[cfg(all(since_647, before_742))]
    ClanEdit {
        user37: u64,
        edit: rs_db::ClanEdit,
    },
    /// Rev-647: whether a clan has the name the player typed for theirs.
    #[cfg(all(since_647, before_742))]
    ClanNameCheck {
        user37: u64,
        name: String,
    },
    /// Rev-647: the player founds a clan called `name` with the founders who
    /// signed their charter (base-37 login names).
    #[cfg(all(since_647, before_742))]
    ClanFound {
        user37: u64,
        name: String,
        founders: Vec<u64>,
    },
    /// Rev-647: the player accepted an invitation to a clan, by the clanmate
    /// who sent it.
    #[cfg(all(since_647, before_742))]
    ClanJoin {
        user37: u64,
        clan: i64,
        inviter: u64,
    },
    /// Rev-647 `p_request_more_suggestions`: another batch of free names.
    #[cfg(since_647)]
    MoreSuggestions {
        user37: u64,
    },
    /// Rev-647: trade the Grand Exchange offers in the book that cross (sent
    /// when the world connects: offers saved before the book matched).
    /// `coins` is the coins obj.
    #[cfg(all(since_647, before_742))]
    StockmarketMatchBook {
        coins: i32,
    },
}

/// Outcome of a rev-647 display-name claim.
#[cfg(since_647)]
pub enum SetDisplayNameResult {
    /// The name was claimed; `user37` is its base-37 hash.
    Success { user37: u64 },
    /// The name is taken (or disallowed); suggestions are free names.
    NameTaken { suggestions: Vec<String> },
    /// Invalid, or the database failed.
    Error,
}

/// How a [`DbRequest::SyncLocal`] went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncOutcome {
    /// Stored, and the file removed.
    Synced,
    /// There's no local file for them.
    NoFile,
    /// The session isn't this world's, so the file is stale: moved aside.
    Orphaned,
    /// Not stored; the file is kept.
    Failed,
}

/// How long a moderator's in-game mute lasts, as the client's abuse report
/// promises ("Mute player for 48 hours").
pub const MUTE_HOURS: i32 = 48;

/// How long the automated ban lasts for sending what only a modified client
/// can.
pub const AUTO_BAN_HOURS: i32 = 48;

/// How long logins (and the addresses they came from) are kept, for staff
/// to link accounts by.
const LOGIN_LOG_DAYS: i32 = 180;
/// How long a script error is kept after it was last seen.
const SCRIPT_ERROR_DAYS: i32 = 30;

/// How long earlier saves are kept to roll players back to, and how many of
/// each player's newest are kept however old.
const SAVE_HISTORY_DAYS: i32 = 30;
const SAVE_HISTORY_KEEP: i64 = 5;

/// How long chat, session logs and wealth events are kept, how often they
/// and the rest above are pruned (the first time once the world is up and
/// its migrations ran), and how many rows a delete takes at a time.
const LOG_DAYS: i32 = 90;
const LOG_PRUNE: Duration = Duration::from_secs(3600);
const FIRST_LOG_PRUNE: Duration = Duration::from_secs(5 * 60);
const LOG_PRUNE_BATCH: i64 = 10_000;

/// The outcome of a [`DbRequest::Authenticate`].
pub enum AuthResult {
    Accepted {
        staff_mod_level: u8,
        muted_for: Option<Duration>,
        left_other_world: Option<Duration>,
        account_age: Duration,
        unread_messages: u16,
        last_login: Option<SystemTime>,
        last_login_ip: Option<Ipv4Addr>,
        member: bool,
        jcoins: i32,
        /// The account's email status, as the lobby sends it (0-4).
        email_status: u8,
        played: Vec<PlayedSession>,
    },
    InvalidCredentials,
    Banned,
    TooManyAttempts,
    MultiLogging,
    Busy,
}

impl AuthResult {
    /// The reply a refused login gets, or `None` for an accepted one.
    pub fn refusal(&self) -> Option<LoginResponse> {
        Some(match self {
            Self::Accepted { .. } => return None,
            Self::InvalidCredentials => LoginResponse::BadCredentials,
            Self::Banned => LoginResponse::Banned,
            Self::TooManyAttempts => LoginResponse::TooManyAttempts,
            Self::MultiLogging => LoginResponse::IpLimit,
            Self::Busy => LoginResponse::BadSave,
        })
    }
}

/// Where a [`DbRequest::Save`] ended up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Stored,
    Unregistered,
    NotOwner,
    Failed,
}

/// The outcome of a [`DbRequest::Load`].
pub enum LoadResult {
    Loaded {
        profile: Option<Box<PlayerProfile>>,
        chat_filters: [u8; 3],
    },
    Refused(LoginResponse),
    Busy,
    Unregistered,
}

/// A response sent from the database client task back to the engine.
pub enum DbResponse {
    #[cfg(since_647)]
    Worlds(Vec<LobbyWorld>),
    /// Rev-647: outcome of a [`DbRequest::SetDisplayName`] claim, keyed by the
    /// requesting account.
    #[cfg(since_647)]
    SetDisplayNameResult {
        user37: u64,
        name: String,
        result: SetDisplayNameResult,
    },
    /// Rev-647: a fresh batch of free display-name suggestions.
    #[cfg(since_647)]
    MoreSuggestions {
        user37: u64,
        suggestions: Vec<String>,
    },
    /// The Grand Exchange's guide prices, (obj, price), read on each connect
    /// before [`DbResponse::DbReady`].
    #[cfg(all(since_647, before_742))]
    StockmarketPrices(Vec<(u16, i32)>),

    /// Rev-647: the clan a [`DbRequest::LoadClan`] found, if any.
    #[cfg(all(since_647, before_742))]
    Clan {
        user37: u64,
        clan: Option<Box<rs_db::ClanRecord>>,
    },
    /// Rev-647: whether another clan has the name of a
    /// [`DbRequest::ClanNameCheck`].
    #[cfg(all(since_647, before_742))]
    ClanNameChecked {
        user37: u64,
        name: String,
        taken: bool,
    },
    /// Rev-647: what a [`DbRequest::ClanFound`] came to, and the clan if it
    /// was founded.
    #[cfg(all(since_647, before_742))]
    ClanFounded {
        user37: u64,
        founded: rs_db::ClanFounded,
        clan: Option<Box<rs_db::ClanRecord>>,
    },
    /// Rev-647: what a [`DbRequest::ClanEdit`] or [`DbRequest::ClanJoin`] of
    /// the player came to.
    #[cfg(all(since_647, before_742))]
    ClanEdited {
        user37: u64,
        edited: Box<rs_db::ClanEdited>,
    },
    DbReady,
    DbDisconnected,
    AuthResponse {
        login: u32,
        result: AuthResult,
    },
    SaveAck {
        user37: u64,
        username: String,
        outcome: SaveOutcome,
        logout: bool,
        /// Rev-647: the book's copy of the player's Grand Exchange slots
        /// once the save's steps are applied, for a save that had steps.
        #[cfg(all(since_647, before_742))]
        stockmarket: Option<Box<rs_db::StockmarketState>>,
    },
    /// Rev-647: the book's copy of a player's Grand Exchange slots after
    /// another player's offer traded with theirs (a NOTIFY on
    /// [`rs_db::STOCKMARKET_CHANNEL`]).
    #[cfg(all(since_647, before_742))]
    StockmarketState {
        user37: u64,
        state: Box<rs_db::StockmarketState>,
    },
    LoadResponse {
        login: u32,
        user37: u64,
        result: LoadResult,
    },
    SessionsLost {
        users37: Vec<u64>,
    },
    Lease {
        at: Instant,
    },
    Muted {
        user37: u64,
        remaining: Duration,
    },
    Sanctions {
        players: Vec<(u64, Option<Duration>, bool)>,
    },
    Moderated {
        moderator37: u64,
        target37: u64,
        action: ModAction,
        outcome: ModOutcome,
    },
}

/// How a [`DbRequest::Moderate`] went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModOutcome {
    Done,
    Refused,
    Offline,
}

/// Aborts a spawned task when dropped, so it can't outlive its owner.
struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Renews this world's heartbeat every [`LEASE_INTERVAL`] on a connection of
/// its own, reporting each renewal to the engine as a [`DbResponse::Lease`].
/// Each attempt is bounded by a timeout, and a failure drops the connection
/// for a fresh one next time.
/// Rev-647: hears of players whose Grand Exchange offers traded (a NOTIFY
/// on [`rs_db::STOCKMARKET_CHANNEL`], sent by the world that made the trade,
/// maybe this one) and sends the book's copy of their slots to the engine,
/// which shows it if it holds them. On its own two connections (the
/// listener's, and one to read the slots), so a notice never waits behind a
/// save. `listening` is told once it first listens. Notices sent while it
/// reconnects are missed; each player's next save reads their slots again.
#[cfg(all(since_647, before_742))]
async fn stockmarket_task(
    config: DbConfig,
    response_tx: UnboundedSender<DbResponse>,
    listening: oneshot::Sender<()>,
) {
    let mut listening = Some(listening);
    loop {
        let served = async {
            let db = Db::connect(&config, 2).await?;
            let mut listener = db.stockmarket_listen().await?;
            if let Some(listening) = listening.take() {
                let _ = listening.send(());
            }
            loop {
                let Some(user37) = listener.recv().await? else {
                    warn!("Grand Exchange notices may have been missed while reconnecting");
                    continue;
                };
                if let Some(state) = db.stockmarket_state(user37).await? {
                    let state = Box::new(state);
                    if response_tx
                        .send(DbResponse::StockmarketState { user37, state })
                        .is_err()
                    {
                        return Ok::<(), rs_db::Error>(());
                    }
                }
            }
        }
        .await;
        match served {
            Ok(()) => return,
            Err(e) => warn!("Grand Exchange listener lost: {}", e),
        }
        // Not listening yet: the world goes on connecting without waiting.
        drop(listening.take());
        sleep(Duration::from_secs(5)).await;
    }
}

async fn lease_task(config: DbConfig, node_id: u8, response_tx: UnboundedSender<DbResponse>) {
    let mut db: Option<Db> = None;
    loop {
        sleep(LEASE_INTERVAL).await;
        if db.is_none() {
            db = timeout(LEASE_INTERVAL, Db::connect(&config, 1))
                .await
                .ok()
                .and_then(Result::ok);
        }
        let Some(conn) = &db else {
            continue;
        };
        let at = Instant::now();
        match timeout(LEASE_INTERVAL, conn.touch_world(node_id.into())).await {
            Ok(Ok(())) => {
                if response_tx.send(DbResponse::Lease { at }).is_err() {
                    return;
                }
            }
            Ok(Err(e)) => {
                warn!("World heartbeat failed: {}", e);
                db = None;
            }
            Err(_) => {
                warn!("World heartbeat timed out");
                db = None;
            }
        }
    }
}

/// Prunes the logs, logins, script errors and save history past their days
/// every [`LOG_PRUNE`], on a connection of its own: there are a lot of
/// them, and the deletes mustn't hold up saves and logins.
async fn prune_logs_task(config: DbConfig) {
    let db = Db::connect_lazy(&config, 1);
    sleep(FIRST_LOG_PRUNE).await;
    loop {
        let prunes = [
            (
                "log",
                LOG_DAYS,
                db.prune_logs(LOG_DAYS, LOG_PRUNE_BATCH).await,
            ),
            (
                "login log",
                LOGIN_LOG_DAYS,
                db.prune_login_logs(LOGIN_LOG_DAYS, LOG_PRUNE_BATCH).await,
            ),
            (
                "script error",
                SCRIPT_ERROR_DAYS,
                db.prune_script_errors(SCRIPT_ERROR_DAYS, LOG_PRUNE_BATCH)
                    .await,
            ),
            (
                "save history",
                SAVE_HISTORY_DAYS,
                db.prune_save_history(SAVE_HISTORY_DAYS, SAVE_HISTORY_KEEP, LOG_PRUNE_BATCH)
                    .await,
            ),
        ];
        for (what, days, pruned) in prunes {
            match pruned {
                Ok(0) => {}
                Ok(n) => info!("Pruned {} {} rows past {} days", n, what, days),
                Err(e) => warn!("Pruning {} rows failed: {}", what, e),
            }
        }
        sleep(LOG_PRUNE).await;
    }
}

/// Handles a request while the database is unreachable. Saves go straight to
/// local files (synced on reconnect) and are acked as failed, so a crash
/// during the outage loses nothing that reached this task; the rest is
/// dropped: the engine rejected its logins when the connection went, and the
/// heartbeat's reconcile cleans up any claim a dropped release would have
/// freed.
fn handle_offline(req: DbRequest, response_tx: &UnboundedSender<DbResponse>) {
    #[cfg(since_647)]
    match req {
        DbRequest::SetDisplayName {
            user37,
            display_name,
        } => {
            let _ = response_tx.send(DbResponse::SetDisplayNameResult {
                user37,
                name: display_name,
                result: SetDisplayNameResult::Error,
            });
            return;
        }
        // Nothing to tell: the client keeps no clan until the database is back.
        #[cfg(all(since_647, before_742))]
        DbRequest::LoadClan { .. }
        | DbRequest::ClanEdit { .. }
        | DbRequest::ClanJoin { .. }
        | DbRequest::ClanNameCheck { .. }
        | DbRequest::ClanFound { .. } => {
            return;
        }
        #[cfg(since_647)]
        DbRequest::MoreSuggestions { user37 } => {
            let _ = response_tx.send(DbResponse::MoreSuggestions {
                user37,
                suggestions: Vec::new(),
            });
            return;
        }
        _ => {}
    }
    if let DbRequest::Logs { logs } = &req {
        drop_logs(logs);
    }
    if let DbRequest::Moderate {
        moderator37,
        target37,
        action,
        reply,
        ..
    } = req
    {
        if let Some(reply) = reply {
            let _ = reply.send(ModOutcome::Offline);
        }
        let _ = response_tx.send(DbResponse::Moderated {
            moderator37,
            target37,
            action,
            outcome: ModOutcome::Offline,
        });
        return;
    }
    if let DbRequest::Save {
        user37,
        username,
        binary,
        logout,
        ..
    } = req
    {
        save_to_file(&username, &binary);
        let _ = response_tx.send(DbResponse::SaveAck {
            user37,
            username,
            outcome: SaveOutcome::Failed,
            logout,
            #[cfg(all(since_647, before_742))]
            stockmarket: None,
        });
    }
}

/// Counts a log batch the database never got.
fn drop_logs(logs: &LogBatch) {
    counters::add(&COUNTERS.log_batches_dropped, 1);
    let rows = logs.chat.len() + logs.sessions.len() + logs.wealth.len();
    counters::add(&COUNTERS.log_rows_dropped, rows as u64);
}

/// Waits out `delay` before the next connect attempt, handling requests
/// offline meanwhile. Returns `false` once the engine has closed the channel
/// and every request is handled: nothing is left to do.
async fn wait_offline(
    delay: Duration,
    request_rx: &mut UnboundedReceiver<DbRequest>,
    response_tx: &UnboundedSender<DbResponse>,
) -> bool {
    let deadline = sleep(delay);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => return true,
            req = request_rx.recv() => match req {
                Some(req) => handle_offline(req, response_tx),
                None => return false,
            },
        }
    }
}

/// Brings the schema up to date, or with `auto_migrate` off, checks that it
/// already is.
pub async fn prepare_schema(db: &Db, auto_migrate: bool) -> Result<(), String> {
    if auto_migrate {
        return db
            .migrate()
            .await
            .map_err(|e| format!("DB migration failed: {e}"));
    }
    match db.pending_migrations().await {
        Ok(pending) if pending.is_empty() => Ok(()),
        Ok(pending) => Err(format!(
            "DB schema is missing migrations {pending:?}; run `rs-server migrate`"
        )),
        Err(e) => Err(format!("DB schema check failed: {e}")),
    }
}

/// Long-running async task that owns the database connection for player
/// operations (authentication, save, load).
///
/// Connects with exponential backoff, applies (or checks for) pending
/// migrations, syncs any locally saved player files to the database, and on
/// the first connect ends every session a previous run of this world left
/// claimed. It then signals readiness via [`DbResponse::DbReady`] and serves
/// requests in order. Requests are handled one at a time so a player's save
/// always lands before a later load or claim; only password checks run
/// beside them (see [`run_requests`]).
///
/// If a query fails, a [`DbResponse::DbDisconnected`] is sent and the task
/// reconnects.
///
/// # Call Stack
/// **Calls:** [`sync_local_saves`], [`run_requests`]
pub async fn db_client_task(
    config: DbClientConfig,
    mut request_rx: UnboundedReceiver<DbRequest>,
    response_tx: UnboundedSender<DbResponse>,
) {
    let passwords = Arc::new(Passwords::new(&config.pepper));
    let mut backoff = Duration::from_secs(1);
    let max_backoff = Duration::from_secs(30);
    let mut first_connect = true;
    let mut lease: Option<AbortOnDrop> = None;
    let _pruner = AbortOnDrop(tokio::spawn(prune_logs_task(config.db.clone())));
    let mut stockmarket: Option<AbortOnDrop> = None;

    loop {
        // The password checks query beside the requests in order.
        let delay = match Db::connect(&config.db, 2 + MAX_AUTH_RUNNING as u32).await {
            Ok(db) => match serve(
                &db,
                &passwords,
                &config,
                &mut first_connect,
                &mut lease,
                &mut stockmarket,
                &mut request_rx,
                &response_tx,
            )
            .await
            {
                Served::Closed => {
                    // Stop renewing first, or the lease would re-list the
                    // world right after it retires.
                    drop(lease.take());
                    retire_node(&db, config.node_id).await;
                    db.close().await;
                    info!("DB request channel closed -- stopping DB client task");
                    return;
                }
                Served::Retry(delay) => {
                    db.close().await;
                    delay
                }
                Served::Lost(e) => {
                    db.close().await;
                    warn!("DB connection lost: {}", e);
                    let _ = response_tx.send(DbResponse::DbDisconnected);
                    backoff = Duration::from_secs(1);
                    backoff
                }
            },
            Err(e) => {
                warn!("DB connect failed: {} (retry in {:?})", e, backoff);
                let delay = backoff;
                backoff = (backoff * 2).min(max_backoff);
                delay
            }
        };

        if !wait_offline(delay, &mut request_rx, &response_tx).await {
            drop(lease);
            info!("DB request channel closed while offline -- saves kept as local files");
            return;
        }
    }
}

/// How one connection's service ended.
enum Served {
    /// The engine closed the request channel: shut down.
    Closed,
    /// The connection couldn't be brought into service; retry after a delay.
    Retry(Duration),
    /// The connection failed mid-service.
    Lost(DbError),
}

/// Brings a fresh connection into service and serves requests on it.
///
/// Checks the schema, then on the first connect takes over this node's
/// leftover sessions and starts the lease task; on a reconnect it syncs the
/// local saves written while offline. It renews the heartbeat before
/// reporting [`DbResponse::DbReady`], so the engine holds a lease from the
/// moment it accepts logins.
async fn serve(
    db: &Db,
    passwords: &Arc<Passwords>,
    config: &DbClientConfig,
    first_connect: &mut bool,
    lease: &mut Option<AbortOnDrop>,
    #[cfg_attr(not(all(since_647, before_742)), allow(unused_variables))] stockmarket: &mut Option<
        AbortOnDrop,
    >,
    request_rx: &mut UnboundedReceiver<DbRequest>,
    response_tx: &UnboundedSender<DbResponse>,
) -> Served {
    info!(
        "DB connected to {}:{}/{}",
        config.db.host, config.db.port, config.db.name
    );

    if let Err(e) = prepare_schema(db, config.auto_migrate).await {
        error!("{}", e);
        return Served::Retry(Duration::from_secs(5));
    }

    if *first_connect {
        match take_over_node(db, config.node_id).await {
            Ok(true) => *first_connect = false,
            Ok(false) => return Served::Retry(Duration::from_secs(5)),
            Err(e) => {
                warn!("Failed to take over leftover sessions: {}", e);
                return Served::Retry(Duration::from_secs(5));
            }
        }
    } else {
        sync_local_saves(db, config.node_id).await;
    }

    let at = Instant::now();
    if let Err(e) = db.touch_world(config.node_id.into()).await {
        return Served::Lost(e);
    }
    #[cfg(since_647)]
    if let Some(world) = &config.endpoint
        && let Err(e) = db
            .advertise_world(config.node_id, world, TAKEOVER_AFTER_SECS)
            .await
    {
        return Served::Lost(e);
    }
    #[cfg(before_647)]
    if let Err(e) = db.clear_world_endpoint(config.node_id).await {
        return Served::Lost(e);
    }
    let _ = response_tx.send(DbResponse::Lease { at });
    // The guide prices are the one book's too: every world reads the same
    // table, so they agree.
    #[cfg(all(since_647, before_742))]
    match db.stockmarket_prices().await {
        Ok(prices) => {
            let prices = prices
                .into_iter()
                .filter_map(|(obj, price)| Some((u16::try_from(obj).ok()?, price)))
                .collect();
            let _ = response_tx.send(DbResponse::StockmarketPrices(prices));
        }
        Err(e) => return Served::Lost(e),
    }
    // Rev-647: the Grand Exchange's notices, listened for before the world
    // takes logins, so none of its players' trades is missed. The listener
    // keeps its own connections: this one closes on a reconnect and at
    // shutdown, and its close waits for every connection it lent.
    #[cfg(all(since_647, before_742))]
    if stockmarket.is_none() {
        let (listening_tx, listening) = oneshot::channel();
        *stockmarket = Some(AbortOnDrop(tokio::spawn(stockmarket_task(
            config.db.clone(),
            response_tx.clone(),
            listening_tx,
        ))));
        if !matches!(
            timeout(Duration::from_secs(10), listening).await,
            Ok(Ok(()))
        ) {
            *stockmarket = None;
            return Served::Retry(Duration::from_secs(5));
        }
    }
    if lease.is_none() {
        *lease = Some(AbortOnDrop(tokio::spawn(lease_task(
            config.db.clone(),
            config.node_id,
            response_tx.clone(),
        ))));
    }
    let _ = response_tx.send(DbResponse::DbReady);

    match run_requests(db, passwords, config, request_rx, response_tx).await {
        Ok(()) => Served::Closed,
        Err(e) => Served::Lost(e),
    }
}

/// Prepares this world's sessions on its first connect: syncs the local save
/// files a previous run left, then ends the sessions that run still owned.
///
/// If this node's heartbeat is still fresh, another process may be running
/// as the same node, and ending "its" sessions would strip a live world's
/// players. A release build then waits (returns `false`) until the heartbeat
/// goes stale; a clean shutdown retires the heartbeat, so only a crash makes
/// a restart wait. Debug builds only warn, to keep dev restarts quick.
///
/// # Call Stack
/// **Called by:** [`db_client_task`]
async fn take_over_node(db: &Db, node_id: u8) -> Result<bool, DbError> {
    let live = db
        .live_worlds(TAKEOVER_AFTER_SECS)
        .await?
        .iter()
        .any(|world| world.node_id == i16::from(node_id));
    if live {
        if cfg!(debug_assertions) {
            warn!(
                "World {} has a fresh heartbeat: if another process runs as this node, \
                 its sessions are about to be ended",
                node_id
            );
        } else {
            warn!(
                "World {} has a fresh heartbeat: another process may be running as this \
                 node (or it just crashed); waiting for it to go stale",
                node_id
            );
            return Ok(false);
        }
    }

    // Local files first: they hold the newest copies of the sessions a
    // previous run still owns, and releasing those sessions before syncing
    // would get the files refused. Files that still can't sync keep their
    // sessions held.
    sync_local_saves(db, node_id).await;
    let ended = db
        .release_node_sessions(node_id.into(), &local_save_users())
        .await?;
    if ended > 0 {
        warn!("Ended {} session(s) left over from a previous run", ended);
    }

    let orphans = fs::read_dir(Path::new("data").join("players"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains(".sav.orphaned-"))
                .count()
        })
        .unwrap_or(0);
    if orphans > 0 {
        warn!(
            "{} orphaned save file(s) in data/players await manual review (refused as stale)",
            orphans
        );
    }
    Ok(true)
}

/// Takes this world offline at a clean shutdown: ends any session it still
/// owns (every player has been logged out by now) and retires its heartbeat.
/// Best effort; a failure here is covered by the next start.
async fn retire_node(db: &Db, node_id: u8) {
    if let Err(e) = db
        .release_node_sessions(node_id.into(), &local_save_users())
        .await
    {
        warn!("Failed to end sessions at shutdown: {}", e);
    }
    if let Err(e) = db.retire_world(node_id.into()).await {
        warn!("Failed to retire world status at shutdown: {}", e);
    }
}

/// The players with a local `.sav` file waiting to be synced.
fn local_save_users() -> Vec<u64> {
    let Ok(entries) = fs::read_dir(Path::new("data").join("players")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != "sav" {
                return None;
            }
            Some(to_userhash(path.file_stem()?.to_str()?))
        })
        .collect()
}

/// Scans the `data/players/` directory for locally saved `.sav` files and
/// uploads each one to the database.
///
/// A file is only accepted for a player whose session this world still
/// owns; then it is the newest copy, and is deleted once stored. A file for
/// a session the world lost (another world took it over, or it already
/// ended) is stale and is moved aside as an orphan rather than overwriting
/// newer data. Files whose player is not registered are kept. This handles
/// the case where the database was unavailable when a save was attempted.
///
/// # Call Stack
/// **Called by:** [`db_client_task`]
async fn sync_local_saves(db: &Db, node_id: u8) {
    let mut synced = 0;
    for user37 in local_save_users() {
        let username = to_raw_username(user37);
        match sync_local_save(db, node_id, user37, &username).await {
            Ok(Some(SaveResult::Stored)) => synced += 1,
            Ok(Some(SaveResult::NotOwner)) => {
                error!(
                    "Local save for '{}' is stale (session not owned by this world) - orphaned",
                    username
                );
            }
            Ok(Some(SaveResult::Unregistered)) => {
                warn!(
                    "No registered player '{}' - keeping local save file",
                    username
                );
            }
            Ok(None) => {}
            Err(e) => {
                warn!("Failed to sync local save '{}' to DB: {}", username, e);
            }
        }
    }

    if synced > 0 {
        info!("Synced {} local save(s) to database", synced);
    }
}

/// Uploads one local save file (see [`sync_local_saves`]). Returns `None` if
/// there is no usable file; an unreadable one is moved aside as an orphan.
async fn sync_local_save(
    db: &Db,
    node_id: u8,
    user37: u64,
    username: &str,
) -> Result<Option<SaveResult>, DbError> {
    let Some(data) = load_from_file(username) else {
        return Ok(None);
    };
    let profile = match load_binary(&data) {
        Ok(profile) => profile,
        Err(e) => {
            error!("Unreadable local save for '{}' - orphaned: {}", username, e);
            orphan_save_file(username);
            return Ok(None);
        }
    };
    let result = db
        .store_save(user37, node_id.into(), &to_save(&profile))
        .await?;
    match result {
        SaveResult::Stored => delete_save_file(username),
        SaveResult::NotOwner => orphan_save_file(username),
        SaveResult::Unregistered => {}
    }
    Ok(Some(result))
}

/// Serves requests until the channel closes or a query fails.
///
/// On save failure, falls back to writing a local `.sav` file.
///
/// Password checks run beside the other requests, so a flood of logins
/// never holds up a save: [`MAX_AUTH_RUNNING`] at once, [`MAX_AUTH_WAITING`]
/// more queued, and any login past those answered [`AuthResult::Busy`] at
/// once. Nothing needs them in order: a login's claim is only sent once its
/// check is answered, and every request before the check was handled before
/// it started.
///
/// # Returns
/// `Ok(())` when the channel closes, or the database error that caused the
/// connection to be considered lost. A request that hits an error gets no
/// response; the engine rejects pending logins on [`DbResponse::DbDisconnected`].
///
/// # Call Stack
/// **Called by:** [`db_client_task`]
/// **Calls:** [`authenticate`], [`claim`]
async fn run_requests(
    db: &Db,
    passwords: &Arc<Passwords>,
    config: &DbClientConfig,
    request_rx: &mut UnboundedReceiver<DbRequest>,
    response_tx: &UnboundedSender<DbResponse>,
) -> Result<(), DbError> {
    let node_id = i16::from(config.node_id);
    let running = Arc::new(Semaphore::new(MAX_AUTH_RUNNING));
    // Dropped with the connection, abandoning the checks still in it.
    let mut auths = JoinSet::<Result<(), DbError>>::new();
    loop {
        let req = tokio::select! {
            req = request_rx.recv() => match req {
                Some(req) => req,
                None => return Ok(()),
            },
            Some(done) = auths.join_next() => {
                match done {
                    // A failed query loses the connection, as in order.
                    Ok(result) => result?,
                    // Its login times out.
                    Err(e) => error!("Password check died: {}", e),
                }
                continue;
            }
        };
        match req {
            DbRequest::Authenticate {
                login,
                user37,
                typed_email,
                password,
                ip,
                uid,
                device,
            } => {
                if auths.len() >= MAX_AUTH_RUNNING + MAX_AUTH_WAITING {
                    let result = AuthResult::Busy;
                    let _ = response_tx.send(DbResponse::AuthResponse { login, result });
                    continue;
                }
                let db = db.clone();
                let passwords = passwords.clone();
                let running = running.clone();
                let response_tx = response_tx.clone();
                let (auto_register, block_multilog, node) = (
                    may_auto_register(config.auto_register, typed_email),
                    config.block_multilog,
                    config.node_id,
                );
                auths.spawn(async move {
                    let _turn = running.acquire_owned().await;
                    let result = authenticate(
                        &db,
                        &passwords,
                        auto_register,
                        block_multilog,
                        node.into(),
                        user37,
                        &password,
                        ip,
                        uid,
                        &device,
                    )
                    .await?;
                    let _ = response_tx.send(DbResponse::AuthResponse { login, result });
                    Ok(())
                });
            }
            DbRequest::Save {
                user37,
                username,
                profile,
                binary,
                logout,
            } => {
                let save = to_save(&profile);
                let result = if logout {
                    db.store_logout_save(user37, node_id, &save).await
                } else {
                    db.store_save(user37, node_id, &save).await
                };
                // Rev-647: the book's copy after the save's steps (read after
                // the commit, so it may hold a later trade too: the world
                // keeps the newest copy).
                // A player with offers or steps gets it with every save, which
                // also makes up for a missed notice.
                #[cfg(all(since_647, before_742))]
                let stockmarket = match &result {
                    Ok(SaveResult::Stored)
                        if !logout
                            && (save.stockmarket.is_some() || !save.stockmarket_ops.is_empty()) =>
                    {
                        db.stockmarket_state(user37)
                            .await
                            .ok()
                            .flatten()
                            .map(Box::new)
                    }
                    _ => None,
                };
                let outcome = match &result {
                    Ok(SaveResult::Stored) => SaveOutcome::Stored,
                    Ok(SaveResult::Unregistered) => {
                        save_to_file(&username, &binary);
                        SaveOutcome::Unregistered
                    }
                    Ok(SaveResult::NotOwner) => {
                        error!(
                            "Save for '{}' refused: session not owned by this world",
                            username
                        );
                        save_orphan(&username, &binary);
                        SaveOutcome::NotOwner
                    }
                    Err(e) => {
                        error!("DB save failed for '{}': {}", username, e);
                        save_to_file(&username, &binary);
                        SaveOutcome::Failed
                    }
                };
                let _ = response_tx.send(DbResponse::SaveAck {
                    user37,
                    username,
                    outcome,
                    logout,
                    #[cfg(all(since_647, before_742))]
                    stockmarket,
                });
                result?;
            }
            DbRequest::Load {
                login,
                user37,
                admission,
            } => {
                #[cfg(since_647)]
                let admission = admission.map(|mut a| {
                    a.allow_direct = config.direct_login;
                    a
                });
                let result = claim(db, config.node_id, user37, admission).await?;
                #[cfg(since_647)]
                let result = with_display_name(db, user37, result).await;
                let _ = response_tx.send(DbResponse::LoadResponse {
                    login,
                    user37,
                    result,
                });
            }
            DbRequest::EditLoad { user37, reply } => {
                let _ = reply.send(claim(db, config.node_id, user37, None).await?);
            }
            DbRequest::EditStore {
                user37,
                profile,
                note,
                reply,
            } => {
                let outcome = match db
                    .store_edit_save(user37, node_id, &to_save(&profile), &note)
                    .await?
                {
                    SaveResult::Stored => SaveOutcome::Stored,
                    SaveResult::NotOwner => SaveOutcome::NotOwner,
                    SaveResult::Unregistered => SaveOutcome::Unregistered,
                };
                let _ = reply.send(outcome);
            }
            DbRequest::SyncLocal { user37, reply } => {
                let username = to_raw_username(user37);
                let outcome = match sync_local_save(db, config.node_id, user37, &username).await {
                    Ok(None) => SyncOutcome::NoFile,
                    Ok(Some(SaveResult::Stored)) => SyncOutcome::Synced,
                    Ok(Some(SaveResult::NotOwner)) => SyncOutcome::Orphaned,
                    Ok(Some(SaveResult::Unregistered)) => SyncOutcome::Failed,
                    Err(e) => {
                        warn!("Failed to sync local save '{}' to DB: {}", username, e);
                        SyncOutcome::Failed
                    }
                };
                let _ = reply.send(outcome);
            }
            #[cfg(since_647)]
            DbRequest::SetDisplayName {
                user37,
                display_name,
            } => {
                let result = set_display_name(db, user37, &display_name).await;
                let _ = response_tx.send(DbResponse::SetDisplayNameResult {
                    user37,
                    name: display_name,
                    result,
                });
            }
            #[cfg(all(since_647, before_742))]
            DbRequest::LoadClan { user37 } => {
                let clan = db.clan_of(user37).await?.map(Box::new);
                let _ = response_tx.send(DbResponse::Clan { user37, clan });
            }
            #[cfg(all(since_647, before_742))]
            DbRequest::StockmarketMatchBook { coins } => {
                let traded = db.stockmarket_match_book(coins).await?;
                if traded > 0 {
                    info!(
                        "Grand Exchange: offers of {} objs traded at connect",
                        traded
                    );
                }
            }
            #[cfg(all(since_647, before_742))]
            DbRequest::ClanEdit { user37, edit } => {
                let edited = Box::new(db.clan_edit(user37, &edit).await?);
                let _ = response_tx.send(DbResponse::ClanEdited { user37, edited });
            }
            #[cfg(all(since_647, before_742))]
            DbRequest::ClanNameCheck { user37, name } => {
                let taken = db.clan_name_taken(&name).await?;
                let _ = response_tx.send(DbResponse::ClanNameChecked {
                    user37,
                    name,
                    taken,
                });
            }
            #[cfg(all(since_647, before_742))]
            DbRequest::ClanFound {
                user37,
                name,
                founders,
            } => {
                let founded = db.found_clan_with(user37, &name, &founders).await?;
                let clan = match founded {
                    rs_db::ClanFounded::Founded(id) => db.clan_by_id(id).await?.map(Box::new),
                    _ => None,
                };
                let _ = response_tx.send(DbResponse::ClanFounded {
                    user37,
                    founded,
                    clan,
                });
            }
            #[cfg(all(since_647, before_742))]
            DbRequest::ClanJoin {
                user37,
                clan,
                inviter,
            } => {
                let edited = Box::new(db.clan_join(clan, inviter, user37).await?);
                let _ = response_tx.send(DbResponse::ClanEdited { user37, edited });
            }
            #[cfg(since_647)]
            DbRequest::MoreSuggestions { user37 } => {
                let suggestions = free_name_suggestions(db, user37, 3).await;
                let _ = response_tx.send(DbResponse::MoreSuggestions {
                    user37,
                    suggestions,
                });
            }
            DbRequest::Release { user37 } => {
                // Unsynced local data means the database copy is stale:
                // keep the claim so no other world loads it.
                if local_save_users().contains(&user37) {
                    warn!(
                        "Kept the session of '{}': it has an unsynced local save",
                        to_raw_username(user37)
                    );
                } else {
                    db.release_session(user37, node_id).await?;
                }
            }
            DbRequest::GrantMembership { user37 } => db.grant_membership(user37).await?,
            DbRequest::WorldStatus {
                players,
                maintenance,
                online,
                mut held,
            } => {
                let at = Instant::now();
                db.report_world_status(node_id, players as i32, maintenance)
                    .await?;
                let _ = response_tx.send(DbResponse::Lease { at });
                #[cfg(since_647)]
                if let Some(endpoint) = &config.endpoint {
                    let worlds = db
                        .lobby_worlds(endpoint.revision, TAKEOVER_AFTER_SECS)
                        .await?;
                    let _ = response_tx.send(DbResponse::Worlds(worlds));
                }
                held.extend(local_save_users());
                let fixed = db.reconcile_sessions(node_id, &online, &held).await?;
                for user37 in &fixed.released {
                    warn!(
                        "Released a leaked session claim on '{}'",
                        to_raw_username(*user37)
                    );
                }
                if !fixed.lost.is_empty() {
                    let _ = response_tx.send(DbResponse::SessionsLost {
                        users37: fixed.lost,
                    });
                }
                db.prune_login_failures(LOGIN_FAILURE_WINDOW_SECS).await?;
                let sanctions = db.sanctions(&online).await?;
                let _ = response_tx.send(DbResponse::Sanctions {
                    players: sanctions
                        .into_iter()
                        .map(|s| (s.name_hash, s.muted_ms.map(millis), s.banned))
                        .collect(),
                });
            }
            DbRequest::Snapshot {
                reporter37,
                offender37,
                reason,
                x,
                z,
                y,
                mute_by,
            } => {
                let muted = match mute_by {
                    Some(level) => {
                        db.mute_player(offender37, MUTE_HOURS, i16::from(level))
                            .await?
                    }
                    None => None,
                };
                if let Some(ms) = muted {
                    counters::add(&COUNTERS.mutes, 1);
                    info!(
                        "'{}' muted '{}' for {} hours",
                        to_raw_username(reporter37),
                        to_raw_username(offender37),
                        MUTE_HOURS
                    );
                    let _ = response_tx.send(DbResponse::Muted {
                        user37: offender37,
                        remaining: millis(ms),
                    });
                }
                db.record_snapshot(&NewSnapshot {
                    reporter_name_hash: reporter37,
                    offender_name_hash: offender37,
                    reason: i16::from(reason),
                    node_id,
                    x: x as i16,
                    z: z as i16,
                    y: i16::from(y),
                    muted: muted.is_some(),
                })
                .await?;
            }
            DbRequest::Logs { logs } => {
                if let Err(e) = db.record_logs(node_id, &logs).await {
                    drop_logs(&logs);
                    return Err(e);
                }
                counters::add(&COUNTERS.log_batches, 1);
                let rows = [logs.chat.len(), logs.sessions.len(), logs.wealth.len()];
                for (total, n) in COUNTERS.log_rows.iter().zip(rows) {
                    counters::add(total, n as u64);
                }
            }
            DbRequest::Moderate {
                moderator37,
                by_level,
                target37,
                action,
                reason,
                reply,
            } => {
                let done = db
                    .moderate(
                        moderator37,
                        i16::from(by_level),
                        target37,
                        action,
                        reason.as_deref(),
                        node_id,
                    )
                    .await?;
                if done {
                    counters::add(&COUNTERS.mod_actions[mod_action_index(action)], 1);
                    info!(
                        "'{}' ran {} on '{}'",
                        to_raw_username(moderator37),
                        action.name(),
                        to_raw_username(target37)
                    );
                }
                let outcome = if done {
                    ModOutcome::Done
                } else {
                    ModOutcome::Refused
                };
                if let Some(reply) = reply {
                    let _ = reply.send(outcome);
                }
                let _ = response_tx.send(DbResponse::Moderated {
                    moderator37,
                    target37,
                    action,
                    outcome,
                });
            }
            DbRequest::Ban { user37, hours } => {
                if db.ban_player(user37, hours).await? {
                    warn!("Banned '{}' for {} hours", to_raw_username(user37), hours);
                }
            }
        }
    }
}

/// Claims a player's session for this world and loads their profile.
///
/// A local save file for the player (data this world failed to store) is
/// newer than the database copy: once the claim makes this world the owner
/// it is stored and used instead.
///
/// # Call Stack
/// **Called by:** [`run_requests`]
async fn claim(
    db: &Db,
    node_id: u8,
    user37: u64,
    admission: Option<LoginAdmission>,
) -> Result<LoadResult, DbError> {
    let username = to_raw_username(user37);
    let (save, chat_filters) = match db
        .claim_login(user37, node_id.into(), TAKEOVER_AFTER_SECS, admission)
        .await?
    {
        Claim::Claimed {
            save,
            took_over,
            chat_filters,
        } => {
            if let Some(dead) = took_over {
                warn!(
                    "Took over the session of '{}' from unresponsive world {}",
                    username, dead
                );
            }
            (save, chat_filters.map(|f| f as u8))
        }
        Claim::Busy { node } => {
            info!("Session of '{}' is owned by world {}", username, node);
            return Ok(LoadResult::Busy);
        }
        Claim::BadSession => {
            return Ok(LoadResult::Refused(LoginResponse::BadSession));
        }
        Claim::IpLimit => return Ok(LoadResult::Refused(LoginResponse::IpLimit)),
        Claim::Unregistered => return Ok(LoadResult::Unregistered),
    };

    if let Some(data) = load_from_file(&username) {
        match load_binary(&data) {
            Ok(local) => {
                if db
                    .store_save(user37, node_id.into(), &to_save(&local))
                    .await?
                    == SaveResult::Stored
                {
                    delete_save_file(&username);
                    warn!("Loaded '{}' from an unsynced local save", username);
                    let chat_filters = [local.public_chat, local.private_chat, local.trade_chat];
                    return Ok(LoadResult::Loaded {
                        profile: Some(Box::new(local)),
                        chat_filters,
                    });
                }
            }
            Err(e) => {
                error!("Unreadable local save for '{}' - orphaned: {}", username, e);
                orphan_save_file(&username);
            }
        }
    }
    Ok(LoadResult::Loaded {
        profile: save.map(|save| Box::new(profile_from_save(*save))),
        chat_filters,
    })
}

/// Authenticates a login against the `players` table.
///
/// Whether an unknown name may be auto-registered. Never when it was typed as
/// an email address: its base37 hash would turn "bob@example.com" into the
/// account "bob_example", and every email starting with the same 12
/// characters into the same account. Logging in by email comes with the
/// in-client Create Account (647); until then such a name is refused like any
/// unknown name.
pub fn may_auto_register(auto_register: bool, typed_email: bool) -> bool {
    auto_register && !typed_email
}

/// Whether a typed login name is an email address.
pub fn is_email(typed: &str) -> bool {
    typed.contains('@')
}

/// An IP with too many recent wrong passwords (across all worlds) is refused
/// before the password is checked. A registered player is accepted if the
/// password verifies and they are not banned (the password is checked first
/// so a ban is never revealed to a wrong password). An unknown name is
/// rejected, unless `auto_register` is set, in which case the player is
/// registered with this password and any local save file for the name is
/// imported. Wrong passwords and unknown names count against the IP; an
/// accepted login is logged with its IP, client uid and device. With
/// `block_multilog`, a login is refused (and logged as such) while another
/// account is online from the same browser.
///
/// # Call Stack
/// **Called by:** [`run_requests`]
pub async fn authenticate(
    db: &Db,
    passwords: &Arc<Passwords>,
    auto_register: bool,
    block_multilog: bool,
    node_id: i16,
    user37: u64,
    password: &str,
    ip: IpAddr,
    uid: Option<i32>,
    device: &LoginDevice,
) -> Result<AuthResult, DbError> {
    let Some(attempt) = db
        .claim_login_attempt(ip, LOGIN_FAILURE_WINDOW_SECS, i64::from(MAX_LOGIN_FAILURES))
        .await?
    else {
        return Ok(AuthResult::TooManyAttempts);
    };

    if let Some(creds) = db.find_credentials(user37, node_id).await? {
        if !verify_password(passwords, password, &creds.password_hash).await {
            return Ok(AuthResult::InvalidCredentials);
        }
        if !creds.funorb_password_set {
            save_funorb_password(db, passwords, user37, password);
        }
        db.forgive_login_attempt(attempt).await?;
        if creds.banned {
            return Ok(AuthResult::Banned);
        }
        if block_multilog
            && let Some(uid) = uid
            && let Some(other) = db.online_from_browser(user37, uid).await?
        {
            info!(
                "Refused '{}': '{}' is online from the same browser",
                to_raw_username(user37),
                other
            );
            db.record_login(
                user37,
                node_id,
                ip,
                Some(uid),
                device,
                Some(refusal::MULTILOG),
            )
            .await?;
            return Ok(AuthResult::MultiLogging);
        }
        db.record_login(user37, node_id, ip, uid, device, None)
            .await?;
        let week_ago = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
            - WEEK_MS;
        let played = if node_id < 0 {
            Vec::new()
        } else {
            db.played_since(user37, week_ago, MAX_PLAYED)
                .await
                .unwrap_or_else(|e| {
                    warn!(
                        "Couldn't read the sessions '{}' played: {}",
                        to_raw_username(user37),
                        e
                    );
                    Vec::new()
                })
        };
        return Ok(AuthResult::Accepted {
            staff_mod_level: creds.staff_mod_level as u8,
            muted_for: creds.muted_ms.map(millis),
            left_other_world: creds.left_other_world_ms.map(millis),
            account_age: millis(creds.age_ms),
            unread_messages: u16::try_from(creds.unread_messages).unwrap_or(u16::MAX),
            last_login: creds
                .last_login_ms
                .and_then(|ms| UNIX_EPOCH.checked_add(millis(ms))),
            last_login_ip: creds
                .last_login_ipv4
                .and_then(|ip| u32::try_from(ip).ok())
                .map(Ipv4Addr::from),
            member: creds.member,
            jcoins: creds.jcoins,
            email_status: creds.email_status.clamp(0, 255) as u8,
            played,
        });
    }

    if !auto_register {
        return Ok(AuthResult::InvalidCredentials);
    }

    // A new account's password follows the website's rule, so it can be used
    // there (appeals) as well as here.
    if let Err(e) = check_new_password(password) {
        info!("Didn't auto-register '{}': {}", to_raw_username(user37), e);
        return Ok(AuthResult::InvalidCredentials);
    }
    // Nor while another account plays from this browser (an account that
    // doesn't exist yet has no login to log the refusal against).
    if block_multilog
        && let Some(uid) = uid
        && let Some(other) = db.online_from_browser(user37, uid).await?
    {
        db.forgive_login_attempt(attempt).await?;
        info!(
            "Didn't auto-register '{}': '{}' is online from the same browser",
            to_raw_username(user37),
            other
        );
        return Ok(AuthResult::MultiLogging);
    }
    let Some(password_hash) = hash_password(passwords, password).await else {
        error!("Failed to hash password for user37={}", user37);
        return Ok(AuthResult::InvalidCredentials);
    };
    // Dev builds hand auto-registered players full staff rights.
    let staff_mod_level = if cfg!(debug_assertions) { 3 } else { 0 };
    let username = to_raw_username(user37);
    let created = db
        .create_player(&NewPlayer {
            name_hash: user37,
            display_name: &to_screen_name(&username),
            password_hash: &password_hash,
            staff_mod_level,
            registration_ip: None,
        })
        .await?;
    if !created {
        // Registered concurrently (another world, or the website).
        return Ok(AuthResult::InvalidCredentials);
    }
    db.forgive_login_attempt(attempt).await?;
    info!("Auto-registered player '{}'", username);

    if node_id >= 0
        && let Some(data) = load_from_file(&username)
        && let Ok(profile) = load_binary(&data)
        && db.import_save(user37, &to_save(&profile)).await?
    {
        delete_save_file(&username);
        info!("Imported local save for '{}'", username);
    }

    db.record_login(user37, node_id, ip, uid, device, None)
        .await?;
    Ok(AuthResult::Accepted {
        staff_mod_level: staff_mod_level as u8,
        muted_for: None,
        left_other_world: None,
        account_age: Duration::ZERO,
        unread_messages: 0,
        last_login: None,
        last_login_ip: None,
        member: false,
        jcoins: 0,
        // A new account has no email address yet: unregistered.
        email_status: 0,
        played: Vec::new(),
    })
}

/// [`Passwords::verify`] on a blocking thread: argon2 is slow by design, and
/// would stall the async threads. A check that panics fails.
async fn verify_password(passwords: &Arc<Passwords>, password: &str, stored: &str) -> bool {
    let (passwords, password, stored) = (passwords.clone(), password.to_owned(), stored.to_owned());
    spawn_blocking(move || passwords.verify(&password, &stored))
        .await
        .unwrap_or(false)
}

/// Saves a hash of `password`'s FunOrb form ([`rs_db::funorb_form`]), so the
/// FunOrb games on the site log in with the same account. Runs on its own,
/// off the login: a failure only leaves FunOrb logins waiting for the next one.
fn save_funorb_password(db: &Db, passwords: &Arc<Passwords>, user37: u64, password: &str) {
    let (db, passwords) = (db.clone(), passwords.clone());
    let form = rs_db::funorb_form_text(&rs_db::funorb_form(password));
    tokio::spawn(async move {
        let hash = spawn_blocking(move || passwords.hash(&form))
            .await
            .ok()
            .flatten();
        let Some(hash) = hash else {
            error!("Failed to hash the FunOrb password for user37={user37}");
            return;
        };
        if let Err(e) = db.save_funorb_password(user37, &hash).await {
            error!("Failed to save the FunOrb password for user37={user37}: {e}");
        }
    });
}

/// [`Passwords::hash`] on a blocking thread, as [`verify_password`].
async fn hash_password(passwords: &Arc<Passwords>, password: &str) -> Option<String> {
    let (passwords, password) = (passwords.clone(), password.to_owned());
    spawn_blocking(move || passwords.hash(&password))
        .await
        .ok()
        .flatten()
}

/// Flattens a [`PlayerProfile`] into its `player_saves` row. Inventory items
/// are spread across the index-aligned `inv_*` arrays, grouped by inventory.
pub(crate) fn to_save(profile: &PlayerProfile) -> PlayerSave {
    let mut save = PlayerSave {
        x: profile.x as i16,
        z: profile.z as i16,
        y: profile.y as i16,
        body: profile.body.iter().map(|&v| v as i16).collect(),
        colors: profile.colors.iter().map(|&v| v as i16).collect(),
        gender: profile.gender as i16,
        runenergy: profile.runenergy as i32,
        playtime: profile.playtime,
        stats: profile.stats.to_vec(),
        levels: profile.levels.iter().map(|&v| v as i16).collect(),
        afk_zones: profile.afk_zones.iter().map(|&v| v as i32).collect(),
        last_afk_zone: profile.last_afk_zone as i16,
        public_chat: profile.public_chat as i16,
        private_chat: profile.private_chat as i16,
        trade_chat: profile.trade_chat as i16,
        last_date: profile.last_date,
        varp_ids: profile.varps.iter().map(|&(id, _)| id as i32).collect(),
        varp_values: profile.varps.iter().map(|&(_, v)| v).collect(),
        exit_x: profile.exit.map_or(-1, |exit| exit.x() as i16),
        exit_z: profile.exit.map_or(-1, |exit| exit.z() as i16),
        exit_y: profile.exit.map_or(-1, |exit| exit.y() as i16),
        ..Default::default()
    };
    // Rev-647: the player's Grand Exchange steps, applied in the save's
    // transaction; the slots only for a first save imported at registration.
    #[cfg(all(since_647, before_742))]
    {
        let book = &profile.stockmarket;
        save.stockmarket = (!book.state.slots.is_empty()).then(|| book.state.slots.clone());
        save.stockmarket_ops = book.ops.clone();
        save.stockmarket_coins = crate::stockmarket::coins();
    }
    for inv in &profile.invs {
        for &(slot, obj_id, count) in &inv.items {
            save.inv_types.push(inv.inv_type as i32);
            save.inv_slots.push(slot as i16);
            save.inv_objs.push(obj_id as i32);
            save.inv_counts.push(count as i32);
        }
    }
    if profile.invs.iter().any(|inv| !inv.vars.is_empty()) {
        for inv in &profile.invs {
            for &(slot, ..) in &inv.items {
                let var = inv.vars.iter().find(|&&(s, _)| s == slot);
                save.inv_vars.push(var.map_or(0, |&(_, var)| var));
            }
        }
    }
    save
}

/// Rebuilds a [`PlayerProfile`] from its `player_saves` row. Short arrays are
/// padded with defaults; the flattened `inv_*` arrays are regrouped per
/// inventory (in any order).
pub fn profile_from_save(save: PlayerSave) -> PlayerProfile {
    fn fill<T: Copy, const N: usize>(default: T, values: impl Iterator<Item = T>) -> [T; N] {
        let mut out = [default; N];
        for (slot, v) in out.iter_mut().zip(values) {
            *slot = v;
        }
        out
    }

    let varps = save
        .varp_ids
        .iter()
        .zip(&save.varp_values)
        .map(|(&id, &val)| (id as u16, val))
        .collect();

    let mut invs: Vec<PlayerProfileInv> = Vec::new();
    for (i, inv_type) in save.inv_types.iter().map(|&x| x as u16).enumerate() {
        let item = (
            save.inv_slots.get(i).copied().unwrap_or(0) as u16,
            save.inv_objs.get(i).copied().unwrap_or(0) as u16,
            save.inv_counts.get(i).copied().unwrap_or(0) as u32,
        );
        let var = save.inv_vars.get(i).copied().unwrap_or(0);
        let index = match invs.iter().position(|inv| inv.inv_type == inv_type) {
            Some(index) => index,
            None => {
                invs.push(PlayerProfileInv {
                    inv_type,
                    items: Vec::new(),
                    vars: Vec::new(),
                });
                invs.len() - 1
            }
        };
        invs[index].items.push(item);
        if var != 0 {
            invs[index].vars.push((item.0, var));
        }
    }

    PlayerProfile {
        x: save.x as u16,
        z: save.z as u16,
        y: save.y as u8,
        body: fill(0, save.body.iter().map(|&v| v as i32)),
        colors: fill(0, save.colors.iter().map(|&v| v as u8)),
        gender: save.gender as u8,
        runenergy: save.runenergy as u16,
        playtime: save.playtime,
        stats: fill(0, save.stats.iter().copied()),
        levels: fill(1, save.levels.iter().map(|&v| v as u8)),
        varps,
        invs,
        afk_zones: fill(0, save.afk_zones.iter().map(|&v| v as u32)),
        last_afk_zone: save.last_afk_zone as u16,
        public_chat: save.public_chat as u8,
        private_chat: save.private_chat as u8,
        trade_chat: save.trade_chat as u8,
        last_date: save.last_date,
        exit: (save.exit_x > 0)
            .then(|| CoordGrid::new(save.exit_x as u16, save.exit_y as u8, save.exit_z as u16)),
        // Rev 647: the account's display name, which isn't part of the
        // save; the load fills it in (`with_display_name`).
        #[cfg(since_647)]
        display_name: None,
        #[cfg(all(since_647, before_742))]
        stockmarket: crate::stockmarket::StockBook::new(rs_db::StockmarketState {
            slots: save.stockmarket.clone().unwrap_or_default(),
            op_seq: save.stockmarket_op_seq,
            rev: save.stockmarket_rev,
        }),
    }
}

/// Rev-647 `p_setdisplayname`: validates `display_name` (the names a player
/// may register, [`rs_db::validate_name`]; none with "jagex" or "mod") and
/// claims it for the account `own_user37` if no other player has it.
#[cfg(since_647)]
async fn set_display_name(db: &Db, own_user37: u64, display_name: &str) -> SetDisplayNameResult {
    let Ok(name) = validate_name(display_name) else {
        return SetDisplayNameResult::Error;
    };
    let lower = name.display.to_lowercase();
    if lower.contains("jagex") || lower.contains("mod") {
        let suggestions = free_name_suggestions(db, own_user37, 3).await;
        return SetDisplayNameResult::NameTaken { suggestions };
    }
    match db.claim_display_name(own_user37, &name).await {
        Ok(true) => {
            info!(
                "Display name '{}' set for {}",
                name.display,
                to_raw_username(own_user37)
            );
            SetDisplayNameResult::Success { user37: name.hash }
        }
        Ok(false) => {
            let suggestions = free_name_suggestions(db, own_user37, 3).await;
            SetDisplayNameResult::NameTaken { suggestions }
        }
        Err(e) => {
            error!("DB set_display_name failed: {e}");
            SetDisplayNameResult::Error
        }
    }
}

/// A random `PrefixSuffixNNN` display-name candidate.
#[cfg(since_647)]
fn random_name(rng: &mut JavaRandom) -> String {
    const PREFIXES: &[&str] = &[
        "Iron", "Dark", "Storm", "Blaze", "Frost", "Shadow", "Rune", "Dusk", "Ember", "Moon",
        "Wolf", "Stone", "Vale", "Ash", "Cinder", "Dawn", "Gloom", "Jade", "Onyx", "Mist", "Bolt",
        "Hex", "Drift", "Flint", "Thorn", "Vex", "Echo", "Grim", "Zeal", "Flux", "Prof", "Smith",
        "Fire", "Ice", "Earth", "Water", "Air", "Mind", "Body", "Soul",
    ];
    const SUFFIXES: &[&str] = &[
        "blade", "shade", "fall", "hawk", "fury", "fly", "light", "vale", "spark", "peak", "rune",
        "forge", "ward", "drift", "crest", "reign", "born", "strike", "keep", "gaze", "bane",
        "doe", "wolf", "fox", "eagle", "raven", "owl", "sparrow", "jay", "crow", "parrot",
    ];
    let prefix = PREFIXES[rng.next_int_bound(PREFIXES.len() as i32) as usize];
    let suffix = SUFFIXES[rng.next_int_bound(SUFFIXES.len() as i32) as usize];
    let num = 100 + rng.next_int_bound(9900);
    format!("{prefix}{suffix}{num}")
}

/// Up to `count` random names `own_user37` could claim (bounded tries, so a
/// crowded table can't loop forever).
#[cfg(since_647)]
async fn free_name_suggestions(db: &Db, own_user37: u64, count: usize) -> Vec<String> {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as i64);
    let mut rng = JavaRandom::new(seed);
    let mut suggestions = Vec::with_capacity(count);
    for _ in 0..count * 10 {
        if suggestions.len() >= count {
            break;
        }
        let Ok(name) = validate_name(&random_name(&mut rng)) else {
            continue;
        };
        if db
            .display_name_free(own_user37, &name)
            .await
            .unwrap_or(false)
        {
            suggestions.push(name.display);
        }
    }
    suggestions
}

/// Rev 647: a loaded profile carries the account's display name, which the
/// player is shown and known by (`p_setdisplayname` claims a new one).
#[cfg(since_647)]
async fn with_display_name(db: &Db, user37: u64, result: LoadResult) -> LoadResult {
    match result {
        LoadResult::Loaded {
            profile: Some(mut profile),
            chat_filters,
        } => {
            profile.display_name = db.display_name(user37).await.ok().flatten();
            LoadResult::Loaded {
                profile: Some(profile),
                chat_filters,
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_entity::build::STAT_COUNT;
    use std::env;
    use tokio::sync::mpsc::unbounded_channel;

    #[test]
    fn profile_round_trips_through_save_row() {
        let profile = PlayerProfile {
            x: 3222,
            z: 3218,
            y: 1,
            body: [0, 10, 18, 26, 33, 36, 42],
            colors: [1, 2, 3, 4, 5],
            gender: 1,
            runenergy: 9000,
            playtime: 600,
            stats: [1154; STAT_COUNT],
            levels: [10; STAT_COUNT],
            varps: vec![(281, 1000), (1000, -1)],
            invs: vec![
                PlayerProfileInv {
                    inv_type: 93,
                    items: vec![(0, 995, u32::MAX >> 1), (27, 1351, 1)],
                    vars: vec![(27, -7)],
                },
                PlayerProfileInv {
                    inv_type: 94,
                    items: vec![(3, 1277, 1)],
                    vars: vec![],
                },
            ],
            afk_zones: [7, 8],
            last_afk_zone: 9,
            public_chat: 1,
            private_chat: 2,
            trade_chat: 3,
            last_date: 1_700_000_000,
            exit: Some(CoordGrid::new(3221, 0, 3218)),
            #[cfg(since_647)]
            display_name: None,
            #[cfg(all(since_647, before_742))]
            stockmarket: Default::default(),
        };

        let back = profile_from_save(to_save(&profile));
        assert_eq!((back.x, back.z, back.y), (3222, 3218, 1));
        assert_eq!(back.exit, profile.exit);
        let nowhere = PlayerProfile {
            exit: None,
            ..profile.clone()
        };
        assert_eq!(profile_from_save(to_save(&nowhere)).exit, None);
        assert_eq!(back.body, profile.body);
        assert_eq!(back.colors, profile.colors);
        assert_eq!(back.stats, profile.stats);
        assert_eq!(back.levels, profile.levels);
        assert_eq!(back.varps, profile.varps);
        assert_eq!(back.invs.len(), 2);
        for (a, b) in back.invs.iter().zip(&profile.invs) {
            assert_eq!(a.inv_type, b.inv_type);
            assert_eq!(a.items, b.items);
            assert_eq!(a.vars, b.vars);
        }
        assert_eq!(back.afk_zones, profile.afk_zones);
        assert_eq!(
            (back.public_chat, back.private_chat, back.trade_chat),
            (1, 2, 3)
        );
        assert_eq!(back.last_date, profile.last_date);
    }

    const AUTH_PEPPER: &str = "pepper";

    async fn auth(db: &Db, auto_register: bool, name: &str, password: &str) -> AuthResult {
        let passwords = Arc::new(Passwords::new(AUTH_PEPPER));
        authenticate(
            db,
            &passwords,
            may_auto_register(auto_register, is_email(name)),
            false,
            1,
            to_userhash(name),
            password,
            [203, 0, 113, 7].into(),
            None,
            &LoginDevice::default(),
        )
        .await
        .unwrap()
    }

    /// Needs a reachable Postgres:
    /// `DATABASE_URL=postgres://postgres:password@localhost/postgres cargo test -p rs-engine client_db -- --ignored`
    #[sqlx::test(migrator = "rs_db::MIGRATOR")]
    #[ignore = "needs DATABASE_URL"]
    async fn login_policy(pool: sqlx::PgPool) {
        let db = Db::from_pool(pool.clone());

        // Unknown names are rejected unless auto-registering.
        assert!(matches!(
            auth(&db, false, "bob", "secret").await,
            AuthResult::InvalidCredentials
        ));
        assert!(
            db.find_credentials(to_userhash("bob"), 1)
                .await
                .unwrap()
                .is_none()
        );

        // Auto-register creates the player with this password.
        let staff = if cfg!(debug_assertions) { 3 } else { 0 };
        assert!(matches!(
            auth(&db, true, "bob", "secret").await,
            AuthResult::Accepted { staff_mod_level, .. } if staff_mod_level == staff
        ));

        // From then on the password is enforced, auto-register or not, and
        // the name matches case- and space/underscore-insensitively.
        assert!(matches!(
            auth(&db, true, "bob", "wrong").await,
            AuthResult::InvalidCredentials
        ));
        assert!(matches!(
            auth(&db, false, "BOB", "secret").await,
            AuthResult::Accepted { .. }
        ));

        sqlx::query("UPDATE players SET banned_until = now() + interval '1 day'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            auth(&db, false, "bob", "secret").await,
            AuthResult::Banned
        ));
        // A wrong password never learns about the ban.
        assert!(matches!(
            auth(&db, false, "bob", "wrong").await,
            AuthResult::InvalidCredentials
        ));

        // That was the IP's third failure (the unknown name, then two wrong
        // passwords); two more lock it out, even with the right password.
        sqlx::query("UPDATE players SET banned_until = NULL")
            .execute(&pool)
            .await
            .unwrap();
        for _ in 0..2 {
            assert!(matches!(
                auth(&db, false, "bob", "wrong").await,
                AuthResult::InvalidCredentials
            ));
        }
        assert!(matches!(
            auth(&db, false, "bob", "secret").await,
            AuthResult::TooManyAttempts
        ));
    }

    /// Auto-register never takes an email address as a username: the base37
    /// name hash would turn "bob@example.com" into the account "bob_example",
    /// and every email starting with the same 12 characters into the same
    /// account. Logging in by email comes with the in-client Create Account
    /// (647); until then such a login is refused like an unknown name. An
    /// account that already exists under the name the email hashes to still
    /// logs in, so nobody registered this way is locked out.
    #[sqlx::test(migrator = "rs_db::MIGRATOR")]
    #[ignore = "needs DATABASE_URL"]
    async fn auto_register_refuses_email_addresses(pool: sqlx::PgPool) {
        let db = Db::from_pool(pool.clone());
        for email in ["bob@example.com", "Bob.Smith@Example.org"] {
            assert!(
                matches!(
                    auth(&db, true, email, "secret").await,
                    AuthResult::InvalidCredentials
                ),
                "{email}"
            );
            assert!(
                db.find_credentials(to_userhash(email), 1)
                    .await
                    .unwrap()
                    .is_none(),
                "{email} was registered"
            );
        }

        // An account already made under that name (by an earlier
        // auto-register) keeps working, by its name or the email as typed.
        assert!(matches!(
            auth(&db, true, "bob_example", "secret").await,
            AuthResult::Accepted { .. }
        ));
        assert!(matches!(
            auth(&db, true, "bob@example.com", "secret").await,
            AuthResult::Accepted { .. }
        ));
    }

    /// The settings to reach a `#[sqlx::test]` database: its name from the
    /// pool, the rest from `DATABASE_URL`.
    fn test_db_config(pool: &sqlx::PgPool) -> DbConfig {
        let url = env::var("DATABASE_URL").unwrap();
        let rest = url.split_once("://").unwrap().1;
        let (auth, host) = rest.split_once('@').unwrap();
        let (user, pass) = auth.split_once(':').unwrap_or((auth, ""));
        let host = host.split('/').next().unwrap();
        let (host, port) = host.split_once(':').unwrap_or((host, "5432"));
        DbConfig {
            host: host.to_owned(),
            port: port.parse().unwrap(),
            name: pool.connect_options().get_database().unwrap().to_owned(),
            user: user.to_owned(),
            pass: pass.to_owned(),
        }
    }

    /// One world's database client task, driven like the engine drives it.
    struct World {
        tx: UnboundedSender<DbRequest>,
        rx: UnboundedReceiver<DbResponse>,
        leases: u32,
        /// The Grand Exchange's guide prices, as the task last sent them.
        #[cfg(all(since_647, before_742))]
        prices: Vec<(u16, i32)>,
        /// The Grand Exchange notices the task sent: (player, slots).
        #[cfg(all(since_647, before_742))]
        notices: Vec<(u64, rs_db::StockmarketState)>,
    }

    const HOPPER: &str = "hopper";

    impl World {
        async fn start(pool: &sqlx::PgPool, node_id: u8) -> Self {
            let (tx, req_rx) = unbounded_channel();
            let (resp_tx, rx) = unbounded_channel();
            let config = DbClientConfig {
                #[cfg(since_647)]
                direct_login: true,
                #[cfg(since_647)]
                endpoint: None,
                db: test_db_config(pool),
                node_id,
                pepper: AUTH_PEPPER.to_owned(),
                auto_register: false,
                auto_migrate: false,
                block_multilog: false,
            };
            tokio::spawn(db_client_task(config, req_rx, resp_tx));
            let mut world = World {
                tx,
                rx,
                leases: 0,
                #[cfg(all(since_647, before_742))]
                prices: Vec::new(),
                #[cfg(all(since_647, before_742))]
                notices: Vec::new(),
            };
            assert!(matches!(world.next().await, DbResponse::DbReady));
            // The world holds a lease before it accepts any login.
            assert_eq!(world.leases, 1);
            world
        }

        /// The next response, skipping lease renewals (but counting them) and
        /// guide prices (but keeping them).
        async fn next(&mut self) -> DbResponse {
            loop {
                let response = timeout(Duration::from_secs(10), self.rx.recv())
                    .await
                    .expect("db task stalled")
                    .expect("db task stopped");
                match response {
                    DbResponse::Lease { .. } => self.leases += 1,
                    #[cfg(all(since_647, before_742))]
                    DbResponse::StockmarketPrices(prices) => self.prices = prices,
                    #[cfg(all(since_647, before_742))]
                    DbResponse::StockmarketState { user37, state } => {
                        self.notices.push((user37, *state))
                    }
                    response => return response,
                }
            }
        }

        fn send_auth(&self, login: u32) {
            let _ = self.tx.send(DbRequest::Authenticate {
                login,
                user37: to_userhash(HOPPER),
                typed_email: false,
                password: "secret".into(),
                ip: [198, 51, 100, 1].into(),
                uid: None,
                device: Box::default(),
            });
        }

        async fn auth(&mut self) -> AuthResult {
            self.send_auth(0);
            match self.next().await {
                DbResponse::AuthResponse { result, .. } => result,
                _ => panic!("expected an auth response"),
            }
        }

        async fn load(&mut self) -> LoadResult {
            let _ = self.tx.send(DbRequest::Load {
                admission: None,
                login: 0,
                user37: to_userhash(HOPPER),
            });
            match self.next().await {
                DbResponse::LoadResponse { result, .. } => result,
                _ => panic!("expected a load response"),
            }
        }

        fn send_save(&self, x: i16, logout: bool) {
            let profile = profile_from_save(PlayerSave {
                x,
                ..PlayerSave::default()
            });
            let _ = self.tx.send(DbRequest::Save {
                user37: to_userhash(HOPPER),
                username: HOPPER.to_owned(),
                profile: Box::new(profile),
                binary: Vec::new(),
                logout,
            });
        }

        async fn save(&mut self, x: i16, logout: bool) -> SaveOutcome {
            self.send_save(x, logout);
            match self.next().await {
                DbResponse::SaveAck { outcome, .. } => outcome,
                _ => panic!("expected a save ack"),
            }
        }

        /// Sends a heartbeat with the player online, then waits on an auth
        /// round trip so the heartbeat has landed. Returns the players the
        /// world was told it lost.
        async fn heartbeat_online(&mut self) -> Vec<u64> {
            let _ = self.tx.send(DbRequest::WorldStatus {
                players: 1,
                maintenance: false,
                online: vec![to_userhash(HOPPER)],
                held: Vec::new(),
            });
            let mut lost = Vec::new();
            self.send_auth(0);
            loop {
                match self.next().await {
                    DbResponse::SessionsLost { users37 } => lost = users37,
                    DbResponse::Sanctions { .. } => {}
                    DbResponse::AuthResponse { .. } => return lost,
                    _ => panic!("unexpected response"),
                }
            }
        }

        /// Saves hopper with Grand Exchange steps `ops` as the engine does:
        /// in the save (a logout save with `logout`). Returns the outcome,
        /// and the book's copy of their slots that comes back.
        #[cfg(all(since_647, before_742))]
        async fn write_stockmarket(
            &mut self,
            ops: Vec<(i64, rs_db::StockmarketOp)>,
            logout: bool,
        ) -> (SaveOutcome, Option<rs_db::StockmarketState>) {
            let mut profile = profile_from_save(PlayerSave::default());
            profile.stockmarket.ops = ops;
            let _ = self.tx.send(DbRequest::Save {
                user37: to_userhash(HOPPER),
                username: HOPPER.to_owned(),
                profile: Box::new(profile),
                binary: Vec::new(),
                logout,
            });
            match self.next().await {
                DbResponse::SaveAck {
                    outcome,
                    stockmarket,
                    ..
                } => (outcome, stockmarket.map(|s| *s)),
                _ => panic!("expected a save ack"),
            }
        }

        /// The next Grand Exchange notice the task sends.
        #[cfg(all(since_647, before_742))]
        async fn notice(&mut self) -> (u64, rs_db::StockmarketState) {
            loop {
                if !self.notices.is_empty() {
                    return self.notices.remove(0);
                }
                let response = timeout(Duration::from_secs(10), self.rx.recv())
                    .await
                    .expect("no notice")
                    .expect("db task stopped");
                match response {
                    DbResponse::Lease { .. } => self.leases += 1,
                    DbResponse::StockmarketState { user37, state } => {
                        self.notices.push((user37, *state))
                    }
                    _ => panic!("unexpected response"),
                }
            }
        }

        /// Hopper's Grand Exchange slots as a login here loads them.
        #[cfg(all(since_647, before_742))]
        async fn loaded_stockmarket(&mut self) -> Vec<rs_db::StockmarketSlot> {
            match self.load().await {
                LoadResult::Loaded {
                    profile: Some(profile),
                    ..
                } => profile.stockmarket.state.slots,
                _ => panic!("expected hopper's save"),
            }
        }
    }

    fn loaded_x(result: LoadResult) -> Option<u16> {
        match result {
            LoadResult::Loaded { profile, .. } => Some(profile.map_or(0, |p| p.x)),
            _ => None,
        }
    }

    /// Two worlds on one database handing a player back and forth: the
    /// session claim refuses a second owner, refuses a stale world's saves,
    /// times out a dead world, and is released on shutdown.
    #[sqlx::test(migrator = "rs_db::MIGRATOR")]
    #[ignore = "needs DATABASE_URL"]
    async fn worlds_hand_over_a_player(pool: sqlx::PgPool) {
        let db = Db::from_pool(pool.clone());
        let hash = Passwords::new(AUTH_PEPPER).hash("secret").unwrap();
        db.create_player(&NewPlayer {
            name_hash: to_userhash(HOPPER),
            display_name: "Hopper",
            password_hash: &hash,
            staff_mod_level: 0,
            registration_ip: None,
        })
        .await
        .unwrap();

        let mut one = World::start(&pool, 1).await;
        let mut two = World::start(&pool, 2).await;

        // World 1 logs the player in and keeps a live heartbeat.
        assert!(matches!(
            one.auth().await,
            AuthResult::Accepted {
                left_other_world: None,
                ..
            }
        ));
        assert_eq!(loaded_x(one.load().await), Some(0));
        assert!(one.heartbeat_online().await.is_empty());

        // World 2 can't claim them while world 1 has them.
        assert!(matches!(two.load().await, LoadResult::Busy));
        assert_eq!(one.save(3100, false).await, SaveOutcome::Stored);

        // World 1's logout save ends the session; world 2 sees the hop and
        // the final save.
        assert_eq!(one.save(3200, true).await, SaveOutcome::Stored);
        match two.auth().await {
            AuthResult::Accepted {
                left_other_world: Some(ago),
                ..
            } => assert!(ago < Duration::from_secs(5)),
            _ => panic!("expected a recent hop"),
        }
        assert_eq!(loaded_x(two.load().await), Some(3200));
        assert!(two.heartbeat_online().await.is_empty());
        assert!(matches!(one.load().await, LoadResult::Busy));

        // A live world's lease keeps its players: world 2 renews its
        // heartbeat on its own even if a stale one is forced on it.
        sqlx::query("UPDATE world_status SET updated_at = now() - interval '2 minutes'")
            .execute(&pool)
            .await
            .unwrap();
        sleep(LEASE_INTERVAL + Duration::from_secs(1)).await;
        assert!(matches!(one.load().await, LoadResult::Busy));

        // A world that went silent (9) loses them: world 1 takes over, and
        // world 2, which still thinks it has them, learns it lost them.
        sqlx::query("UPDATE players SET online_node = 9")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO world_status (node_id, players, updated_at)
             VALUES (9, 1, now() - interval '2 minutes')",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(loaded_x(one.load().await), Some(3200));
        assert_eq!(two.heartbeat_online().await, vec![to_userhash(HOPPER)]);
        assert!(two.leases >= 2, "the lease task renews on its own");

        // A login that never entered releases its claim.
        let _ = one.tx.send(DbRequest::Release {
            user37: to_userhash(HOPPER),
        });
        one.auth().await;
        assert_eq!(loaded_x(two.load().await), Some(3200));

        // A clean shutdown releases what the world held and retires it.
        drop(two.tx);
        while let Some(response) = two.rx.recv().await {
            assert!(matches!(response, DbResponse::Lease { .. }));
        }
        assert!(
            !db.live_worlds(60)
                .await
                .unwrap()
                .iter()
                .any(|w| w.node_id == 2)
        );
        assert_eq!(loaded_x(one.load().await), Some(3200));
    }

    /// A world reads the Grand Exchange's guide prices, 2011-05-12's
    /// (migration 0053), each time it connects and before it takes logins,
    /// so the exchange has them from its first offer.
    #[cfg(all(since_647, before_742))]
    #[sqlx::test(migrator = "rs_db::MIGRATOR")]
    #[ignore = "needs DATABASE_URL"]
    async fn a_world_reads_the_guide_prices_when_it_connects(pool: sqlx::PgPool) {
        let world = World::start(&pool, 1).await;
        let prices: std::collections::HashMap<u16, i32> = world.prices.iter().copied().collect();
        assert_eq!(prices.len(), 3415, "one for each obj on the exchange");
        assert_eq!(prices.get(&453), Some(&214), "coal");
    }

    /// Rev-647: two worlds on one database share the Grand Exchange's book.
    /// World 1 holds hopper and places their offer; world 2, which does not
    /// hold them, has its steps for them refused, and restarts without
    /// writing anything. A buyer on world 2 trades with hopper's offer, and
    /// world 1 hears of it at once. The offer, traded, goes to world 2 when
    /// hopper moves there.
    #[cfg(all(since_647, before_742))]
    #[sqlx::test(migrator = "rs_db::MIGRATOR")]
    #[ignore = "needs DATABASE_URL"]
    async fn two_worlds_never_overwrite_each_others_stockmarket_rows(pool: sqlx::PgPool) {
        use rs_db::StockmarketOp::{Abort, Place};
        let db = Db::from_pool(pool.clone());
        let hash = Passwords::new(AUTH_PEPPER).hash("secret").unwrap();
        for (name_hash, display_name) in [(to_userhash(HOPPER), "Hopper"), (77, "Buyer")] {
            db.create_player(&NewPlayer {
                name_hash,
                display_name,
                password_hash: &hash,
                staff_mod_level: 0,
                registration_ip: None,
            })
            .await
            .unwrap();
        }
        // Selling 1000 coal at 228 each.
        let sale = (
            1,
            Place {
                slot: 2,
                sell: true,
                obj: 453,
                count: 1000,
                price: 228,
            },
        );
        let rows = || async {
            sqlx::query_as::<_, (i16, i32, i32)>(
                "SELECT slot, obj, completed_count FROM stockmarket_slots ORDER BY slot",
            )
            .fetch_all(&pool)
            .await
            .unwrap()
        };

        // The engine records the coins obj from the cache before any save.
        crate::stockmarket::set_coins_obj(995);
        let mut one = World::start(&pool, 1).await;
        let mut two = World::start(&pool, 2).await;
        assert!(matches!(one.auth().await, AuthResult::Accepted { .. }));
        assert_eq!(loaded_x(one.load().await), Some(0));
        assert!(one.heartbeat_online().await.is_empty());

        let (outcome, book) = one.write_stockmarket(vec![sale], false).await;
        assert_eq!(outcome, SaveOutcome::Stored);
        let book = book.expect("the book's copy comes back with the save");
        assert_eq!((book.op_seq, book.slots.len()), (1, 1));
        assert_eq!(rows().await, [(2, 453, 0)]);

        // World 2 doesn't hold hopper.
        let abort = (2, Abort { slot: 2 });
        assert_eq!(
            two.write_stockmarket(vec![abort], false).await,
            (SaveOutcome::NotOwner, None)
        );
        assert_eq!(
            rows().await,
            [(2, 453, 0)],
            "world 2 changed world 1's offer"
        );

        // A world restarting writes nothing.
        drop(two.tx);
        while two.rx.recv().await.is_some() {}
        let mut two = World::start(&pool, 2).await;
        assert!(one.heartbeat_online().await.is_empty());
        assert_eq!(rows().await, [(2, 453, 0)], "a restart changed the offer");

        // A buyer on world 2 takes 400 at 230: world 1 is told.
        db.claim_session(77, 2, 60).await.unwrap();
        let buy = PlayerSave {
            stockmarket_ops: vec![(
                1,
                Place {
                    slot: 0,
                    sell: false,
                    obj: 453,
                    count: 400,
                    price: 230,
                },
            )],
            stockmarket_coins: 995,
            ..PlayerSave::default()
        };
        assert_eq!(
            db.store_save(77, 2, &buy).await.unwrap(),
            SaveResult::Stored
        );
        let (user37, traded) = one.notice().await;
        assert_eq!(user37, to_userhash(HOPPER));
        assert_eq!(
            (
                traded.slots[0].completed_count,
                traded.slots[0].completed_gold
            ),
            (400, 400 * 228),
            "at hopper's price, the earlier offer's"
        );
        assert!(traded.slots[0].rev > book.slots[0].rev);
        assert_eq!(rows().await, [(0, 453, 400), (2, 453, 400)]);

        // World 1's logout save, its step sent again, hands hopper and their
        // offer to world 2.
        one.write_stockmarket(vec![sale], true).await;
        assert!(matches!(two.auth().await, AuthResult::Accepted { .. }));
        assert_eq!(two.loaded_stockmarket().await, traded.slots);
    }

    /// A flood of logins never holds up a save, and a login past the queue
    /// is turned away at once.
    #[sqlx::test(migrator = "rs_db::MIGRATOR")]
    #[ignore = "needs DATABASE_URL"]
    async fn login_flood_spares_saves(pool: sqlx::PgPool) {
        let db = Db::from_pool(pool.clone());
        let hash = Passwords::new(AUTH_PEPPER).hash("secret").unwrap();
        db.create_player(&NewPlayer {
            name_hash: to_userhash(HOPPER),
            display_name: "Hopper",
            password_hash: &hash,
            staff_mod_level: 0,
            registration_ip: None,
        })
        .await
        .unwrap();

        let mut world = World::start(&pool, 1).await;
        assert!(matches!(world.auth().await, AuthResult::Accepted { .. }));
        assert_eq!(loaded_x(world.load().await), Some(0));

        let flood = (MAX_AUTH_RUNNING + MAX_AUTH_WAITING + 1) as u32;
        for login in 1..=flood {
            world.send_auth(login);
        }
        world.send_save(3100, false);
        let mut checked = 0;
        let mut busy = Vec::new();
        loop {
            match world.next().await {
                DbResponse::AuthResponse {
                    login,
                    result: AuthResult::Busy,
                } => busy.push(login),
                DbResponse::AuthResponse { .. } => checked += 1,
                DbResponse::SaveAck { outcome, .. } => {
                    assert_eq!(outcome, SaveOutcome::Stored);
                    break;
                }
                _ => panic!("unexpected response"),
            }
        }
        assert_eq!(busy, [flood]);
        assert!(
            checked < flood - 1,
            "the save waited on all {checked} password checks"
        );
    }

    /// With the database down, the task must still finish once the engine
    /// hangs up, or a shutdown would wait on it forever.
    #[tokio::test]
    async fn offline_wait_ends_when_the_engine_hangs_up() {
        let (tx, mut rx) = unbounded_channel();
        let (resp_tx, mut resp_rx) = unbounded_channel();
        let _ = tx.send(DbRequest::Release { user37: 1 });
        assert!(wait_offline(Duration::from_millis(50), &mut rx, &resp_tx).await);
        assert!(rx.try_recv().is_err(), "requests are handled while offline");

        drop(tx);
        let wait = wait_offline(Duration::from_secs(60), &mut rx, &resp_tx);
        let done = timeout(Duration::from_secs(1), wait).await;
        assert_eq!(
            done.ok(),
            Some(false),
            "returns at once, not after the delay"
        );
        assert!(resp_rx.try_recv().is_err());
    }

    #[test]
    fn short_arrays_are_padded() {
        let back = profile_from_save(PlayerSave::default());
        assert_eq!(back.levels, [1; STAT_COUNT]);
        assert_eq!(back.stats, [0; STAT_COUNT]);
        assert!(back.invs.is_empty());
    }
}
