mod afk;
pub mod anticheat;
pub mod format;
pub mod input;
// Replay keyframes in the jag-era protocol; rev 647 keeps none yet.
#[cfg(before_530)]
mod keyframe;
pub mod menu;
#[cfg(since_254)]
mod paths;
pub mod playback;
mod reaction;
mod repetition;
pub mod schedule;
mod slots;
mod state;

pub use anticheat::{AntiCheat, MapBase, Op, Report};

/// User agent words only automation puts there: headless Chrome (Puppeteer,
/// Playwright, Selenium) and PhantomJS.
const AUTOMATION: [&str; 2] = ["HeadlessChrome", "PhantomJS"];

/// Whether a login's device says it's automated: a web client whose user
/// agent names a headless browser. One with none says nothing: the headers
/// can be cut short before it, and a bot can send any it likes anyway.
pub fn automated(device: &rs_db::LoginDevice) -> bool {
    device.web
        && device
            .user_agent
            .as_deref()
            .is_some_and(|ua| AUTOMATION.iter().any(|word| ua.contains(word)))
}

use crate::counters::{self, COUNTERS};
use format::{
    CLIENT, KEYFRAME, LOGIN, NOTE, RECONNECT, SERVER, TICK, TICK_DELTA, put_bytes, put_error,
    put_flag, put_varint,
};
use rs_protocol::network::game::client_prot::ClientProt;
#[cfg(before_274)]
use rs_protocol::network::game::server_prot::ServerProt;
use rs_util::{Clock, Nid, Pid};
use rs_ver::TypeId;
use rs_vm::ComId;
use rustc_hash::FxHashMap;
use state::ClientState;
use std::fmt::{self, Write as _};
use std::mem;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::Sender;

/// A chunk is handed over after this long...
pub const CHUNK_MS: u32 = 30_000;
/// ...or this long while staff watch it live, so they're seconds behind.
pub const LIVE_CHUNK_MS: u32 = 2_000;
/// ...or once it's this big, whichever comes first.
pub const CHUNK_BYTES: usize = 64 << 10;
/// How many requests the recording task can fall behind by before chunks
/// are lost.
pub const QUEUE: usize = 4096;
/// How much chunk memory the recording task can fall behind by before
/// chunks are lost: what the queue holds while the database is down.
pub const QUEUED_BYTES: usize = 32 << 20;

/// The chunk memory handed to the recording task and not yet stored.
static QUEUED: AtomicUsize = AtomicUsize::new(0);

/// Counts `bytes` more chunk memory as queued, unless that's more than
/// [`QUEUED_BYTES`].
fn queue_bytes(bytes: usize) -> bool {
    QUEUED
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |queued| {
            (queued + bytes <= QUEUED_BYTES).then_some(queued + bytes)
        })
        .is_ok()
}

/// Takes `bytes` of chunk memory off the queued count, once they're stored
/// (or given up on).
pub fn unqueue_bytes(bytes: usize) {
    QUEUED.fetch_sub(bytes, Ordering::Relaxed);
}
/// The most of the client's packets recorded in a tick. A real client sends
/// far less (its biggest, the input report before 274, is about 500 bytes),
/// so past this a modified one is flooding and the rest of the tick is left
/// out.
const CLIENT_BYTES_PER_TICK: usize = 1 << 10;
/// How long a recording runs before it's ended, well short of where its
/// times (stored as `i32` milliseconds) would wrap. The checks end with it.
pub const MAX_RECORDED_MS: u32 = 20 * 24 * 3_600_000;
/// How often a recording takes a keyframe: a replay seeking anywhere plays
/// at most this much to get there.
pub const KEYFRAME_MS: u32 = 60_000;
/// Before 274, how often (in ticks) the client is asked for its input
/// report, which it otherwise holds until it has 500 bytes.
#[cfg(before_274)]
pub const TRACKING_TICKS: u32 = 17;
/// `ENABLE_TRACKING`'s opcode: the client's input report starts a new run.
#[cfg(before_274)]
pub const TRACKING_ENABLED: u8 = ServerProt::EnableTracking as u8;

/// How long after marking one of a check's incidents (or a script's error)
/// on the timeline the next is left off: a bot repeats them every tick.
const MARK_GAP_MS: u32 = 5_000;
/// The most incidents of each check marked in a session.
const MAX_MARKS: u16 = 200;

/// What a "use" or spell action was done with.
#[derive(Clone, Copy, Debug, Hash)]
pub enum Using {
    Item(TypeId),
    Spell(ComId),
}

/// What a "use" or spell action was done on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Npc(Nid),
    Loc { id: TypeId, x: u16, z: u16 },
    Obj { id: TypeId, x: u16, z: u16 },
    Player(Pid),
    Item(TypeId),
    Coord { x: u16, z: u16 },
}

/// What a world asks its recording task to do.
pub enum ReplayRequest {
    Start {
        id: i64,
        user37: u64,
    },
    Store {
        id: i64,
        chunk: Option<RawChunk>,
        duration_ms: u32,
        /// The checks' verdict, when one was due (see `next_report_ms`).
        report: Option<Report>,
        ended: bool,
        complete: bool,
        /// When the player chose an action, whole, if it changed (see
        /// [`rs_db::ACTIVITY_STEP_MS`]).
        activity: Option<Vec<u8>>,
    },
}

/// A chunk of a recording, not yet compressed.
pub struct RawChunk {
    pub seq: i32,
    pub start_ms: u32,
    pub end_ms: u32,
    pub data: Vec<u8>,
}

struct Recording {
    id: i64,
    tx: Sender<ReplayRequest>,
    buf: Vec<u8>,
    seq: i32,
    chunk_start_ms: u32,
    tick: Option<Clock>,
    tick_ms: u32,
    client_bytes: usize,
    lost: bool,
    state: ClientState,
    next_keyframe_ms: u32,
    next_chunk_ms: u32,
    next_report_ms: u32,
}

/// A player's session as moderators see it.
pub struct Watch {
    pub anticheat: AntiCheat,
    started: Instant,
    arrived: Option<Instant>,
    recording: Option<Recording>,
    live_until: Option<Instant>,
    raised: Vec<&'static str>,
    marks: FxHashMap<String, (u32, u16)>,
    scratch: String,
    activity: Vec<u8>,
    activity_changed: bool,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            anticheat: AntiCheat::default(),
            started: Instant::now(),
            arrived: None,
            recording: None,
            live_until: None,
            raised: Vec::new(),
            marks: FxHashMap::default(),
            scratch: String::new(),
            activity: Vec::new(),
            activity_changed: false,
        }
    }
}

/// A new recording's id: when it started (Unix ms), the world, and a count
/// to tell apart logins in the same millisecond. Ids sort by start.
fn new_id(node_id: u8) -> i64 {
    static COUNT: AtomicU8 = AtomicU8::new(0);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    (ms << 16) | (i64::from(node_id) << 8) | i64::from(COUNT.fetch_add(1, Ordering::Relaxed))
}

/// Recording `id`'s bits, mixed (splitmix64's finaliser): where in its
/// keyframe and chunk cycles it starts, so sessions that log in together
/// (everyone, after a reboot) don't keyframe and hand over chunks on the
/// same ticks.
fn stagger(id: i64) -> u64 {
    let mut x = id as u64;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// `elapsed` in milliseconds, held at `u32::MAX` past 49 days rather than
/// wrapping.
fn millis(elapsed: Duration) -> u32 {
    u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX)
}

/// Room for the next chunk: a quarter more than the last took, so a busy
/// session's isn't grown as it fills.
fn chunk_capacity(last: usize) -> usize {
    (last + (last >> 2)).clamp(CHUNK_BYTES >> 4, CHUNK_BYTES + (CHUNK_BYTES >> 2))
}

impl Watch {
    /// Starts watching a session that just logged in, recording it through
    /// `tx` if given.
    pub fn start(user37: u64, node_id: u8, tx: Option<&Sender<ReplayRequest>>) -> Self {
        let recording = tx.and_then(|tx| {
            let id = new_id(node_id);
            tx.try_send(ReplayRequest::Start { id, user37 }).ok()?;
            let stagger = stagger(id);
            let next_chunk_ms = ((stagger >> 32) as u32) % CHUNK_MS;
            Some(Recording {
                id,
                tx: tx.clone(),
                buf: Vec::with_capacity(CHUNK_BYTES >> 2),
                seq: 0,
                chunk_start_ms: 0,
                tick: None,
                tick_ms: 0,
                client_bytes: 0,
                lost: false,
                state: ClientState::default(),
                next_keyframe_ms: (stagger as u32) % KEYFRAME_MS,
                next_chunk_ms,
                next_report_ms: next_chunk_ms,
            })
        });
        let mut anticheat = AntiCheat::default();
        anticheat.off = recording.is_none();
        Self {
            anticheat,
            started: Instant::now(),
            arrived: None,
            recording,
            live_until: None,
            raised: Vec::new(),
            marks: FxHashMap::default(),
            scratch: String::new(),
            activity: Vec::new(),
            activity_changed: false,
        }
    }

    /// The recording's id, while it goes on whole.
    pub fn recording_id(&self) -> Option<i64> {
        self.recording.as_ref().filter(|r| !r.lost).map(|r| r.id)
    }

    /// Staff watch recording `id` live for the next `secs` seconds: its
    /// chunks are stored every [`LIVE_CHUNK_MS`] meanwhile. Whether it's
    /// this one (and still whole).
    pub fn watch_live(&mut self, id: i64, secs: u64) -> bool {
        if self.recording_id() != Some(id) {
            return false;
        }
        self.live_until = Some(Instant::now() + Duration::from_secs(secs));
        true
    }

    /// Milliseconds into the session.
    pub fn ms(&self) -> u32 {
        millis(self.started.elapsed())
    }

    /// Milliseconds into the session at `at`.
    pub fn ms_at(&self, at: Instant) -> u32 {
        millis(at.saturating_duration_since(self.started))
    }

    /// The client packet being handled arrived `at`.
    pub fn arrived(&mut self, at: Instant) {
        self.arrived = Some(at);
    }

    /// Milliseconds into the session the client packet being handled
    /// arrived: when the player did it, give or take the network, rather
    /// than when the tick got to it.
    pub fn packet_ms(&self) -> u32 {
        self.arrived.map_or_else(|| self.ms(), |at| self.ms_at(at))
    }

    /// The recording to append to on tick `clock`, with the tick's entry
    /// written. `None` when not recording.
    fn buf(&mut self, clock: Clock) -> Option<&mut Vec<u8>> {
        let recording = self.recording.as_mut().filter(|r| !r.lost)?;
        if recording.tick != Some(clock) {
            let ms = millis(self.started.elapsed());
            if recording.tick.is_none() {
                recording.buf.push(TICK);
                put_varint(&mut recording.buf, ms);
            } else {
                recording.buf.push(TICK_DELTA);
                put_varint(&mut recording.buf, ms.saturating_sub(recording.tick_ms));
            }
            recording.tick = Some(clock);
            recording.tick_ms = ms;
            recording.client_bytes = 0;
        }
        Some(&mut recording.buf)
    }

    /// Whether the checks are fed: only while the session is recorded.
    pub fn checking(&self) -> bool {
        !self.anticheat.off
    }

    /// Whether the session is being recorded (whole): notes for the replay's
    /// timeline are only worth making then.
    pub fn recording(&self) -> bool {
        self.recording.as_ref().is_some_and(|r| !r.lost)
    }

    /// Packets sent to the client: `opcode` then `rest` (frame and body).
    pub fn server(&mut self, clock: Clock, opcode: u8, rest: &[u8]) {
        #[cfg(before_274)]
        if opcode == TRACKING_ENABLED {
            let ms = self.ms();
            self.anticheat.inputs.tracking_restarted(ms);
        }
        if let Some(buf) = self.buf(clock) {
            buf.push(SERVER);
            put_varint(buf, rest.len() as u32 + 1);
            buf.push(opcode);
            buf.extend_from_slice(rest);
        }
    }

    /// A packet queued for the client: `opcode`, then `rest` (a `frame`-byte
    /// length, then the body). Kept if it sets state a keyframe brings back.
    pub fn remember(&mut self, opcode: u8, frame: usize, rest: &[u8]) {
        if let Some(recording) = self.recording.as_mut().filter(|r| !r.lost) {
            recording.state.remember(opcode, frame, rest);
        }
    }

    /// A friend taken off the client's list (see
    /// [`ClientState::forget_friend`]).
    pub fn forget_friend(&mut self, user37: u64) {
        if let Some(recording) = self.recording.as_mut() {
            recording.state.forget_friend(user37);
        }
    }

    /// Whether it's time for a keyframe.
    pub fn keyframe_due(&self) -> bool {
        self.recording
            .as_ref()
            .is_some_and(|r| !r.lost && self.ms() >= r.next_keyframe_ms)
    }

    /// Records a keyframe on tick `clock`: `head` (the map and what's on it),
    /// what the client holds on to, then `tail` (inventories, players and
    /// NPCs). Each is a packet: opcode, frame and body.
    pub fn keyframe(&mut self, clock: Clock, head: &[Vec<u8>], tail: &[Vec<u8>]) {
        let ms = self.ms();
        let Some(recording) = self.recording.as_mut().filter(|r| !r.lost) else {
            return;
        };
        recording.next_keyframe_ms = ms + KEYFRAME_MS;
        let mut payload = Vec::with_capacity(16 << 10);
        let kept = recording.state.packets();
        for packet in head
            .iter()
            .map(Vec::as_slice)
            .chain(kept)
            .chain(tail.iter().map(Vec::as_slice))
        {
            payload.extend_from_slice(&(packet.len() as u16).to_be_bytes());
            payload.extend_from_slice(packet);
        }
        if let Some(buf) = self.buf(clock) {
            put_bytes(buf, KEYFRAME, &payload);
        }
    }

    /// A packet from the client: `prot`, sent as `opcode`.
    pub fn client(&mut self, clock: Clock, prot: &ClientProt, opcode: u8, data: &[u8]) {
        self.anticheat.client(prot, data);
        if self.buf(clock).is_none() {
            return;
        }
        let Some(recording) = self.recording.as_mut() else {
            return;
        };
        let before = recording.client_bytes;
        recording.client_bytes += data.len();
        if recording.client_bytes > CLIENT_BYTES_PER_TICK {
            if before <= CLIENT_BYTES_PER_TICK {
                self.flooded(clock);
            }
            return;
        }
        let buf = &mut recording.buf;
        buf.push(CLIENT);
        buf.push(opcode);
        put_varint(buf, data.len() as u32);
        buf.extend_from_slice(data);
    }

    /// Notes on the timeline, now and then, that the client sent more than
    /// [`CLIENT_BYTES_PER_TICK`] in tick `clock` and the rest isn't recorded.
    fn flooded(&mut self, clock: Clock) {
        let ms = self.ms();
        if self.may_mark("unrecorded", ms) {
            self.note(
                clock,
                "The client sent over 1 KiB this tick: the rest isn't recorded",
            );
        }
    }

    pub fn login(&mut self, clock: Clock, reply: &[u8]) {
        if let Some(buf) = self.buf(clock) {
            put_bytes(buf, LOGIN, reply);
        }
    }

    pub fn reconnect(&mut self, clock: Clock, reply: &[u8]) {
        if let Some(buf) = self.buf(clock) {
            put_bytes(buf, RECONNECT, reply);
        }
    }

    /// Notes what the player did, for the replay's timeline.
    pub fn note(&mut self, clock: Clock, text: &str) {
        if let Some(buf) = self.buf(clock) {
            put_bytes(buf, NOTE, text.as_bytes());
        }
    }

    /// An empty string to write a note in, to hand back with
    /// [`Self::note_string`].
    pub fn note_buf(&mut self) -> String {
        let mut text = mem::take(&mut self.scratch);
        text.clear();
        text
    }

    /// Notes `text` (from [`Self::note_buf`]) unless it's empty, keeping it
    /// for the next.
    pub fn note_string(&mut self, clock: Clock, text: String) {
        if !text.is_empty() {
            self.note(clock, &text);
        }
        self.scratch = text;
    }

    /// [`Self::note`], formatted.
    pub fn note_fmt(&mut self, clock: Clock, args: fmt::Arguments<'_>) {
        let mut text = self.note_buf();
        _ = text.write_fmt(args);
        self.note_string(clock, text);
    }

    /// Whether a mark for `what` goes on the timeline `ms` into the session:
    /// not within [`MARK_GAP_MS`] of the last, nor past [`MAX_MARKS`].
    fn may_mark(&mut self, what: &str, ms: u32) -> bool {
        let Some((last, count)) = self.marks.get_mut(what) else {
            self.marks.insert(what.to_owned(), (ms, 1));
            return true;
        };
        if *count >= MAX_MARKS || (*count > 0 && ms.saturating_sub(*last) < MARK_GAP_MS) {
            return false;
        }
        *last = ms;
        *count += 1;
        true
    }

    /// A script that ran on the player was aborted, on tick `clock`: counted
    /// for the checks' report, and marked on the timeline.
    pub fn script_error(&mut self, clock: Clock, script: &str, message: &str) {
        self.anticheat.script_errors += 1;
        let ms = self.ms();
        if !self.recording() || !self.may_mark(script, ms) {
            return;
        }
        if let Some(buf) = self.buf(clock) {
            put_error(buf, script, message);
        }
    }

    /// Marks what the checks caught since the last tick, on tick `clock`.
    fn mark_incidents(&mut self, clock: Clock) {
        if self.anticheat.incidents.is_empty() {
            return;
        }
        let incidents = mem::take(&mut self.anticheat.incidents);
        if !self.recording() {
            return;
        }
        let now = self.ms();
        for incident in incidents {
            let ms = incident.ms.unwrap_or(now);
            if self.may_mark(incident.flag, ms)
                && let Some(buf) = self.buf(clock)
            {
                put_flag(buf, ms, incident.flag, &incident.detail);
            }
        }
    }

    /// Marks the flags `report` raises that weren't raised before, `ms`
    /// into the session.
    fn mark_raised(&mut self, report: &Report, ms: u32) {
        let Some(tick) = self.recording.as_ref().filter(|r| !r.lost).map(|r| r.tick) else {
            return;
        };
        for &flag in &report.flags {
            if self.raised.contains(&flag) {
                continue;
            }
            self.raised.push(flag);
            // Within the tick being recorded, or one of its own.
            if let Some(buf) = self.buf(tick.unwrap_or(Clock::MAX)) {
                put_flag(buf, ms, flag, "");
            }
        }
    }

    /// A menu action, for the checks (see [`AntiCheat::op`]), and the
    /// moment it was chosen in, for telling one person on two accounts.
    pub fn op(&mut self, op: Op, clock: Clock, base: MapBase) {
        self.anticheat.op(op, clock, base);
        if self.recording.is_some() {
            let moment = (self.ms() / rs_db::ACTIVITY_STEP_MS) as usize;
            let (byte, bit) = (moment >> 3, 1 << (moment & 7));
            if byte >= self.activity.len() {
                self.activity.resize(byte + 1, 0);
            }
            if self.activity[byte] & bit == 0 {
                self.activity[byte] |= bit;
                self.activity_changed = true;
            }
        }
    }

    /// At the end of tick `clock`: marks what the checks caught, and hands
    /// over the chunk when it's due.
    pub fn end_tick(&mut self, clock: Clock) {
        self.mark_incidents(clock);
        let Some(r) = &self.recording else {
            return;
        };
        let ms = self.ms();
        if ms >= MAX_RECORDED_MS {
            self.flush(true);
            self.recording = None;
            self.anticheat.off = true;
            return;
        }
        let live = self.live_until.is_some_and(|until| Instant::now() < until);
        let age = ms.saturating_sub(r.chunk_start_ms);
        let due = r.buf.len() >= CHUNK_BYTES
            || ms >= r.next_chunk_ms
            || (live && age >= LIVE_CHUNK_MS && !r.buf.is_empty());
        if due {
            self.flush(false);
        }
    }

    fn flush(&mut self, ended: bool) {
        if self.recording.is_none() {
            return;
        }
        let ms = self.ms();
        let live = self.live_until.is_some_and(|until| Instant::now() < until);
        let due = self
            .recording
            .as_ref()
            .is_some_and(|r| ended || live || ms >= r.next_report_ms);
        let report = due.then(|| self.anticheat.report(ms));
        if let Some(report) = &report {
            self.mark_raised(report, ms);
        }
        let Some(recording) = self.recording.as_mut() else {
            return;
        };
        if due {
            recording.next_report_ms = ms + CHUNK_MS;
        }
        let capacity = chunk_capacity(recording.buf.len());
        let mut chunk = (!recording.lost && !recording.buf.is_empty()).then(|| RawChunk {
            seq: recording.seq,
            start_ms: recording.chunk_start_ms,
            end_ms: ms,
            data: mem::replace(&mut recording.buf, Vec::with_capacity(capacity)),
        });
        let queued = chunk.as_ref().map_or(0, |c| c.data.capacity());
        if queued > 0 && !queue_bytes(queued) {
            chunk = None;
            recording.lost = true;
            counters::add(&COUNTERS.replay_chunks_dropped, 1);
        }
        let had_chunk = chunk.is_some();
        let activity = mem::take(&mut self.activity_changed).then(|| self.activity.clone());
        let sent = recording.tx.try_send(ReplayRequest::Store {
            id: recording.id,
            chunk,
            duration_ms: ms,
            report,
            ended,
            complete: !recording.lost,
            activity,
        });
        if sent.is_err() && had_chunk {
            unqueue_bytes(queued);
            recording.lost = true;
            counters::add(&COUNTERS.replay_chunks_dropped, 1);
        }
        recording.seq += 1;
        recording.chunk_start_ms = ms;
        recording.next_chunk_ms = ms + CHUNK_MS;
        // A new chunk starts with its tick's entry, in full.
        recording.tick = None;
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.flush(true);
    }
}

#[cfg(test)]
mod tests {
    use super::format::{Entry, Reader, TICK, TICK_DELTA};
    use super::{MapBase, Op, ReplayRequest, Watch, automated};
    use rs_db::LoginDevice;
    use rs_protocol::network::game::client_prot::ClientProt;
    use rs_util::Clock;
    use tokio::sync::mpsc;

    #[test]
    fn a_flooding_client_is_recorded_up_to_a_kib_a_tick() {
        let (tx, mut rx) = mpsc::channel(16);
        let mut watch = Watch::start(42, 10, Some(&tx));
        for clock in (0..2).map(Clock::new) {
            for _ in 0..20 {
                watch.client(clock, &ClientProt::MessagePublic, 1, &[0; 200]);
            }
        }
        drop(watch);
        let (mut ticks, mut recorded, mut notes) = (Vec::new(), 0, 0);
        while let Ok(req) = rx.try_recv() {
            let ReplayRequest::Store {
                chunk: Some(chunk), ..
            } = req
            else {
                continue;
            };
            for entry in Reader::new(&chunk.data) {
                match entry {
                    Entry::Tick { .. } if recorded > 0 => {
                        ticks.push(recorded);
                        recorded = 0;
                    }
                    Entry::Client { data, .. } => recorded += data.len(),
                    Entry::Note(_) => notes += 1,
                    _ => {}
                }
            }
        }
        ticks.push(recorded);
        // Five of each tick's twenty fit; the gap is noted once, the second
        // being too soon after.
        assert_eq!(ticks, [1000, 1000]);
        assert_eq!(notes, 1);
    }

    #[test]
    fn each_chunk_starts_with_a_whole_tick() {
        let (tx, mut rx) = mpsc::channel(16);
        let mut watch = Watch::start(42, 10, Some(&tx));
        for clock in (0..3).map(Clock::new) {
            watch.note(clock, "a");
        }
        watch.flush(false);
        for clock in (3..5).map(Clock::new) {
            watch.note(clock, "b");
        }
        drop(watch);
        let mut chunks = Vec::new();
        while let Ok(req) = rx.try_recv() {
            if let ReplayRequest::Store {
                chunk: Some(chunk), ..
            } = req
            {
                chunks.push(chunk.data);
            }
        }
        assert_eq!(chunks.len(), 2);
        for (chunk, ticks) in chunks.iter().zip([3, 2]) {
            assert_eq!(chunk[0], TICK);
            // The note after the first tick, then the next tick's tag.
            let next = 1 + chunk[1..].iter().position(|&b| b & 0x80 == 0).unwrap() + 1 + 3;
            assert_eq!(chunk[next], TICK_DELTA);
            let read = Reader::new(chunk)
                .filter(|e| matches!(e, Entry::Tick { .. }))
                .count();
            assert_eq!(read, ticks);
        }
    }

    #[test]
    fn activity_is_stored_when_it_changes() {
        let (tx, mut rx) = mpsc::channel(16);
        let mut watch = Watch::start(42, 10, Some(&tx));
        watch.op(Op::Other, Clock::ZERO, MapBase::default());
        watch.flush(false);
        // Nothing chosen since: the last stored stands.
        watch.flush(false);
        watch.op(Op::Other, Clock::ZERO, MapBase::default());
        watch.flush(false);
        let mut sent = Vec::new();
        while let Ok(req) = rx.try_recv() {
            if let ReplayRequest::Store { activity, .. } = req {
                sent.push(activity);
            }
        }
        assert_eq!(sent, [Some(vec![1]), None, None]);
    }

    #[test]
    fn marks_incidents_errors_and_raised_flags() {
        let (tx, mut rx) = mpsc::channel(16);
        let mut watch = Watch::start(42, 10, Some(&tx));
        // A bot repeats itself every tick: only the first goes on.
        for clock in (0..3).map(Clock::new) {
            watch.anticheat.malformed();
            watch.script_error(clock, "[opnpc1,man]", "Stack underflow");
            watch.end_tick(clock);
        }
        assert_eq!(watch.anticheat.script_errors, 3);
        drop(watch);
        let mut recording = Vec::new();
        while let Ok(req) = rx.try_recv() {
            if let ReplayRequest::Store {
                chunk: Some(chunk), ..
            } = req
            {
                recording.extend(chunk.data);
            }
        }
        let marks: Vec<Entry> = Reader::new(&recording)
            .filter(|e| matches!(e, Entry::Flag { .. } | Entry::Error { .. }))
            .collect();
        assert!(
            matches!(
                marks[..],
                [
                    Entry::Error {
                        script: "[opnpc1,man]",
                        message: "Stack underflow"
                    },
                    Entry::Flag {
                        flag: "modified_client",
                        detail: "A packet shorter than any the real client sends",
                        ..
                    },
                    // Raised when the chunk went.
                    Entry::Flag {
                        flag: "modified_client",
                        detail: "",
                        ..
                    },
                    ..
                ]
            ),
            "{marks:?}"
        );
    }

    #[test]
    fn headless_browsers_are_automated() {
        let web = |ua: Option<&str>| LoginDevice {
            web: true,
            user_agent: ua.map(str::to_owned),
            ..LoginDevice::default()
        };
        assert!(automated(&web(Some(
            "Mozilla/5.0 (X11; Linux x86_64) HeadlessChrome/141.0.0.0"
        ))));
        assert!(!automated(&web(None)));
        assert!(!automated(&web(Some(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/141.0"
        ))));
        // The desktop client never sends one.
        assert!(!automated(&LoginDevice::default()));
    }
}
