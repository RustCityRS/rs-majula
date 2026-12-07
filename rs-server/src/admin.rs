use crate::recovery;
use crate::{ConnectionGuard, REVISION};
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream;
use rand::random;
use rs_admin_api::ModAction as ApiModAction;
use rs_admin_api::transfer as api_transfer;
use rs_admin_api::{
    AccountActivity, AccountsLookup, ActivityHour, ActivityLookup, AnticheatLeader,
    AnticheatLookup, BannedLink, Broadcast, CancelReboot, ChainLink, ChatLookup, ChatRecord,
    CheckPatterns, ControlsSet, EdgeItem, Evasion, EvasionLookup, GraphAccount, Health, HeldIn,
    HiscoreRow, HiscoreStanding, HiscoresChange, HiscoresLookup, Holder, HoldersLookup, InvSheet,
    ItemCirculation, ItemForms, ItemHolders, ItemLine, ItemTrace, KeptOff, KeptOffLookup, Kick,
    LinkBetween, LinkChainLookup, LinkedAccount, LinkedLookup, LinkedTransfer, Links, LinksLookup,
    LiveReplay, LoginAddress, LoginDeviceSeen, MAX_RESTORE_ITEMS, MAX_SWITCH_SCRIPTS, Maintenance,
    ModOutcome, Moderate, ModerationLookup, ModerationRecord, Multilog, MultilogLookup, ObjLine,
    ObjSearch, OnlinePlayer, Outcome, PasswordReset, PlayTurns, PlayerEdit, PlayerEditRequest,
    PlayerLookup, PlayerRecord, PlayerSearch, PlayerSheet, ProgressLookup, ProgressPoint, Reboot,
    ReceiversLookup, ReloadScripts, ReplayGet, ReplayLookup, ReplayStorage, ReplayStorageLookup,
    ReplaySummary, ReportLookup, ReportRecord, ResetIssued, Rollback, Sanction, SanctionsLookup,
    SavePointLine, SavePointLookup, SavePointsLookup, ScriptsReloaded, SessionClaim, SessionLookup,
    SessionState, SetControls, SheetLookup, StaffAccountRecord, StaffAccountsLookup, StatLine,
    TimelineEntry, TimelineLookup, TopReceiver, TotalsLookup, TraceLine, TraceLookup, TradeEdge,
    TradeGraph, TradeGraphLookup, TransferLookup, Unstick, Verifier, WealthLine, WealthLookup,
    WorldControls, WorldStatus, path,
};
use rs_admin_api::{ClaimCheck, RecoveryCheck, RecoveryEvidence, Verdict};
use rs_admin_api::{ScriptErrorGroup, ScriptErrorLookup, ScriptErrorRecord, ScriptErrorsLookup};
use rs_admin_api::{chat_channel_name, utc_time};
use rs_db::transfer as db_transfer;
use rs_db::{
    Db, DbConfig, ModAction, Passwords, TimelineCursor, code_from_bits, lobby_id, validate_name,
};
use rs_engine::ModOutcome as EngineModOutcome;
use rs_engine::console::{self, Change};
use rs_engine::controls::{self, Controls};
use rs_engine::support::Unstick as EngineUnstick;
use rs_engine::watch::playback::{self, Builder};
use rs_engine::{
    DbRequest, Engine, LoadResult, PlayerProfile, SaveOutcome, SyncOutcome, TAKEOVER_AFTER_SECS,
    TickStats, profile_from_save,
};
use rs_util::base37::{is_valid_userhash, to_raw_username, to_screen_name, to_userhash};
use serde_json::Map;
use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::iter;
use std::mem;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{Mutex as AsyncMutex, oneshot, watch};
use tokio::task::spawn_blocking;
use tokio::time::{sleep, timeout};
use tower_http::compression::CompressionLayer;
use tracing::{info, warn};

/// The exit code of a world that was shut down rather than rebooted. Its
/// systemd unit names it in `RestartPreventExitStatus` (and
/// `SuccessExitStatus`), so the world stays off until it's started again.
pub const STAY_DOWN_EXIT: i32 = 3;

/// Whether the countdown going on is a shutdown (see [`STAY_DOWN_EXIT`]).
pub static STAY_DOWN: AtomicBool = AtomicBool::new(false);

/// Work for the engine thread to run between ticks, with the engine to itself.
pub type EngineJob = Box<dyn FnOnce(&mut Engine) + Send>;

/// How long a request waits on the engine (or its database) before it's
/// answered as unavailable.
const ENGINE_TIMEOUT: Duration = Duration::from_secs(10);

/// Request bodies are a few small JSON fields.
const MAX_BODY: usize = 16 << 10;

/// The longest a reboot may be scheduled ahead: ten hours, inside the
/// client's countdown (a u16 of ticks, about 10.9 hours).
const MAX_REBOOT_SECS: u32 = 36_000;

/// The longest broadcast, in characters.
const MAX_BROADCAST_CHARS: usize = 400;

/// The longest mute or ban: 10 years, as in game.
const MAX_MOD_HOURS: i32 = 87_600;

/// The longest reboot reason, in characters.
const MAX_REASON_CHARS: usize = 80;

/// The longest reason logged with a moderation command, in characters.
const MAX_MOD_REASON_CHARS: usize = 300;

/// The longest kill switch pattern, in characters.
const MAX_PATTERN_CHARS: usize = 100;

/// The longest login lockdown: a year.
const MAX_LOCKDOWN_HOURS: u32 = 8760;

/// The most accounts and addresses a links lookup returns.
const MAX_LINKS: u32 = 100;

/// The most rows a lookup returns.
const MAX_LOOKUP_ROWS: u32 = 200;

/// Database connections kept for lookups, apart from the game's own.
const LOOKUP_CONNECTIONS: u32 = 2;

/// How long a lookup's statement may run: they share the database with the
/// game's saves, so a slow one is cut off sooner than the game's own.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);

/// Ticks the health summary covers: a minute's worth.
const HEALTH_TICKS: usize = 100;

/// The game tick, and the length a tick may take before it overruns.
const TICK_BUDGET_MS: f32 = 600.0;

struct AdminState {
    verifier: Verifier,
    jobs: UnboundedSender<EngineJob>,
    node_id: u8,
    members: bool,
    started: Instant,
    db: Db,
    ticks: Mutex<VecDeque<f32>>,
    connections: ConnectionGuard,
    sys: Mutex<Option<System>>,
    pid: Option<Pid>,
    reboot_reason: Mutex<Option<String>>,
    spectates: Mutex<HashMap<String, Arc<AsyncMutex<Spectate>>>>,
    passwords: Passwords,
    reloading: AsyncMutex<()>,
    building: AsyncMutex<()>,
}

impl AdminState {
    fn health(&self) -> Health {
        let ticks = self.ticks.lock().unwrap_or_else(|e| e.into_inner());
        let count = ticks.len().max(1) as f32;
        Health {
            tick_ms: ticks.iter().sum::<f32>() / count,
            tick_max_ms: ticks.iter().copied().fold(0.0, f32::max),
            overruns: ticks.iter().filter(|&&ms| ms > TICK_BUDGET_MS).count() as u32,
            memory_bytes: self.resident_bytes(),
            connections: self.connections.active() as u32,
        }
    }

    fn resident_bytes(&self) -> Option<u64> {
        let pid = self.pid?;
        let mut sys = self.sys.lock().ok()?;
        let sys = sys.as_mut()?;
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_memory(),
        );
        sys.process(pid).map(|p| p.memory())
    }
}

/// Keeps the last [`HEALTH_TICKS`] tick times for the health summary.
async fn record_ticks(mut stats: watch::Receiver<TickStats>, state: Arc<AdminState>) {
    while stats.changed().await.is_ok() {
        let ms = stats.borrow_and_update().total_ms as f32;
        let mut ticks = state.ticks.lock().unwrap_or_else(|e| e.into_inner());
        if ticks.len() == HEALTH_TICKS {
            ticks.pop_front();
        }
        ticks.push_back(ms);
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn serve(
    host: String,
    port: u16,
    secret: String,
    jobs: UnboundedSender<EngineJob>,
    node_id: u8,
    members: bool,
    db: DbConfig,
    pepper: String,
    stats: watch::Receiver<TickStats>,
    connections: ConnectionGuard,
) {
    let listener = match TcpListener::bind((host.as_str(), port)).await {
        Ok(l) => l,
        Err(e) => {
            warn!("Failed to bind the admin API on: {}:{} - {}", host, port, e);
            return;
        }
    };
    info!("Admin API available at: http://{}:{}", host, port);
    let state = Arc::new(AdminState {
        verifier: Verifier::new(&secret),
        jobs,
        node_id,
        members,
        started: Instant::now(),
        db: Db::connect_lazy_with_timeout(&db, LOOKUP_CONNECTIONS, LOOKUP_TIMEOUT),
        ticks: Mutex::new(VecDeque::with_capacity(HEALTH_TICKS)),
        connections,
        sys: Mutex::new(System::new().ok()),
        pid: sysinfo::get_current_pid().ok(),
        reboot_reason: Mutex::default(),
        spectates: Mutex::default(),
        passwords: Passwords::new(&pepper),
        reloading: AsyncMutex::new(()),
        building: AsyncMutex::new(()),
    });
    tokio::spawn(record_ticks(stats, state.clone()));
    let router = Router::new()
        .route(path::STATUS, get(status))
        .route(path::PLAYERS, get(players))
        .route(path::REBOOT, post(reboot))
        .route(path::CANCEL_REBOOT, post(cancel_reboot))
        .route(path::BROADCAST, post(broadcast))
        .route(path::KICK, post(kick))
        .route(path::MODERATE, post(moderate))
        .route(path::MAINTENANCE, post(maintenance))
        .route(path::CONTROLS, post(set_controls))
        .route(path::CONTROLS_CHECK, post(check_patterns))
        .route(path::PLAYER, post(player_lookup))
        .route(path::PLAYER_SEARCH, post(player_search))
        .route(path::MODERATION, post(moderation_lookup))
        .route(path::SANCTIONS, post(sanctions_lookup))
        .route(path::CHAT, post(chat_lookup))
        .route(path::REPORTS, post(reports_lookup))
        .route(path::TIMELINE, post(timeline_lookup))
        .route(path::LINKS, post(links_lookup))
        .route(path::LINK_CHAIN, post(link_chain_lookup))
        .route(path::EVASION, post(evasion_lookup))
        .route(path::MULTILOG, post(multilog_lookup))
        .route(path::LINKED_TRANSFERS, post(transfers_lookup))
        .route(path::STAFF_ACCOUNTS, post(staff_accounts_lookup))
        .route(path::LINKED, post(linked_lookup))
        .route(path::REPLAYS, post(replays_lookup))
        .route(path::REPLAY, post(replay_lookup))
        .route(path::REPLAY_STORAGE, post(replay_storage))
        .route(
            path::REPLAY_DATA,
            post(replay_data).layer(CompressionLayer::new()),
        )
        .route(
            path::LIVE_REPLAY,
            post(live_replay).layer(CompressionLayer::new()),
        )
        .route(path::ANTICHEAT, post(anticheat_lookup))
        .route(path::ACCOUNTS, post(accounts_lookup))
        .route(path::PLAYER_SHEET, post(player_sheet))
        .route(path::RECOVERY_CHECK, post(recovery_check))
        .route(path::PLAYER_EDIT, post(player_edit))
        .route(path::OBJ_SEARCH, post(obj_search))
        .route(path::SESSION, post(session_lookup))
        .route(path::UNSTICK, post(unstick))
        .route(path::SAVE_POINTS, post(save_points_lookup))
        .route(path::SAVE_POINT, post(save_point_sheet))
        .route(path::ROLLBACK, post(rollback))
        .route(path::PASSWORD_RESET, post(password_reset))
        .route(path::WEALTH, post(wealth_lookup))
        .route(path::PROGRESS, post(progress_lookup))
        .route(path::ACTIVITY, post(activity_lookup))
        .route(path::ITEM_TRACE, post(item_trace))
        .route(path::ITEM_HOLDERS, post(item_holders))
        .route(path::ITEM_TOTALS, post(item_totals))
        .route(path::TRADE_GRAPH, post(trade_graph))
        .route(path::TOP_RECEIVERS, post(top_receivers))
        .route(path::HISCORES, post(hiscores_lookup))
        .route(path::HISCORES_CHANGE, post(hiscores_change))
        .route(path::HISCORES_KEPT_OFF, post(hiscores_kept_off))
        .route(path::RELOAD_SCRIPTS, post(reload_scripts))
        .route(path::SCRIPT_ERRORS, post(script_errors_lookup))
        .route(path::SCRIPT_ERROR, post(script_error_lookup))
        .layer(middleware::from_fn_with_state(state.clone(), authenticate))
        .with_state(state);
    if let Err(e) = axum::serve(listener, router).await {
        warn!("Admin API stopped: {}", e);
    }
}

/// Refuses any request that isn't signed with the shared secret, is stale,
/// or replays a nonce already used.
async fn authenticate(State(state): State<Arc<AdminState>>, req: Request, next: Next) -> Response {
    let (parts, body) = req.into_parts();
    let Ok(body) = to_bytes(body, MAX_BODY).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let path = parts
        .uri
        .path_and_query()
        .map_or(parts.uri.path(), |p| p.as_str());
    let header = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok());
    if let Err(reason) = state
        .verifier
        .check(header, parts.method.as_str(), path, &body)
    {
        warn!("Admin API refused {} {}: {}", parts.method, path, reason);
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(Request::from_parts(parts, Body::from(body))).await
}

/// Runs `f` on the engine between ticks and returns what it does. Once
/// nobody waits for it (timed out, or the request was dropped) it's skipped,
/// so a stall doesn't leave the engine a backlog of answers nobody wants.
async fn on_engine<T: Send + 'static>(
    state: &AdminState,
    f: impl FnOnce(&mut Engine) -> T + Send + 'static,
) -> Result<T, StatusCode> {
    let (tx, rx) = oneshot::channel();
    state
        .jobs
        .send(Box::new(move |engine| {
            if !tx.is_closed() {
                let _ = tx.send(f(engine));
            }
        }))
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    match timeout(ENGINE_TIMEOUT, rx).await {
        Ok(Ok(value)) => Ok(value),
        _ => Err(StatusCode::SERVICE_UNAVAILABLE),
    }
}

/// `300` -> `5:00`, `3725` -> `1:02:05`.
fn clock(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Seconds a game tick lasts.
const TICK_SECS: f64 = 0.6;

/// A staff-supplied line with control characters dropped, or `None` if
/// nothing is left.
fn clean_line(text: &str) -> Option<String> {
    let text: String = text.trim().chars().filter(|c| !c.is_control()).collect();
    (!text.is_empty()).then_some(text)
}

fn world_status(state: &AdminState, engine: &Engine) -> WorldStatus {
    let players = engine
        .player_list
        .players
        .iter()
        .flatten()
        .filter(|active| !active.player.bot)
        .count() as u32;
    WorldStatus {
        node_id: state.node_id,
        revision: REVISION.to_owned(),
        members: state.members,
        players,
        uptime_secs: state.started.elapsed().as_secs(),
        reboot_in_secs: engine
            .is_pending_shutdown()
            .then(|| (engine.shutdown_ticks_remaining().max(0) as f64 * TICK_SECS) as u32),
        shutting_down: engine.is_shutdown(),
        stays_down: engine.is_pending_shutdown() && STAY_DOWN.load(Ordering::Relaxed),
        maintenance: engine.maintenance_mode,
        reboot_reason: engine
            .is_pending_shutdown()
            .then(|| state.reboot_reason.lock().ok()?.clone())
            .flatten(),
        // Filled in off the engine: reading the memory is a system call.
        health: None,
        controls: Some(WorldControls {
            switches: engine.controls.patterns().to_vec(),
            min_account_age_hours: engine.controls.min_account_age_hours,
        }),
        control_matches: Some(
            engine
                .controls
                .matched()
                .iter()
                .map(|&n| n as u32)
                .collect(),
        ),
    }
}

async fn status(State(state): State<Arc<AdminState>>) -> Result<Json<WorldStatus>, StatusCode> {
    let s = state.clone();
    let mut status = on_engine(&state, move |engine| world_status(&s, engine)).await?;
    status.health = Some(state.health());
    Ok(Json(status))
}

async fn players(
    State(state): State<Arc<AdminState>>,
) -> Result<Json<Vec<OnlinePlayer>>, StatusCode> {
    on_engine(&state, |engine| {
        engine
            .player_list
            .players
            .iter()
            .flatten()
            .filter(|active| !active.player.bot)
            .map(|active| {
                let coord = active.player.pathing.coord;
                OnlinePlayer {
                    name: to_screen_name(&active.player.uid.username()),
                    staff_level: active.player.staff_mod_level as u8,
                    x: coord.x(),
                    z: coord.z(),
                    level: coord.y(),
                    muted: active.is_muted(),
                    replay: active.watch.recording_id().map(|id| id.to_string()),
                }
            })
            .collect()
    })
    .await
    .map(Json)
}

async fn reboot(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<Reboot>,
) -> Result<Json<Outcome>, StatusCode> {
    if req.seconds > MAX_REBOOT_SECS {
        return Ok(Json(Outcome::refused(format!(
            "A reboot can be at most {MAX_REBOOT_SECS} seconds away."
        ))));
    }
    let reason = req.reason.as_deref().and_then(clean_line);
    if reason
        .as_ref()
        .is_some_and(|r| r.chars().count() > MAX_REASON_CHARS)
    {
        return Ok(Json(Outcome::refused(format!(
            "A reboot reason can be at most {MAX_REASON_CHARS} characters."
        ))));
    }
    let s = state.clone();
    on_engine(&state, move |engine| {
        if engine.is_shutdown() {
            return Outcome::refused("The world is already shutting down.");
        }
        if let Some(refused) = shutdown_held(engine, req.actor.staff_level) {
            return refused;
        }
        let clocks = (u64::from(req.seconds) * 1000).div_ceil(600);
        engine.reboot_timer(clocks);
        STAY_DOWN.store(req.stay_down, Ordering::Relaxed);
        let what = if req.stay_down {
            "Shutting down"
        } else {
            "Rebooting"
        };
        let message = match &reason {
            Some(reason) => format!("{what} in {}: {reason}", clock(req.seconds)),
            None => format!("{what} in {}.", clock(req.seconds)),
        };
        // Players see the countdown either way; a reason also goes out as a
        // message beside it.
        if reason.is_some() {
            engine.broadcast(&message);
        }
        *s.reboot_reason.lock().unwrap_or_else(|e| e.into_inner()) = reason;
        info!(
            "{} scheduled a {} in {}s from the admin console",
            req.actor.name,
            if req.stay_down { "shutdown" } else { "reboot" },
            req.seconds
        );
        Outcome::ok(message)
    })
    .await
    .map(Json)
}

/// Refuses a change to a shutdown on its way unless `actor` (a staff level)
/// is a maintainer: only they shut worlds down.
fn shutdown_held(engine: &Engine, actor: u8) -> Option<Outcome> {
    (engine.is_pending_shutdown() && STAY_DOWN.load(Ordering::Relaxed) && actor < MAINTAINER).then(
        || {
            Outcome::refused(
                "A maintainer is shutting this world down: only a maintainer can change that.",
            )
        },
    )
}

async fn cancel_reboot(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<CancelReboot>,
) -> Result<Json<Outcome>, StatusCode> {
    let s = state.clone();
    on_engine(&state, move |engine| {
        if engine.is_shutdown() {
            Outcome::refused("The reboot has already begun.")
        } else if let Some(refused) = shutdown_held(engine, req.actor.staff_level) {
            refused
        } else if engine.cancel_reboot() {
            *s.reboot_reason.lock().unwrap_or_else(|e| e.into_inner()) = None;
            STAY_DOWN.store(false, Ordering::Relaxed);
            info!(
                "{} cancelled the reboot from the admin console",
                req.actor.name
            );
            Outcome::ok("Reboot cancelled.")
        } else {
            Outcome::refused("No reboot is scheduled.")
        }
    })
    .await
    .map(Json)
}

async fn broadcast(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<Broadcast>,
) -> Result<Json<Outcome>, StatusCode> {
    let message: String = req
        .message
        .trim()
        .chars()
        .filter(|&c| c == '\n' || !c.is_control())
        .collect();
    if message.is_empty() || message.chars().count() > MAX_BROADCAST_CHARS {
        return Ok(Json(Outcome::refused(format!(
            "A broadcast must be 1 to {MAX_BROADCAST_CHARS} characters."
        ))));
    }
    on_engine(&state, move |engine| {
        engine.broadcast(&message);
        info!(
            "{} broadcast from the admin console: {}",
            req.actor.name, message
        );
        Outcome::ok("Sent.")
    })
    .await
    .map(Json)
}

async fn kick(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<Kick>,
) -> Result<Json<Outcome>, StatusCode> {
    let target37 = to_userhash(&req.name);
    if !is_valid_userhash(target37) {
        return Ok(Json(Outcome::refused("That isn't a valid name.")));
    }
    on_engine(&state, move |engine| {
        let name = to_screen_name(&req.name);
        let Some(target) = engine
            .find_pid_by_user37(target37)
            .and_then(|pid| engine.get_player_mut(pid))
        else {
            return Outcome::refused(format!("{name} isn't on this world."));
        };
        if target.player.staff_mod_level as u8 >= req.actor.staff_level {
            return Outcome::refused(format!("{name} is staff of your level or above."));
        }
        if !target.player.logout_sent {
            target.logout();
        }
        info!("{} kicked {} from the admin console", req.actor.name, name);
        Outcome::ok(format!("Kicked {name}."))
    })
    .await
    .map(Json)
}

async fn moderate(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<Moderate>,
) -> Result<Json<ModOutcome>, StatusCode> {
    let target37 = to_userhash(&req.name);
    let hours = req.hours.unwrap_or(0);
    let action = match req.action {
        ApiModAction::Mute => ModAction::Mute { hours },
        ApiModAction::Unmute => ModAction::Unmute,
        ApiModAction::Ban => ModAction::Ban { hours },
        ApiModAction::Unban => ModAction::Unban,
    };
    if !is_valid_userhash(target37)
        || (action.hours().is_some() && !(1..=MAX_MOD_HOURS).contains(&hours))
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let reason = req
        .reason
        .as_deref()
        .and_then(clean_line)
        .map(|r| r.chars().take(MAX_MOD_REASON_CHARS).collect());
    let moderator37 = to_userhash(&req.actor.name);
    let by_level = req.actor.staff_level;
    let (reply, outcome) = oneshot::channel();
    let sent = on_engine(&state, move |engine| match &engine.db_tx {
        Some(tx) => tx
            .send(DbRequest::Moderate {
                moderator37,
                by_level,
                target37,
                action,
                reason,
                reply: Some(reply),
            })
            .is_ok(),
        None => false,
    })
    .await?;
    if !sent {
        return Ok(Json(ModOutcome::Offline));
    }
    let outcome = match timeout(ENGINE_TIMEOUT, outcome).await {
        Ok(Ok(EngineModOutcome::Done)) => ModOutcome::Done,
        Ok(Ok(EngineModOutcome::Refused)) => ModOutcome::Refused,
        Ok(Ok(EngineModOutcome::Offline)) | Ok(Err(_)) => ModOutcome::Offline,
        Err(_) => ModOutcome::Pending,
    };
    info!(
        "{} ran {} on {} from the admin console: {:?}",
        req.actor.name,
        action.name(),
        req.name,
        outcome
    );
    Ok(Json(outcome))
}

async fn maintenance(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<Maintenance>,
) -> Result<Json<Outcome>, StatusCode> {
    on_engine(&state, move |engine| {
        if engine.maintenance_mode == req.enabled {
            return Outcome::ok(if req.enabled {
                "Logins were already closed."
            } else {
                "Logins were already open."
            });
        }
        engine.maintenance_mode = req.enabled;
        info!(
            "{} {} logins from the admin console",
            req.actor.name,
            if req.enabled { "closed" } else { "reopened" }
        );
        Outcome::ok(if req.enabled {
            "Logins closed. Players already on stay, and staff can still log in."
        } else {
            "Logins open again."
        })
    })
    .await
    .map(Json)
}

/// Replaces the kill switches and login lockdown. Refuses (changing nothing)
/// a pattern that is empty, too long, or matches too many scripts.
async fn set_controls(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<SetControls>,
) -> Result<Json<Result<ControlsSet, String>>, StatusCode> {
    let controls = req.controls;
    if controls.switches.len() > controls::MAX_SWITCHES {
        return Ok(Json(Err(format!(
            "A world takes at most {} kill switches.",
            controls::MAX_SWITCHES
        ))));
    }
    if let Some(bad) = controls
        .switches
        .iter()
        .find(|p| p.trim().is_empty() || p.chars().count() > MAX_PATTERN_CHARS)
    {
        return Ok(Json(Err(format!(
            "\"{bad}\" isn't a pattern: they're 1 to {MAX_PATTERN_CHARS} characters."
        ))));
    }
    if controls.min_account_age_hours > MAX_LOCKDOWN_HOURS {
        return Ok(Json(Err(format!(
            "A lockdown can turn away accounts at most {MAX_LOCKDOWN_HOURS} hours old."
        ))));
    }
    let actor = req.actor.name;
    on_engine(&state, move |engine| {
        let counts: Vec<usize> = controls
            .switches
            .iter()
            .map(|p| Controls::matches(p, &engine.scripts))
            .collect();
        if let Some((p, n)) = controls
            .switches
            .iter()
            .zip(&counts)
            .find(|&(_, &n)| n > MAX_SWITCH_SCRIPTS)
        {
            return Err(format!(
                "\"{p}\" matches {n} scripts, more than the {MAX_SWITCH_SCRIPTS} a switch may turn off."
            ));
        }
        let changed = engine.controls.patterns() != controls.switches.as_slice()
            || engine.controls.min_account_age_hours != controls.min_account_age_hours;
        engine.controls.min_account_age_hours = controls.min_account_age_hours;
        let matched = engine
            .controls
            .set_switches(controls.switches.clone(), &engine.scripts);
        if changed {
            info!(
                "{} set the kill switches to {:?} and the login lockdown to {}h from the admin console",
                actor, controls.switches, controls.min_account_age_hours
            );
        }
        Ok(ControlsSet {
            matched: matched.into_iter().map(|n| n as u32).collect(),
        })
    })
    .await
    .map(Json)
}

/// How many scripts each pattern would switch off here, changing nothing.
async fn check_patterns(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<CheckPatterns>,
) -> Result<Json<Vec<u32>>, StatusCode> {
    if req.patterns.len() > controls::MAX_SWITCHES
        || req
            .patterns
            .iter()
            .any(|p| p.chars().count() > MAX_PATTERN_CHARS)
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    on_engine(&state, move |engine| {
        req.patterns
            .iter()
            .map(|p| Controls::matches(p, &engine.scripts) as u32)
            .collect()
    })
    .await
    .map(Json)
}

/// A lookup's database failure: logged, and answered as the database being
/// out of reach.
fn db_failed(e: rs_db::Error) -> StatusCode {
    warn!("Admin lookup failed: {}", e);
    StatusCode::BAD_GATEWAY
}

/// `name` as a base37 name hash, if it could be a player's.
fn name_hash(name: &str) -> Result<u64, StatusCode> {
    let hash = to_userhash(name);
    if is_valid_userhash(hash) {
        Ok(hash)
    } else {
        Err(StatusCode::UNPROCESSABLE_ENTITY)
    }
}

fn node(id: Option<i16>) -> Option<u8> {
    id.and_then(|id| u8::try_from(id).ok())
}

async fn player_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<PlayerLookup>,
) -> Result<Json<Option<PlayerRecord>>, StatusCode> {
    let record = state
        .db
        .player_record(name_hash(&req.name)?)
        .await
        .map_err(db_failed)?;
    Ok(Json(record.map(player_record)))
}

async fn player_search(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<PlayerSearch>,
) -> Result<Json<Vec<PlayerRecord>>, StatusCode> {
    let rows = state
        .db
        .players_by_prefix(
            name_hash(&req.prefix)?,
            i64::from(req.limit.clamp(1, MAX_LOOKUP_ROWS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(rows.into_iter().map(player_record).collect()))
}

fn player_record(p: rs_db::PlayerRecord) -> PlayerRecord {
    PlayerRecord {
        name: p.display_name,
        staff_level: p.staff_mod_level.clamp(0, 255) as u8,
        registered_ms: p.registered_ms,
        online_node: node(p.online_node),
        online_lobby: p.online_node.and_then(lobby_id),
        online_since_ms: p.online_since_ms,
        last_node: node(p.last_logout_node),
        last_seen_ms: p.last_logout_ms,
        muted_until_ms: p.muted_until_ms,
        banned_until_ms: p.banned_until_ms,
        reset_until_ms: p.reset_until_ms,
    }
}

async fn moderation_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ModerationLookup>,
) -> Result<Json<Vec<ModerationRecord>>, StatusCode> {
    let target = req.name.as_deref().map(name_hash).transpose()?;
    let moderator = req.moderator.as_deref().map(name_hash).transpose()?;
    let rows = state
        .db
        .moderation_history(
            target,
            moderator,
            req.before,
            i64::from(req.limit.clamp(1, MAX_LOOKUP_ROWS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|m| ModerationRecord {
                id: m.id,
                moderator: m.moderator,
                target: m.target,
                action: m.action,
                hours: m.hours,
                node: node(Some(m.node_id)).unwrap_or_default(),
                at_ms: m.at_ms,
                reason: m.reason,
            })
            .collect(),
    ))
}

async fn sanctions_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<SanctionsLookup>,
) -> Result<Json<Vec<Sanction>>, StatusCode> {
    let rows = state
        .db
        .sanctioned_players(i64::from(req.limit.clamp(1, MAX_LOOKUP_ROWS)))
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|s| Sanction {
                name: s.display_name,
                muted_until_ms: s.muted_until_ms,
                banned_until_ms: s.banned_until_ms,
                last_action: s.last_action,
                moderator: s.moderator,
                at_ms: s.at_ms,
            })
            .collect(),
    ))
}

async fn chat_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ChatLookup>,
) -> Result<Json<Vec<ChatRecord>>, StatusCode> {
    let sender = req.name.as_deref().map(name_hash).transpose()?;
    let rows = state
        .db
        .chat_history(
            sender,
            req.node.map(i16::from),
            req.before,
            req.after,
            req.max_staff_level.map(i16::from),
            i64::from(req.limit.clamp(1, MAX_LOOKUP_ROWS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|c| ChatRecord {
                id: c.id,
                from: c.sender,
                channel: c.channel as u8,
                to: c
                    .to_name_hash
                    .map(|h| to_screen_name(&to_raw_username(h as u64))),
                node: node(Some(c.node_id)).unwrap_or_default(),
                x: c.x as u16,
                z: c.z as u16,
                level: c.y as u8,
                message: c.message,
                at_ms: c.at_ms,
            })
            .collect(),
    ))
}

async fn reports_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ReportLookup>,
) -> Result<Json<Vec<ReportRecord>>, StatusCode> {
    let offender = req.offender.as_deref().map(name_hash).transpose()?;
    let rows = state
        .db
        .abuse_reports(
            offender,
            req.before,
            i64::from(req.limit.clamp(1, MAX_LOOKUP_ROWS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| ReportRecord {
                id: r.id,
                reporter: r.reporter,
                offender: r.offender.unwrap_or_else(|| {
                    to_screen_name(&to_raw_username(r.offender_name_hash as u64))
                }),
                reason: r.reason.clamp(0, 255) as u8,
                node: node(Some(r.node_id)).unwrap_or_default(),
                x: r.x as u16,
                z: r.z as u16,
                level: r.y as u8,
                muted: r.muted,
                at_ms: r.at_ms,
            })
            .collect(),
    ))
}

/// The most timeline rows a page returns.
const MAX_TIMELINE_ROWS: u32 = 200;

async fn timeline_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<TimelineLookup>,
) -> Result<Json<Vec<TimelineEntry>>, StatusCode> {
    let player = name_hash(&req.name)?;
    let before = req.before.map(|c| TimelineCursor {
        at_ms: c.at_ms,
        kind: c.kind,
        id: c.id,
    });
    let rows = state
        .db
        .timeline(
            player,
            &req.kinds,
            before.as_ref(),
            i64::from(req.limit.clamp(1, MAX_TIMELINE_ROWS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                let detail = match (r.kind.as_str(), r.event_type) {
                    ("chat", Some(channel)) => Some(chat_channel_name(channel as u8).to_owned()),
                    _ => r.detail,
                };
                TimelineEntry {
                    kind: r.kind,
                    id: r.id.to_string(),
                    at_ms: r.at_ms,
                    node: node(r.node_id),
                    x: r.x.map(|x| x as u16),
                    z: r.z.map(|z| z as u16),
                    level: r.y.map(|y| y as u8),
                    event_type: r.event_type,
                    text: r.text,
                    other: r.other.or_else(|| {
                        r.other_hash
                            .map(|h| to_screen_name(&to_raw_username(h as u64)))
                    }),
                    count: r.count,
                    value: r.value,
                    hours: r.hours,
                    detail,
                }
            })
            .collect(),
    ))
}

async fn links_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<LinksLookup>,
) -> Result<Json<Links>, StatusCode> {
    let player = name_hash(&req.name)?;
    let limit = i64::from(req.limit.clamp(1, MAX_LINKS));
    let addresses = state
        .db
        .login_addresses(player, limit)
        .await
        .map_err(db_failed)?;
    let accounts = state
        .db
        .linked_accounts(player, limit)
        .await
        .map_err(db_failed)?;
    let devices = state
        .db
        .login_devices(player, limit)
        .await
        .map_err(db_failed)?;
    let banned = state.db.banned_links(player).await.map_err(db_failed)?;
    Ok(Json(Links {
        addresses: addresses
            .into_iter()
            .map(|a| LoginAddress {
                ip: a.ip,
                logins: a.logins,
                first_ms: a.first_ms,
                last_ms: a.last_ms,
                others: a.others,
            })
            .collect(),
        accounts: accounts
            .into_iter()
            .map(|a| LinkedAccount {
                name: a.display_name,
                staff_level: a.staff_mod_level.clamp(0, 255) as u8,
                shared: a.shared,
                shared_clients: a.shared_clients,
                shared_fingerprints: a.shared_fingerprints,
                logins: a.logins,
                last_ms: a.last_ms,
                muted_until_ms: a.muted_until_ms,
                banned_until_ms: a.banned_until_ms,
            })
            .collect(),
        devices: devices
            .into_iter()
            .map(|d| LoginDeviceSeen {
                web: d.web,
                user_agent: d.user_agent,
                platform: d.platform,
                language: d.language,
                touch: d.touch,
                uid: d.uid.map(|uid| uid.to_string()),
                fingerprint: d.fingerprint.map(|f| format!("{:016x}", f as u64)),
                engine: d.engine,
                js_platform: d.js_platform,
                gpu: d.gpu,
                tamper: d.tamper,
                logins: d.logins,
                addresses: d.addresses,
                ips: d.ips,
                first_ms: d.first_ms,
                last_ms: d.last_ms,
                others: d.others,
                fingerprint_others: d.fingerprint_others,
            })
            .collect(),
        banned: banned
            .into_iter()
            .map(|b| BannedLink {
                name: b.name,
                via: b.via,
                banned_ms: b.banned_ms,
                after_ban: b.after_ban,
            })
            .collect(),
    }))
}

/// How far a link chain reaches at most, and how many accounts it lists.
const MAX_CHAIN_DEPTH: u8 = 3;
const MAX_CHAIN: u32 = 200;

async fn link_chain_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<LinkChainLookup>,
) -> Result<Json<Vec<ChainLink>>, StatusCode> {
    let player = name_hash(&req.name)?;
    let chain = state
        .db
        .link_chain(
            player,
            req.depth.clamp(1, MAX_CHAIN_DEPTH),
            req.limit.clamp(1, MAX_CHAIN) as usize,
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        chain
            .into_iter()
            .map(|c| ChainLink {
                name: c.name,
                staff_level: c.staff_mod_level.clamp(0, 255) as u8,
                depth: c.depth,
                via: c.via,
                link: c.link,
                muted_until_ms: c.muted_until_ms,
                banned_until_ms: c.banned_until_ms,
                last_ms: c.last_ms,
            })
            .collect(),
    ))
}

async fn staff_accounts_lookup(
    State(state): State<Arc<AdminState>>,
    Json(_): Json<StaffAccountsLookup>,
) -> Result<Json<Vec<StaffAccountRecord>>, StatusCode> {
    let rows = state.db.staff_accounts().await.map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| StaffAccountRecord {
                name: r.name,
                staff_level: r.staff_mod_level.clamp(0, 255) as u8,
            })
            .collect(),
    ))
}

async fn linked_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<LinkedLookup>,
) -> Result<Json<LinkBetween>, StatusCode> {
    let via = state
        .db
        .link_between(name_hash(&req.name)?, name_hash(&req.other)?)
        .await
        .map_err(db_failed)?;
    Ok(Json(LinkBetween { via }))
}

async fn evasion_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<EvasionLookup>,
) -> Result<Json<Vec<Evasion>>, StatusCode> {
    let rows = state
        .db
        .ban_evasion(
            req.days.clamp(1, 365) as i32,
            req.max_staff_level.map_or(i16::MAX, i16::from),
            i64::from(req.limit.clamp(1, MAX_LEADERS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| Evasion {
                name: r.name,
                staff_level: r.staff_mod_level.clamp(0, 255) as u8,
                banned: r.banned,
                via: r.via,
                banned_ms: r.banned_ms,
                logins: r.logins,
                first_ms: r.first_ms,
                last_ms: r.last_ms,
            })
            .collect(),
    ))
}

async fn multilog_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<MultilogLookup>,
) -> Result<Json<Vec<Multilog>>, StatusCode> {
    let rows = state
        .db
        .multilogging(
            req.name.as_deref().map(name_hash).transpose()?,
            req.days.clamp(1, 365) as i32,
            req.min_overlap_secs.min(86_400) as i32,
            req.max_staff_level.map_or(i16::MAX, i16::from),
            i64::from(req.limit.clamp(1, MAX_LEADERS)),
        )
        .await
        .map_err(db_failed)?;
    // Whether they took turns, where their sessions overlapped.
    let mut turns = Vec::with_capacity(rows.len());
    for r in &rows {
        let t = if r.sessions > 0 {
            let t = state
                .db
                .turns_between(r.player_id, r.other_id, r.first_ms, r.last_ms)
                .await
                .map_err(db_failed)?;
            (t.moments > 0).then(|| PlayTurns {
                moments: t.moments,
                active: t.active,
                other_active: t.other_active,
                both: t.both,
                expected_both: t.expected_both(),
                alternating: t.alternating(),
            })
        } else {
            None
        };
        turns.push(t);
    }
    Ok(Json(
        rows.into_iter()
            .zip(turns)
            .map(|(r, turns)| Multilog {
                name: r.name,
                staff_level: r.staff_mod_level.clamp(0, 255) as u8,
                created_ms: r.created_ms,
                other: r.other,
                other_staff_level: r.other_staff_mod_level.clamp(0, 255) as u8,
                other_created_ms: r.other_created_ms,
                via: r.via,
                day_ms: r.day_ms,
                sessions: r.sessions,
                overlap_ms: r.overlap_ms,
                attempts: r.attempts,
                first_ms: r.first_ms,
                last_ms: r.last_ms,
                live: r.live,
                nodes: r.nodes.into_iter().filter_map(|n| node(Some(n))).collect(),
                turns,
            })
            .collect(),
    ))
}

async fn transfers_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<TransferLookup>,
) -> Result<Json<Vec<LinkedTransfer>>, StatusCode> {
    let rows = state
        .db
        .linked_transfers(
            req.name.as_deref().map(name_hash).transpose()?,
            req.days.clamp(1, 365) as i32,
            req.timing_value.max(0),
            req.max_staff_level.map_or(i16::MAX, i16::from),
            i64::from(req.limit.clamp(1, MAX_LEADERS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| LinkedTransfer {
                from: r.from,
                from_staff_level: r.from_staff_mod_level.clamp(0, 255) as u8,
                to: r.to,
                to_staff_level: r.to_staff_mod_level.clamp(0, 255) as u8,
                via: r.via,
                day_ms: r.day_ms,
                transfers: r.transfers,
                value: r.value,
                methods: r.methods,
                swaps: r.swaps,
                items: r.items,
                counts: r.counts,
                first_ms: r.first_ms,
                last_ms: r.last_ms,
            })
            .collect(),
    ))
}

fn replay_summary(r: rs_db::ReplayRecord) -> ReplaySummary {
    ReplaySummary {
        id: r.id.to_string(),
        player: r.player,
        node: node(Some(r.node_id)).unwrap_or_default(),
        revision: r.revision,
        started_ms: r.started_ms,
        ended_ms: r.ended_ms,
        updated_ms: r.updated_ms,
        duration_ms: r.duration_ms.max(0) as u32,
        bytes: r.bytes.max(0) as u64,
        complete: r.complete,
        score: r.score,
        flags: r.flags,
        stats: r.stats,
    }
}

fn replay_id(id: &str) -> Result<i64, StatusCode> {
    id.parse().map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)
}

async fn replays_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ReplayLookup>,
) -> Result<Json<Vec<ReplaySummary>>, StatusCode> {
    let player = req.name.as_deref().map(name_hash).transpose()?;
    let rows = state
        .db
        .replays(
            player,
            req.flagged,
            req.before,
            req.max_staff_level.map(i16::from),
            i64::from(req.limit.clamp(1, MAX_LOOKUP_ROWS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(rows.into_iter().map(replay_summary).collect()))
}

async fn replay_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ReplayGet>,
) -> Result<Json<Option<ReplaySummary>>, StatusCode> {
    let id = replay_id(&req.id)?;
    let record = state.db.replay(id).await.map_err(db_failed)?;
    Ok(Json(record.map(replay_summary)))
}

async fn replay_storage(
    State(state): State<Arc<AdminState>>,
    Json(_): Json<ReplayStorageLookup>,
) -> Result<Json<ReplayStorage>, StatusCode> {
    let s = state.db.replay_storage().await.map_err(db_failed)?;
    let count = |n: i64| n.max(0) as u64;
    Ok(Json(ReplayStorage {
        recordings: count(s.recordings),
        bytes: count(s.bytes),
        disk_bytes: count(s.disk_bytes),
        oldest_ms: s.oldest_ms,
        play_ms: count(s.play_ms),
        day_recordings: count(s.day_recordings),
        day_bytes: count(s.day_bytes),
    }))
}

/// Stored chunks read at a time, building a replay file.
const REPLAY_PAGE: i64 = 32;

/// How much of a replay file is sent (and gzipped) at a time.
const SEND_PIECE: usize = 64 << 10;

/// Feeds recording `id`'s chunks from `seq` on to `builder`, a page at a
/// time. Returns the seq after the last read and how many bytes were read.
async fn feed_stored(
    state: &AdminState,
    builder: &mut playback::Builder,
    id: i64,
    mut seq: i32,
) -> Result<(i32, i64), StatusCode> {
    let mut bytes = 0;
    loop {
        let page = state
            .db
            .replay_chunks_page(id, seq, REPLAY_PAGE)
            .await
            .map_err(db_failed)?;
        let Some(last) = page.last() else {
            return Ok((seq, bytes));
        };
        seq = last.seq + 1;
        bytes += page.iter().map(|c| c.data.len() as i64).sum::<i64>();
        let full = page.len() as i64 == REPLAY_PAGE;
        let mut fed = mem::take(builder);
        let (fed, whole) = spawn_blocking(move || {
            let whole = page.iter().all(|c| fed.feed_chunk(&c.data));
            (fed, whole)
        })
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        *builder = fed;
        if !whole || !full {
            return Ok((seq, bytes));
        }
    }
}

/// A replay file ([`playback::Builder::take_parts`]) to send, its frames in
/// pieces so each is gzipped without holding up the runtime for long.
fn replay_response((start, frames): (Vec<u8>, Vec<u8>)) -> Response {
    let frames = Bytes::from(frames);
    let len = frames.len();
    let pieces = (0..len)
        .step_by(SEND_PIECE)
        .map(move |at| frames.slice(at..(at + SEND_PIECE).min(len)));
    let body = iter::once(Bytes::from(start))
        .chain(pieces)
        .map(Ok::<_, Infallible>);
    (
        [(header::CONTENT_TYPE, "application/octet-stream")],
        Body::from_stream(stream::iter(body)),
    )
        .into_response()
}

/// The replay file for a recording ([`playback`]). Only a world of the
/// revision it was recorded at can read it.
async fn replay_data(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ReplayGet>,
) -> Result<Response, StatusCode> {
    let id = replay_id(&req.id)?;
    let _building = state.building.lock().await;
    let mut retried = false;
    loop {
        let Some(record) = state.db.replay(id).await.map_err(db_failed)? else {
            return Err(StatusCode::NOT_FOUND);
        };
        if record.revision != REVISION {
            return Err(StatusCode::CONFLICT);
        }
        let mut builder = Builder::default();
        let (_, bytes) = feed_stored(&state, &mut builder, id, 0).await?;
        // An ended recording changes only by being compacted: one compacted
        // between its pages may have come cut short, so it's read again.
        if record.ended_ms.is_some() && bytes != record.bytes && !retried {
            retried = true;
            continue;
        }
        let mut extra = Map::new();
        extra.insert("id".into(), record.id.to_string().into());
        extra.insert("player".into(), record.player.into());
        extra.insert("node".into(), record.node_id.into());
        extra.insert("revision".into(), record.revision.into());
        extra.insert("startedMs".into(), record.started_ms.into());
        extra.insert("complete".into(), record.complete.into());
        return Ok(replay_response(builder.take_parts(extra)));
    }
}

/// How long a live watch keeps a session's chunks coming every couple of
/// seconds without hearing from the console again.
const LIVE_SECS: u64 = 30;

/// A live watch the console stopped asking about is forgotten after this.
const SPECTATE_IDLE: Duration = Duration::from_secs(60);

/// A session that stopped being stored this long ago without ending (its
/// world went down) is over.
const STALE_MS: i64 = 90_000;

/// How far behind the end of what's stored a live replay plays, so the
/// player's input (reported in batches) is in before it's needed. Before
/// 274 the client holds its report for up to 17 ticks.
const LIVE_DELAY_MS: u32 = if cfg!(before_274) { 14_000 } else { 6_000 };

/// A session staff are watching live: what's been built from it so far.
struct Spectate {
    id: i64,
    builder: playback::Builder,
    next_seq: i32,
    used: Instant,
}

/// The header fields of a live replay's file.
fn live_header(token: &str, ended: bool) -> serde_json::Map<String, serde_json::Value> {
    let mut extra = Map::new();
    extra.insert(
        "live".into(),
        serde_json::json!({ "token": token, "delayMs": LIVE_DELAY_MS, "ended": ended }),
    );
    extra
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// A session going on now on this world, to watch live: the recording so far
/// (and a token), then with the token what's been stored since. Watching
/// keeps the session's chunks coming every couple of seconds.
async fn live_replay(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<LiveReplay>,
) -> Result<Response, StatusCode> {
    let id = replay_id(&req.id)?;
    state
        .spectates
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|_, s| {
            s.try_lock()
                .map_or(true, |s| s.used.elapsed() < SPECTATE_IDLE)
        });
    let file = match req.token {
        None => {
            let _building = state.building.lock().await;
            start_spectate(&state, id).await?
        }
        Some(token) => {
            let spectate = state
                .spectates
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&token)
                .cloned()
                .ok_or(StatusCode::NOT_FOUND)?;
            let mut spectate = spectate.lock().await;
            if spectate.id != id {
                return Err(StatusCode::NOT_FOUND);
            }
            spectate.used = Instant::now();
            let (file, ended) = continue_spectate(&state, &mut spectate, &token).await?;
            if ended {
                state
                    .spectates
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&token);
            }
            file
        }
    };
    Ok(replay_response(file))
}

/// Whether recording `id` is going on on this world, keeping its chunks
/// coming quickly if it is.
async fn keep_live(state: &AdminState, id: i64) -> Result<bool, StatusCode> {
    on_engine(state, move |engine| {
        engine
            .player_list
            .players
            .iter_mut()
            .flatten()
            .any(|active| active.watch.watch_live(id, LIVE_SECS))
    })
    .await
}

async fn start_spectate(state: &AdminState, id: i64) -> Result<(Vec<u8>, Vec<u8>), StatusCode> {
    let Some(record) = state.db.replay(id).await.map_err(db_failed)? else {
        return Err(StatusCode::NOT_FOUND);
    };
    if record.revision != REVISION || !record.complete || !keep_live(state, id).await? {
        return Err(StatusCode::CONFLICT);
    }
    let mut builder = Builder::default();
    let (next_seq, _) = feed_stored(state, &mut builder, id, 0).await?;
    let token = format!("{:032x}", random::<u128>());
    let mut extra = live_header(&token, false);
    extra.insert("id".into(), record.id.to_string().into());
    extra.insert("player".into(), record.player.into());
    extra.insert("node".into(), record.node_id.into());
    extra.insert("revision".into(), record.revision.into());
    extra.insert("startedMs".into(), record.started_ms.into());
    extra.insert("complete".into(), true.into());
    let file = builder.take_parts(extra);
    let spectate = Spectate {
        id,
        builder,
        next_seq,
        used: Instant::now(),
    };
    state
        .spectates
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(token, Arc::new(AsyncMutex::new(spectate)));
    Ok(file)
}

/// What's been stored of a live session since the last time, and whether it
/// has ended (and all of it has been sent).
async fn continue_spectate(
    state: &AdminState,
    spectate: &mut Spectate,
    token: &str,
) -> Result<((Vec<u8>, Vec<u8>), bool), StatusCode> {
    let id = spectate.id;
    // Over once it's no longer going on here and its end is stored: that's
    // read before the chunks, so the last of them come with it.
    let ended = if keep_live(state, id).await? {
        false
    } else {
        match state.db.replay(id).await.map_err(db_failed)? {
            None => true,
            Some(r) => r.ended_ms.is_some() || !r.complete || now_ms() - r.updated_ms > STALE_MS,
        }
    };
    let (next_seq, _) = feed_stored(state, &mut spectate.builder, id, spectate.next_seq).await?;
    spectate.next_seq = next_seq;
    Ok((
        spectate.builder.take_parts(live_header(token, ended)),
        ended,
    ))
}

/// The most players the anti-cheat leaderboard lists.
const MAX_LEADERS: u32 = 200;
/// The most stretches a leader's trend splits the window into.
const MAX_BUCKETS: u32 = 48;
/// The most accounts an activity lookup returns.
const MAX_ACCOUNTS: u32 = 5000;

async fn anticheat_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<AnticheatLookup>,
) -> Result<Json<Vec<AnticheatLeader>>, StatusCode> {
    let rows = state
        .db
        .anticheat_leaders(
            req.since_ms,
            req.buckets.clamp(1, MAX_BUCKETS) as i32,
            req.max_staff_level.map(i16::from),
            i64::from(req.limit.clamp(1, MAX_LEADERS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| AnticheatLeader {
                name: r.name,
                sessions: r.sessions,
                flagged: r.flagged,
                max_score: r.max_score,
                total_score: r.total_score,
                play_ms: r.play_ms,
                flags: r.flags,
                last_flagged_ms: r.last_flagged_ms,
                trend: r.trend,
                online_node: node(r.online_node),
                muted_until_ms: r.muted_until_ms,
                banned_until_ms: r.banned_until_ms,
            })
            .collect(),
    ))
}

/// The most script errors (or rows of one) a lookup returns.
const MAX_SCRIPT_ERRORS: u32 = 500;

/// A script error's trace, a caller a line.
fn trace_lines(trace: &str) -> Vec<String> {
    trace.lines().map(str::to_owned).collect()
}

async fn script_errors_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ScriptErrorsLookup>,
) -> Result<Json<Vec<ScriptErrorGroup>>, StatusCode> {
    let rows = state
        .db
        .script_error_groups(
            req.since_ms,
            i64::from(req.limit.clamp(1, MAX_SCRIPT_ERRORS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| ScriptErrorGroup {
                trace: trace_lines(&r.trace),
                script: r.script,
                line: r.line,
                message: r.message,
                file: r.file,
                count: r.count,
                first_ms: r.first_ms,
                last_ms: r.last_ms,
                players: r.players,
                npcs: r.npcs,
                nodes: r.nodes.into_iter().filter_map(|n| node(Some(n))).collect(),
            })
            .collect(),
    ))
}

async fn script_error_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ScriptErrorLookup>,
) -> Result<Json<Vec<ScriptErrorRecord>>, StatusCode> {
    let rows = state
        .db
        .script_error_records(
            &req.script,
            req.line,
            &req.message,
            i64::from(req.limit.clamp(1, MAX_SCRIPT_ERRORS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| ScriptErrorRecord {
                node: node(Some(r.node_id)).unwrap_or_default(),
                first_ms: r.first_ms,
                last_ms: r.last_ms,
                count: r.count,
                player: r.player,
                npc: r.npc,
                x: r.x,
                z: r.z,
                y: r.y,
                replay_id: r.replay_id.map(|id| id.to_string()),
                replay_ms: r.replay_ms,
                trace: trace_lines(&r.trace),
            })
            .collect(),
    ))
}

async fn accounts_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<AccountsLookup>,
) -> Result<Json<Vec<AccountActivity>>, StatusCode> {
    let rows = state
        .db
        .account_activity(req.since_ms, i64::from(req.limit.clamp(1, MAX_ACCOUNTS)))
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|a| AccountActivity {
                name: a.name,
                registered_ms: a.registered_ms,
                registration_ip: a.registration_ip,
                login_ips: a.login_ips,
                sessions: a.sessions,
                play_ms: a.play_ms,
                flagged: a.flagged,
                max_score: a.max_score,
                rhythm: a.rhythm,
                hours: a.hours,
                x: a.x.map(|x| x as u16),
                z: a.z.map(|z| z as u16),
                level: a.y.map(|y| y as u8),
                online_node: node(a.online_node),
                muted_until_ms: a.muted_until_ms,
                banned_until_ms: a.banned_until_ms,
            })
            .collect(),
    ))
}

/// The staff levels changes to players need, whatever the console allowed:
/// admins send stuck players home, restore items and roll back, maintainers
/// edit the rest. Player moderators (1) change nobody.
const ADMIN: u8 = 2;
const MAINTAINER: u8 = 3;

/// The longest note kept with a save staff changed, in characters.
const MAX_NOTE_CHARS: usize = 400;

/// The most items a search returns.
const MAX_OBJ_RESULTS: usize = 30;

/// The most other accounts a recovery request's address or browser lists.
const MAX_SEEN_FROM: i64 = 20;

fn sheet(name: String, sheet: console::Sheet) -> PlayerSheet {
    PlayerSheet {
        name,
        online: sheet.online,
        x: sheet.x,
        z: sheet.z,
        level: sheet.level,
        stats: sheet
            .stats
            .into_iter()
            .map(|s| StatLine {
                id: s.id,
                name: s.name,
                level: s.level,
                base: s.base,
                xp: s.xp,
            })
            .collect(),
        invs: sheet
            .invs
            .into_iter()
            .map(|inv| InvSheet {
                name: inv.name,
                size: inv.size,
                items: inv
                    .items
                    .into_iter()
                    .map(|i| ItemLine {
                        slot: i.slot,
                        id: i.id,
                        name: i.name,
                        count: i.count,
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// A player's stats, items and position: live if they're on this world,
/// otherwise from their save.
async fn player_sheet(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<SheetLookup>,
) -> Result<Json<Option<PlayerSheet>>, StatusCode> {
    let user37 = name_hash(&req.name)?;
    Ok(Json(sheet_of(&state, user37, &req.name).await?))
}

/// `name`'s sheet: live if they're on this world, otherwise from their save.
/// `None` if they aren't registered.
async fn sheet_of(
    state: &AdminState,
    user37: u64,
    name: &str,
) -> Result<Option<PlayerSheet>, StatusCode> {
    if let Some(live) = on_engine(state, move |engine| engine.player_sheet(user37)).await? {
        return Ok(Some(sheet(to_screen_name(name), live)));
    }
    let Some(record) = state.db.player_record(user37).await.map_err(db_failed)? else {
        return Ok(None);
    };
    let save = state.db.load_save(user37).await.map_err(db_failed)?;
    let profile = profile_from_save(save.unwrap_or_default());
    let saved = on_engine(state, move |engine| engine.profile_sheet(&profile)).await?;
    Ok(Some(sheet(record.display_name, saved)))
}

/// Checks a recovery request's answers, and where it came from, against
/// the account's logins, sheet and contacts.
async fn recovery_check(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<RecoveryCheck>,
) -> Result<Json<Option<RecoveryEvidence>>, StatusCode> {
    let r = &req.request;
    let user37 = name_hash(&r.player)?;
    let db = &state.db;
    let Some(record) = db.player_record(user37).await.map_err(db_failed)? else {
        return Ok(Json(None));
    };
    let Some(facts) = db
        .recovery_facts(
            r.id,
            user37,
            &r.ip,
            &r.uids,
            r.user_agent.as_deref(),
            r.platform.as_deref(),
            r.language.as_deref(),
            r.last_played.as_deref(),
        )
        .await
        .map_err(db_failed)?
    else {
        return Ok(Json(None));
    };
    let seen_from = db
        .accounts_seen_from(user37, &r.ip, &r.uids, MAX_SEEN_FROM)
        .await
        .map_err(db_failed)?;
    let sheet = sheet_of(&state, user37, &r.player).await?;
    let items = match (&r.items, &sheet) {
        (Some(text), Some(sheet)) => recovery::check_items(text, sheet),
        _ => Vec::new(),
    };
    // The friend lists are the ether service's: a database login without
    // them reads nothing.
    let friends = match &r.friends {
        None => Some(Vec::new()),
        Some(text) => match db.friend_hashes(user37).await {
            Ok(known) => Some(recovery::check_names(text, &known)),
            Err(e) => {
                warn!("Couldn't read {}'s friend list: {}", record.display_name, e);
                None
            }
        },
    };
    let traded_with = match &r.traded_with {
        None => Vec::new(),
        Some(text) => {
            let known = db.trade_partner_hashes(user37).await.map_err(db_failed)?;
            recovery::check_names(text, &known)
        }
    };
    let mut other_accounts = Vec::new();
    for said in r
        .other_accounts
        .as_deref()
        .map(recovery::listed)
        .unwrap_or_default()
    {
        let (verdict, detail) = match validate_name(&said) {
            Err(_) => (Verdict::Unknown, "Not a name".to_owned()),
            Ok(other) => match db
                .link_between(user37, other.hash)
                .await
                .map_err(db_failed)?
            {
                Some(via) => (
                    Verdict::Match,
                    format!(
                        "Shares {} with it",
                        if via == "browser" {
                            "a browser"
                        } else {
                            "an address"
                        }
                    ),
                ),
                None => (Verdict::No, "Not linked".to_owned()),
            },
        };
        other_accounts.push(ClaimCheck {
            said,
            verdict,
            detail,
        });
    }
    Ok(Json(Some(RecoveryEvidence {
        registered_ms: facts.registered_ms,
        registered_from_ip: facts.registered_from_ip,
        staff_level: record.staff_mod_level.clamp(0, 255) as u8,
        banned_until_ms: record.banned_until_ms,
        logins: facts.logins,
        last_login_ms: facts.last_login_ms,
        from_ip: facts.from_ip,
        last_from_ip_ms: facts.last_from_ip_ms,
        from_network: facts.from_network,
        from_browser: facts.from_browser,
        last_from_browser_ms: facts.last_from_browser_ms,
        same_agent: facts.same_agent,
        same_platform: facts.same_platform,
        same_language: facts.same_language,
        web_logins: facts.web_logins,
        phone_logins: facts.phone_logins,
        client_logins: facts.client_logins,
        logins_since: facts.logins_since,
        addresses_since: facts.addresses_since,
        new_addresses_since: facts.new_addresses_since,
        other_requests: facts.other_requests,
        other_requests_elsewhere: facts.other_requests_elsewhere,
        seen_from,
        items,
        friends,
        traded_with,
        other_accounts,
        x: sheet.as_ref().map(|s| s.x),
        z: sheet.as_ref().map(|s| s.z),
    })))
}

/// Items by name, config name or id.
async fn obj_search(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ObjSearch>,
) -> Result<Json<Vec<ObjLine>>, StatusCode> {
    let found = on_engine(&state, move |engine| {
        engine.find_objs(&req.query, MAX_OBJ_RESULTS)
    })
    .await?;
    Ok(Json(
        found
            .into_iter()
            .map(|o| ObjLine {
                id: o.id,
                name: o.name,
                debugname: o.debugname,
                stackable: o.stackable,
            })
            .collect(),
    ))
}

fn change(edit: PlayerEdit) -> Change {
    match edit {
        PlayerEdit::SetStat { stat, level } => Change::SetStat { stat, level },
        PlayerEdit::SetVarp { varp, value } => Change::SetVarp {
            varp: varp.to_string(),
            value,
        },
        PlayerEdit::Give { inv, obj, count } => Change::Give { inv, obj, count },
        PlayerEdit::Take { inv, obj, count } => Change::Take { inv, obj, count },
        PlayerEdit::Move { x, z, level } => Change::Move { x, z, level },
        PlayerEdit::Restore { items } => Change::Restore {
            items: items
                .into_iter()
                .map(|i| console::Restored {
                    inv: i.inv,
                    obj: i.obj,
                    count: i.count,
                })
                .collect(),
        },
        PlayerEdit::SendHome => Change::SendHome,
    }
}

/// The staff level an edit needs, whatever the console allowed, and who
/// that is.
fn edit_level(edit: &PlayerEdit) -> (u8, &'static str) {
    match edit {
        PlayerEdit::SendHome => (ADMIN, "admins"),
        PlayerEdit::Restore { items } if !items.is_empty() && items.len() <= MAX_RESTORE_ITEMS => {
            (ADMIN, "admins")
        }
        // Over the limit: nobody.
        PlayerEdit::Restore { .. } => (u8::MAX, "nobody"),
        _ => (MAINTAINER, "maintainers"),
    }
}

/// Whether staff of `actor` level may change a player of `target` level:
/// only those below them, but maintainers anyone.
fn may_change(actor: u8, target: u8) -> bool {
    actor >= MAINTAINER || target < actor
}

/// Refuses a change to a player of the actor's staff level or above, by
/// their record (so whether or not they're online). Unregistered players
/// are left to the change to refuse.
async fn check_outranked(
    state: &AdminState,
    user37: u64,
    actor: u8,
) -> Result<Option<Outcome>, StatusCode> {
    let record = state.db.player_record(user37).await.map_err(db_failed)?;
    Ok(record
        .filter(|r| !may_change(actor, r.staff_mod_level.clamp(0, 255) as u8))
        .map(|r| {
            Outcome::refused(format!(
                "{} is staff of your level or above.",
                r.display_name
            ))
        }))
}

/// Changes a player: live if they're on this world, otherwise their save,
/// under this world's claim on their session (see [`rs_engine::console`]).
async fn player_edit(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<PlayerEditRequest>,
) -> Result<Json<Outcome>, StatusCode> {
    let user37 = name_hash(&req.name)?;
    let (level, who) = edit_level(&req.edit);
    if req.actor.staff_level < level {
        return Ok(Json(Outcome::refused(format!(
            "Only {who} can make that change."
        ))));
    }
    if let Some(refused) = check_outranked(&state, user37, req.actor.staff_level).await? {
        return Ok(Json(refused));
    }
    // Its own task, so a dropped request can't stop an edit half way and
    // leave the claim held.
    tokio::spawn(edit_player(state, user37, req))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// Ends an offline edit however it finishes: releases the claim unless the
/// edited save was stored (which ended it).
struct EditHold {
    jobs: UnboundedSender<EngineJob>,
    user37: u64,
    stored: bool,
}

impl Drop for EditHold {
    fn drop(&mut self) {
        let (user37, stored) = (self.user37, self.stored);
        let _ = self.jobs.send(Box::new(move |engine| {
            engine.end_offline_edit(user37, stored);
        }));
    }
}

/// What a save that staff changed is kept in its history as.
fn staff_note(actor: &str, message: &str, reason: Option<&str>) -> String {
    let note = match reason.and_then(clean_line) {
        Some(reason) => format!("{actor}: {message} ({reason})"),
        None => format!("{actor}: {message}"),
    };
    note.chars().take(MAX_NOTE_CHARS).collect()
}

async fn edit_player(state: Arc<AdminState>, user37: u64, req: PlayerEditRequest) -> Outcome {
    let name = to_screen_name(&req.name);
    let actor = req.actor.name.clone();
    let reason = req.reason.clone();
    let change = Arc::new(change(req.edit));
    let live = change.clone();
    const UNANSWERED: &str = "The world didn't answer in time; nothing was changed.";
    let begun = on_engine(&state, move |engine| {
        match engine.edit_player(user37, &live) {
            Some(done) => Ok(Begun::Live(done)),
            None => engine.begin_offline_edit(user37).map(Begun::Offline),
        }
    })
    .await;
    let outcome = match begun {
        Err(_) => Outcome::refused(UNANSWERED),
        Ok(Err(refused)) | Ok(Ok(Begun::Live(Err(refused)))) => Outcome::refused(refused),
        Ok(Ok(Begun::Live(Ok(done)))) => Outcome::ok(done),
        Ok(Ok(Begun::Offline(loading))) => {
            finish_offline(&state, user37, &name, loading, move |engine, profile| {
                let message = engine.edit_profile(profile, &change)?;
                let note = staff_note(&actor, &message, reason.as_deref());
                Ok((message, note))
            })
            .await
        }
    };
    if outcome.ok {
        info!(
            "{} changed {} from the admin console: {}",
            req.actor.name, name, outcome.message
        );
    }
    outcome
}

/// What [`Engine::edit_player`] or [`Engine::begin_offline_edit`] made of an edit.
enum Begun {
    Live(Result<String, String>),
    Offline(oneshot::Receiver<LoadResult>),
}

/// Finishes a change to a logged-out player begun with
/// [`Engine::begin_offline_edit`]: once their save is loaded, `apply` changes
/// it on the engine (saying what it did, and what to note in the history),
/// and the result is stored, which ends the claim.
async fn finish_offline(
    state: &AdminState,
    user37: u64,
    name: &str,
    loading: oneshot::Receiver<LoadResult>,
    apply: impl FnOnce(&Engine, &mut PlayerProfile) -> Result<(String, String), String> + Send + 'static,
) -> Outcome {
    const UNANSWERED: &str = "The world didn't answer in time; nothing was changed.";
    let mut hold = EditHold {
        jobs: state.jobs.clone(),
        user37,
        stored: false,
    };

    let profile = match timeout(ENGINE_TIMEOUT, loading).await {
        Ok(Ok(LoadResult::Loaded {
            profile: Some(profile),
            ..
        })) => profile,
        Ok(Ok(LoadResult::Loaded { profile: None, .. })) => {
            return Outcome::refused(format!(
                "{name} has never logged in, so there's no save to change yet."
            ));
        }
        Ok(Ok(LoadResult::Busy | LoadResult::Refused(_))) => {
            return Outcome::refused(format!("{name} is logged in on another world; try again."));
        }
        Ok(Ok(LoadResult::Unregistered)) => {
            return Outcome::refused(format!("No player named {name} is registered."));
        }
        _ => return Outcome::refused("The game database didn't answer; nothing was changed."),
    };

    let edited = on_engine(state, move |engine| {
        let mut profile = *profile;
        let (message, note) = apply(engine, &mut profile)?;
        let stored = engine
            .store_offline_edit(user37, profile, note)
            .ok_or_else(|| "This world's database is down; nothing was changed.".to_owned())?;
        Ok::<_, String>((message, stored))
    })
    .await;
    let (message, stored) = match edited {
        Err(_) => return Outcome::refused(UNANSWERED),
        Ok(Err(refused)) => return Outcome::refused(refused),
        Ok(Ok(edited)) => edited,
    };
    match timeout(ENGINE_TIMEOUT, stored).await {
        Ok(Ok(SaveOutcome::Stored)) => {
            hold.stored = true;
            Outcome::ok(message)
        }
        Ok(Ok(_)) => Outcome::refused("Another world took their session; nothing was changed."),
        _ => Outcome::refused(
            "The game database didn't answer; the change may not have been saved. Look them up again.",
        ),
    }
}

/// How long a rollback waits for a player it logged out to be gone.
const LOGOUT_WAIT: Duration = Duration::from_secs(15);

/// Logs `user37` out of this world if they're on it, as a kick would, and
/// once they're gone (their logout save landed) begins an offline edit of
/// them, in the same engine job so they can't slip back in between.
async fn begin_after_logout(
    state: &AdminState,
    user37: u64,
    actor_level: u8,
    name: &str,
) -> Result<oneshot::Receiver<LoadResult>, String> {
    const UNANSWERED: &str = "The world didn't answer in time; nothing was changed.";
    let kicked = on_engine(state, move |engine| {
        let Some(target) = engine
            .find_pid_by_user37(user37)
            .and_then(|pid| engine.get_player_mut(pid))
        else {
            return Ok(false);
        };
        if !may_change(actor_level, target.player.staff_mod_level as u8) {
            return Err("They're staff of your level or above.".to_owned());
        }
        if !target.player.logout_sent {
            target.logout();
        }
        Ok(true)
    })
    .await
    .map_err(|_| UNANSWERED.to_owned())??;
    if kicked {
        info!("Logged {} out for a rollback", name);
    }
    let deadline = Instant::now() + LOGOUT_WAIT;
    loop {
        let begun = on_engine(state, move |engine| {
            let hold = engine.session_hold(user37);
            if hold.online || hold.logout_save.is_some() {
                return Ok(None);
            }
            engine.begin_offline_edit(user37).map(Some)
        })
        .await
        .map_err(|_| UNANSWERED.to_owned())??;
        if let Some(loading) = begun {
            return Ok(loading);
        }
        if Instant::now() > deadline {
            return Err(format!(
                "{name} is still logging out (their save hasn't reached the database); nothing was changed. Try again."
            ));
        }
        sleep(Duration::from_millis(250)).await;
    }
}

/// Puts an earlier save back in place of a player's current one, which is
/// kept in the history.
async fn rollback(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<Rollback>,
) -> Result<Json<Outcome>, StatusCode> {
    let user37 = name_hash(&req.name)?;
    if req.actor.staff_level < ADMIN {
        return Ok(Json(Outcome::refused("Only admins can roll players back.")));
    }
    if let Some(refused) = check_outranked(&state, user37, req.actor.staff_level).await? {
        return Ok(Json(refused));
    }
    tokio::spawn(roll_back(state, user37, req))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn roll_back(state: Arc<AdminState>, user37: u64, req: Rollback) -> Outcome {
    let name = to_screen_name(&req.name);
    let (point, save) = match state.db.save_point(user37, req.point).await {
        Ok(Some(found)) => found,
        Ok(None) => return Outcome::refused("That save isn't theirs, or has been pruned."),
        Err(e) => {
            warn!("Failed to load save point {}: {}", req.point, e);
            return Outcome::refused("The game database didn't answer; nothing was changed.");
        }
    };
    let loading = match begin_after_logout(&state, user37, req.actor.staff_level, &name).await {
        Ok(loading) => loading,
        Err(refused) => return Outcome::refused(refused),
    };
    let message = format!(
        "Rolled {name} back to their save from {} (point {}).",
        utc_time(point.saved_ms),
        point.id
    );
    let note = staff_note(&req.actor.name, &message, Some(&req.reason));
    let restored = profile_from_save(save);
    let outcome = finish_offline(&state, user37, &name, loading, move |_, profile| {
        *profile = restored;
        Ok((message, note))
    })
    .await;
    if outcome.ok {
        info!(
            "{} rolled {} back to save point {} from the admin console",
            req.actor.name, name, point.id
        );
    }
    outcome
}

/// A player's session: who owns it, and how this world holds it.
async fn session_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<SessionLookup>,
) -> Result<Json<Option<SessionState>>, StatusCode> {
    let user37 = name_hash(&req.name)?;
    if state
        .db
        .player_record(user37)
        .await
        .map_err(db_failed)?
        .is_none()
    {
        return Ok(Json(None));
    }
    let owner = state.db.session_owner(user37).await.map_err(db_failed)?;
    let here = on_engine(&state, move |engine| engine.session_hold(user37)).await?;
    Ok(Json(Some(SessionState {
        owner: owner.and_then(|o| {
            Some(SessionClaim {
                node: lobby_id(o.node).or_else(|| u8::try_from(o.node).ok())?,
                lobby: o.node < 0,
                since_ms: o.since_ms,
                heartbeat_age_ms: o.heartbeat_age_ms,
                takeover_after_ms: i64::from(TAKEOVER_AFTER_SECS) * 1000,
            })
        }),
        here: rs_admin_api::SessionHold {
            online: here.online,
            logging_in: here.logging_in,
            logout_save: here.logout_save,
            editing: here.editing,
            local_save: here.local_save,
        },
    })))
}

/// Frees a player's session for a player who can't log in: on the world
/// that owns it, by finishing whatever holds it or letting it go; on any
/// other, only once the owner has stopped.
async fn unstick(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<Unstick>,
) -> Result<Json<Outcome>, StatusCode> {
    let user37 = name_hash(&req.name)?;
    let name = to_screen_name(&req.name);
    let owner = state.db.session_owner(user37).await.map_err(db_failed)?;
    let outcome = match owner {
        None => Outcome::ok(format!(
            "No world holds {name}'s session; they can log in anywhere."
        )),
        Some(owner) if owner.node == i16::from(state.node_id) => {
            unstick_here(&state, user37, &name).await?
        }
        Some(owner) => match state
            .db
            .release_dead_session(user37, TAKEOVER_AFTER_SECS)
            .await
            .map_err(db_failed)?
        {
            Some(node) => Outcome::ok(match lobby_id(node) {
                Some(lobby) => format!(
                    "Released {name}'s session from lobby node {lobby}, which has stopped; they can log in now."
                ),
                None => format!(
                    "Released {name}'s session from node {node}, which has stopped; they can log in now."
                ),
            }),
            None => Outcome::refused(match lobby_id(owner.node) {
                Some(lobby) => format!(
                    "Lobby node {lobby} is still running (its heartbeat is recent), so {name} may be in it. They should leave the lobby, or wait for it to stop."
                ),
                None => format!(
                    "Node {} is still running (its heartbeat is recent), so it may have {name}. Ask that world, or wait until it's been silent for {TAKEOVER_AFTER_SECS} seconds.",
                    owner.node
                ),
            }),
        },
    };
    if outcome.ok {
        info!(
            "{} freed {}'s session from the admin console: {}",
            req.actor.name, name, outcome.message
        );
    }
    Ok(Json(outcome))
}

async fn unstick_here(state: &AdminState, user37: u64, name: &str) -> Result<Outcome, StatusCode> {
    let done = on_engine(state, move |engine| engine.unstick(user37)).await?;
    Ok(match done {
        Err(refused) => Outcome::refused(refused),
        Ok(EngineUnstick::Released) => Outcome::ok(format!(
            "Released {name}'s session on this world; they can log in now."
        )),
        Ok(EngineUnstick::Resent) => Outcome::ok(format!(
            "Sent {name}'s logout save to the database again; once it lands they can log in."
        )),
        Ok(EngineUnstick::Syncing(syncing)) => match timeout(ENGINE_TIMEOUT, syncing).await {
            Ok(Ok(SyncOutcome::Synced | SyncOutcome::NoFile)) => {
                on_engine(state, move |engine| engine.release_claim(user37)).await?;
                Outcome::ok(format!(
                    "Stored the save this world kept for {name} while its database was down, and released their session."
                ))
            }
            Ok(Ok(SyncOutcome::Orphaned)) => Outcome::ok(format!(
                "The save this world kept for {name} was stale (another world had their session since), so it was set aside in data/players for review."
            )),
            Ok(Ok(SyncOutcome::Failed)) => Outcome::refused(format!(
                "Couldn't store the save this world kept for {name}; it's kept, and so is their session. See the world's log."
            )),
            _ => Outcome::refused("The game database didn't answer; try again."),
        },
    })
}

/// The most save points a lookup returns.
const MAX_SAVE_POINTS: u32 = 100;

async fn save_points_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<SavePointsLookup>,
) -> Result<Json<Vec<SavePointLine>>, StatusCode> {
    let points = state
        .db
        .save_points(
            name_hash(&req.name)?,
            req.before,
            req.saved_by_ms,
            i64::from(req.limit.clamp(1, MAX_SAVE_POINTS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        points
            .into_iter()
            .map(|p| SavePointLine {
                id: p.id,
                kind: p.kind,
                node: node(Some(p.node_id)).unwrap_or_default(),
                note: p.note,
                saved_ms: p.saved_ms,
            })
            .collect(),
    ))
}

/// One of a player's earlier saves, as a sheet.
async fn save_point_sheet(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<SavePointLookup>,
) -> Result<Json<Option<PlayerSheet>>, StatusCode> {
    let Some((_, save)) = state
        .db
        .save_point(name_hash(&req.name)?, req.id)
        .await
        .map_err(db_failed)?
    else {
        return Ok(Json(None));
    };
    let profile = profile_from_save(save);
    let saved = on_engine(&state, move |engine| engine.profile_sheet(&profile)).await?;
    Ok(Json(Some(sheet(to_screen_name(&req.name), saved))))
}

/// The most save points a progress chart reaches back over.
const MAX_PROGRESS_POINTS: u32 = 500;
/// The most days an activity chart covers.
const MAX_ACTIVITY_DAYS: u32 = 365;

/// A player's XP and wealth at each save point, and now.
async fn progress_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ProgressLookup>,
) -> Result<Json<Vec<ProgressPoint>>, StatusCode> {
    let saves = state
        .db
        .save_progress(
            name_hash(&req.name)?,
            i64::from(req.limit.clamp(1, MAX_PROGRESS_POINTS)),
        )
        .await
        .map_err(db_failed)?;
    let points = on_engine(&state, move |engine| {
        saves
            .into_iter()
            .map(|save| {
                let progress = engine.progress(&save.stats, &save.inv_objs, &save.inv_counts);
                ProgressPoint {
                    kind: save.kind,
                    at_ms: save.saved_ms,
                    xp: progress.xp,
                    total_level: progress.total_level,
                    wealth: progress.wealth,
                }
            })
            .collect()
    })
    .await?;
    Ok(Json(points))
}

/// How many events a player's scripts logged, hour by hour.
async fn activity_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ActivityLookup>,
) -> Result<Json<Vec<ActivityHour>>, StatusCode> {
    let hours = state
        .db
        .activity_hours(
            name_hash(&req.name)?,
            req.days.clamp(1, MAX_ACTIVITY_DAYS) as i32,
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        hours
            .into_iter()
            .map(|(hour_ms, events)| ActivityHour { hour_ms, events })
            .collect(),
    ))
}

/// How long a password reset code can be redeemed for.
const RESET_HOURS: i32 = 72;

/// A new reset code, as `XXXX-XXXX-XXXX` (60 random bits).
fn reset_code() -> String {
    code_from_bits(random::<u128>(), 3)
}

/// Issues a password reset: a code for the player to set a new password
/// with on the website, which only its hash is stored of.
async fn password_reset(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<PasswordReset>,
) -> Result<Json<ResetIssued>, StatusCode> {
    let refused = |message: String| {
        Json(ResetIssued {
            ok: false,
            message,
            code: None,
            until_ms: None,
        })
    };
    let user37 = name_hash(&req.name)?;
    let name = to_screen_name(&req.name);
    if req.actor.staff_level < ADMIN {
        return Ok(refused("Only admins can reset passwords.".to_owned()));
    }
    let Some(record) = state.db.player_record(user37).await.map_err(db_failed)? else {
        return Ok(refused(format!("No player named {name} is registered.")));
    };
    if record.staff_mod_level >= i16::from(req.actor.staff_level) {
        return Ok(refused(format!(
            "{} is staff of your level or above.",
            record.display_name
        )));
    }
    let code = reset_code();
    let passwords = state.passwords.clone();
    let typed = code.replace('-', "");
    let hash = spawn_blocking(move || passwords.hash(&typed))
        .await
        .ok()
        .flatten()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    if !state
        .db
        .issue_password_reset(user37, &hash, RESET_HOURS, req.lock)
        .await
        .map_err(db_failed)?
    {
        return Ok(refused(format!("No player named {name} is registered.")));
    }
    if req.lock {
        // Whoever has their password now is logged out of here; the console
        // asks the world they're on.
        on_engine(&state, move |engine| {
            if let Some(target) = engine
                .find_pid_by_user37(user37)
                .and_then(|pid| engine.get_player_mut(pid))
                && !target.player.logout_sent
            {
                target.logout();
            }
        })
        .await?;
    }
    info!(
        "{} issued a password reset for {} from the admin console{}",
        req.actor.name,
        record.display_name,
        if req.lock {
            " and locked their password"
        } else {
            ""
        }
    );
    Ok(Json(ResetIssued {
        ok: true,
        message: format!(
            "Give {} this code. It sets a new password at /recover on the website, once, within {RESET_HOURS} hours.",
            record.display_name
        ),
        code: Some(code),
        until_ms: Some(now_ms() + i64::from(RESET_HOURS) * 3_600_000),
    }))
}

async fn wealth_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<WealthLookup>,
) -> Result<Json<Option<WealthLine>>, StatusCode> {
    let found = state
        .db
        .wealth_event(name_hash(&req.name)?, req.id)
        .await
        .map_err(db_failed)?;
    Ok(Json(found.map(|w| WealthLine {
        id: w.id,
        node: node(Some(w.node_id)).unwrap_or_default(),
        x: w.x as u16,
        z: w.z as u16,
        level: w.y as u8,
        event_type: w.event_type,
        item: w.item,
        count: w.count,
        value: w.value,
        at_ms: w.at_ms,
    })))
}

// The engine's own wealth event types, as the console reads them.
const _: () = assert!(
    api_transfer::TRADE == db_transfer::TRADE
        && api_transfer::STAKE == db_transfer::STAKE
        && api_transfer::GIVE == db_transfer::GIVE
        && api_transfer::DROP == db_transfer::DROP
        && api_transfer::TAKE == db_transfer::TAKE
        && api_transfer::SPAWNED == db_transfer::SPAWNED
);

/// How many holders back a trace may go.
const MAX_TRACE_DEPTH: u8 = 6;
/// The sources each holder's step lists, and the most steps in a trace.
const TRACE_PER_STEP: i64 = 25;
const MAX_TRACE_STEPS: usize = 300;
/// The most accounts an item's holders list.
const MAX_HOLDERS: u32 = 500;
/// The most items one totals lookup counts.
const MAX_TOTALS: usize = 100;
/// The most partners a trade graph shows around a player.
const MAX_PARTNERS: u32 = 60;
/// The most receivers listed.
const MAX_RECEIVERS: u32 = 200;
/// The most accounts kept off the hiscores listed.
const MAX_KEPT_OFF: u32 = 500;
/// The most of a compiler's report sent back.
const MAX_ERRORS_CHARS: usize = 8000;

fn forms(found: console::ItemForms) -> (ItemForms, Vec<String>) {
    (
        ItemForms {
            id: found.id,
            name: found.name,
            debugname: found.debugname,
            forms: found.forms,
        },
        found.debugnames,
    )
}

/// Where a player's item came from, back through the players it passed.
async fn item_trace(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<TraceLookup>,
) -> Result<Json<Option<ItemTrace>>, StatusCode> {
    let user37 = name_hash(&req.name)?;
    let obj = req.obj;
    let Some(found) = on_engine(&state, move |engine| engine.item_forms(obj)).await? else {
        return Ok(Json(None));
    };
    let (item, debugnames) = forms(found);
    let steps = state
        .db
        .item_trace(
            user37,
            &debugnames,
            req.depth.clamp(1, MAX_TRACE_DEPTH),
            TRACE_PER_STEP,
            MAX_TRACE_STEPS,
            req.max_staff_level.map(i16::from),
        )
        .await
        .map_err(db_failed)?;
    let steps = steps
        .into_iter()
        .map(|step| {
            let s = step.source;
            TraceLine {
                holder: step.holder,
                depth: step.depth,
                parent: step.parent.map(|p| p as u32),
                id: s.id,
                event_type: s.event_type,
                at_ms: s.at_ms,
                count: s.count,
                value: s.value,
                node: node(Some(s.node_id)).unwrap_or_default(),
                x: s.x as u16,
                z: s.z as u16,
                level: s.y as u8,
                from: s.from_name,
                detail: s.detail,
            }
        })
        .collect();
    Ok(Json(Some(ItemTrace { item, steps })))
}

/// The accounts whose saves hold an item, the most first.
async fn item_holders(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<HoldersLookup>,
) -> Result<Json<Option<ItemHolders>>, StatusCode> {
    let obj = req.obj;
    let Some(found) = on_engine(&state, move |engine| engine.item_forms(obj)).await? else {
        return Ok(Json(None));
    };
    let (item, _) = forms(found);
    let ids: Vec<i32> = item.forms.iter().map(|&id| i32::from(id)).collect();
    let totals = state.db.item_totals(&ids).await.map_err(db_failed)?;
    let accounts = state
        .db
        .item_holders(
            &ids,
            i64::from(req.min_count),
            i64::from(req.limit.clamp(1, MAX_HOLDERS)),
        )
        .await
        .map_err(db_failed)?;
    let accounts = on_engine(&state, move |engine| {
        accounts
            .into_iter()
            .map(|h| Holder {
                name: h.name,
                staff_level: h.staff_level.max(0) as u8,
                total: h.total,
                held_in: h
                    .inv_types
                    .iter()
                    .zip(&h.inv_counts)
                    .map(|(&inv, &count)| HeldIn {
                        inv: engine.inv_name(inv),
                        count,
                    })
                    .collect(),
                saved_ms: h.saved_ms,
                online_node: node(h.online_node),
                banned_until_ms: h.banned_until_ms,
            })
            .collect()
    })
    .await?;
    Ok(Json(Some(ItemHolders {
        item,
        total: totals.iter().map(|t| t.total).sum(),
        // A save holding both forms is counted once per form; near enough
        // for a count of holders, and exact for items without a note.
        holders: totals.iter().map(|t| t.holders).max().unwrap_or(0),
        accounts,
    })))
}

/// How much of each item every save holds between them.
async fn item_totals(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<TotalsLookup>,
) -> Result<Json<Vec<ItemCirculation>>, StatusCode> {
    let mut objs = req.objs;
    objs.sort_unstable();
    objs.dedup();
    objs.truncate(MAX_TOTALS);
    let items: Vec<ItemForms> = on_engine(&state, move |engine| {
        objs.into_iter()
            .filter_map(|obj| engine.item_forms(obj))
            .map(|found| forms(found).0)
            .collect()
    })
    .await?;
    let ids: Vec<i32> = items
        .iter()
        .flat_map(|item| item.forms.iter().map(|&id| i32::from(id)))
        .collect();
    let totals = state.db.item_totals(&ids).await.map_err(db_failed)?;
    Ok(Json(
        items
            .into_iter()
            .map(|item| {
                let mine = totals
                    .iter()
                    .filter(|t| item.forms.iter().any(|&f| i32::from(f) == t.obj));
                let (total, holders) = mine.fold((0, 0), |(total, holders), t| {
                    (total + t.total, holders.max(t.holders))
                });
                ItemCirculation {
                    item,
                    total,
                    holders,
                }
            })
            .collect(),
    ))
}

/// Who a player hands items to and gets them from.
async fn trade_graph(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<TradeGraphLookup>,
) -> Result<Json<TradeGraph>, StatusCode> {
    let graph = state
        .db
        .trade_graph(
            name_hash(&req.name)?,
            req.since_ms,
            i64::from(req.partners.clamp(1, MAX_PARTNERS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(TradeGraph {
        accounts: graph
            .accounts
            .into_iter()
            .map(|a| GraphAccount {
                name: a.name,
                staff_level: a.staff_level.max(0) as u8,
                online_node: node(a.online_node),
                banned_until_ms: a.banned_until_ms,
            })
            .collect(),
        edges: graph
            .edges
            .into_iter()
            .map(|e| TradeEdge {
                from: e.from,
                to: e.to,
                value: e.value,
                handovers: e.handovers,
                last_ms: e.last_ms,
                items: e
                    .items
                    .into_iter()
                    .map(|(item, count)| EdgeItem { item, count })
                    .collect(),
            })
            .collect(),
    }))
}

/// The accounts many players hand items to.
async fn top_receivers(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ReceiversLookup>,
) -> Result<Json<Vec<TopReceiver>>, StatusCode> {
    let rows = state
        .db
        .top_receivers(
            req.since_ms,
            i64::from(req.min_givers),
            i64::from(req.limit.clamp(1, MAX_RECEIVERS)),
        )
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| TopReceiver {
                name: r.name,
                staff_level: r.staff_level.max(0) as u8,
                givers: r.givers,
                handovers: r.handovers,
                received: r.received,
                given: r.given,
                last_ms: r.last_ms,
                online_node: node(r.online_node),
                banned_until_ms: r.banned_until_ms,
            })
            .collect(),
    ))
}

/// A player's hiscore entries and what keeps them off.
async fn hiscores_lookup(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<HiscoresLookup>,
) -> Result<Json<Option<HiscoreStanding>>, StatusCode> {
    let standing = state
        .db
        .hiscore_standing(name_hash(&req.name)?)
        .await
        .map_err(db_failed)?;
    Ok(Json(standing.map(|s| {
        HiscoreStanding {
            staff_level: s.staff_level.max(0) as u8,
            banned: s.banned,
            hidden: s.hidden,
            removed: s.removed,
            rows: s
                .rows
                .into_iter()
                .map(|r| HiscoreRow {
                    category: r.category,
                    level: r.level,
                    xp: r.xp,
                    rank: r.rank,
                })
                .collect(),
        }
    })))
}

/// Keeps a player off the hiscores, or lets them back on.
async fn hiscores_change(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<HiscoresChange>,
) -> Result<Json<Outcome>, StatusCode> {
    let user37 = name_hash(&req.name)?;
    if req.actor.staff_level < ADMIN {
        return Ok(Json(Outcome::refused(
            "Only admins can change the hiscores.",
        )));
    }
    let known = |c: &i16| rs_db::HISCORE_CATEGORIES.contains(c);
    if !req.remove.iter().chain(&req.restore).all(known) {
        return Ok(Json(Outcome::refused("There's no such hiscore table.")));
    }
    if req.hidden.is_none() && req.remove.is_empty() && req.restore.is_empty() {
        return Ok(Json(Outcome::refused("Nothing to change.")));
    }
    let found = state
        .db
        .change_hiscores(user37, req.hidden, &req.remove, &req.restore)
        .await
        .map_err(db_failed)?;
    let name = to_screen_name(&req.name);
    if !found {
        return Ok(Json(Outcome::refused(format!(
            "No player named {name} is registered."
        ))));
    }
    info!(
        "{} changed {}'s hiscores from the admin console (hidden {:?}, removed {:?}, restored {:?}): {}",
        req.actor.name, name, req.hidden, req.remove, req.restore, req.reason
    );
    let message = match req.hidden {
        Some(true) => format!("{name} is kept off every hiscore table."),
        Some(false) => format!("{name} is back on the hiscores."),
        None if req.restore.is_empty() => format!("Removed {name}'s entries."),
        None => format!("Put {name}'s entries back."),
    };
    Ok(Json(Outcome::ok(message)))
}

/// Every account staff keep off the hiscores.
async fn hiscores_kept_off(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<KeptOffLookup>,
) -> Result<Json<Vec<KeptOff>>, StatusCode> {
    let rows = state
        .db
        .hiscores_kept_off(i64::from(req.limit.clamp(1, MAX_KEPT_OFF)))
        .await
        .map_err(db_failed)?;
    Ok(Json(
        rows.into_iter()
            .map(|k| KeptOff {
                name: k.name,
                hidden: k.hidden,
                removed: k.removed,
            })
            .collect(),
    ))
}

/// `text` cut to at most `max` characters, saying so if it was.
fn at_most(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}\n... (cut short)", &text[..end]),
        None => text.to_owned(),
    }
}

/// Recompiles this world's scripts from its content and swaps them in.
async fn reload_scripts(
    State(state): State<Arc<AdminState>>,
    Json(req): Json<ReloadScripts>,
) -> Result<Json<ScriptsReloaded>, StatusCode> {
    let refused = |message: &str| ScriptsReloaded {
        ok: false,
        message: message.to_owned(),
        applied: false,
        scripts: 0,
        compile_ms: 0,
        errors: None,
    };
    if req.actor.staff_level < MAINTAINER {
        return Ok(Json(refused("Only maintainers can reload scripts.")));
    }
    let Ok(_one_at_a_time) = state.reloading.try_lock() else {
        return Ok(Json(refused("A script reload is already running here.")));
    };
    let started = Instant::now();
    let compiled = spawn_blocking(|| {
        rs_pack::compile_scripts(
            Path::new(rs_pack::CONTENT_DIR),
            Path::new(rs_pack::PACK_DIR),
        )
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let compile_ms = started.elapsed().as_millis() as u32;
    let scripts = match compiled {
        Ok(scripts) => scripts,
        Err(e) => {
            warn!(
                "{}'s script reload from the admin console didn't compile: {:#}",
                req.actor.name, e
            );
            return Ok(Json(ScriptsReloaded {
                errors: Some(at_most(&format!("{e:#}"), MAX_ERRORS_CHARS)),
                compile_ms,
                ..refused("The scripts didn't compile; nothing was changed.")
            }));
        }
    };
    let count = scripts.count() as u32;
    if req.check_only {
        return Ok(Json(ScriptsReloaded {
            ok: true,
            message: format!("All {count} scripts compile. Nothing was changed."),
            applied: false,
            scripts: count,
            compile_ms,
            errors: None,
        }));
    }
    let (loaded, old) = on_engine(&state, move |engine| engine.reload_scripts(scripts)).await?;
    let loaded = loaded as u32;
    let _ = spawn_blocking(move || {
        drop(old);
        crate::release_freed_memory();
    })
    .await;
    info!(
        "{} reloaded the scripts ({} of them) from the admin console: {}",
        req.actor.name, loaded, req.reason
    );
    Ok(Json(ScriptsReloaded {
        ok: true,
        message: format!(
            "Reloaded {loaded} scripts. Scripts already running finish on the old code."
        ),
        applied: true,
        scripts: loaded,
        compile_ms,
        errors: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use flate2::read::GzDecoder;
    use rs_db::CODE_ALPHABET;
    use std::io::Read;
    use tower::ServiceExt;

    #[test]
    fn compiler_reports_are_cut_short() {
        assert_eq!(at_most("short", 10), "short");
        assert_eq!(
            at_most("abcdef", 3),
            "abc
... (cut short)"
        );
    }

    #[test]
    fn reset_codes_read_out_cleanly() {
        let code = reset_code();
        assert_eq!(code.len(), 14);
        assert!(code.split('-').all(|g| g.len() == 4));
        assert!(
            code.bytes()
                .all(|b| b == b'-' || CODE_ALPHABET.contains(&b))
        );
        assert_ne!(reset_code(), code);
    }

    #[test]
    fn set_varp_edits_name_the_varp_or_give_its_id() {
        let named: PlayerEdit =
            serde_json::from_str(r#"{"kind":"set_varp","varp":"cookquest","value":2}"#).unwrap();
        let by_id: PlayerEdit =
            serde_json::from_str(r#"{"kind":"set_varp","varp":29,"value":2}"#).unwrap();
        let (Change::SetVarp { varp: a, value: 2 }, Change::SetVarp { varp: b, value: 2 }) =
            (change(named), change(by_id))
        else {
            panic!("set_varp is a SetVarp");
        };
        assert_eq!((a.as_str(), b.as_str()), ("cookquest", "29"));
        assert_eq!(
            edit_level(&PlayerEdit::SetVarp {
                varp: rs_admin_api::VarpRef::Id(29),
                value: 0
            })
            .0,
            MAINTAINER
        );
    }

    #[test]
    fn staff_change_only_those_below_them() {
        assert!(may_change(ADMIN, 0));
        assert!(may_change(ADMIN, 1));
        assert!(!may_change(ADMIN, ADMIN));
        assert!(!may_change(ADMIN, MAINTAINER));
        // Maintainers, at the top, change anyone (their own accounts too).
        assert!(may_change(MAINTAINER, MAINTAINER));
    }

    #[test]
    fn edits_need_their_level() {
        assert_eq!(edit_level(&PlayerEdit::SendHome).0, ADMIN);
        let one = rs_admin_api::RestoreItem {
            inv: "bank".to_owned(),
            obj: 995,
            count: 1,
        };
        assert_eq!(
            edit_level(&PlayerEdit::Restore {
                items: vec![one.clone()]
            })
            .0,
            ADMIN
        );
        assert_eq!(
            edit_level(&PlayerEdit::Restore {
                items: vec![one; MAX_RESTORE_ITEMS + 1]
            })
            .0,
            u8::MAX
        );
        assert_eq!(
            edit_level(&PlayerEdit::Move {
                x: 1,
                z: 1,
                level: 0
            })
            .0,
            MAINTAINER
        );
    }

    #[tokio::test]
    async fn replay_files_go_gzipped_in_pieces() {
        let start = b"RSRP header".to_vec();
        let frames: Vec<u8> = (0..SEND_PIECE * 3 + 7).map(|i| (i % 251) as u8).collect();
        let whole = [start.clone(), frames.clone()].concat();
        let router = Router::new().route(
            "/",
            post(move || {
                let file = (start.clone(), frames.clone());
                async move { replay_response(file) }
            })
            .layer(CompressionLayer::new()),
        );
        let request = Request::post("/")
            .header(header::ACCEPT_ENCODING, "gzip")
            .body(Body::empty())
            .unwrap();
        let response = router.oneshot(request).await.unwrap();
        assert_eq!(response.headers()[header::CONTENT_ENCODING], "gzip");
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(body.len() < whole.len() >> 2);
        let mut sent = Vec::new();
        GzDecoder::new(&body[..]).read_to_end(&mut sent).unwrap();
        assert_eq!(sent, whole);
    }
}
