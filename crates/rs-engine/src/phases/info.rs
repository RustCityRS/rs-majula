use crate::core::Engine;
use crate::info::{NpcSnapshot, PlayerSnapshot};
use crate::phases::shared::panic_message;
#[cfg(since_592)]
use rs_entity::BuildArea;
use rs_entity::InteractionTarget;
use rs_grid::CoordGrid;
#[cfg(since_592)]
use rs_info::Visibility;
use rs_protocol::network::game::info_prot::PlayerInfoProt;
use rs_util::{Nid, Pid};
use std::panic::{AssertUnwindSafe, catch_unwind};
use tracing::error;

impl Engine {
    /// Processes the info phase of the engine tick.
    ///
    /// Computes and stores per-entity info update masks for both players
    /// and NPCs, which the output phase will encode into client packets.
    ///
    /// Returns early if no players are online.
    pub(crate) fn infos(&mut self) {
        if self.player_list.count() == 0 {
            return;
        }
        self.player_snapshots.reset();
        self.npc_snapshots.fill(NpcSnapshot::ABSENT);
        self.process_player_info();
        self.process_npc_info();
    }

    #[inline(always)]
    fn process_player_info(&mut self) {
        let pids = self.player_list.take_pids();
        let mut start = 0;
        loop {
            let result = catch_unwind(AssertUnwindSafe(|| {
                for &pid in &pids[start..] {
                    Self::compute_player_info(self, pid);
                    start += 1;
                }
            }));
            match result {
                Ok(()) => break,
                Err(panic) => {
                    let pid = pids[start];
                    let msg = panic_message(&panic);
                    error!("panic during player info for pid {pid}: {msg}");
                    self.emergency_remove_player(pid);
                    start += 1;
                }
            }
        }
        #[cfg(rev = "592")]
        self.player_renderer
            .limit_region_moves(crate::info::PlayerInfo::MAX_REGION_MOVES);
        self.player_list.put_pids(pids);
    }

    #[inline(always)]
    fn compute_player_info(&mut self, pid: Pid) {
        let target = match self.player_list.players[pid.index()].as_ref() {
            Some(active) => active.player.interaction.target,
            None => return,
        };
        let pathing_face = self.resolve_pathing_face(target);

        let Some(active) = self.player_list.players[pid.index()].as_mut() else {
            return;
        };

        active.player.reorient(pathing_face);
        #[cfg(since_592)]
        {
            active.player.sync_move_speeds();
            if active.player.info.vis != Visibility::Hard {
                self.player_renderer
                    .track_region(pid, BuildArea::pack_mapsquare(active.player.pathing.coord));
            }
        }
        active.rebuild_normal(false);
        #[cfg(all(since_647, before_742))]
        active.refresh_pvp_appearance();
        if active.player.info.masks & PlayerInfoProt::Appearance as u16 != 0 {
            active.generateappearance(self.clock);
        }
        self.player_renderer
            .compute_info(pid, &active.player.info, active.player.pathing.coord);
        self.player_renderer
            .cache_low(pid, &active.player.info, active.player.pathing.coord);

        let len = self.player_renderer.highdefinitions(pid) as u16;
        self.player_snapshots
            .set(pid, PlayerSnapshot::new(&active.player, len));
    }

    #[inline(always)]
    fn process_npc_info(&mut self) {
        let nids = self.npc_list.take_nids();
        let mut start = 0;
        loop {
            let result = catch_unwind(AssertUnwindSafe(|| {
                for &nid in &nids[start..] {
                    Self::compute_npc_info(self, nid);
                    start += 1;
                }
            }));
            match result {
                Ok(()) => break,
                Err(panic) => {
                    let nid = nids[start];
                    let msg = panic_message(&panic);
                    error!("panic during npc info for nid {nid}: {msg}");
                    self.emergency_deactivate_npc(nid);
                    start += 1;
                }
            }
        }
        self.npc_list.put_nids(nids);
    }

    #[inline(always)]
    fn compute_npc_info(&mut self, nid: Nid) {
        let target = match self.npc_list.npcs[nid.index()].as_ref() {
            Some(active) => active.npc.interaction.target,
            None => return,
        };
        let pathing_face = self.resolve_pathing_face(target);

        let Some(active) = self.npc_list.npcs[nid.index()].as_mut() else {
            return;
        };

        active.npc.reorient(pathing_face);
        self.npc_renderer.compute_info(nid, &active.npc.info);
        self.npc_renderer.cache_low(
            nid,
            &active.npc.info,
            active.npc.pathing.coord,
            active.npc.pathing.size,
        );

        let len = self.npc_renderer.highdefinitions(nid) as u16;
        self.npc_snapshots[nid.index()] = NpcSnapshot::new(&active.npc, len);
    }

    /// Resolves the live fine (sub-tile) coordinate of a pathing-entity interaction
    /// target, or `None` for non-pathing targets and despawned entities.
    ///
    /// `InteractionTarget::{Npc, Player}` store only an index, so their facing coordinate
    /// can't be derived from the target alone -- it must be read from the entity's current
    /// pathing position here, where both registries are in scope. Consumed by `reorient`
    /// to re-face a moving target each tick.
    fn resolve_pathing_face(&self, target: Option<InteractionTarget>) -> Option<(u16, u16)> {
        match target? {
            InteractionTarget::Player { pid } => {
                let p = &self.player_list.players.get(pid.index())?.as_ref()?.player;
                Some((
                    CoordGrid::fine(p.pathing.coord.x(), p.pathing.size),
                    CoordGrid::fine(p.pathing.coord.z(), p.pathing.size),
                ))
            }
            InteractionTarget::Npc { nid } => {
                let n = &self.npc_list.npcs.get(nid.index())?.as_ref()?.npc;
                Some((
                    CoordGrid::fine(n.pathing.coord.x(), n.pathing.size),
                    CoordGrid::fine(n.pathing.coord.z(), n.pathing.size),
                ))
            }
            _ => None,
        }
    }
}
