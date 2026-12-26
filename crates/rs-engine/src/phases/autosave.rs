use crate::active_player::ActivePlayer;
use crate::clients::client_db::DbRequest;
use crate::core::Engine;
use crate::save::save_binary;
use crate::script::errors::FLUSH_TICKS;
use rs_util::Clock;
#[cfg(all(since_647, before_742))]
use rs_util::Pid;
use rs_vm::engine::ScriptPlayer;
use std::mem;
use tracing::info;

/// Number of ticks between autosave cycles. At 600ms per tick this is
/// approximately 150 seconds (~2.5 minutes).
const AUTOSAVE_INTERVAL: u32 = 250;

/// Number of ticks between `world_status` heartbeats (~10 seconds). The
/// website treats a world as offline once its heartbeat is 30 seconds old.
const STATUS_INTERVAL: u32 = 17;

impl Engine {
    /// Processes the autosave phase of the engine tick.
    ///
    /// Every tick, increments each active player's `playtime` counter.
    ///
    /// Every tick, sends the tick's chat to the database via
    /// [`DbRequest::Chat`].
    ///
    /// Every [`STATUS_INTERVAL`] ticks, reports the number of (non-bot)
    /// players online via [`DbRequest::WorldStatus`], with the players this
    /// world has online or held mid-login/mid-logout, so the database can
    /// square its session claims with them.
    ///
    /// Every [`AUTOSAVE_INTERVAL`] ticks (excluding tick 0), extracts and
    /// Serializes every active player's profile and sends it to the
    /// database via [`DbRequest::Save`]. This provides periodic
    /// durability so that player progress is not lost on a crash.
    ///
    /// Rev-647: every tick, also saves each player whose Grand Exchange
    /// slots changed (see [`crate::stockmarket`]), so the slots are written
    /// with the rest of the save as soon as they change.
    ///
    /// # Side Effects
    ///
    /// * Increments `playtime` on every active player every tick.
    /// * Sends `DbRequest::WorldStatus` at the status interval.
    /// * Sends `DbRequest::Save` for every active player at the autosave
    ///   interval.
    ///
    /// # Call Stack
    ///
    /// **Called by:** `Engine::tick`
    /// **Calls:** `Engine::profile_of`, `save_binary`, `DbRequest::Save`
    pub(crate) fn autosave(&mut self) {
        let mut players = 0;
        for &pid in self.player_list.processing.iter() {
            if let Some(active) = self.player_list.players[pid.index()].as_mut() {
                if !active.player.bot {
                    active.player.playtime += 1;
                    players += 1;
                }
            }
        }

        if self.clock.is_multiple_of(FLUSH_TICKS) {
            self.logs.script_errors = self.script_errors.take();
        }
        if !self.logs.is_empty()
            && let Some(tx) = &self.db_tx
        {
            let _ = tx.send(DbRequest::Logs {
                logs: mem::take(&mut self.logs),
            });
        }

        // Rev-647: a player with new Grand Exchange steps is saved now; the
        // database applies the steps in the save's transaction (a world
        // without one, in its own book).
        #[cfg(all(since_647, before_742))]
        {
            let players = &mut self.player_list.players;
            let due: Vec<Pid> = self
                .player_list
                .processing
                .iter()
                .copied()
                .filter(|&pid| {
                    players[pid.index()].as_mut().is_some_and(|active| {
                        mem::take(&mut active.stockmarket_save) && !active.player.bot
                    })
                })
                .collect();
            for pid in due {
                if self.db_tx.is_none() {
                    self.stockmarket_apply_local(pid);
                } else if let Some(active) = self.player_list.players[pid.index()].as_ref() {
                    self.send_save(active);
                }
            }
        }

        if self.clock.is_multiple_of(STATUS_INTERVAL)
            && let Some(tx) = &self.db_tx
        {
            let online = self
                .player_list
                .processing
                .iter()
                .filter_map(|&pid| self.player_list.players[pid.index()].as_ref())
                .filter(|active| !active.player.bot)
                .map(|active| active.uid().username37())
                .collect();
            let held = self
                .pending_logins
                .iter()
                .map(|p| p.user37)
                .chain(self.logout_saves.keys().copied())
                .chain(self.offline_edits.iter().copied())
                .collect();
            let _ = tx.send(DbRequest::WorldStatus {
                players,
                maintenance: self.maintenance_mode,
                online,
                held,
            });
        }

        if !self.clock.is_multiple_of(AUTOSAVE_INTERVAL) || self.clock == Clock::ZERO {
            return;
        }

        let mut count = 0;
        for &pid in self.player_list.processing.iter() {
            if let Some(active) = self.player_list.players[pid.index()].as_ref() {
                if active.player.bot {
                    continue;
                }
                self.send_save(active);
                count += 1;
            }
        }

        if count > 0 {
            info!("Autosaved {} player(s)", count);
        }
    }

    /// Sends `active`'s save (not a logout) to the database, if there is one.
    fn send_save(&self, active: &ActivePlayer) {
        if let Some(tx) = &self.db_tx {
            let profile = self.profile_of(active);
            let binary = save_binary(&profile, self.cache);
            let _ = tx.send(DbRequest::Save {
                user37: active.uid().username37(),
                username: active.uid().username(),
                profile: Box::new(profile),
                binary,
                logout: false,
            });
        }
    }
}
