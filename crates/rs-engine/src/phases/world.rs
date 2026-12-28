use crate::core::{Engine, engine_mut};
use rs_pack::types::HuntModeType;
use rs_util::Clock;
use rs_vm::state::{ExecutionState, ScriptState};

impl Engine {
    /// Processes the world phase of the engine tick.
    ///
    /// Executes global world-level logic that is not tied to any single
    /// player or NPC:
    ///
    /// 1. Drains and executes delayed world scripts from the world queue.
    /// 2. Spawns delayed objects whose timers have expired.
    /// 3. Runs NPC-hunts-players logic (player-type hunts that must run
    ///    before the per-NPC phase so that newly observed players are
    ///    visible to NPC AI).
    ///
    /// # Side Effects
    ///
    /// * Executes RuneScript world scripts, which may suspend into player
    ///   or NPC active scripts.
    /// * Adds objects to zones via `add_obj`.
    /// * Sets `hunt_target` on NPCs whose hunt type is `Player`.
    ///
    /// # Call Stack
    ///
    /// **Called by:** `Engine::tick`
    /// **Calls:** `process_world_queue`, `process_obj_delayed_queue`,
    ///   `process_npc_hunt_players`
    pub(crate) fn world(&mut self) {
        // - world queue
        self.process_world_queue();
        // - add objs delayed
        self.process_obj_delayed_queue();
        // - npc hunt players
        self.process_npc_hunt_players();
        // - a world without a database: its book's copies from last tick
        #[cfg(all(since_647, before_742))]
        self.stockmarket_deliver_local();
    }

    /// Schedules a script for the next world tick plus the requested delay.
    pub fn enqueue_world_script(&mut self, mut script: ScriptState, delay: i32) {
        script.execution_tick = execution_tick(self.clock, delay);
        self.world_queue.add_tail(script);
    }

    /// Runs each world script whose execution tick has arrived.
    ///
    /// * `WorldSuspended` -- re-enqueues the script with a new delay popped
    ///   from the script stack.
    /// * `Suspended` -- parks the script as the active script on its
    ///   associated player.
    /// * `NpcSuspended` -- parks the script as the active script on its
    ///   associated NPC.
    /// * All other states are discarded (script finished).
    ///
    /// # Side Effects
    ///
    /// * Executes RuneScript VM instructions.
    /// * Releases any protected player access the script took, so a
    ///   `world_delay` resume must `p_finduid` again.
    /// * May modify player or NPC `active_script` state.
    fn process_world_queue(&mut self) {
        let mut h = self.world_queue.head();
        while let Some(idx) = h {
            if self.clock >= self.world_queue[idx].execution_tick {
                let script = self.world_queue.unlink(idx);
                self.run_world_script(script);
            }

            h = self.world_queue.next();
        }
    }

    /// Runs a script that belongs to no player or npc, and parks it where
    /// it suspends: back in the world queue, or on the player or npc it
    /// suspended on.
    pub(crate) fn run_world_script(&mut self, mut script: ScriptState) {
        let result = engine_mut().runescript_vm_execute(&mut script);
        self.release_protected_players(&mut script);

        #[cfg(since_254)]
        let result = match result {
            ExecutionState::MapBuildPending => ExecutionState::Suspended,
            other => other,
        };

        match result {
            ExecutionState::WorldSuspended => {
                let delay = script.pop_int();
                engine_mut().enqueue_world_script(script, delay);
            }
            ExecutionState::Suspended => {
                if let Some(uid) = script.active_player {
                    if let Some(active) = &mut self.player_list.players[uid.pid().index()] {
                        active.player.state.active_script = Some(Box::new(script));
                    }
                }
            }
            ExecutionState::NpcSuspended => {
                if let Some(uid) = script.active_npc {
                    if let Some(active) = &mut self.npc_list.npcs[uid.nid().index()] {
                        active.npc.state.active_script = Some(Box::new(script));
                    }
                }
            }
            _ => {}
        }
    }

    /// Drains the delayed-object queue and spawns objects whose timers have
    /// expired.
    ///
    /// Each entry's delay counts down once per pass ([`tick_down`]). When it
    /// is due, the object is constructed and added to the world via `add_obj`
    /// with the configured receiver and despawn duration.
    ///
    /// # Side Effects
    ///
    /// * Adds new [`Obj`] entities to zones.
    fn process_obj_delayed_queue(&mut self) {
        let mut h = self.obj_delayed_queue.head();
        while let Some(idx) = h {
            if !tick_down(&mut self.obj_delayed_queue.get_mut(idx).delay) {
                h = self.obj_delayed_queue.next();
                continue;
            }

            h = self.obj_delayed_queue.next();
            let request = self.obj_delayed_queue.unlink(idx);
            engine_mut().add_item_obj(
                request.coord,
                request.item,
                request.receiver,
                request.duration,
            );
        }
    }

    /// Runs player-type hunt checks for all active NPCs.
    ///
    /// Only processes NPCs that are active, have a hunt mode configured,
    /// and have at least one observer. Player hunts are handled here in the
    /// world phase (rather than in the per-NPC phase) so that every NPC
    /// sees a consistent snapshot of player positions before individual NPC
    /// processing begins.
    ///
    /// Returns early if no players are online.
    ///
    /// # Side Effects
    ///
    /// * Sets `hunt_target` on NPCs that successfully find a player target.
    fn process_npc_hunt_players(&mut self) {
        if self.player_list.count() == 0 {
            return;
        }
        for &nid in self.npc_list.processing.iter() {
            let Some(active) = self.npc_list.npcs[nid.index()].as_mut() else {
                continue;
            };
            if !active.npc.active {
                continue;
            }
            let Some(hunt_id) = active.npc.hunt_mode else {
                continue;
            };
            if active.npc.observers == 0 {
                continue;
            }
            let Some(hunt) = self.cache.hunts.get_by_id(hunt_id) else {
                continue;
            };
            if hunt.hunt_type != HuntModeType::Player {
                continue;
            }
            Self::npc_hunt_all(&mut **active, hunt);
        }
    }
}

fn execution_tick(clock: Clock, delay: i32) -> Clock {
    clock.saturating_add(1).saturating_add_signed(delay)
}

/// A delayed object is due when its delay was zero or less before this pass.
#[inline(always)]
fn tick_down(delay: &mut i32) -> bool {
    let before = *delay;
    *delay = before.saturating_sub(1);
    before <= 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_datastruct::LinkList;

    #[test]
    fn delayed_obj_lands_like_upstream() {
        for (mut delay, pass) in [(-3, 1), (-1, 1), (0, 1), (1, 2), (5, 6)] {
            assert_eq!((1..=6).find(|_| tick_down(&mut delay)), Some(pass));
        }
    }

    #[test]
    fn world_delay_resumes_like_upstream() {
        for (delay, tick) in [(-2, 9), (-1, 10), (0, 11), (1, 12), (4, 15)] {
            assert_eq!(execution_tick(Clock::new(10), delay), Clock::new(tick));
        }
    }

    #[test]
    fn requeued_world_delay_waits_for_the_next_tick() {
        for followed in [false, true] {
            let mut queue = LinkList::new();
            queue.add_tail(execution_tick(Clock::ZERO, 0));
            if followed {
                queue.add_tail(execution_tick(Clock::ZERO, 9));
            }
            let mut ran = Vec::new();
            for clock in (1..=3).map(Clock::new) {
                let mut h = queue.head();
                while let Some(idx) = h {
                    if clock >= queue[idx] {
                        queue.unlink(idx);
                        ran.push(clock);
                        if ran.len() == 1 {
                            queue.add_tail(execution_tick(clock, 0));
                        }
                    }
                    h = queue.next();
                }
            }
            assert_eq!(ran, [1, 2].map(Clock::new));
        }
    }
}
