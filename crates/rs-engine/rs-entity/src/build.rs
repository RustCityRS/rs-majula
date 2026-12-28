use rs_grid::{CoordGrid, ZoneCoordGrid};
use rs_util::{Clock, Nid, Pid};
use std::mem;

/// Maximum number of players supported by the engine.
pub const MAX_PLAYERS: usize = 2048;
/// Maximum number of NPCs supported by the engine.
#[cfg(before_254)]
pub const MAX_NPCS: usize = 8192;
#[cfg(all(since_254, before_530))]
pub const MAX_NPCS: usize = 16384;
/// Rev-530: the npc-info add format carries a 15-bit npc id.
#[cfg(since_530)]
pub const MAX_NPCS: usize = 32768;

/// Number of player skills.
#[cfg(before_530)]
pub const STAT_COUNT: usize = 21;
/// Rev-530: the client keeps 25 skills.
#[cfg(since_530)]
pub const STAT_COUNT: usize = 25;

/// A compact set of entity IDs backed by a bit vector for O(1) membership checks
/// and an ordered ID list for iteration.
#[allow(clippy::len_without_is_empty)]
pub struct IdBitSet<T> {
    bits: Vec<u32>,
    ids: Vec<T>,
}

impl<T: Copy + Eq + Into<usize>> IdBitSet<T> {
    /// Creates a new `IdBitSet` with a bit vector sized for `len` IDs and a pre-allocated
    /// ID list of the given `capacity`.
    #[inline]
    pub fn new(len: usize, capacity: usize) -> Self {
        Self {
            bits: vec![0; len >> 5],
            ids: Vec::with_capacity(capacity),
        }
    }

    #[inline]
    fn bit(id: T) -> (usize, u32) {
        let index: usize = id.into();
        (index >> 5, 1 << (index & 0x1F))
    }

    /// Returns `true` if the given ID is present in the set. O(1) via bit check.
    #[inline]
    pub fn contains(&self, id: T) -> bool {
        let (word, mask) = Self::bit(id);
        self.bits[word] & mask != 0
    }

    /// Inserts an ID into the set if not already present.
    #[inline]
    pub fn insert(&mut self, id: T) {
        let (word, mask) = Self::bit(id);
        if self.bits[word] & mask != 0 {
            return;
        }
        self.bits[word] |= mask;
        self.ids.push(id);
    }

    /// Removes an ID from the set if present.
    #[inline]
    pub fn remove(&mut self, id: T) {
        let (word, mask) = Self::bit(id);
        if self.bits[word] & mask == 0 {
            return;
        }
        self.bits[word] &= !mask;
        if let Some(index) = self.ids.iter().position(|&x| x == id) {
            self.ids.remove(index);
        }
    }

    /// Clears only the bit for an ID without touching the ordered ID list.
    ///
    /// This is an O(1) operation intended for use when the caller has swapped
    /// out the `ids` vec and will reconcile it later via [`retain_bits`](Self::retain_bits).
    #[inline]
    pub fn remove_bit(&mut self, id: T) {
        let (word, mask) = Self::bit(id);
        self.bits[word] &= !mask;
    }

    /// Removes entries from the ordered ID list whose bits have been cleared.
    ///
    /// Call this after one or more [`remove_bit`](Self::remove_bit) calls to
    /// bring the `ids` list back in sync with the bit vector.
    #[inline]
    pub fn retain_bits(&mut self) {
        self.ids.retain(|&id| {
            let (word, mask) = Self::bit(id);
            self.bits[word] & mask != 0
        });
    }

    /// Swaps the internal ordered ID list with the provided vec.
    ///
    /// This is a pointer swap (no copy). Use this to temporarily take ownership
    /// of the ID list for iteration while the set's bit operations remain valid.
    #[inline]
    pub fn swap_ids(&mut self, other: &mut Vec<T>) {
        mem::swap(&mut self.ids, other);
    }

    /// Returns the number of IDs currently in the set.
    #[inline]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Returns a slice of all IDs in insertion order for iteration.
    #[inline]
    pub fn iter(&self) -> &[T] {
        &self.ids
    }

    /// Removes all IDs from the set by zeroing the bit vector and clearing the ID list.
    #[inline]
    pub fn clear(&mut self) {
        self.bits.fill(0);
        self.ids.clear();
    }

    /// The bit vector, one bit per ID in 32-bit words.
    #[inline]
    pub fn words(&self) -> &[u32] {
        &self.bits
    }
}

/// Tracks the player's viewport and the entities/zones visible to them.
///
/// The build area determines which map zones need to be sent to the client, which
/// players and NPCs are in range, and manages dynamic view distance that shrinks
/// when too many players are nearby and grows when player density decreases.
pub struct BuildArea {
    pub loaded_zones: Vec<ZoneCoordGrid>,
    pub active_zones: Vec<ZoneCoordGrid>,
    pub zones_settled: Option<u64>,
    pub mapsquares: Vec<u16>,
    pub origin: CoordGrid,
    #[cfg(since_254)]
    pub loading: bool,
    pub players: IdBitSet<Pid>,
    pub npcs: IdBitSet<Nid>,
    pub appearances: Box<[Clock; MAX_PLAYERS]>,
    pub force_view_distance: bool,
    pub view_distance: u8,
    pub last_resize: u32,
    #[cfg(before_647)]
    pub nearby_players: Vec<Pid>,
    pub nearby_npcs: Vec<Nid>,
    #[cfg(since_647)]
    pub skipped: Box<[u64; MAX_PLAYERS >> 6]>,
    #[cfg(since_647)]
    pub skipping: Box<[u64; MAX_PLAYERS >> 6]>,
    #[cfg(since_647)]
    pub locals: Box<[u64; MAX_PLAYERS >> 6]>,
    #[cfg(since_530)]
    pub rebuild: bool,
    #[cfg(since_530)]
    pub dynamic: bool,
}

impl BuildArea {
    /// Number of ticks between view distance growth attempts.
    pub const INTERVAL: u8 = 10;
    /// Maximum preferred number of tracked players before shrinking view distance.
    pub const PREFERRED_PLAYERS: u8 = 250;
    /// Maximum preferred number of tracked NPCs.
    pub const PREFERRED_NPCS: u8 = 128;
    /// The maximum and default view distance in zones.
    pub const PREFERRED_VIEW_DISTANCE: u8 = 15;

    /// Creates a new `BuildArea` with empty zone lists, default view distance,
    /// and pre-allocated ID sets.
    pub fn new() -> BuildArea {
        BuildArea {
            loaded_zones: Vec::with_capacity(7 * 7),
            active_zones: Vec::with_capacity(7 * 7),
            zones_settled: None,
            mapsquares: Vec::with_capacity(3 * 3),
            origin: CoordGrid::new(0, 0, 0),
            #[cfg(since_254)]
            loading: false,
            players: IdBitSet::new(MAX_PLAYERS, BuildArea::PREFERRED_PLAYERS as usize),
            npcs: IdBitSet::new(MAX_NPCS, BuildArea::PREFERRED_NPCS as usize),
            appearances: Box::new([Clock::ZERO; MAX_PLAYERS]),
            force_view_distance: false,
            view_distance: BuildArea::PREFERRED_VIEW_DISTANCE,
            last_resize: 0,
            #[cfg(before_647)]
            nearby_players: Vec::with_capacity(BuildArea::PREFERRED_PLAYERS as usize),
            nearby_npcs: Vec::with_capacity(BuildArea::PREFERRED_NPCS as usize),
            #[cfg(since_647)]
            skipped: Box::new([0; MAX_PLAYERS >> 6]),
            #[cfg(since_647)]
            skipping: Box::new([0; MAX_PLAYERS >> 6]),
            #[cfg(since_647)]
            locals: Box::new([0; MAX_PLAYERS >> 6]),
            #[cfg(since_530)]
            rebuild: false,
            #[cfg(since_530)]
            dynamic: false,
        }
    }

    /// Rev-647: the state a new client starts from, tracking only itself.
    #[cfg(since_647)]
    pub fn init_nsn_state(&mut self, self_pid: Pid) {
        self.skipping.fill(0);
        self.players.clear();
        self.players.insert(self_pid);
        self.cycle_nsn_flags();
    }

    /// Rev-647: what was skipped this tick is what was skipped last tick next
    /// tick, and the tracked players are the next tick's locals.
    #[cfg(since_647)]
    pub fn cycle_nsn_flags(&mut self) {
        *self.skipped = *self.skipping;
        self.skipping.fill(0);
        let words = self.players.words();
        for (w, local) in self.locals.iter_mut().enumerate() {
            *local =
                (words[w << 1] as u64 | (words[(w << 1) + 1] as u64) << 32) & !((w == 0) as u64);
        }
    }

    /// Rev-647: 18-bit packed region `level << 16 | x/64 << 8 | z/64`.
    #[cfg(since_647)]
    pub fn pack_mapsquare(coord: CoordGrid) -> u32 {
        ((coord.y() as u32) << 16) | ((coord.x() as u32 >> 6) << 8) | (coord.z() as u32 >> 6)
    }

    /// Clears all tracked state in the build area.
    ///
    /// If `reconnecting` is `true`, the clear is skipped entirely so the client retains
    /// its current viewport data across a reconnection.
    pub fn clear(&mut self, reconnecting: bool) {
        if reconnecting {
            return;
        }
        self.loaded_zones.clear();
        self.active_zones.clear();
        self.zones_settled = None;
        self.mapsquares.clear();
        self.players.clear();
        self.npcs.clear();
        self.appearances.fill(Clock::ZERO);
        #[cfg(since_254)]
        {
            self.loading = false;
        }
        #[cfg(since_530)]
        {
            self.rebuild = false;
            self.dynamic = false;
        }
    }

    /// Rebuilds the active zone list centered on the player's current coordinate.
    ///
    /// Computes a 7x7 zone grid centered on the player's zone, clipped to the bounds
    /// of the current build area origin (13x13 zone grid), and populates `active_zones`.
    pub fn rebuild_zones(&mut self, coord: CoordGrid) {
        self.active_zones.clear();
        self.zones_settled = None;

        let center_x = coord.zone_x();
        let center_z = coord.zone_z();

        let origin_x = self.origin.zone_x();
        let origin_z = self.origin.zone_z();

        let left_x = origin_x.saturating_sub(6);
        let right_x = origin_x.saturating_add(6);
        let top_z = origin_z.saturating_add(6);
        let bottom_z = origin_z.saturating_sub(6);

        for x in center_x.saturating_sub(3)..=center_x.saturating_add(3) {
            for z in center_z.saturating_sub(3)..=center_z.saturating_add(3) {
                if x < left_x || x > right_x || z > top_z || z < bottom_z {
                    continue;
                }
                self.active_zones
                    .push(ZoneCoordGrid::new(x << 3, coord.y(), z << 3));
            }
        }
    }

    /// Performs a full build area rebuild centered on the given coordinate.
    ///
    /// Recomputes the mapsquare list for the 13x13 zone grid, sets the build area
    /// origin to the given coordinate, and clears the loaded zone list so all zones
    /// are re-sent to the client.
    pub fn rebuild_normal(&mut self, coord: &CoordGrid) {
        let zone_x = coord.zone_x();
        let zone_z = coord.zone_z();

        self.mapsquares.clear();
        let min_x = zone_x.saturating_sub(6);
        let max_x = zone_x.saturating_add(6);
        let min_z = zone_z.saturating_sub(6);
        let max_z = zone_z.saturating_add(6);

        for x in min_x..=max_x {
            let mx = CoordGrid::mapsquare(x << 3);
            for z in min_z..=max_z {
                let mz = CoordGrid::mapsquare(z << 3);
                let key = (mx << 8) | mz;
                if !self.mapsquares.contains(&key) {
                    self.mapsquares.push(key);
                }
            }
        }

        self.origin = CoordGrid::from(coord.raw());
        #[cfg(since_254)]
        {
            self.loading = true;
        }
        self.loaded_zones.clear();
        self.zones_settled = None;
    }

    /// Returns `true` if the player has moved far enough from the build area origin
    /// to require a full rebuild.
    ///
    /// A rebuild is needed when the player's zone coordinate differs from the origin
    /// by more than 4 zones in either axis, which means they are approaching the edge
    /// of the currently loaded 13x13 zone grid.
    pub fn needs_rebuild(&self, coord: &CoordGrid) -> bool {
        let cx = coord.zone_x() as i32;
        let cz = coord.zone_z() as i32;
        let ox = self.origin.zone_x() as i32;
        let oz = self.origin.zone_z() as i32;
        (cx - ox).abs() > 4 || (cz - oz).abs() > 4
    }

    /// Dynamically adjusts the view distance based on nearby player density.
    ///
    /// If `force_view_distance` is set, does nothing. Otherwise:
    /// - If there are >= `PREFERRED_PLAYERS` tracked, shrinks `view_distance` by 1
    ///   (minimum 1) and resets the resize counter.
    /// - Otherwise, increments the resize counter and grows `view_distance` by 1
    ///   (up to `PREFERRED_VIEW_DISTANCE`) every `INTERVAL` ticks.
    #[inline]
    pub fn resize(&mut self) {
        if self.force_view_distance {
            return;
        }

        if self.players.len() >= BuildArea::PREFERRED_PLAYERS as usize {
            if self.view_distance > 1 {
                self.view_distance -= 1;
            }
            self.last_resize = 0;
            return;
        }

        self.last_resize += 1;
        if self.last_resize >= BuildArea::INTERVAL as u32 {
            if self.view_distance < BuildArea::PREFERRED_VIEW_DISTANCE {
                self.view_distance += 1;
            } else {
                self.last_resize = 0;
            }
        }
    }

    /// Returns `true` if the stored appearance clock for the given player matches
    /// the provided clock, meaning the client already has the latest appearance data.
    #[inline]
    pub const fn has_appearance(&self, pid: Pid, clock: Clock) -> bool {
        unsafe { (*self.appearances.as_ptr().add(pid.index())).raw() == clock.raw() }
    }

    /// Saves the appearance version clock for the given player, indicating the client
    /// now has up-to-date appearance data for that player.
    #[inline]
    pub fn save_appearance(&mut self, pid: Pid, clock: Clock) {
        unsafe { *self.appearances.as_mut_ptr().add(pid.index()) = clock }
    }

    /// Forgets the appearances of the players not tracked now, so each is
    /// sent again when it comes back into view.
    pub fn forget_untracked_appearances(&mut self) {
        let kept: Vec<(Pid, Clock)> = self
            .players
            .iter()
            .iter()
            .map(|&pid| (pid, self.appearances[pid.index()]))
            .collect();
        self.appearances.fill(Clock::ZERO);
        for (pid, clock) in kept {
            self.appearances[pid.index()] = clock;
        }
    }
}
