use crate::zone_event::ZoneEvent;
use crate::zone_event_type::ZoneEventType;
use crate::zone_message::ZoneMessage;
use rs_entity::{EntityLifeTime, Loc, Obj};
use rs_grid::ZoneCoordGrid;
use rs_io::Packet;
use rs_pack::types::LocLayer;
use rs_protocol::network::game::server::loc_add_change::LocAddChange;
use rs_protocol::network::game::server::loc_anim::LocAnim;
#[cfg(since_647)]
use rs_protocol::network::game::server::loc_customise::LocCustomise;
use rs_protocol::network::game::server::loc_del::LocDel;
#[cfg(since_647)]
use rs_protocol::network::game::server::loc_prefetch::LocPrefetch;
use rs_protocol::network::game::server::obj_add::ObjAdd;
use rs_protocol::network::game::server::obj_del::ObjDel;
use rs_protocol::network::game::server::obj_reveal::ObjReveal;
use rs_util::{Clock, LocSerial, Nid, ObjSerial, Pid};
use rs_ver::TypeId;
use rustc_hash::FxHashMap;
use std::mem;

/// An 8x8 tile region that manages all entities and events within its bounds.
///
/// Each `Zone` tracks the players, NPCs, locs (map objects/scenery), and objs
/// (ground items) occupying its 8x8 tile area. It also maintains a queue of
/// [`ZoneEvent`]s representing state changes that must be communicated to
/// observing clients.
///
/// # Event model
///
/// When entities are added, removed, or modified, the zone queues events that
/// are consumed during the zone output phase of each engine tick. Events are
/// categorized as:
///
/// - **Enclosed** -- broadcast to all players observing the zone.
/// - **Follows** -- sent only to a specific player (e.g., privately visible objs).
///
/// Enclosed events are batched into a shared byte buffer via [`compute_shared`](Self::compute_shared)
/// for efficient delivery.
///
/// # Lifecycle
///
/// Entities with [`EntityLifeTime::Despawn`] are removed from storage when deleted.
/// Entities with [`EntityLifeTime::Respawn`] remain in storage but become invisible
/// until their respawn clock expires.
#[derive(Debug)]
pub struct Zone {
    pub coord: ZoneCoordGrid,
    pub players: Vec<Pid>,
    pub npcs: Vec<Nid>,
    pub locs: Vec<Loc>,
    pub objs: Vec<Obj>,
    receivers: FxHashMap<u64, u64>,
    dropped_for: FxHashMap<u64, u64>,
    #[cfg(since_530)]
    vars: FxHashMap<u64, i32>,
    #[cfg(since_647)]
    customisations: Vec<(u64, LocCustomise)>,
    events: Vec<ZoneEvent>,
    shared: Vec<u8>,
    next_obj_serial: ObjSerial,
    next_loc_serial: LocSerial,
}

impl Zone {
    /// Maximum number of objs (respawn + despawn) retained in a zone. Once this
    /// total is reached, the next add evicts the oldest *despawn* obj to make room;
    /// respawn (static) objs count toward the total but are never evicted.
    /// `((8 * 8(<<3)) << 1) - 1 = 127`.
    pub const MAX_OBJS: usize = ((8 << 3) << 1) - 1;

    /// Maximum number of locs (respawn + despawn) retained in a zone. Once this
    /// total is reached, the next add evicts the oldest *despawn* loc to make room;
    /// respawn (static) locs count toward the total but are never evicted.
    /// `((8 * 8(<<3)) << 2) - 1 = 255`.
    pub const MAX_LOCS: usize = ((8 << 3) << 2) - 1;

    /// Creates a new, empty zone at the given coordinate.
    ///
    /// # Arguments
    ///
    /// * `coord` -- The zone's position in the zone grid.
    ///
    /// # Returns
    ///
    /// A `Zone` with empty entity lists and no queued events.
    ///
    /// **Called by:** [`ZoneMap::zone_mut`](crate::zone_map::ZoneMap::zone_mut) when
    /// lazily creating zones on first access.
    #[inline]
    pub fn new(coord: ZoneCoordGrid) -> Self {
        Self {
            coord,
            players: Vec::new(),
            npcs: Vec::new(),
            locs: Vec::new(),
            objs: Vec::new(),
            receivers: FxHashMap::default(),
            dropped_for: FxHashMap::default(),
            #[cfg(since_530)]
            vars: FxHashMap::default(),
            #[cfg(since_647)]
            customisations: Vec::new(),
            events: Vec::new(),
            shared: Vec::new(),
            next_obj_serial: ObjSerial::FIRST,
            next_loc_serial: LocSerial::FIRST,
        }
    }

    /// Registers a player as present in this zone.
    ///
    /// No-op if the player is already registered. Uses a linear search since
    /// the player count per zone is expected to be small.
    ///
    /// # Arguments
    ///
    /// * `player` -- The player's PID (player index).
    ///
    /// # Side Effects
    ///
    /// Appends `player` to `self.players` if not already present.
    ///
    /// **Called by:** `ActivePlayer::update_zones` when a player enters a zone.
    #[inline]
    pub fn add_player(&mut self, player: Pid) {
        if !self.players.contains(&player) {
            self.players.push(player);
        }
    }

    /// Unregisters a player from this zone.
    ///
    /// Uses `swap_remove` for O(1) removal. No-op if the player is not present.
    ///
    /// # Arguments
    ///
    /// * `player` -- The player's PID to remove.
    ///
    /// # Side Effects
    ///
    /// Removes `player` from `self.players` via swap-remove (order is not preserved).
    ///
    /// **Called by:** `ActivePlayer::update_zones` when a player leaves a zone.
    #[inline]
    pub fn remove_player(&mut self, player: Pid) {
        if let Some(i) = self.players.iter().position(|&p| p == player) {
            self.players.swap_remove(i);
        }
    }

    /// Registers an NPC as present in this zone.
    ///
    /// No-op if the NPC is already registered.
    ///
    /// # Arguments
    ///
    /// * `npc` -- The NPC's index.
    ///
    /// # Side Effects
    ///
    /// Appends `npc` to `self.npcs` if not already present.
    ///
    /// **Called by:** `Engine` methods when an NPC enters this zone.
    #[inline]
    pub fn add_npc(&mut self, npc: Nid) {
        if !self.npcs.contains(&npc) {
            self.npcs.push(npc);
        }
    }

    /// Unregisters an NPC from this zone.
    ///
    /// Uses `swap_remove` for O(1) removal. No-op if the NPC is not present.
    ///
    /// # Arguments
    ///
    /// * `npc` -- The NPC's index to remove.
    ///
    /// # Side Effects
    ///
    /// Removes `npc` from `self.npcs` via swap-remove.
    ///
    /// **Called by:** `Engine` methods when an NPC leaves this zone.
    #[inline]
    pub fn remove_npc(&mut self, npc: Nid) {
        if let Some(i) = self.npcs.iter().position(|&n| n == npc) {
            self.npcs.swap_remove(i);
        }
    }

    /// Adds a static (map-defined) loc to this zone during world loading.
    ///
    /// Static locs are loaded from the game cache at startup. Unlike dynamic locs
    /// added via [`add_loc`](Self::add_loc), no zone event is queued because
    /// players receive static locs through the map loading protocol.
    ///
    /// # Arguments
    ///
    /// * `loc` -- The loc to add.
    ///
    /// # Side Effects
    ///
    /// Gives the loc a serial, which it keeps for good, and appends it to
    /// `self.locs`.
    ///
    /// **Called by:** `GameMap::load` during server startup.
    #[inline]
    pub fn add_static_loc(&mut self, mut loc: Loc) {
        loc.set_serial(self.take_loc_serial());
        self.locs.push(loc);
    }

    /// Adds a static (map-defined) obj to this zone during world loading.
    ///
    /// Static objs are loaded from the game cache at startup. Unlike dynamic objs
    /// added via [`add_obj`](Self::add_obj), no zone event is queued because
    /// players receive static objs through the zone rebuild protocol.
    ///
    /// # Arguments
    ///
    /// * `obj` -- The obj to add.
    ///
    /// # Side Effects
    ///
    /// Gives the obj a serial (so its [`oid`](Obj::oid) is zone-unique) and
    /// appends it to `self.objs`.
    ///
    /// **Called by:** `GameMap::load` during server startup.
    #[inline]
    pub fn add_static_obj(&mut self, mut obj: Obj) {
        obj.set_serial(self.next_obj_serial());
        self.objs.push(obj);
    }

    /// Hands out the next obj [`ObjSerial`].
    fn next_obj_serial(&mut self) -> ObjSerial {
        let serial = self.next_obj_serial;
        self.next_obj_serial = serial.next();
        serial
    }

    /// Hands out the next loc [`LocSerial`].
    fn take_loc_serial(&mut self) -> LocSerial {
        let serial = self.next_loc_serial;
        self.next_loc_serial = serial.next();
        serial
    }

    // ---- zone events ----

    /// Appends a zone event to the pending event queue.
    ///
    /// Events remain in the queue until the next call to [`reset`](Self::reset),
    /// which occurs at the start of each engine tick. Enclosed events are
    /// serialized into a shared buffer via [`compute_shared`](Self::compute_shared).
    ///
    /// # Arguments
    ///
    /// * `id` -- Optional entity identifier (oid or lid) used for event cancellation
    ///   via [`clear_queued_events`](Self::clear_queued_events). `None` for non-entity
    ///   events like map animations.
    /// * `event_type` -- Whether this event is broadcast (`Enclosed`) or targeted (`Follows`).
    /// * `receiver37` -- The target player UID (lower 37 bits) for `Follows` events,
    ///   or `None` for `Enclosed` events.
    /// * `message` -- The protocol message payload.
    ///
    /// # Side Effects
    ///
    /// Pushes a new [`ZoneEvent`] onto `self.events`.
    ///
    /// **Called by:** `add_loc`, `change_loc`, `remove_loc`, `respawn_loc`, `anim_loc`,
    /// `merge_loc`, `customise_loc`, `add_obj`, `reveal_obj`, `remove_obj_at`, `respawn_obj`,
    /// `anim_map`, `map_proj_anim`.
    pub fn queue_event(
        &mut self,
        id: Option<u64>,
        event_type: ZoneEventType,
        receiver37: Option<u64>,
        message: ZoneMessage,
    ) {
        self.events.push(ZoneEvent {
            event_type,
            receiver37,
            message,
            id,
        });
    }

    /// Removes all queued events matching the given entity identifier.
    ///
    /// Used to cancel stale events when an entity is removed or replaced before
    /// the events have been dispatched. For example, when a loc is removed, any
    /// previously queued `LocAddChange` event for that loc is cancelled.
    ///
    /// # Arguments
    ///
    /// * `id` -- The entity identifier (oid or lid) whose events should be removed.
    ///
    /// # Side Effects
    ///
    /// Retains only events whose `id` does not match `Some(id)`.
    ///
    /// **Called by:** `remove_loc`, `reveal_obj`, `remove_obj_at`.
    pub fn clear_queued_events(&mut self, id: u64) {
        self.events.retain(|e| e.id != Some(id));
    }

    /// Pre-serializes all enclosed events into a shared byte buffer.
    ///
    /// Iterates over all queued events with type [`ZoneEventType::Enclosed`],
    /// encodes each into a contiguous byte buffer, and stores the result in
    /// `self.shared`. This buffer can then be sent to every player observing
    /// the zone without re-serializing per player.
    ///
    /// If there are no enclosed events, `self.shared` is left empty.
    ///
    /// # Side Effects
    ///
    /// Fills `self.shared` with the serialized enclosed-event bytes (reusing its
    /// allocation from previous ticks), or empties it if there are none.
    ///
    /// **Called by:** `Engine::compute_zone_shared` during the zone phase.
    ///
    /// **Calls:** [`ZoneMessage::sizeof_zone`], [`ZoneMessage::encode_zone`].
    pub fn compute_shared(&mut self) {
        let len: usize = self
            .events
            .iter()
            .filter(|e| e.event_type == ZoneEventType::Enclosed)
            .map(|e| e.message.sizeof_zone())
            .sum();

        if len == 0 {
            self.shared.clear();
            return;
        }

        let mut buf = mem::take(&mut self.shared);
        buf.resize(len, 0);
        let mut packet = Packet::from(buf);
        for event in &self.events {
            if event.event_type != ZoneEventType::Enclosed {
                continue;
            }
            event.message.encode_zone(&mut packet);
        }
        self.shared = packet.data;
    }

    /// Returns the pre-serialized enclosed event bytes, if any were computed.
    ///
    /// # Returns
    ///
    /// `Some(&[u8])` containing the serialized enclosed events, or `None` if
    /// [`compute_shared`](Self::compute_shared) was not called or there were no
    /// enclosed events.
    ///
    /// **Called by:** `ActivePlayer::update_zones` to append shared zone data
    /// to each observing player's output buffer.
    pub fn shared_bytes(&self) -> Option<&[u8]> {
        if self.shared.is_empty() {
            None
        } else {
            Some(&self.shared)
        }
    }

    /// Returns `true` if this zone has any pending follows (player-targeted) events.
    ///
    /// Used as a fast check to skip per-player event filtering when there are
    /// no follows events.
    ///
    /// **Called by:** `ActivePlayer::update_zones` to decide whether to iterate
    /// follows events for each player.
    pub fn has_follows_events(&self) -> bool {
        self.events
            .iter()
            .any(|e| e.event_type == ZoneEventType::Follows)
    }

    /// Returns an iterator over all pending follows (player-targeted) events.
    ///
    /// # Returns
    ///
    /// An iterator yielding references to [`ZoneEvent`]s with type
    /// [`ZoneEventType::Follows`].
    ///
    /// **Called by:** [`visible_follows_events`](Self::visible_follows_events).
    pub fn follows_events(&self) -> impl Iterator<Item = &ZoneEvent> {
        self.events
            .iter()
            .filter(|e| e.event_type == ZoneEventType::Follows)
    }

    /// Returns an iterator over all pending enclosed (broadcast) events.
    ///
    /// # Returns
    ///
    /// An iterator yielding references to [`ZoneEvent`]s with type
    /// [`ZoneEventType::Enclosed`].
    pub fn enclosed_events(&self) -> impl Iterator<Item = &ZoneEvent> {
        self.events
            .iter()
            .filter(|e| e.event_type == ZoneEventType::Enclosed)
    }

    /// Returns `true` if this zone has any pending events of any type.
    ///
    /// Used as a fast check to determine whether the zone needs processing
    /// during the zone output phase.
    pub fn has_events(&self) -> bool {
        !self.events.is_empty()
    }

    // ---- zone output ----

    /// Returns an iterator over all objs in this zone that are visible to a given player.
    ///
    /// Visibility is determined by two criteria:
    /// 1. The obj must be visible at the given clock (i.e., not expired for despawn objs,
    ///    or past its respawn time for respawn objs).
    /// 2. The obj must either have no receiver (visible to all) or its receiver must
    ///    match `user37` (privately visible to that player only).
    ///
    /// # Arguments
    ///
    /// * `user37` -- The lower-37-bit UID of the player requesting visibility.
    /// * `clock` -- The current engine tick clock for expiry checks.
    ///
    /// # Returns
    ///
    /// An iterator over visible [`Obj`] references.
    ///
    /// **Called by:** `ActivePlayer::update_zones` to send ground item data when
    /// a player enters a new zone.
    pub fn visible_objs(&self, user37: u64, clock: Clock) -> impl Iterator<Item = &Obj> {
        let receivers = &self.receivers;
        self.objs
            .iter()
            .filter(move |obj| obj.visible(clock) && matches_receiver(receivers, obj, Some(user37)))
    }

    /// Returns an iterator over follows event messages visible to a given player.
    ///
    /// Filters follows events to include only those that either have no receiver
    /// (visible to all) or match the given `user37`.
    ///
    /// # Arguments
    ///
    /// * `user37` -- The lower-37-bit UID of the player requesting events.
    ///
    /// # Returns
    ///
    /// An iterator over [`ZoneMessage`] references for matching follows events.
    ///
    /// **Called by:** `ActivePlayer::update_zones` to send player-specific zone
    /// updates (e.g., privately visible obj adds/deletes).
    ///
    /// **Calls:** [`follows_events`](Self::follows_events).
    pub fn visible_follows_events(&self, user37: u64) -> impl Iterator<Item = &ZoneMessage> {
        self.follows_events()
            .filter(move |e| e.receiver37.is_none_or(|r| r == user37))
            .map(|e| &e.message)
    }

    /// Clears all queued events and the shared byte buffer for the next tick.
    ///
    /// Called at the start of each engine tick after events from the previous
    /// tick have been dispatched to all observing players.
    ///
    /// # Side Effects
    ///
    /// - Clears `self.shared` (retaining its allocation for reuse).
    /// - Clears `self.events`.
    ///
    /// **Called by:** The engine's tick reset phase.
    pub fn reset(&mut self) {
        self.shared.clear();
        self.events.clear();
    }

    // ---- loc management ----

    /// Dynamically adds a loc to this zone and queues an enclosed `LocAddChange` event.
    ///
    /// The loc is reverted to its base state, shown, and its clock is cleared before
    /// insertion. Only locs with [`EntityLifeTime::Despawn`] are stored in `self.locs`,
    /// each with a new serial; respawn locs are assumed to already exist in storage
    /// (as static locs loaded from the map).
    ///
    /// If the zone already holds [`Self::MAX_LOCS`] locs in total (respawn +
    /// despawn), the oldest despawn loc is evicted first (see
    /// [`make_room_for_loc`](Self::make_room_for_loc)) and returned, so the caller
    /// can drop its collision -- which is owned by the engine, not the zone.
    ///
    /// # Arguments
    ///
    /// * `loc` -- The loc to add.
    ///
    /// # Returns
    ///
    /// The evicted despawn loc when the zone was at the loc cap, otherwise `None`.
    ///
    /// # Side Effects
    ///
    /// - Calls `loc.revert()` and clears `loc.last_clock`.
    /// - Evicts the oldest despawn loc (queuing its `LocDel`) if at [`Self::MAX_LOCS`].
    /// - Pushes the loc to `self.locs` if it has `Despawn` lifetime.
    /// - Queues an enclosed `LocAddChange` event.
    ///
    /// **Called by:** `Engine` methods when scripts or game logic place a loc.
    ///
    /// **Calls:** [`make_room_for_loc`](Self::make_room_for_loc),
    /// [`queue_event`](Self::queue_event).
    pub fn add_loc(&mut self, mut loc: Loc) -> Option<Loc> {
        loc.revert();
        loc.set_visible(true);
        loc.set_last_clock(Clock::MAX);
        let mut evicted = None;
        if loc.lifetime() == EntityLifeTime::Despawn {
            evicted = self.make_room_for_loc();
            loc.set_serial(self.take_loc_serial());
            self.locs.push(loc);
        }
        self.queue_event(
            Some(loc.lid()),
            ZoneEventType::Enclosed,
            None,
            loc_add_change_msg(&loc),
        );
        evicted
    }

    /// Evicts the oldest despawn loc when the zone is at the loc cap.
    ///
    /// The cap counts *all* locs (respawn + despawn). Once the zone holds
    /// [`Self::MAX_LOCS`] locs in total, the first (oldest) *despawn* loc is removed
    /// via [`remove_loc`](Self::remove_loc) -- which queues a `LocDel` so clients
    /// drop it -- and returned so the caller can clear its collision. Static
    /// (respawn) locs count toward the cap but are never evicted, so a zone
    /// saturated with respawn locs may exceed the cap. Returns `None` when there is
    /// still room or no despawn loc is available to evict.
    fn make_room_for_loc(&mut self) -> Option<Loc> {
        if self.locs.len() < Self::MAX_LOCS {
            return None;
        }
        let idx = self
            .locs
            .iter()
            .position(|l| l.lifetime() == EntityLifeTime::Despawn)?;
        let evicted = self.locs[idx];
        self.remove_loc(idx);
        Some(evicted)
    }

    /// Notifies clients that a loc at the given index has changed its type/shape/angle.
    ///
    /// The loc is shown (a change brings a removed map loc back, as in the
    /// reference engine), its `last_clock` is cleared and an enclosed
    /// `LocAddChange` event is queued with the loc's current (changed) state. The
    /// caller is responsible for having already called `loc.change(...)` on the loc
    /// before invoking this.
    ///
    /// # Arguments
    ///
    /// * `idx` -- The index into `self.locs` of the loc that changed.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds for `self.locs`.
    ///
    /// # Side Effects
    ///
    /// - Shows `self.locs[idx]` and clears its `last_clock`.
    /// - Queues an enclosed `LocAddChange` event.
    ///
    /// **Called by:** `Engine` methods when scripts change a loc's type.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    pub fn change_loc(&mut self, idx: usize) {
        let loc = &mut self.locs[idx];
        loc.set_visible(true);
        loc.set_last_clock(Clock::MAX);
        let lid = loc.lid();
        let message = loc_add_change_msg(loc);
        self.events
            .retain(|e| e.id != Some(lid) || !matches!(e.message, ZoneMessage::LocAddChange(_)));
        self.queue_event(Some(lid), ZoneEventType::Enclosed, None, message);
        #[cfg(since_647)]
        self.uncustomise_loc(lid);
    }

    /// Removes a loc from this zone and queues an enclosed `LocDel` event.
    ///
    /// behavior depends on the loc's lifetime:
    /// - [`EntityLifeTime::Despawn`]: The loc is removed from `self.locs` with an
    ///   order-preserving remove, so the remaining locs keep their relative order
    ///   (a zone reload re-sends locs in their original add order).
    /// - [`EntityLifeTime::Respawn`]: The loc remains in storage, hidden until it
    ///   respawns. It keeps its current type (as in the reference engine) until
    ///   [`respawn_loc`](Self::respawn_loc) reverts it.
    ///
    /// Any previously queued events for this loc are cancelled before the
    /// delete event is queued.
    ///
    /// # Arguments
    ///
    /// * `idx` -- The index into `self.locs` of the loc to remove.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds for `self.locs`.
    ///
    /// # Side Effects
    ///
    /// - Cancels prior events via [`clear_queued_events`](Self::clear_queued_events).
    /// - Removes or hides the loc depending on its lifetime.
    /// - Queues an enclosed `LocDel` event.
    ///
    /// **Called by:** `Engine::remove_loc`, zone phase `LocDelete` processing.
    ///
    /// **Calls:** [`clear_queued_events`](Self::clear_queued_events),
    /// [`queue_event`](Self::queue_event).
    pub fn remove_loc(&mut self, idx: usize) {
        let loc = &self.locs[idx];
        let coord = loc.packed_zone_coord();
        let lid = loc.lid();
        let shape_angle = loc.packed_shape_angle();
        let lifetime = loc.lifetime();
        self.clear_queued_events(lid);
        if lifetime == EntityLifeTime::Despawn {
            self.locs.remove(idx);
        } else {
            self.locs[idx].set_visible(false);
        }
        self.queue_event(
            Some(lid),
            ZoneEventType::Enclosed,
            None,
            ZoneMessage::LocDel(LocDel { coord, shape_angle }),
        );
        #[cfg(since_647)]
        self.uncustomise_loc(lid);
    }

    /// Finds the index of a visible loc at the given position with the given type id.
    ///
    /// Searches `self.locs` for a loc matching the exact x/z coordinates and type
    /// id that is currently visible (active).
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate to match.
    /// * `z` -- The absolute z coordinate to match.
    /// * `id` -- The loc type id to match.
    ///
    /// # Returns
    ///
    /// `Some(index)` if a matching visible loc is found, `None` otherwise.
    ///
    /// **Called by:** `Engine` methods for loc lookup, zone phase processing,
    /// op handlers (`oploc`).
    pub fn get_loc(&self, x: u16, z: u16, id: TypeId) -> Option<usize> {
        self.locs
            .iter()
            .position(|loc| loc.is_at(x, z) && loc.id() == id && loc.visible())
    }

    /// Finds the index of a visible loc at the given position on the given layer.
    ///
    /// Searches `self.locs` for a loc matching the exact x/z coordinates and
    /// [`LocLayer`] that is currently visible.
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate to match.
    /// * `z` -- The absolute z coordinate to match.
    /// * `layer` -- The loc layer to match (e.g., Ground, WallDecor).
    ///
    /// # Returns
    ///
    /// `Some(index)` if a matching visible loc is found, `None` otherwise.
    ///
    /// **Called by:** `Engine` shared phase for loc collision checks.
    pub fn get_loc_by_layer(&self, x: u16, z: u16, layer: LocLayer) -> Option<usize> {
        self.locs
            .iter()
            .position(|loc| loc.is_at(x, z) && loc.layer() == layer && loc.visible())
    }

    /// Finds the index of the exact loc with `serial` at the given position and
    /// layer, shown or not: a removed map loc is still found until it respawns,
    /// a loc a script added is not once it is gone.
    ///
    /// **Called by:** `Engine` loc ops and interaction validation, which follow
    /// one loc by the serial its reference holds.
    pub fn loc_index(&self, x: u16, z: u16, layer: LocLayer, serial: LocSerial) -> Option<usize> {
        self.locs
            .iter()
            .position(|loc| loc.serial() == serial && loc.is_at(x, z) && loc.layer() == layer)
    }

    /// Respawns a previously removed loc, restoring it to its base state.
    ///
    /// Reverts the loc to its original type/shape/angle, shows it, clears its
    /// clock, and queues an enclosed `LocAddChange` event to notify clients.
    ///
    /// # Arguments
    ///
    /// * `idx` -- The index into `self.locs` of the loc to respawn.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds for `self.locs`.
    ///
    /// # Side Effects
    ///
    /// - Calls `revert()` on the loc, shows it and clears `last_clock`.
    /// - Queues an enclosed `LocAddChange` event.
    ///
    /// **Called by:** Zone phase `LocDelete` processing when a respawn timer expires.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    pub fn respawn_loc(&mut self, idx: usize) {
        let loc = &mut self.locs[idx];
        loc.revert();
        loc.set_visible(true);
        loc.set_last_clock(Clock::MAX);
        let lid = loc.lid();
        let message = loc_add_change_msg(loc);
        self.queue_event(Some(lid), ZoneEventType::Enclosed, None, message);
        #[cfg(since_647)]
        self.uncustomise_loc(lid);
    }

    /// Plays an animation sequence on a loc and queues an enclosed `LocAnim` event.
    ///
    /// # Arguments
    ///
    /// * `idx` -- The index into `self.locs` of the loc to animate.
    /// * `seq` -- The animation sequence id to play.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds for `self.locs`.
    ///
    /// # Side Effects
    ///
    /// Queues an enclosed `LocAnim` event.
    ///
    /// **Called by:** `Engine` methods when scripts trigger a loc animation.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    pub fn anim_loc(&mut self, idx: usize, seq: TypeId) {
        let loc = &self.locs[idx];
        self.queue_event(
            Some(loc.lid()),
            ZoneEventType::Enclosed,
            None,
            ZoneMessage::LocAnim(LocAnim {
                coord: loc.packed_zone_coord(),
                shape_angle: loc.packed_shape_angle(),
                seq,
            }),
        );
    }

    /// Queues a pre-built zone message for a loc merge operation.
    ///
    /// Loc merges are used for multi-tile locs that affect rendering across
    /// zone boundaries. The caller constructs the [`ZoneMessage::LocMerge`]
    /// payload externally.
    ///
    /// # Arguments
    ///
    /// * `idx` -- The index into `self.locs` of the loc being merged.
    /// * `message` -- The pre-built `LocMerge` zone message.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds for `self.locs`.
    ///
    /// # Side Effects
    ///
    /// Queues an enclosed event with the provided message.
    ///
    /// **Called by:** `Engine` methods for loc merge operations.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    #[cfg(before_647)]
    pub fn merge_loc(&mut self, idx: usize, message: ZoneMessage) {
        let loc = &self.locs[idx];
        self.queue_event(Some(loc.lid()), ZoneEventType::Enclosed, None, message);
    }

    /// Queues `customise` for loc `idx` and keeps it for players who load the
    /// zone later, replacing one queued this tick. A customisation with no
    /// lists resets the loc, if it was customised.
    ///
    /// **Called by:** `Engine::loc_customise`.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    #[cfg(since_647)]
    pub fn customise_loc(&mut self, idx: usize, customise: LocCustomise) {
        if customise.models.is_none() && customise.recol.is_none() && customise.retex.is_none() {
            self.uncustomise_loc(self.locs[idx].lid());
            return;
        }
        let lid = self.locs[idx].lid();
        self.events
            .retain(|e| e.id != Some(lid) || !matches!(e.message, ZoneMessage::LocCustomise(_)));
        match self.customisations.iter_mut().find(|(id, _)| *id == lid) {
            Some((_, stored)) => *stored = customise.clone(),
            None => self.customisations.push((lid, customise.clone())),
        }
        self.queue_event(
            Some(lid),
            ZoneEventType::Enclosed,
            None,
            ZoneMessage::LocCustomise(customise),
        );
    }

    /// Resets the customisation on `lid`'s tile and layer, if it has one. The
    /// client keeps a customisation on the tile, not the loc, so a loc that
    /// changes, goes or comes back must drop it.
    #[cfg(since_647)]
    fn uncustomise_loc(&mut self, lid: u64) {
        self.events
            .retain(|e| e.id != Some(lid) || !matches!(e.message, ZoneMessage::LocCustomise(_)));
        if let Some(pos) = self.customisations.iter().position(|(id, _)| *id == lid) {
            let (_, customise) = self.customisations.swap_remove(pos);
            let reset = LocCustomise {
                models: None,
                recol: None,
                retex: None,
                ..customise
            };
            self.queue_event(
                Some(lid),
                ZoneEventType::Enclosed,
                None,
                ZoneMessage::LocCustomise(reset),
            );
        }
    }

    /// The customisations a player loading this zone needs, after its locs.
    #[cfg(since_647)]
    pub fn loc_customisations(&self) -> impl Iterator<Item = &LocCustomise> {
        self.customisations.iter().map(|(_, customise)| customise)
    }

    /// Queues an enclosed `LocPrefetch` of loc type `id`'s models for `shape`,
    /// unless one for the same type and shape is already queued this tick.
    ///
    /// **Called by:** `Engine::loc_prefetchall`.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    #[cfg(since_647)]
    pub fn prefetch_loc(&mut self, id: TypeId, shape: u8) {
        let queued = self.events.iter().any(
            |e| matches!(&e.message, ZoneMessage::LocPrefetch(m) if m.id == id && m.shape == shape),
        );
        if !queued {
            let message = ZoneMessage::LocPrefetch(LocPrefetch { id, shape });
            self.queue_event(None, ZoneEventType::Enclosed, None, message);
        }
    }

    // ---- obj management ----

    /// Adds an obj (ground item) to this zone and queues an `ObjAdd` event.
    ///
    /// Only objs with [`EntityLifeTime::Despawn`] are stored in `self.objs`.
    /// Respawn objs are assumed to already exist in storage.
    ///
    /// The event type depends on whether the obj has a receiver:
    /// - No receiver (`None`): queues an `Enclosed` event visible to all.
    /// - With receiver (`Some`): queues a `Follows` event visible only to the receiver.
    ///
    /// # Arguments
    ///
    /// * `obj` -- The obj to add. Consumed by this method.
    /// * `receiver37` -- The player UID (lower 37 bits) who should see the obj
    ///   privately, or `None` for a publicly visible obj.
    ///
    /// If the zone already holds [`Self::MAX_OBJS`] objs in total (respawn +
    /// despawn), the oldest despawn obj is evicted first (see
    /// [`make_room_for_obj`](Self::make_room_for_obj)). Unlike locs, objs carry no
    /// collision, so eviction is fully handled here.
    ///
    /// The obj is then given a serial, so its [`oid`](Obj::oid) is unique within
    /// the zone before the `ObjAdd` event is queued.
    ///
    /// # Side Effects
    ///
    /// - Evicts the oldest despawn obj (queuing its `ObjDel`) if at [`Self::MAX_OBJS`].
    /// - Gives the obj a zone-unique serial.
    /// - Pushes the obj to `self.objs` if it has `Despawn` lifetime.
    /// - Queues an `ObjAdd` event (enclosed or follows depending on receiver).
    ///
    /// # Returns
    ///
    /// The serial the obj was given, or [`ObjSerial::NONE`] for a respawn obj,
    /// which isn't kept.
    ///
    /// **Called by:** `Engine::add_obj` when scripts or game logic drop a ground item.
    ///
    /// **Calls:** [`make_room_for_obj`](Self::make_room_for_obj),
    /// [`queue_event`](Self::queue_event).
    pub fn add_obj(&mut self, mut obj: Obj, receiver37: Option<u64>) -> ObjSerial {
        let despawn = obj.lifetime() == EntityLifeTime::Despawn;
        if despawn {
            self.make_room_for_obj();
        }
        let serial = if despawn {
            self.next_obj_serial()
        } else {
            ObjSerial::NONE
        };
        obj.set_serial(serial);
        let oid = obj.oid();
        let message = ZoneMessage::ObjAdd(ObjAdd {
            coord: obj.packed_zone_coord(),
            id: obj.id(),
            count: clamp_count(obj.count()),
        });
        if despawn {
            if let Some(r) = receiver37 {
                obj.set_has_receiver(true);
                self.receivers.insert(oid, r);
            }
            self.objs.push(obj);
        }
        let (event_type, event_receiver) = if receiver37.is_none() {
            (ZoneEventType::Enclosed, None)
        } else {
            (ZoneEventType::Follows, receiver37)
        };
        self.queue_event(Some(oid), event_type, event_receiver, message);
        serial
    }

    /// Evicts the oldest despawn obj when the zone is at the obj cap.
    ///
    /// The cap counts *all* objs (respawn + despawn). Once the zone holds
    /// [`Self::MAX_OBJS`] objs in total, the first (oldest) *despawn* obj is removed
    /// via [`remove_obj_at`](Self::remove_obj_at), which queues an `ObjDel` so
    /// clients drop it. Static (respawn) objs count toward the cap but are never
    /// evicted, so a zone saturated with respawn objs may exceed the cap. No-op
    /// while there is still room.
    fn make_room_for_obj(&mut self) {
        if self.objs.len() < Self::MAX_OBJS {
            return;
        }
        if let Some(idx) = self
            .objs
            .iter()
            .position(|o| o.lifetime() == EntityLifeTime::Despawn)
        {
            self.remove_obj_at(idx, None);
        }
    }

    /// Finds the index of an obj matching exact coordinates, type id, and receiver.
    ///
    /// Unlike [`get_obj`](Self::get_obj), this requires an exact receiver match
    /// rather than falling back to public objs.
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate to match.
    /// * `z` -- The absolute z coordinate to match.
    /// * `id` -- The obj type id to match.
    /// * `receiver37` -- The exact receiver UID to match.
    ///
    /// # Returns
    ///
    /// `Some(index)` if a matching obj is found, `None` otherwise.
    ///
    /// **Called by:** `Engine` methods when checking for existing receiver-specific
    /// objs before merging or stacking.
    pub fn get_obj_of_receiver(
        &self,
        x: u16,
        z: u16,
        id: TypeId,
        receiver37: u64,
    ) -> Option<usize> {
        let receivers = &self.receivers;
        self.objs.iter().position(|obj| {
            obj.is_valid() && obj.is_at(x, z) && obj.id() == id && owns(receivers, obj, receiver37)
        })
    }

    /// Finds the index of the first [valid](Obj::is_valid) obj matching
    /// coordinates, type id, and optional receiver.
    ///
    /// A respawning obj that was taken and hasn't come back yet never matches,
    /// nor does an empty stack.
    ///
    /// Receiver matching behavior:
    /// - `None`: matches only public objs (those with `NO_RECEIVER`).
    /// - `Some(r)`: matches objs that are either public (`NO_RECEIVER`) or
    ///   privately owned by the given receiver.
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate to match.
    /// * `z` -- The absolute z coordinate to match.
    /// * `id` -- The obj type id to match.
    /// * `receiver37` -- The player UID to match against, or `None` for public-only.
    ///
    /// # Returns
    ///
    /// `Some(index)` if a matching obj is found, `None` otherwise.
    ///
    /// **Called by:** op handlers (`opobj`), `OBJ_FIND`.
    pub fn get_obj(&self, x: u16, z: u16, id: TypeId, receiver37: Option<u64>) -> Option<usize> {
        let receivers = &self.receivers;
        self.objs.iter().position(|obj| {
            obj.is_valid()
                && obj.is_at(x, z)
                && obj.id() == id
                && matches_receiver(receivers, obj, receiver37)
        })
    }

    /// Finds the index of the obj with this [`serial`](Obj::serial), while it
    /// is [on the floor](Obj::is_active).
    ///
    /// The tile and id are checked too, so a reference into another zone finds
    /// nothing.
    pub fn obj_index(&self, x: u16, z: u16, id: TypeId, serial: ObjSerial) -> Option<usize> {
        self.objs.iter().position(|obj| {
            obj.serial() == serial && obj.is_at(x, z) && obj.id() == id && obj.is_active()
        })
    }

    /// Finds the index of the obj with this [`serial`](Obj::serial), if it can
    /// be counted or taken: [valid](Obj::is_valid), and not private to someone
    /// other than `receiver37`.
    ///
    /// `None` skips the receiver check: an npc, or a script with no player,
    /// may count any obj.
    pub fn valid_obj(
        &self,
        x: u16,
        z: u16,
        id: TypeId,
        serial: ObjSerial,
        receiver37: Option<u64>,
    ) -> Option<usize> {
        let idx = self.obj_index(x, z, id, serial)?;
        let obj = &self.objs[idx];
        let hidden =
            receiver37.is_some_and(|r| obj.has_receiver() && !owns(&self.receivers, obj, r));
        (obj.count() > 0 && !hidden).then_some(idx)
    }

    /// Who the obj with this [`serial`](Obj::serial) was dropped for: the
    /// player for their own private drop, the player it was revealed from for
    /// one everyone can now see, or `None` for one nobody dropped (a map spawn,
    /// or one a script put down for everyone).
    pub fn obj_dropped_for(&self, x: u16, z: u16, id: TypeId, serial: ObjSerial) -> Option<u64> {
        let obj = &self.objs[self.obj_index(x, z, id, serial)?];
        let oid = obj.oid();
        if obj.has_receiver() {
            self.receivers.get(&oid).copied()
        } else {
            self.dropped_for.get(&oid).copied()
        }
    }

    /// The varobjs of the obj with this [`serial`](Obj::serial): 0 for one
    /// with none set, or that isn't there.
    #[cfg(since_530)]
    pub fn obj_var(&self, x: u16, z: u16, id: TypeId, serial: ObjSerial) -> i32 {
        self.obj_index(x, z, id, serial)
            .and_then(|idx| self.vars.get(&self.objs[idx].oid()).copied())
            .unwrap_or(0)
    }

    /// Sets the varobjs of the dropped obj with this [`serial`](Obj::serial).
    /// A map spawn keeps none, so it is refused, as is an obj that isn't there.
    #[cfg(since_530)]
    pub fn set_obj_var(&mut self, x: u16, z: u16, id: TypeId, serial: ObjSerial, var: i32) -> bool {
        let Some(idx) = self.obj_index(x, z, id, serial) else {
            return false;
        };
        let obj = &self.objs[idx];
        if obj.lifetime() != EntityLifeTime::Despawn {
            return false;
        }
        let oid = obj.oid();
        if var == 0 {
            self.vars.remove(&oid);
        } else {
            self.vars.insert(oid, var);
        }
        true
    }

    /// Reveals a privately-owned obj to all players and queues an enclosed `ObjReveal` event.
    ///
    /// Transitions an obj from player-private visibility to public visibility by
    /// clearing its receiver. Any previously queued events for this obj are
    /// canceled before the reveal event is queued.
    ///
    /// No-op if no matching obj is found.
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate of the obj.
    /// * `z` -- The absolute z coordinate of the obj.
    /// * `id` -- The obj type id.
    /// * `receiver37` -- The current owner's UID (lower 37 bits) to match.
    /// * `receiver_pid` -- The PID of the player who originally owned the obj,
    ///   included in the reveal message for client rendering.
    ///
    /// # Side Effects
    ///
    /// - Sets the obj's `receiver37` to `NO_RECEIVER`.
    /// - Cancels prior events via [`clear_queued_events`](Self::clear_queued_events).
    /// - Queues an enclosed `ObjReveal` event.
    ///
    /// **Called by:** Zone phase `ObjReveal` processing when the reveal timer expires.
    ///
    /// **Calls:** [`clear_queued_events`](Self::clear_queued_events),
    /// [`queue_event`](Self::queue_event).
    pub fn reveal_obj(&mut self, x: u16, z: u16, id: TypeId, receiver37: u64, receiver_pid: Pid) {
        let idx = {
            let receivers = &self.receivers;
            self.objs.iter().position(|obj| {
                obj.is_at(x, z) && obj.id() == id && owns(receivers, obj, receiver37)
            })
        };
        let Some(idx) = idx else {
            return;
        };
        let oid = self.objs[idx].oid();
        self.clear_queued_events(oid);
        let count = self.objs[idx].count();
        self.objs[idx].set_has_receiver(false);
        if let Some(receiver37) = self.receivers.remove(&oid) {
            self.dropped_for.insert(oid, receiver37);
        }
        self.queue_event(
            Some(oid),
            ZoneEventType::Enclosed,
            None,
            ZoneMessage::ObjReveal(ObjReveal {
                coord: self.objs[idx].packed_zone_coord(),
                id,
                count: clamp_count(count),
                receiver: receiver_pid,
            }),
        );
    }

    /// Removes an obj whose `last_clock` matches the expected clock value.
    ///
    /// This is a clock-guarded removal used for scheduled despawns. If the obj's
    /// clock has been updated since the removal was scheduled (e.g., due to a
    /// merge/stack), the removal is a no-op, preventing stale deletions.
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate of the obj.
    /// * `z` -- The absolute z coordinate of the obj.
    /// * `id` -- The obj type id.
    /// * `expected_clock` -- The clock value the obj must have for removal to proceed.
    ///
    /// # Side Effects
    ///
    /// Delegates to [`remove_obj_at`](Self::remove_obj_at) if a match is found.
    ///
    /// **Called by:** Zone phase `ObjDelete` processing when a despawn timer fires.
    ///
    /// **Calls:** [`remove_obj_at`](Self::remove_obj_at).
    pub fn remove_obj_by_clock(&mut self, x: u16, z: u16, id: TypeId, expected_clock: Clock) {
        let Some(idx) = self.objs.iter().position(|obj| {
            obj.is_at(x, z) && obj.id() == id && obj.last_clock() == expected_clock
        }) else {
            return;
        };
        self.remove_obj_at(idx, None);
    }

    /// Moves the scheduled despawn of a private obj to `new_clock`, so the
    /// delete event already queued for `expected_clock` finds nothing.
    ///
    /// Only an obj still private to its receiver is moved: a revealed obj's
    /// despawn is left as it was.
    ///
    /// # Returns
    ///
    /// `true` if a private obj of this id with `expected_clock` stood at
    /// (`x`, `z`) and now has `new_clock`.
    ///
    /// **Called by:** the zone phase's `ObjDelete` processing, for an obj
    /// kept under a gravestone.
    pub fn postpone_private_obj_delete(
        &mut self,
        x: u16,
        z: u16,
        id: TypeId,
        expected_clock: Clock,
        new_clock: Clock,
    ) -> bool {
        let Some(obj) = self.objs.iter_mut().find(|obj| {
            obj.is_at(x, z)
                && obj.id() == id
                && obj.last_clock() == expected_clock
                && obj.has_receiver()
        }) else {
            return false;
        };
        obj.set_last_clock(new_clock);
        true
    }

    /// Removes the obj with this [`serial`](Obj::serial), with an optional
    /// respawn clock.
    ///
    /// Used for player-initiated removal (e.g., picking up a ground item) and
    /// engine-driven removal. Removes the obj [`obj_index`](Self::obj_index)
    /// finds, whatever its count or receiver.
    ///
    /// No-op if no matching obj is found.
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate of the obj.
    /// * `z` -- The absolute z coordinate of the obj.
    /// * `id` -- The obj type id.
    /// * `serial` -- The obj's serial.
    /// * `respawn_at` -- For respawn objs, the clock tick at which the obj should
    ///   reappear. Ignored for despawn objs.
    ///
    /// # Returns
    ///
    /// The obj as it was before removal and who it was private to, or `None`
    /// if nothing matched.
    ///
    /// # Side Effects
    ///
    /// Delegates to [`remove_obj_at`](Self::remove_obj_at) if a match is found.
    ///
    /// **Called by:** `Engine::remove_obj`.
    ///
    /// **Calls:** [`remove_obj_at`](Self::remove_obj_at).
    pub fn remove_obj(
        &mut self,
        x: u16,
        z: u16,
        id: TypeId,
        serial: ObjSerial,
        respawn_at: Option<Clock>,
    ) -> Option<(Obj, Option<u64>)> {
        let idx = self.obj_index(x, z, id, serial)?;
        let obj = self.objs[idx];
        let receiver37 = self.receivers.get(&obj.oid()).copied();
        self.remove_obj_at(idx, respawn_at);
        Some((obj, receiver37))
    }

    /// Internal helper that removes the obj at the given index and queues an `ObjDel` event.
    ///
    /// behavior depends on the obj's lifetime:
    /// - [`EntityLifeTime::Despawn`]: The obj is removed from `self.objs` with an
    ///   order-preserving remove, so the remaining objs keep their relative order
    ///   (a zone reload re-sends ground-item stacks oldest-first).
    /// - [`EntityLifeTime::Respawn`]: The obj remains in storage but its `last_clock` is
    ///   set to `respawn_at` (or `u64::MAX` if `None`), hiding it until that tick.
    ///
    /// The event type mirrors the obj's visibility: privately-owned objs get a
    /// `Follows` event; public objs get an `Enclosed` event.
    ///
    /// # Arguments
    ///
    /// * `idx` -- The index into `self.objs` of the obj to remove.
    /// * `respawn_at` -- For respawn objs, the clock tick at which to reappear.
    ///
    /// # Panics
    ///
    /// Panics if `idx` is out of bounds for `self.objs`.
    ///
    /// # Side Effects
    ///
    /// - Cancels prior events via [`clear_queued_events`](Self::clear_queued_events).
    /// - Removes or hides the obj depending on its lifetime.
    /// - Queues an `ObjDel` event (enclosed or follows).
    ///
    /// **Called by:** [`remove_obj`](Self::remove_obj),
    /// [`remove_obj_by_clock`](Self::remove_obj_by_clock).
    ///
    /// **Calls:** [`clear_queued_events`](Self::clear_queued_events),
    /// [`queue_event`](Self::queue_event).
    fn remove_obj_at(&mut self, idx: usize, respawn_at: Option<Clock>) {
        let obj = &self.objs[idx];
        let oid = obj.oid();
        let coord = obj.packed_zone_coord();
        let id = obj.id();
        let (event_type, event_receiver) = match self.receivers.get(&oid) {
            Some(&receiver37) => (ZoneEventType::Follows, Some(receiver37)),
            None => (ZoneEventType::Enclosed, None),
        };
        self.clear_queued_events(oid);
        self.receivers.remove(&oid);
        self.dropped_for.remove(&oid);
        #[cfg(since_530)]
        self.vars.remove(&oid);
        if self.objs[idx].lifetime() == EntityLifeTime::Despawn {
            self.objs.remove(idx);
        } else {
            self.objs[idx].set_last_clock(respawn_at.unwrap_or(Clock::MAX));
        }
        self.queue_event(
            Some(oid),
            event_type,
            event_receiver,
            ZoneMessage::ObjDel(ObjDel { coord, id }),
        );
    }

    /// Respawns a previously removed obj, making it visible again.
    ///
    /// Only matches objs with [`EntityLifeTime::Respawn`] that are currently
    /// hidden (i.e., `last_clock != u64::MAX`). Resets the obj's clock to
    /// `u64::MAX` (permanently visible) and queues an enclosed `ObjAdd` event.
    ///
    /// No-op if no matching hidden respawn obj is found.
    ///
    /// # Arguments
    ///
    /// * `x` -- The absolute x coordinate of the obj.
    /// * `z` -- The absolute z coordinate of the obj.
    /// * `id` -- The obj type id.
    ///
    /// # Side Effects
    ///
    /// - Sets `last_clock` to `u64::MAX` on the matching obj.
    /// - Queues an enclosed `ObjAdd` event.
    ///
    /// **Called by:** Zone phase `ObjAdd` processing when a respawn timer expires.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    pub fn respawn_obj(&mut self, x: u16, z: u16, id: TypeId) {
        let Some(idx) = self.objs.iter().position(|obj| {
            obj.is_at(x, z)
                && obj.id() == id
                && obj.lifetime() == EntityLifeTime::Respawn
                && obj.last_clock() != Clock::MAX
        }) else {
            return;
        };
        self.objs[idx].set_last_clock(Clock::MAX);
        let count = self.objs[idx].count();
        let oid = self.objs[idx].oid();
        self.queue_event(
            Some(oid),
            ZoneEventType::Enclosed,
            None,
            ZoneMessage::ObjAdd(ObjAdd {
                coord: self.objs[idx].packed_zone_coord(),
                id,
                count: clamp_count(count),
            }),
        );
    }

    // ---- non-entity events ----

    /// Queues a map animation event (e.g., a spot animation on a tile).
    ///
    /// Map animations are not tied to any entity and are always broadcast to
    /// all players observing the zone.
    ///
    /// # Arguments
    ///
    /// * `message` -- The pre-built [`ZoneMessage::MapAnim`] payload.
    ///
    /// # Side Effects
    ///
    /// Queues an enclosed event with no entity id.
    ///
    /// **Called by:** `Engine` methods when scripts trigger tile animations.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    pub fn anim_map(&mut self, message: ZoneMessage) {
        self.queue_event(None, ZoneEventType::Enclosed, None, message);
    }

    /// Queues a map projectile animation event (e.g., an arrow flying between tiles).
    ///
    /// Projectile animations are not tied to any entity and are always broadcast
    /// to all players observing the zone.
    ///
    /// # Arguments
    ///
    /// * `message` -- The pre-built [`ZoneMessage::MapProjAnim`] payload.
    ///
    /// # Side Effects
    ///
    /// Queues an enclosed event with no entity id.
    ///
    /// **Called by:** `Engine` methods when scripts trigger projectile animations.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    pub fn map_proj_anim(&mut self, message: ZoneMessage) {
        self.queue_event(None, ZoneEventType::Enclosed, None, message);
    }

    /// Queues a tile-anchored sound effect event.
    ///
    /// Area sounds are not tied to any entity and are always broadcast to all
    /// players observing the zone.
    ///
    /// # Arguments
    ///
    /// * `message` -- The pre-built [`ZoneMessage::SoundArea`] payload.
    ///
    /// # Side Effects
    ///
    /// Queues an enclosed event with no entity id.
    ///
    /// **Called by:** `Engine::sound_area` when scripts trigger area sounds.
    ///
    /// **Calls:** [`queue_event`](Self::queue_event).
    #[cfg(since_289)]
    pub fn sound_area(&mut self, message: ZoneMessage) {
        self.queue_event(None, ZoneEventType::Enclosed, None, message);
    }
}

/// Clamps an obj count into the `u16` range used by obj protocol messages.
///
/// Mirrors the inline `count.clamp(0, 65535) as u16` used at every obj message
/// construction site.
fn clamp_count(n: u32) -> u16 {
    n.clamp(0, 65535) as u16
}

/// Builds the `LocAddChange` zone message describing a loc's current state.
///
/// Captures the identical payload constructed when a loc is added, changed, or
/// respawned.
fn loc_add_change_msg(loc: &Loc) -> ZoneMessage {
    ZoneMessage::LocAddChange(LocAddChange {
        coord: loc.packed_zone_coord(),
        id: loc.id(),
        shape_angle: loc.packed_shape_angle(),
    })
}

/// Returns whether `obj` is privately owned by the player `receiver37`.
///
/// An obj is owned when it carries a receiver and that receiver's recorded UID
/// matches `receiver37`. Public objs (no receiver) are never owned.
fn owns(receivers: &FxHashMap<u64, u64>, obj: &Obj, receiver37: u64) -> bool {
    obj.has_receiver() && receivers.get(&obj.oid()) == Some(&receiver37)
}

/// Returns whether `obj` is visible to the player identified by `receiver37`.
///
/// - `None`: matches only public objs (those without a receiver).
/// - `Some(r)`: matches objs that are either public or privately owned by `r`.
fn matches_receiver(receivers: &FxHashMap<u64, u64>, obj: &Obj, receiver37: Option<u64>) -> bool {
    match receiver37 {
        None => !obj.has_receiver(),
        Some(r) => !obj.has_receiver() || receivers.get(&obj.oid()) == Some(&r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_grid::CoordGrid;
    use rs_pack::types::{LocAngle, LocLayer, LocShape};

    fn zone() -> Zone {
        Zone::new(ZoneCoordGrid::new(402, 0, 402))
    }

    fn coord(x: u16, z: u16) -> CoordGrid {
        CoordGrid::new(x, 0, z)
    }

    fn despawn_obj(x: u16, z: u16, id: TypeId, count: u32) -> Obj {
        Obj::new(coord(x, z), EntityLifeTime::Despawn, id, count)
    }

    fn respawn_obj(x: u16, z: u16, id: TypeId, count: u32) -> Obj {
        Obj::new(coord(x, z), EntityLifeTime::Respawn, id, count)
    }

    fn push_private_obj(z: &mut Zone, mut obj: Obj, receiver37: u64) {
        obj.set_serial(z.next_obj_serial());
        obj.set_has_receiver(true);
        z.objs.push(obj);
        let oid = z.objs.last().unwrap().oid();
        z.receivers.insert(oid, receiver37);
    }

    fn respawn_loc(x: u16, z: u16, id: TypeId) -> Loc {
        Loc::new(
            coord(x, z),
            EntityLifeTime::Respawn,
            id,
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        )
    }

    fn despawn_loc(x: u16, z: u16, id: TypeId) -> Loc {
        Loc::new(
            coord(x, z),
            EntityLifeTime::Despawn,
            id,
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        )
    }

    fn count_enclosed(zone: &Zone) -> usize {
        zone.enclosed_events().count()
    }

    fn count_follows(zone: &Zone) -> usize {
        zone.follows_events().count()
    }

    // ---- obj: add ----

    #[test]
    fn add_despawn_obj_pushes_to_vec() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, None);
        assert_eq!(z.objs.len(), 1);
        assert_eq!(z.objs[0].id(), TypeId::new(100));
    }

    #[test]
    fn add_respawn_obj_does_not_push_to_vec() {
        let mut z = zone();
        z.add_obj(respawn_obj(3222, 3222, TypeId::new(100), 5), None);
        assert_eq!(z.objs.len(), 0);
    }

    #[test]
    fn add_obj_without_receiver_queues_enclosed_event() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, None);
        assert_eq!(count_enclosed(&z), 1);
        assert_eq!(count_follows(&z), 0);
    }

    #[test]
    fn add_obj_with_receiver_queues_follows_event() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, Some(12345));
        assert_eq!(count_follows(&z), 1);
        assert_eq!(count_enclosed(&z), 0);
    }

    // ---- obj: visible_objs ----

    #[test]
    fn visible_objs_despawn_before_expiry() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        assert_eq!(z.visible_objs(0, Clock::new(100)).count(), 1);
    }

    #[test]
    fn visible_objs_despawn_at_expiry_hidden() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        assert_eq!(z.visible_objs(0, Clock::new(200)).count(), 0);
    }

    #[test]
    fn visible_objs_despawn_after_expiry_hidden() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        assert_eq!(z.visible_objs(0, Clock::new(250)).count(), 0);
    }

    #[test]
    fn visible_objs_respawn_no_clock_visible() {
        let mut z = zone();
        z.objs.push(respawn_obj(3222, 3222, TypeId::new(100), 1));
        assert_eq!(z.visible_objs(0, Clock::ZERO).count(), 1);
    }

    #[test]
    fn visible_objs_respawn_hidden_until_clock() {
        let mut z = zone();
        let mut obj = respawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(50));
        z.objs.push(obj);
        assert_eq!(z.visible_objs(0, Clock::new(49)).count(), 0);
        assert_eq!(z.visible_objs(0, Clock::new(50)).count(), 1);
        assert_eq!(z.visible_objs(0, Clock::new(51)).count(), 1);
    }

    #[test]
    fn visible_objs_receiver_filtering() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        assert_eq!(z.visible_objs(111, Clock::new(50)).count(), 1);
        assert_eq!(z.visible_objs(222, Clock::new(50)).count(), 0);
    }

    #[test]
    fn visible_objs_no_receiver_visible_to_all() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        assert_eq!(z.visible_objs(111, Clock::new(50)).count(), 1);
        assert_eq!(z.visible_objs(222, Clock::new(50)).count(), 1);
    }

    // ---- obj: reveal ----

    #[test]
    fn reveal_obj_clears_receiver() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        assert!(!z.objs[0].has_receiver());
    }

    #[test]
    fn revealed_obj_stays_on_record_as_its_droppers() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        assert_eq!(
            z.obj_dropped_for(3222, 3222, TypeId::new(100), ObjSerial::FIRST),
            Some(111)
        );
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        assert_eq!(
            z.obj_dropped_for(3222, 3222, TypeId::new(100), ObjSerial::FIRST),
            Some(111)
        );
        z.remove_obj(3222, 3222, TypeId::new(100), ObjSerial::FIRST, None);
        assert!(z.dropped_for.is_empty(), "forgotten once it's gone");
        // Nobody dropped a public spawn.
        let serial = z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), None);
        assert_eq!(
            z.obj_dropped_for(3222, 3222, TypeId::new(100), serial),
            None
        );
    }

    #[test]
    fn reveal_obj_makes_visible_to_all() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        assert_eq!(z.visible_objs(222, Clock::new(50)).count(), 0);
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        assert_eq!(z.visible_objs(222, Clock::new(50)).count(), 1);
    }

    #[test]
    fn reveal_obj_queues_enclosed_event() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::ObjReveal(_)))
        );
    }

    #[test]
    fn reveal_obj_nonexistent_is_noop() {
        let mut z = zone();
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        assert_eq!(count_enclosed(&z), 0);
    }

    // ---- obj: remove_obj_by_clock ----

    #[test]
    fn remove_obj_by_clock_matching() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(200));
        assert_eq!(z.objs.len(), 0);
    }

    #[test]
    fn remove_obj_by_clock_stale_is_noop() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(300));
        z.objs.push(obj);
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(200));
        assert_eq!(z.objs.len(), 1);
    }

    #[test]
    fn remove_obj_by_clock_queues_del_event() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(200));
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::ObjDel(_)))
        );
    }

    // ---- obj: remove_obj (player pickup) ----

    #[test]
    fn remove_obj_despawn_removes_from_vec() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        z.remove_obj(3222, 3222, TypeId::new(100), ObjSerial::FIRST, None);
        assert_eq!(z.objs.len(), 0);
    }

    #[test]
    fn remove_obj_respawn_stays_in_vec() {
        let mut z = zone();
        z.objs.push(respawn_obj(3222, 3222, TypeId::new(100), 1));
        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::FIRST,
            Some(Clock::new(50)),
        );
        assert_eq!(z.objs.len(), 1);
        assert_eq!(z.objs[0].last_clock(), Clock::new(50));
    }

    #[test]
    fn remove_obj_respawn_hidden_until_respawn() {
        let mut z = zone();
        z.objs.push(respawn_obj(3222, 3222, TypeId::new(100), 1));
        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::FIRST,
            Some(Clock::new(50)),
        );
        assert_eq!(z.visible_objs(0, Clock::new(49)).count(), 0);
        assert_eq!(z.visible_objs(0, Clock::new(50)).count(), 1);
    }

    #[test]
    fn remove_obj_with_receiver_matches_receiver() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        z.remove_obj(3222, 3222, TypeId::new(100), ObjSerial::FIRST, None);
        assert_eq!(z.objs.len(), 0);
    }

    #[test]
    fn remove_obj_wrong_serial_is_noop() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::from_packed(1),
            None,
        );
        assert_eq!(z.objs.len(), 1);
    }

    #[test]
    fn remove_obj_revealed_then_delete_uses_enclosed() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        z.reset();
        z.remove_obj(3222, 3222, TypeId::new(100), ObjSerial::FIRST, None);
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::ObjDel(_)))
        );
        assert_eq!(count_follows(&z), 0);
    }

    #[test]
    fn remove_obj_unrevealed_delete_uses_follows() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        z.remove_obj(3222, 3222, TypeId::new(100), ObjSerial::FIRST, None);
        assert!(
            z.follows_events()
                .any(|e| matches!(&e.message, ZoneMessage::ObjDel(_)))
        );
    }

    #[test]
    fn postponing_a_private_obj_delete_moves_its_clock() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        assert!(z.postpone_private_obj_delete(
            3222,
            3222,
            TypeId::new(100),
            Clock::new(200),
            Clock::new(900)
        ));
        // The delete queued for tick 200 now finds nothing, the one for 900 finds it.
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(200));
        assert_eq!(z.objs.len(), 1);
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(900));
        assert!(z.objs.is_empty());
    }

    #[test]
    fn postponing_leaves_a_revealed_obj_and_a_stale_clock_alone() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, obj, 111);
        assert!(!z.postpone_private_obj_delete(
            3222,
            3222,
            TypeId::new(100),
            Clock::new(150),
            Clock::new(900)
        ));
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        assert!(!z.postpone_private_obj_delete(
            3222,
            3222,
            TypeId::new(100),
            Clock::new(200),
            Clock::new(900)
        ));
    }

    #[test]
    fn remove_obj_skips_already_hidden_respawn() {
        let mut z = zone();
        let obj = respawn_obj(3222, 3222, TypeId::new(100), 1);
        z.objs.push(obj);
        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::FIRST,
            Some(Clock::new(50)),
        );
        z.reset();
        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::FIRST,
            Some(Clock::new(100)),
        );
        assert_eq!(count_enclosed(&z), 0);
    }

    #[test]
    fn remove_obj_returns_what_it_removed() {
        let mut z = zone();
        z.objs.push(respawn_obj(3222, 3222, TypeId::new(100), 7));
        assert_eq!(
            z.remove_obj(
                3222,
                3222,
                TypeId::new(100),
                ObjSerial::FIRST,
                Some(Clock::new(50))
            )
            .map(|(o, _)| o.count()),
            Some(7)
        );
        // Taken and not back yet: a second take gets nothing.
        assert!(
            z.remove_obj(
                3222,
                3222,
                TypeId::new(100),
                ObjSerial::FIRST,
                Some(Clock::new(50))
            )
            .is_none()
        );
    }

    #[test]
    fn get_obj_skips_hidden_respawn() {
        let mut z = zone();
        z.add_static_obj(respawn_obj(3222, 3222, TypeId::new(100), 1));
        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::FIRST,
            Some(Clock::new(50)),
        );
        assert!(z.get_obj(3222, 3222, TypeId::new(100), None).is_none());

        // A drop of the same id on that tile is found past the hidden spawn.
        let mut drop = despawn_obj(3222, 3222, TypeId::new(100), 3);
        drop.set_last_clock(Clock::new(200));
        z.add_obj(drop, None);
        let idx = z.get_obj(3222, 3222, TypeId::new(100), None).unwrap();
        assert_eq!(z.objs[idx].count(), 3);

        z.respawn_obj(3222, 3222, TypeId::new(100));
        assert_eq!(
            z.objs[z.get_obj(3222, 3222, TypeId::new(100), None).unwrap()].count(),
            1
        );
    }

    #[test]
    fn get_obj_skips_empty_stack() {
        let mut z = zone();
        z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 0), None);
        let serial = z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 4), Some(111));
        let idx = z.get_obj(3222, 3222, TypeId::new(100), Some(111)).unwrap();
        assert_eq!(z.objs[idx].serial(), serial);
    }

    // ---- obj: serials ----

    #[test]
    fn serials_are_unique_and_never_handed_out_twice() {
        let mut z = zone();
        z.add_static_obj(respawn_obj(3222, 3222, TypeId::new(100), 1));
        let a = z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), None);
        z.remove_obj(3222, 3222, TypeId::new(100), a, None);
        let b = z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), None);
        assert_eq!(
            (a, b),
            (ObjSerial::from_packed(1), ObjSerial::from_packed(2))
        );
        // The old reference doesn't find the drop that took its place.
        assert!(z.obj_index(3222, 3222, TypeId::new(100), a).is_none());
        assert!(z.obj_index(3222, 3222, TypeId::new(100), b).is_some());
    }

    #[test]
    fn serial_survives_respawn() {
        let mut z = zone();
        z.add_static_obj(respawn_obj(3222, 3222, TypeId::new(100), 1));
        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::FIRST,
            Some(Clock::new(50)),
        );
        assert!(
            z.obj_index(3222, 3222, TypeId::new(100), ObjSerial::FIRST)
                .is_none(),
            "taken"
        );
        z.respawn_obj(3222, 3222, TypeId::new(100));
        assert!(
            z.obj_index(3222, 3222, TypeId::new(100), ObjSerial::FIRST)
                .is_some(),
            "back"
        );
    }

    #[test]
    fn serial_survives_restack_and_reveal() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(200));
        let serial = z.add_obj(obj, Some(111));
        z.objs[0].set_count(9);
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        let idx = z
            .valid_obj(3222, 3222, TypeId::new(100), serial, Some(222))
            .unwrap();
        assert_eq!(z.objs[idx].count(), 9);
    }

    #[test]
    fn valid_obj_hides_others_private_objs() {
        let mut z = zone();
        let serial = z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), Some(111));
        assert!(
            z.valid_obj(3222, 3222, TypeId::new(100), serial, Some(111))
                .is_some()
        );
        assert!(
            z.valid_obj(3222, 3222, TypeId::new(100), serial, Some(222))
                .is_none()
        );
        assert!(
            z.valid_obj(3222, 3222, TypeId::new(100), serial, None)
                .is_some(),
            "no player: no receiver check"
        );
    }

    #[test]
    fn valid_obj_rejects_empty_stack() {
        let mut z = zone();
        let serial = z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 0), None);
        assert!(
            z.valid_obj(3222, 3222, TypeId::new(100), serial, None)
                .is_none()
        );
        assert!(
            z.obj_index(3222, 3222, TypeId::new(100), serial).is_some(),
            "still removable"
        );
    }

    #[test]
    fn valid_obj_keeps_drop_until_removed() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        let serial = z.add_obj(obj, None);
        // Due to despawn this tick, but the zone phase hasn't run yet.
        assert!(
            z.valid_obj(3222, 3222, TypeId::new(100), serial, None)
                .is_some()
        );
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(200));
        assert!(
            z.valid_obj(3222, 3222, TypeId::new(100), serial, None)
                .is_none()
        );
    }

    #[test]
    fn remove_obj_preserves_remaining_stack_order() {
        let mut z = zone();

        // Drop X on one tile, then a two-item stack A, B on another -- in order.
        for (x, zz, id) in [(3216, 3216, 10), (3220, 3220, 20), (3220, 3220, 30)] {
            let mut obj = despawn_obj(x, zz, TypeId::new(id), 1);
            obj.set_last_clock(Clock::new(200));
            z.add_obj(obj, None);
        }
        assert_eq!(
            z.visible_objs(0, Clock::new(100))
                .map(|o| o.id())
                .collect::<Vec<_>>(),
            [10, 20, 30].map(TypeId::new),
        );

        // Pick up X (oldest, index 0). The A,B stack must stay A-then-B.
        z.remove_obj(3216, 3216, TypeId::new(10), ObjSerial::FIRST, None);
        assert_eq!(
            z.visible_objs(0, Clock::new(100))
                .map(|o| o.id())
                .collect::<Vec<_>>(),
            [20, 30].map(TypeId::new),
            "removing an obj reordered the remaining stack",
        );
    }

    // ---- obj: respawn_obj ----

    #[test]
    fn respawn_obj_clears_clock_and_queues_add() {
        let mut z = zone();
        let mut obj = respawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(50));
        z.objs.push(obj);
        z.respawn_obj(3222, 3222, TypeId::new(100));
        assert_eq!(z.objs[0].last_clock(), Clock::MAX);
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::ObjAdd(_)))
        );
    }

    #[test]
    fn respawn_obj_not_hidden_is_noop() {
        let mut z = zone();
        z.objs.push(respawn_obj(3222, 3222, TypeId::new(100), 5));
        z.respawn_obj(3222, 3222, TypeId::new(100));
        assert_eq!(count_enclosed(&z), 0);
    }

    #[test]
    fn respawn_obj_despawn_is_noop() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(50));
        z.objs.push(obj);
        z.respawn_obj(3222, 3222, TypeId::new(100));
        assert_eq!(count_enclosed(&z), 0);
    }

    // ---- obj: merge simulation ----

    #[test]
    fn merge_obj_stale_delete_ignored() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(100));
        z.objs.push(obj);
        z.objs[0].set_count(10);
        z.objs[0].set_last_clock(Clock::new(200));
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(100));
        assert_eq!(z.objs.len(), 1);
        assert_eq!(z.objs[0].count(), 10);
    }

    #[test]
    fn merge_obj_new_delete_works() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 10);
        obj.set_last_clock(Clock::new(200));
        z.objs.push(obj);
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(200));
        assert_eq!(z.objs.len(), 0);
    }

    // ---- obj: full lifecycle ----

    #[test]
    fn obj_full_lifecycle_add_reveal_delete() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 5);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, Some(111));
        assert_eq!(z.objs.len(), 1);
        assert_eq!(z.visible_objs(111, Clock::new(10)).count(), 1);
        assert_eq!(z.visible_objs(222, Clock::new(10)).count(), 0);

        z.reset();
        z.reveal_obj(3222, 3222, TypeId::new(100), 111, Pid::new(1));
        assert_eq!(z.visible_objs(222, Clock::new(60)).count(), 1);

        z.reset();
        z.remove_obj_by_clock(3222, 3222, TypeId::new(100), Clock::new(200));
        assert_eq!(z.objs.len(), 0);
    }

    #[test]
    fn obj_respawn_full_lifecycle() {
        let mut z = zone();
        z.objs.push(respawn_obj(3222, 3222, TypeId::new(100), 5));
        assert_eq!(z.visible_objs(0, Clock::ZERO).count(), 1);

        z.remove_obj(
            3222,
            3222,
            TypeId::new(100),
            ObjSerial::FIRST,
            Some(Clock::new(50)),
        );
        assert_eq!(z.objs.len(), 1);
        assert_eq!(z.visible_objs(0, Clock::new(49)).count(), 0);

        z.reset();
        z.respawn_obj(3222, 3222, TypeId::new(100));
        assert_eq!(z.visible_objs(0, Clock::new(50)).count(), 1);
        assert_eq!(z.objs[0].last_clock(), Clock::MAX);
    }

    // ---- loc: add ----

    #[test]
    fn add_despawn_loc_pushes_to_vec() {
        let mut z = zone();
        z.add_loc(despawn_loc(3222, 3222, TypeId::new(100)));
        assert_eq!(z.locs.len(), 1);
    }

    #[test]
    fn add_respawn_loc_does_not_push() {
        let mut z = zone();
        z.add_loc(respawn_loc(3222, 3222, TypeId::new(100)));
        assert_eq!(z.locs.len(), 0);
    }

    #[test]
    fn add_loc_queues_enclosed_event() {
        let mut z = zone();
        z.add_loc(despawn_loc(3222, 3222, TypeId::new(100)));
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::LocAddChange(_)))
        );
    }

    #[test]
    fn add_loc_reverts_and_clears_clock() {
        let mut z = zone();
        let mut loc = despawn_loc(3222, 3222, TypeId::new(100));
        loc.change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        loc.set_last_clock(Clock::new(999));
        z.add_loc(loc);
        assert!(!z.locs[0].is_changed());
        assert_eq!(z.locs[0].last_clock(), Clock::MAX);
    }

    // ---- loc: active() derived state ----

    #[test]
    fn loc_active_normal_respawn() {
        let loc = respawn_loc(3222, 3222, TypeId::new(100));
        assert!(loc.visible());
    }

    #[test]
    fn loc_active_despawn_always() {
        let mut loc = despawn_loc(3222, 3222, TypeId::new(100));
        loc.set_last_clock(Clock::new(999));
        assert!(loc.visible());
    }

    #[test]
    fn loc_active_changed_respawn() {
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        loc.set_last_clock(Clock::new(999));
        assert!(loc.visible());
    }

    #[test]
    fn loc_clock_alone_does_not_hide() {
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.set_last_clock(Clock::new(999));
        assert!(loc.visible());
    }

    #[test]
    fn loc_hidden_keeps_its_type() {
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        loc.set_visible(false);
        assert!(!loc.visible());
        assert_eq!(loc.id(), TypeId::new(200));
        loc.set_visible(true);
        assert!(loc.visible());
    }

    #[test]
    fn loc_serial_and_flag_leave_other_bits_alone() {
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.set_last_clock(Clock::new(1234));
        loc.set_serial(LocSerial::from_packed((1 << LocSerial::BITS) - 1));
        loc.set_visible(false);
        assert_eq!(loc.id(), TypeId::new(100));
        assert_eq!(loc.last_clock(), Clock::new(1234));
        assert_eq!(loc.layer(), LocLayer::Ground);
        assert_eq!(
            loc.serial(),
            LocSerial::from_packed((1 << LocSerial::BITS) - 1)
        );
        loc.set_serial(LocSerial::FIRST);
        assert!(!loc.visible());
        assert_eq!(loc.last_clock(), Clock::new(1234));
    }

    // ---- loc: change ----

    #[test]
    fn change_loc_updates_type() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.change_loc(0);
        assert!(z.locs[0].is_changed());
        assert_eq!(z.locs[0].id(), TypeId::new(200));
    }

    #[test]
    fn change_loc_queues_add_change_event() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.change_loc(0);
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::LocAddChange(_)))
        );
    }

    #[test]
    fn change_loc_clears_last_clock() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.locs[0].set_last_clock(Clock::new(999));
        z.change_loc(0);
        assert_eq!(z.locs[0].last_clock(), Clock::MAX);
    }

    #[test]
    fn change_to_different_shape_updates_shape() {
        let mut loc = despawn_loc(3222, 3222, TypeId::new(100)); // centrepiece_straight
        assert_eq!(loc.shape(), LocShape::CentrepieceStraight);
        loc.change(
            TypeId::new(200),
            LocShape::WallDiagonal,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        assert_eq!(loc.shape(), LocShape::WallDiagonal);
        assert_eq!(loc.id(), TypeId::new(200));
    }

    #[test]
    fn change_to_different_shape_keeps_base_layer() {
        let mut loc = despawn_loc(3222, 3222, TypeId::new(100));
        let base_layer = loc.layer();
        loc.change(
            TypeId::new(200),
            LocShape::WallDiagonal,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        assert_eq!(loc.layer(), base_layer);
    }

    #[test]
    fn revert_restores_base_shape() {
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100)); // centrepiece_straight
        loc.change(
            TypeId::new(200),
            LocShape::WallDiagonal,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        assert_eq!(loc.shape(), LocShape::WallDiagonal);
        loc.revert();
        assert_eq!(loc.shape(), LocShape::CentrepieceStraight);
        assert!(!loc.is_changed());
    }

    #[test]
    fn loc_id_supports_full_u16() {
        #[cfg(before_742)]
        let max = TypeId::new(u16::MAX);
        #[cfg(since_742)]
        let max = TypeId::from_int((1 << 17) - 1);
        let mut loc = Loc::new(
            coord(3222, 3222),
            EntityLifeTime::Despawn,
            max,
            LocShape::CentrepieceStraight,
            LocAngle::North,
            false,
            false,
            false,
            2,
            4,
        );
        assert_eq!(loc.id(), max);
        assert_eq!((loc.width(), loc.length()), (2, 4));
        loc.change(
            TypeId::new(60000),
            LocShape::WallDiagonal,
            LocAngle::East,
            true,
            true,
            false,
            5,
            3,
        );
        assert_eq!(loc.id(), TypeId::new(60000));
        assert_eq!(loc.shape(), LocShape::WallDiagonal);
        assert_eq!(loc.angle(), LocAngle::East);
        assert_eq!((loc.width(), loc.length()), (5, 3));
        loc.revert();
        assert_eq!(loc.id(), max);
        assert_eq!(loc.shape(), LocShape::CentrepieceStraight);
        assert_eq!((loc.width(), loc.length()), (2, 4));
    }

    #[test]
    fn change_loc_event_carries_new_shape() {
        let mut z = zone();
        z.locs.push(despawn_loc(3222, 3222, TypeId::new(100))); // centrepiece_straight
        z.locs[0].change(
            TypeId::new(200),
            LocShape::WallDiagonal,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.change_loc(0);
        let shape = z
            .enclosed_events()
            .find_map(|e| match &e.message {
                ZoneMessage::LocAddChange(lac) => Some(lac.shape_angle >> 2),
                _ => None,
            })
            .expect("a LocAddChange event should be queued");
        assert_eq!(shape, LocShape::WallDiagonal as u8);
    }

    // ---- loc: remove ----

    #[test]
    fn remove_despawn_loc_removes_from_vec() {
        let mut z = zone();
        z.locs.push(despawn_loc(3222, 3222, TypeId::new(100)));
        z.remove_loc(0);
        assert_eq!(z.locs.len(), 0);
    }

    #[test]
    fn remove_respawn_loc_stays_in_vec() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.remove_loc(0);
        assert_eq!(z.locs.len(), 1);
    }

    #[test]
    fn remove_respawn_loc_keeps_changed_type() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.remove_loc(0);
        assert!(!z.locs[0].visible());
        assert!(z.locs[0].is_changed());
        assert_eq!(z.locs[0].id(), TypeId::new(200));
    }

    #[test]
    fn remove_loc_queues_del_event() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.remove_loc(0);
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::LocDel(_)))
        );
    }

    #[test]
    fn remove_loc_cancels_previous_events() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.change_loc(0);
        assert_eq!(count_enclosed(&z), 1);
        z.remove_loc(0);
        let active_enclosed: Vec<_> = z.enclosed_events().collect();
        assert_eq!(active_enclosed.len(), 1);
        assert!(matches!(
            &active_enclosed[0].message,
            ZoneMessage::LocDel(_)
        ));
    }

    #[test]
    fn remove_loc_preserves_remaining_order() {
        let mut z = zone();

        // Add three dynamic locs on distinct tiles, in order.
        for (x, zz, id) in [(3216, 3216, 10), (3220, 3220, 20), (3221, 3221, 30)] {
            z.locs.push(despawn_loc(x, zz, TypeId::new(id)));
        }
        assert_eq!(
            z.locs.iter().map(|l| l.id()).collect::<Vec<_>>(),
            [10, 20, 30].map(TypeId::new),
        );

        // Remove the oldest (index 0). The remaining locs must keep their order.
        z.remove_loc(0);
        assert_eq!(
            z.locs.iter().map(|l| l.id()).collect::<Vec<_>>(),
            [20, 30].map(TypeId::new),
            "removing a loc reordered the remaining locs",
        );
    }

    // ---- loc: get_loc / get_loc_by_layer ----

    #[test]
    fn get_loc_finds_active() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        assert!(z.get_loc(3222, 3222, TypeId::new(100)).is_some());
    }

    #[test]
    fn get_loc_skips_inactive() {
        let mut z = zone();
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.set_visible(false);
        z.locs.push(loc);
        assert!(z.get_loc(3222, 3222, TypeId::new(100)).is_none());
    }

    #[test]
    fn get_loc_by_layer_finds_active() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        assert!(z.get_loc_by_layer(3222, 3222, LocLayer::Ground).is_some());
    }

    #[test]
    fn get_loc_by_layer_finds_changed() {
        let mut z = zone();
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        loc.set_last_clock(Clock::new(999));
        z.locs.push(loc);
        assert!(z.get_loc_by_layer(3222, 3222, LocLayer::Ground).is_some());
    }

    // ---- loc: respawn ----

    #[test]
    fn respawn_loc_reverts_and_clears_clock() {
        let mut z = zone();
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        loc.set_visible(false);
        loc.set_last_clock(Clock::new(50));
        z.locs.push(loc);
        assert!(!z.locs[0].visible());
        z.respawn_loc(0);
        assert!(z.locs[0].visible());
        assert_eq!(z.locs[0].last_clock(), Clock::MAX);
        assert!(!z.locs[0].is_changed());
    }

    #[test]
    fn respawn_loc_queues_add_change_event() {
        let mut z = zone();
        let mut loc = respawn_loc(3222, 3222, TypeId::new(100));
        loc.set_visible(false);
        loc.set_last_clock(Clock::new(50));
        z.locs.push(loc);
        z.respawn_loc(0);
        assert!(
            z.enclosed_events()
                .any(|e| matches!(&e.message, ZoneMessage::LocAddChange(_)))
        );
    }

    // ---- loc: full lifecycle ----

    #[test]
    fn loc_change_and_revert_lifecycle() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        assert_eq!(z.locs[0].id(), TypeId::new(100));
        assert!(z.locs[0].visible());

        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.locs[0].set_last_clock(Clock::new(50));
        z.change_loc(0);
        assert_eq!(z.locs[0].id(), TypeId::new(200));
        assert!(z.locs[0].visible());
        assert!(z.locs[0].is_changed());

        z.reset();
        z.locs[0].revert();
        z.locs[0].set_last_clock(Clock::MAX);
        z.change_loc(0);
        assert_eq!(z.locs[0].id(), TypeId::new(100));
        assert!(z.locs[0].visible());
        assert!(!z.locs[0].is_changed());
    }

    #[test]
    fn loc_remove_and_respawn_lifecycle() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        assert!(z.locs[0].visible());

        z.remove_loc(0);
        z.locs[0].set_last_clock(Clock::new(50));
        assert!(!z.locs[0].visible());

        z.reset();
        z.respawn_loc(0);
        assert!(z.locs[0].visible());
        assert_eq!(z.locs[0].id(), TypeId::new(100));
    }

    #[test]
    fn loc_changed_then_removed_then_respawned() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));

        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.locs[0].set_last_clock(Clock::new(50));
        z.change_loc(0);
        assert_eq!(z.locs[0].id(), TypeId::new(200));
        assert!(z.locs[0].visible());

        z.reset();
        z.remove_loc(0);
        z.locs[0].set_last_clock(Clock::new(100));
        assert!(!z.locs[0].visible());
        assert!(z.locs[0].is_changed());
        assert_eq!(z.locs[0].id(), TypeId::new(200));

        z.reset();
        z.respawn_loc(0);
        assert!(z.locs[0].visible());
        assert!(!z.locs[0].is_changed());
        assert_eq!(z.locs[0].id(), TypeId::new(100));
    }

    // ---- loc: serials ----

    #[test]
    fn locs_get_distinct_serials() {
        let mut z = zone();
        z.add_static_loc(respawn_loc(3222, 3222, TypeId::new(100)));
        z.add_static_loc(respawn_loc(3223, 3222, TypeId::new(100)));
        z.add_loc(despawn_loc(3224, 3222, TypeId::new(100)));
        assert_ne!(z.locs[0].serial(), z.locs[1].serial());
        assert_ne!(z.locs[1].serial(), z.locs[2].serial());
        assert_ne!(z.locs[0].serial(), z.locs[2].serial());
    }

    #[test]
    fn map_loc_keeps_serial_through_change_remove_respawn() {
        let mut z = zone();
        z.add_static_loc(respawn_loc(3222, 3222, TypeId::new(100)));
        let serial = z.locs[0].serial();
        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.change_loc(0);
        z.remove_loc(0);
        assert_eq!(z.loc_index(3222, 3222, LocLayer::Ground, serial), Some(0));
        z.respawn_loc(0);
        assert_eq!(z.locs[0].serial(), serial);
    }

    #[test]
    fn loc_index_finds_removed_map_loc() {
        let mut z = zone();
        z.add_static_loc(respawn_loc(3222, 3222, TypeId::new(100)));
        let serial = z.locs[0].serial();
        z.remove_loc(0);
        assert!(z.get_loc_by_layer(3222, 3222, LocLayer::Ground).is_none());
        assert_eq!(z.loc_index(3222, 3222, LocLayer::Ground, serial), Some(0));
    }

    #[test]
    fn loc_index_misses_a_replaced_added_loc() {
        let mut z = zone();
        z.add_loc(despawn_loc(3222, 3222, TypeId::new(100)));
        let first = z.locs[0].serial();
        z.remove_loc(0);
        z.add_loc(despawn_loc(3222, 3222, TypeId::new(100)));
        let second = z.locs[0].serial();
        assert_ne!(first, second);
        assert_eq!(z.loc_index(3222, 3222, LocLayer::Ground, first), None);
        assert_eq!(z.loc_index(3222, 3222, LocLayer::Ground, second), Some(0));
    }

    #[test]
    fn loc_index_checks_tile_and_layer() {
        let mut z = zone();
        z.add_static_loc(respawn_loc(3222, 3222, TypeId::new(100)));
        let serial = z.locs[0].serial();
        assert_eq!(z.loc_index(3223, 3222, LocLayer::Ground, serial), None);
        assert_eq!(z.loc_index(3222, 3222, LocLayer::Wall, serial), None);
    }

    #[test]
    fn change_loc_brings_back_a_removed_map_loc() {
        let mut z = zone();
        z.add_static_loc(respawn_loc(3222, 3222, TypeId::new(100)));
        z.remove_loc(0);
        assert!(!z.locs[0].visible());
        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.change_loc(0);
        assert!(z.locs[0].visible());
        assert_eq!(z.locs[0].id(), TypeId::new(200));
    }

    #[test]
    fn despawn_loc_add_then_expire() {
        let mut z = zone();
        let mut loc = despawn_loc(3222, 3222, TypeId::new(100));
        loc.set_last_clock(Clock::new(50));
        z.add_loc(loc);
        assert_eq!(z.locs.len(), 1);
        assert!(z.locs[0].visible());

        z.reset();
        z.remove_loc(0);
        assert_eq!(z.locs.len(), 0);
    }

    // ---- zone: reset ----

    #[test]
    fn reset_clears_events_and_shared() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, None);
        z.compute_shared();
        assert!(z.shared_bytes().is_some());
        z.reset();
        assert!(z.shared_bytes().is_none());
        assert!(!z.has_events());
    }

    // ---- zone: event cancellation ----

    #[test]
    fn clear_queued_events_cancels_matching() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, None);
        assert_eq!(count_enclosed(&z), 1);
        let oid = z.objs[0].oid();
        z.clear_queued_events(oid);
        assert_eq!(count_enclosed(&z), 0);
    }

    // ---- entity keys ----

    #[test]
    fn obj_entity_key_differs_for_identical_objs() {
        let mut z = zone();
        z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), Some(111));
        z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), Some(222));
        assert_ne!(z.objs[0].oid(), z.objs[1].oid());
    }

    #[test]
    fn obj_entity_key_not_reused_on_the_same_tile() {
        let mut z = zone();
        let first = z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), None);
        let oid = z.objs[0].oid();
        z.remove_obj(3222, 3222, TypeId::new(100), first, None);
        z.add_obj(despawn_obj(3222, 3222, TypeId::new(100), 1), None);
        assert_ne!(z.objs[0].oid(), oid);
    }

    #[test]
    fn obj_entity_key_never_equals_a_loc_key() {
        // Obj id 2 used to make the same key as the layer 2 (ground) loc on its
        // tile, so removing one cancelled the other's queued events.
        let mut z = zone();
        z.add_obj(despawn_obj(3222, 3222, TypeId::new(2), 1), None);
        let loc = despawn_loc(3222, 3222, TypeId::new(1));
        assert_eq!(loc.layer(), LocLayer::Ground);
        assert_ne!(z.objs[0].oid(), loc.lid());
    }

    #[test]
    fn loc_entity_key_differs_by_layer() {
        let l1 = respawn_loc(3222, 3222, TypeId::new(100));
        let l2 = Loc::new(
            coord(3222, 3222),
            EntityLifeTime::Respawn,
            TypeId::new(100),
            LocShape::WallDecorStraightNoOffset,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        assert_ne!(l1.lid(), l2.lid());
    }

    // ---- multiple objs in same zone ----

    #[test]
    fn multiple_objs_same_coord_different_type() {
        let mut z = zone();
        let mut o1 = despawn_obj(3222, 3222, TypeId::new(100), 1);
        o1.set_last_clock(Clock::new(200));
        let mut o2 = despawn_obj(3222, 3222, TypeId::new(200), 1);
        o2.set_last_clock(Clock::new(200));
        z.objs.push(o1);
        z.objs.push(o2);
        z.remove_obj(3222, 3222, TypeId::new(100), ObjSerial::FIRST, None);
        assert_eq!(z.objs.len(), 1);
        assert_eq!(z.objs[0].id(), TypeId::new(200));
    }

    #[test]
    fn multiple_objs_same_type_different_receiver() {
        let mut z = zone();
        let mut o1 = despawn_obj(3222, 3222, TypeId::new(100), 1);
        o1.set_last_clock(Clock::new(200));
        let mut o2 = despawn_obj(3222, 3222, TypeId::new(100), 1);
        o2.set_last_clock(Clock::new(200));
        push_private_obj(&mut z, o1, 111);
        push_private_obj(&mut z, o2, 222);
        z.remove_obj(3222, 3222, TypeId::new(100), ObjSerial::FIRST, None);
        assert_eq!(z.objs.len(), 1);
        assert_eq!(z.receivers.get(&z.objs[0].oid()), Some(&222));
    }

    // ---- visible_follows_events ----

    #[test]
    fn visible_follows_events_filters_by_receiver() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, Some(111));
        assert_eq!(z.visible_follows_events(111).count(), 1);
        assert_eq!(z.visible_follows_events(222).count(), 0);
    }

    // ---- compute_shared ----

    #[test]
    fn compute_shared_only_enclosed() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, None);
        let mut obj2 = despawn_obj(3222, 3222, TypeId::new(200), 1);
        obj2.set_last_clock(Clock::new(200));
        z.add_obj(obj2, Some(111));
        z.compute_shared();
        assert!(z.shared_bytes().is_some());
    }

    #[test]
    fn compute_shared_empty_when_no_enclosed() {
        let mut z = zone();
        let mut obj = despawn_obj(3222, 3222, TypeId::new(100), 1);
        obj.set_last_clock(Clock::new(200));
        z.add_obj(obj, Some(111));
        z.compute_shared();
        assert!(z.shared_bytes().is_none());
    }

    #[cfg(since_647)]
    fn recolour(id: TypeId) -> LocCustomise {
        LocCustomise {
            coord: 0,
            id,
            shape_angle: 10 << 2,
            models: None,
            recol: Some(Box::new([960])),
            retex: None,
        }
    }

    /// The queued customisations, as their loc type and whether each resets.
    #[cfg(since_647)]
    fn queued_customisations(zone: &Zone) -> Vec<(TypeId, bool)> {
        zone.enclosed_events()
            .filter_map(|e| match &e.message {
                ZoneMessage::LocCustomise(m) => Some((m.id, m.recol.is_none())),
                _ => None,
            })
            .collect()
    }

    /// A customisation stays for players who load the zone later, one queued
    /// per tick, until the loc changes; the reset names the type the client
    /// sized the customisation by.
    #[cfg(since_647)]
    #[test]
    fn customise_loc_is_kept_until_the_loc_changes() {
        let mut z = zone();
        z.locs.push(respawn_loc(3222, 3222, TypeId::new(100)));
        z.customise_loc(0, recolour(TypeId::new(100)));
        z.customise_loc(0, recolour(TypeId::new(100)));
        assert_eq!(queued_customisations(&z), [(TypeId::new(100), false)]);
        assert_eq!(z.loc_customisations().count(), 1);

        z.reset();
        z.locs[0].change(
            TypeId::new(200),
            LocShape::CentrepieceStraight,
            LocAngle::North,
            true,
            true,
            false,
            1,
            1,
        );
        z.change_loc(0);
        assert_eq!(queued_customisations(&z), [(TypeId::new(100), true)]);
        assert_eq!(z.loc_customisations().count(), 0);

        z.reset();
        let reset = LocCustomise {
            recol: None,
            ..recolour(TypeId::new(200))
        };
        z.customise_loc(0, reset);
        assert!(queued_customisations(&z).is_empty(), "nothing to reset");
    }
}
