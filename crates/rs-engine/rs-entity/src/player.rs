use crate::build::{BuildArea, STAT_COUNT};
use crate::direction::Direction;
use crate::interaction::InteractionState;
use crate::interaction::InteractionTarget;
use crate::pathing::{MoveStrategy, PathingEntity};
use crate::state::EntityState;
#[cfg(since_530)]
use crate::subs::SubTable;
use rs_cam::CamQueue;
use rs_grid::CoordGrid;
use rs_hero::HeroPoints;
use rs_info::{EntityMasks, FocusKind, PlayerInfoProt};
use rs_inv::Inventory;
#[cfg(since_530)]
use rs_pack::cache::area::{NO_AREAS, TileAreas};
use rs_pack::types::{BlockWalk, MoveRestrict, PlayerStat};
use rs_stat::Stats;
#[cfg(test)]
use rs_util::Pid;
use rs_util::{Clock, PlayerUid};
use rs_var::VarSet;
use rs_ver::{ComId, TypeId};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::{Deref, DerefMut};

// The gameframe has sixteen tab stones from 592, including Music and Notes at 14 and 15.
const TAB_COUNT: usize = if cfg!(since_592) { 16 } else { 14 };

/// No modal interface is open.
pub const MODAL_NONE: u8 = 0;
/// Bitmask flag: the main (fullscreen) modal interface is open.
pub const MODAL_MAIN: u8 = 1 << 0;
/// Bitmask flag: the chatbox modal interface is open.
pub const MODAL_CHAT: u8 = 1 << 1;
/// Bitmask flag: the sidebar modal interface is open.
pub const MODAL_SIDE: u8 = 1 << 2;
/// Bitmask flag: the tutorial modal interface is open.
pub const MODAL_TUT: u8 = 1 << 3;

/// The staff moderation level of a player, controlling access to privileged commands
/// and visibility of the moderator crown icon.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffModLevel {
    /// Regular player with no moderation privileges.
    Normal = 0,
    /// Player moderator with mute capabilities.
    PlayerModerator = 1,
    /// Jagex moderator with full moderation capabilities.
    JagexModerator = 2,
    /// Maintainer with unrestricted access.
    Maintainer = 3,
}

impl StaffModLevel {
    /// Converts a stored numeric staff level back into the enum, mapping any
    /// unrecognized value to [`StaffModLevel::Normal`].
    ///
    /// This is the inverse of `staff_mod_level as u8` and is used when
    /// restoring a persisted profile.
    pub const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::PlayerModerator,
            2 => Self::JagexModerator,
            3 => Self::Maintainer,
            _ => Self::Normal,
        }
    }

    /// Whether this level is kept out of the economy and PvP where the world
    /// isolates staff (see `Engine::staff_isolation`): jagex moderators and up
    /// don't trade, duel, fight or use items or spells on other players, nor
    /// they on them, and nothing they drop is ever shown to anyone else.
    pub const fn is_isolated(self) -> bool {
        self as u8 >= Self::JagexModerator as u8
    }
}

/// Summoning's stat id (`animallore`, stat.pack 23): cache 786 has 25 stats, and `PlayerStat`
/// names the first 21.
#[cfg(since_647)]
pub const STAT_ANIMALLORE: usize = 23;

/// Rev-647: the appearance's PvP range when the player is not in the
/// Wilderness: the client limits no one's colouring by it.
#[cfg(all(since_647, before_742))]
pub const NO_PVP_RANGE: u8 = u8::MAX;

/// Rev-647 chat modes, as CHAT_SETMODE carries them (CS2 op 5006): typed chat
/// goes to public chat, the friends chat, the player's clan chat, or the clan
/// chat they visit as a guest.
#[cfg(since_647)]
pub const CHAT_MODE_PUBLIC: u8 = 0;
#[cfg(since_647)]
pub const CHAT_MODE_FRIENDS_CHAT: u8 = 1;
#[cfg(since_647)]
pub const CHAT_MODE_CLAN: u8 = 2;
#[cfg(since_647)]
pub const CHAT_MODE_GUEST_CLAN: u8 = 3;

/// Whether a player can have these public, private and trade chat filters:
/// on, friends or off, and hide for public chat.
pub const fn chat_filters_valid(public: u8, private: u8, trade: u8) -> bool {
    public <= 3 && private <= 2 && trade <= 2
}

/// `filters` (public, private, trade) if a player can have them, else all on.
pub const fn checked_chat_filters(filters: [u8; 3]) -> [u8; 3] {
    let [public, private, trade] = filters;
    if chat_filters_valid(public, private, trade) {
        filters
    } else {
        [0; 3]
    }
}

/// The movement speed mode of an entity, determining how many tiles it moves per tick.
/// The values are 647's move speeds, as the MoveSpeed and TempMoveSpeed blocks carry
/// them (`Class244.method1590`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveSpeed {
    /// Entity moves one tile every other tick (half speed).
    Crawl = 0,
    /// Entity moves one tile per tick (normal speed).
    Walk = 1,
    /// Entity moves two tiles per tick (double speed).
    Run = 2,
    /// A jump: placed on its new tile instead of moving there
    /// (`PlayerEntity.method4080`), and no steps that tick.
    Instant = 127,
}

/// A player entity in the game world with full game state.
///
/// Contains all per-player state: identity, movement/pathing, combat stats, skill
/// levels, inventories, interface modals, interaction targets, chat settings,
/// appearance, build area viewport, and script execution state. This is the
/// central struct manipulated by the engine, script VM, and network layer.
pub struct Player {
    pub uid: PlayerUid,
    pub low_memory: bool,
    pub info: EntityMasks,
    pub pathing: PathingEntity,
    pub runenergy: u16,
    pub last_runenergy: Option<u16>,
    pub runweight: i32,
    pub playtime: i32,
    pub stats: Stats<STAT_COUNT>,
    pub combat_level: u8,
    #[cfg(since_274)]
    pub skill_level: u16,
    pub vars: VarSet,
    #[cfg(since_530)]
    pub varcs: VarSet,
    pub state: EntityState,
    pub interaction: InteractionState,
    pub cam_queue: CamQueue,
    pub staff_mod_level: StaffModLevel,
    pub is_member: bool,
    pub run_step: Option<Direction>,
    pub move_speed: MoveSpeed,
    pub temp_move_speed: Option<MoveSpeed>,
    #[cfg(since_592)]
    pub client_move_speed: Option<MoveSpeed>,
    #[cfg(since_530)]
    pub region_entry: Option<CoordGrid>,
    pub move_request: bool,
    pub modal_state: u8,
    pub modal_main: Option<u16>,
    pub last_modal_main: Option<u16>,
    pub modal_chat: Option<u16>,
    pub last_modal_chat: Option<u16>,
    #[cfg(since_530)]
    pub modal_chat_parent: i32,
    #[cfg(since_530)]
    pub modal_main_parent: i32,
    #[cfg(since_530)]
    pub modal_side_parent: i32,
    #[cfg(since_530)]
    pub subs: SubTable,
    pub modal_side: Option<u16>,
    pub last_modal_side: Option<u16>,
    pub modal_tutorial: Option<u16>,
    pub refresh_modal: bool,
    pub refresh_modal_close: bool,
    #[cfg(all(since_647, before_742))]
    pub pvp_range: u8,
    #[cfg(all(since_647, before_742))]
    pub pvp_built: Option<(u8, u8, u8)>,
    /// Rev-647: subs a script mounted inside a modal that opens at the end of
    /// this tick, as (sub, parent com). They go out after the modal's own
    /// IF_OPENSUB (see [`Player::modal_pending`]).
    #[cfg(all(since_647, before_742))]
    pub pending_subs: Vec<(u16, i32)>,
    pub request_modal_close: bool,
    #[cfg(since_647)]
    pub client_closed: Option<(Clock, Vec<u16>)>,
    pub chat_filters: u8,
    pub logout_requested: bool,
    pub logout_idle_requested: bool,
    #[cfg(since_647)]
    pub logout_full: bool,
    pub logout_prevented_until: Option<Clock>,
    pub logout_prevented_message: Option<Box<str>>,
    pub logout_sent: bool,
    pub disconnected_at: Option<Clock>,
    pub last_response: Clock,
    pub last_active: Clock,
    pub active: bool,
    pub move_clicked: bool,
    pub block_walk: BlockWalk,
    pub invs: FxHashMap<TypeId, Inventory>,
    #[cfg(since_592)]
    pub pending_login: bool,
    #[cfg(since_647)]
    pub chat_mode: u8,
    #[cfg(since_530)]
    pub toplevel: u16,
    #[cfg(since_530)]
    pub frame_toplevel: u16,
    #[cfg(since_530)]
    pub window_mode: u8,
    #[cfg(since_530)]
    pub window_width: u16,
    #[cfg(since_530)]
    pub window_height: u16,
    #[cfg(since_647)]
    pub display_name: Option<String>,
    #[cfg(since_647)]
    pub name_suggestions: Vec<String>,
    #[cfg(since_647)]
    pub name_suggestion_page: usize,
    pub inv_transmits: FxHashMap<TypeId, Vec<ComId>>,
    pub inv_other_transmits: FxHashMap<ComId, (i32, TypeId)>,
    #[cfg(before_592)]
    pub inv_first_seen: FxHashSet<ComId>,
    #[cfg(since_592)]
    pub inv_first_seen: FxHashSet<u16>,
    #[cfg(since_530)]
    pub inv_other_first_seen: FxHashSet<u16>,
    pub build_area: BuildArea,
    pub last_zone: CoordGrid,
    pub last_map_zone: CoordGrid,
    #[cfg(since_530)]
    pub areas: TileAreas,
    pub afk_event_ready: bool,
    pub afk_zones: [u32; 2],
    pub last_afk_zone: u16,
    pub opcalled: bool,
    pub next_target: Option<InteractionTarget>,
    pub walktrigger: Option<i32>,
    pub bot: bool,
    cold: Box<PlayerCold>,
}

pub struct PlayerCold {
    pub last_date: i64,
    pub last_login_date: i64,
    pub hero_points: HeroPoints,
    pub allow_design: bool,
    pub last_com: Option<ComId>,
    pub last_slot: Option<u16>,
    pub last_target_slot: Option<u16>,
    #[cfg(since_530)]
    pub last_target_com: Option<ComId>,
    #[cfg(since_530)]
    pub last_coord: Option<CoordGrid>,
    pub last_use_slot: Option<u16>,
    pub last_item: Option<TypeId>,
    pub last_use_item: Option<TypeId>,
    pub last_use_com: Option<ComId>,
    pub resume_buttons: Option<Vec<ComId>>,
    pub tabs: [Option<TypeId>; TAB_COUNT],
    pub gender: u8,
    /// The head icon bits scripts set (`headicon.constant`).
    pub headicons: u16,
    #[cfg(since_254)]
    pub transmog: Option<u16>,
    pub body: [i32; 7],
    pub colours: [u8; 5],
    pub bot_home: CoordGrid,
}

impl Deref for Player {
    type Target = PlayerCold;
    fn deref(&self) -> &PlayerCold {
        &self.cold
    }
}
impl DerefMut for Player {
    fn deref_mut(&mut self) -> &mut PlayerCold {
        &mut self.cold
    }
}

/// Run energy, in 1/100ths of a percent, that standing or walking gives back
/// each tick (0.6 s) at this agility level, May 2011.
///
/// Sourced by the Energy wiki page (revisions 4281476, 2011-05-15, and
/// 4295962, 2011-05-19, <https://runescape.wiki/w/Energy?oldid=4281476>):
/// - agility 1: 0.45 a second, 27 a tick;
/// - agility 70: full in 1 min 47 s, 56.07 a tick;
/// - agility 90: full in 1 min 27 s, 68.97 a tick.
///
/// One exponential runs through all three, so the levels between are fitted,
/// rounded to the nearest whole number. Free worlds give agility nothing
/// ("Free players ... have a recovery rate of 0.45 energy per second"; Agility
/// revision 4281185, 2011-05-15: the June 2009 update "caused Agility to offer
/// no extra benefits on Free-to-play worlds").
#[cfg(since_647)]
fn idle_energy_per_tick(agility: u16, free_world: bool) -> u16 {
    if free_world || agility <= 1 {
        return 27;
    }
    (27.0 * (56.07_f64 / 27.0).powf((f64::from(agility) - 1.0) / 69.0)).round() as u16
}

impl Player {
    /// Creates a new player at the given coordinate with the specified identity and variables.
    ///
    /// The player starts with teleport enabled (so the client receives the initial
    /// position), default walk speed, maintainer staff level, member status, and all
    /// interfaces closed.
    ///
    /// # Arguments
    /// * `uid` - The player's unique identifier (username + slot index).
    /// * `coord` - The starting coordinate.
    /// * `varps` - The variable set (player variables / varps).
    /// * `bot` - Whether this player is a bot (automated) rather than a real client.
    ///
    /// # Returns
    /// A new `Player` with all state initialized to defaults.
    ///
    /// # Call Stack
    /// **Called by:** `Engine::add_player`
    pub fn new(uid: PlayerUid, coord: CoordGrid, vars: VarSet, bot: bool) -> Self {
        let mut pathing = PathingEntity::new(coord, 1, MoveRestrict::Player, MoveStrategy::Smart);
        pathing.tele = true;
        Self {
            uid,
            low_memory: false,
            pathing,
            runenergy: 10000,
            last_runenergy: None,
            runweight: 0,
            playtime: 0,
            stats: Stats::new(1),
            combat_level: 3,
            #[cfg(since_274)]
            skill_level: 0,
            vars,
            #[cfg(since_530)]
            varcs: VarSet::new([].into_iter()),
            state: EntityState::new(),
            info: EntityMasks::new(),
            interaction: InteractionState::new(),
            cam_queue: CamQueue::new(),
            #[cfg(debug_assertions)]
            staff_mod_level: StaffModLevel::Maintainer,
            #[cfg(not(debug_assertions))]
            staff_mod_level: StaffModLevel::Normal,
            is_member: true,
            run_step: None,
            move_speed: MoveSpeed::Walk,
            temp_move_speed: None,
            #[cfg(since_592)]
            client_move_speed: None,
            #[cfg(since_530)]
            region_entry: None,
            move_request: false,
            modal_state: MODAL_NONE,
            modal_main: None,
            last_modal_main: None,
            modal_chat: None,
            last_modal_chat: None,
            #[cfg(since_530)]
            modal_chat_parent: 0,
            #[cfg(since_530)]
            modal_main_parent: 0,
            #[cfg(since_530)]
            modal_side_parent: 0,
            #[cfg(since_530)]
            subs: SubTable::default(),
            modal_side: None,
            last_modal_side: None,
            modal_tutorial: None,
            refresh_modal: false,
            refresh_modal_close: false,
            #[cfg(all(since_647, before_742))]
            pvp_range: NO_PVP_RANGE,
            #[cfg(all(since_647, before_742))]
            pvp_built: None,
            #[cfg(all(since_647, before_742))]
            pending_subs: Vec::new(),
            request_modal_close: false,
            #[cfg(since_647)]
            client_closed: None,
            chat_filters: 0,
            logout_requested: false,
            logout_idle_requested: false,
            #[cfg(since_647)]
            logout_full: false,
            #[cfg(since_592)]
            pending_login: true,
            #[cfg(since_647)]
            chat_mode: CHAT_MODE_PUBLIC,
            #[cfg(since_530)]
            toplevel: 0,
            #[cfg(since_530)]
            frame_toplevel: 0,
            #[cfg(since_530)]
            window_mode: 1,
            #[cfg(since_530)]
            window_width: 765,
            #[cfg(since_530)]
            window_height: 503,
            #[cfg(since_647)]
            display_name: None,
            #[cfg(since_647)]
            name_suggestions: Vec::new(),
            #[cfg(since_647)]
            name_suggestion_page: 0,
            logout_prevented_until: None,
            logout_prevented_message: None,
            logout_sent: false,
            disconnected_at: None,
            last_response: Clock::ZERO,
            last_active: Clock::ZERO,
            active: true,
            move_clicked: false,
            block_walk: BlockWalk::Npc,
            invs: FxHashMap::default(),
            inv_transmits: FxHashMap::default(),
            inv_other_transmits: FxHashMap::default(),
            inv_first_seen: FxHashSet::default(),
            #[cfg(since_530)]
            inv_other_first_seen: FxHashSet::default(),
            build_area: BuildArea::new(),
            last_zone: CoordGrid::new(0, 0, 0),
            last_map_zone: CoordGrid::new(0, 0, 0),
            #[cfg(since_530)]
            areas: NO_AREAS,
            afk_event_ready: false,
            afk_zones: [0; 2],
            last_afk_zone: 0,
            opcalled: false,
            next_target: None,
            walktrigger: None,
            bot,
            cold: Box::new(PlayerCold {
                last_date: 0,
                last_login_date: 0,
                hero_points: HeroPoints::new(),
                allow_design: false,
                last_com: None,
                last_slot: None,
                last_target_slot: None,
                #[cfg(since_530)]
                last_target_com: None,
                #[cfg(since_530)]
                last_coord: None,
                last_use_slot: None,
                last_item: None,
                last_use_item: None,
                last_use_com: None,
                resume_buttons: None,
                tabs: [None; TAB_COUNT],
                gender: 0,
                headicons: 0,
                #[cfg(since_254)]
                transmog: None,
                body: [0, 10, 18, 26, 33, 36, 42],
                colours: [0; 5],
                bot_home: coord,
            }),
        }
    }

    /// Returns `true` if a blocking modal interface (main or chat) is currently open.
    ///
    /// Modal main and chat interfaces block player actions. Side and tutorial modals
    /// do not block.
    pub const fn contains_modal_interface(&self) -> bool {
        (self.modal_state & (MODAL_MAIN | MODAL_CHAT)) != MODAL_NONE
    }

    /// Rev-647: the IF_OPENSUB type for a sub mounted on `parent` (see
    /// [`SubTable::kind`]). A main or chat modal mounts as type 0 at the end
    /// of the tick, after the script.
    ///
    /// At 647 a sub inside a modal is type 3, not the modal's 0. The 647
    /// client empties the menu when its walk reaches a type-0 sub, after
    /// the layer's own children have added theirs, so nothing under a
    /// type-0 sub can be clicked: the Bank PIN keypad's fourth digit
    /// (bankpin_main:com_6..15, pause buttons on the layer bankpin_numbers
    /// mounts on) never sent a click. A type-3 sub skips that, and the
    /// client closes it with the interface it is in (`CloseSubinterface`
    /// closes only type-3 children), as [`SubTable::closed`] does.
    #[cfg(since_530)]
    pub fn sub_kind(&self, parent: i32) -> u8 {
        let iface = (parent as u32 >> 16) as u16;
        let kind = if self.modal_main == Some(iface) || self.modal_chat == Some(iface) {
            0
        } else {
            self.subs.kind(parent)
        };
        #[cfg(all(since_647, before_742))]
        if kind == 0 {
            return 3;
        }
        kind
    }

    /// Rev-647: whether `parent` lies in a main or chat modal the script has
    /// opened and the end of the tick has yet to mount. A sub opened there
    /// goes out after the modal, as the 2011 server's own order is: the client
    /// closes the type-3 subs of a modal it re-mounts over itself (the Bank
    /// PIN keypad opens again to confirm a PIN), so a pad sent first would be
    /// closed by the mount that follows.
    #[cfg(all(since_647, before_742))]
    pub fn modal_pending(&self, parent: i32) -> bool {
        let iface = (parent as u32 >> 16) as u16;
        self.refresh_modal && (self.modal_main == Some(iface) || self.modal_chat == Some(iface))
    }

    /// Rev-647: whether interface `iface` is on screen under the toplevel
    /// (see [`SubTable::is_open`]).
    #[cfg(since_530)]
    pub fn is_interface_open(&self, iface: u16) -> bool {
        self.subs.is_open(self.toplevel, iface)
    }

    /// Returns `true` if the given interface root is currently visible to the player.
    ///
    /// Checks the main modal, chat modal, side modal, tutorial modal, and all 14
    /// tab interfaces. Returns `false` for negative root values.
    ///
    /// # Arguments
    /// * `root` - The interface root id to check. Negative values always return `false`.
    pub fn is_interface_visible(&self, root: i32) -> bool {
        if root < 0 {
            return false;
        }
        let root_u16 = root as u16;
        self.modal_main == Some(root_u16)
            || self.modal_chat == Some(root_u16)
            || self.modal_side == Some(root_u16)
            || self.modal_tutorial == Some(root_u16)
            || self.tabs.iter().flatten().any(|id| id.int() == root)
    }

    /// The name the player is drawn with (the appearance block) and named by
    /// (`displayname`): the display name they claimed, else their login name
    /// as 289's `displayname` gives it ("Test Player"). 2011's client finds a
    /// player by it (a trade request's "Accept trade").
    #[cfg(since_647)]
    pub fn shown_name(&self) -> String {
        self.display_name
            .clone()
            .unwrap_or_else(|| self.uid.screen_name())
    }

    /// Collects all inventory transmit component IDs attached to the given interface root.
    ///
    /// Iterates over all `inv_transmits` entries and returns the component IDs whose
    /// root layer matches the specified root. These components need to have their
    /// listeners cleared when the interface is closed.
    ///
    /// # Arguments
    /// * `root` - The interface root being closed. If `None`, returns an empty list.
    /// * `get_root_layer` - A closure that maps a component ID to its root layer ID.
    ///
    /// # Returns
    /// A vector of component IDs that were attached to the closing root.
    pub fn clear_interface_listeners<F>(
        &mut self,
        root: Option<u16>,
        get_root_layer: F,
    ) -> Vec<ComId>
    where
        F: Fn(ComId) -> Option<i32>,
    {
        let Some(root) = root else {
            return Vec::new();
        };
        let root = root as i32;
        let mut coms_to_clear = Vec::new();
        for coms in self.inv_transmits.values() {
            for &com in coms {
                if let Some(layer) = get_root_layer(com)
                    && layer == root
                {
                    coms_to_clear.push(com);
                }
            }
        }
        // Cross-player (`invother_transmit`) listeners are keyed by component and
        // live in a separate map, so they must be collected here too -- otherwise a
        // component that only mirrors another player's inventory would leak on close.
        for &com in self.inv_other_transmits.keys() {
            if let Some(layer) = get_root_layer(com)
                && layer == root
            {
                coms_to_clear.push(com);
            }
        }
        coms_to_clear
    }

    /// Removes the given component ID from all inventory transmit lists.
    ///
    /// Called when a component's interface is closed so that inventory updates are
    /// no longer sent to that component.
    ///
    /// # Arguments
    /// * `com` - The component ID to remove from all transmit lists.
    ///
    /// # Side Effects
    /// * Removes `com` from every entry in `self.inv_transmits`.
    pub fn clear_inv_transmits(&mut self, com: ComId) {
        #[cfg(since_530)]
        self.subs
            .events
            .retain(|&(component, _), _| component != com.int());
        for coms in self.inv_transmits.values_mut() {
            coms.retain(|&c| c != com);
        }
        self.inv_other_transmits.remove(&com);
        // Before 592 a component is seen afresh once it stops (530's if1
        // inventories hold their own items); from 592 the client keys
        // inventories by inv id, and so does first-sight.
        #[cfg(before_592)]
        self.inv_first_seen.remove(&com);
        // From 530 an inventory no component transmits any more is dropped:
        // it stops going to the client (a closed shop's restocks), and from
        // 592 the next transmit sends it whole again.
        #[cfg(all(since_530, before_592))]
        self.inv_transmits.retain(|_, coms| !coms.is_empty());
        #[cfg(since_592)]
        {
            let first_seen = &mut self.inv_first_seen;
            self.inv_transmits.retain(|inv, coms| {
                if coms.is_empty() {
                    first_seen.remove(&inv.g2());
                }
                !coms.is_empty()
            });
        }
        // Another player's inv no component shows any more goes whole next
        // time, so a new trade starts from its partner's offer.
        #[cfg(since_530)]
        {
            let others = &self.inv_other_transmits;
            self.inv_other_first_seen
                .retain(|inv| others.values().any(|&(_, other)| other.g2() == *inv));
        }
    }

    /// Clears the active script if it is suspended waiting for the player's
    /// answer to a dialog (a pause button, count, string, name, obj, colour or
    /// quick find code).
    ///
    /// This is called when a modal interface is opened, which invalidates any
    /// suspended dialog script that was waiting for player input.
    ///
    /// # Side Effects
    /// * Sets `self.state.active_script` to `None` if the script's execution state
    ///   `awaits_input`.
    /// * Clears `self.resume_buttons`, since the resume targets belonged to the
    ///   script being discarded.
    pub fn clear_suspended_script(&mut self) {
        if let Some(s) = &self.state.active_script
            && s.execution.awaits_input()
        {
            self.state.active_script = None;
            self.resume_buttons = None;
        }
    }

    /// Returns `true` if the player can process new input actions.
    ///
    /// A player cannot be accessed when they are protected (mid-script execution)
    /// or busy (delayed or has a modal interface open).
    pub const fn can_access(&self) -> bool {
        !self.state.protect && !self.busy()
    }

    /// Returns `true` if the player is busy -- either delayed (waiting for a timer)
    /// or has a blocking modal interface open.
    pub const fn busy(&self) -> bool {
        self.state.delayed || self.contains_modal_interface()
    }

    /// Computes the player's combat level from their base skill levels.
    ///
    /// Uses the standard formula: base = 0.25 * (Defence + Hitpoints + floor(Prayer/2)),
    /// then adds the highest of melee (0.325 * (Attack + Strength)),
    /// ranged (0.325 * (floor(Ranged/2) + Ranged)),
    /// or magic (0.325 * (floor(Magic/2) + Magic)).
    ///
    /// # Returns
    /// The computed combat level as a `u8`.
    ///
    /// # Call Stack
    /// **Called by:** `impl ScriptPlayer for ActivePlayer`
    pub fn get_combat_level(&self) -> u8 {
        self.combat_level_counting(true)
    }

    /// Rev-647: the two combat levels the appearance carries (see
    /// `Appearance`): the level other players see, and the
    /// level with Summoning counted in it, which the client shows apart ("79+6")
    /// when it is the higher. 2011 counts Summoning on members' worlds
    /// outside the Wilderness and shows the level without it in the
    /// Wilderness (2011 wiki, Combat level, 18 May 2011); a free world has no
    /// Summoning in its level at all.
    #[cfg(all(since_647, before_742))]
    pub fn appearance_levels(&self, members: bool) -> (u8, u8) {
        let without = self.combat_level_counting(false);
        if !members {
            return (without, without);
        }
        let with = self.combat_level_counting(true);
        if self.pvp_range == NO_PVP_RANGE {
            (with, with)
        } else {
            (without, with)
        }
    }

    /// The combat level with or without Summoning counted in it. 2011 counts
    /// Summoning on members' worlds outside the Wilderness (2011 wiki, Combat
    /// level, 18 May 2011), and elsewhere shows the level without it.
    fn combat_level_counting(&self, summoning: bool) -> u8 {
        #[cfg(not(since_647))]
        let _ = summoning;
        let levels = &self.stats.base_levels;
        let defence = levels[PlayerStat::Defence as usize] as u32;
        let hitpoints = levels[PlayerStat::Hitpoints as usize] as u32;
        let prayer = levels[PlayerStat::Prayer as usize] as u32;
        let attack = levels[PlayerStat::Attack as usize] as u32;
        let strength = levels[PlayerStat::Strength as usize] as u32;
        let ranged = levels[PlayerStat::Ranged as usize] as u32;
        let magic = levels[PlayerStat::Magic as usize] as u32;

        // floor(x / 2) == x >> 1.
        let base_sum = defence + hitpoints + (prayer >> 1);
        // 2011's: Summoning counts as Prayer does, "+ 1/2 summoning" inside the quarter (2011
        // wiki, Combat level, 18 May 2011), on members' worlds outside the Wilderness. A level
        // of 1, all a free player has, adds nothing.
        #[cfg(since_647)]
        let base_sum = base_sum
            + if summoning {
                levels[STAT_ANIMALLORE] as u32 >> 1
            } else {
                0
            };
        let melee_sum = attack + strength;
        let range_sum = (ranged >> 1) + ranged;
        let magic_sum = (magic >> 1) + magic;
        // max(0.325*a, 0.325*b, 0.325*c) == 0.325 * max(a, b, c).
        let max_sum = melee_sum.max(range_sum).max(magic_sum);

        // The original was floor(0.25*base_sum + 0.325*max_sum). With 0.25 = 10/40
        // and 0.325 = 13/40 that is exactly floor((10*base_sum + 13*max_sum) / 40).
        //   *10 = (x << 3) + (x << 1)      *13 = (x << 3) + (x << 2) + x
        let numerator =
            (base_sum << 3) + (base_sum << 1) + (max_sum << 3) + (max_sum << 2) + max_sum;
        (numerator / 40) as u8
    }

    /// Clears the player's interaction state, removing the active target and resetting
    /// all interaction fields to defaults.
    ///
    /// # Side Effects
    /// * Calls `InteractionState::clear()`.
    pub fn clear_interaction(&mut self) {
        self.interaction.clear();
    }

    /// Sets a new interaction target for this player.
    ///
    /// Configures the interaction state with the target, operation code, and approach
    /// range. For `Obj` and `Loc` targets, stores the type id as the subject type and
    /// records the fine coordinate for orientation. For `Npc` and `Player` targets,
    /// the subject type is set to `None`.
    ///
    /// # Arguments
    /// * `target` - The interaction target (obj, loc, npc, or player).
    /// * `op` - The trigger operation code (e.g., `ApObj1`, `OpLoc3`).
    /// * `is_engine` - Whether this interaction was initiated by the engine (affects
    ///   whether orientation is locked for non-pathing targets).
    ///
    /// # Side Effects
    /// * Mutates `self.interaction` fields.
    /// * Updates player orientation via `self.info.focus_player`.
    ///
    /// # Call Stack
    /// **Called by:** `impl ScriptPlayer for ActivePlayer`, input handlers
    pub fn set_interaction(&mut self, target: InteractionTarget, op: u8, is_engine: bool) {
        // Only non-pathing targets yield a coordinate to face here; pathing-entity targets
        // are tracked via the FaceEntity mask and re-faced each tick in `reorient`.
        if let Some((fine_x, fine_z)) = self.interaction.set(target, op) {
            self.info.focus_player(fine_x, fine_z, is_engine);
        }
    }

    /// Updates the face-entity info mask to reflect the current interaction target.
    ///
    /// If the target is a player, the face entity id is the player index offset by 32768.
    /// If the target is an NPC, the face entity id is the NPC index. For all other target
    /// types (or no target), the face entity is cleared. Only flags the mask as changed
    /// if the value actually changed.
    ///
    /// # Side Effects
    /// * Mutates `self.info.face_entity`.
    /// * Calls `self.info.face_entity_player()` if the value changed.
    pub fn set_face_entity(&mut self) {
        self.interaction
            .set_face_entity(&mut self.info, FocusKind::Player);
    }

    /// Returns `true` if the player has an active interaction target.
    pub fn has_interaction(&self) -> bool {
        self.interaction.has_interaction()
    }

    /// Sets the player's orientation to face south (its default idle direction).
    pub fn unfocus(&mut self) {
        self.interaction
            .unfocus(&mut self.info, self.pathing.coord, self.pathing.size);
    }

    /// Updates the player's facing direction toward its current interaction target.
    /// `pathing_face` is the live fine coordinate of a player/NPC target (resolved by the
    /// caller), or `None`; a non-pathing target falls back to its stored stationary
    /// coordinate on arrival.
    pub fn reorient(&mut self, pathing_face: Option<(u16, u16)>) {
        self.interaction.reorient(
            &mut self.info,
            FocusKind::Player,
            self.pathing.steps_taken,
            pathing_face,
        );
    }

    /// Clears all queued waypoints, stopping movement.
    ///
    /// # Side Effects
    /// * Calls `self.pathing.clear_waypoints()`.
    pub fn clear_waypoints(&mut self) {
        self.pathing.clear_waypoints();
    }

    /// Opens a chatbox modal interface, closing any conflicting main or side modals.
    ///
    /// # Arguments
    /// * `com` - The interface component ID to open in the chatbox.
    ///
    /// # Returns
    /// `true` if a main or side modal was closed to make room for the chat modal.
    ///
    /// # Side Effects
    /// * Clears `MODAL_MAIN` and `MODAL_SIDE` if they were set.
    /// * Sets `MODAL_CHAT` and `self.modal_chat`.
    /// * Sets `self.refresh_modal` to `true`.
    /// * Calls `clear_suspended_script` to cancel any pending dialog input.
    pub fn open_chat_modal(&mut self, com: u16) -> bool {
        let mut needs_close = false;
        if self.modal_state & MODAL_MAIN != MODAL_NONE {
            needs_close = true;
            self.modal_state &= !MODAL_MAIN;
            self.modal_main = None;
        }
        if self.modal_state & MODAL_SIDE != MODAL_NONE {
            needs_close = true;
            self.modal_state &= !MODAL_SIDE;
            self.modal_side = None;
        }
        self.modal_state |= MODAL_CHAT;
        self.modal_chat = Some(com);
        self.refresh_modal = true;
        self.clear_suspended_script();
        // A box opens with no buttons of its own yet: a last one's would refuse this one's click.
        #[cfg(since_530)]
        {
            self.resume_buttons = None;
        }
        needs_close
    }

    /// Opens both a main and side modal interface, closing any conflicting chat modal.
    ///
    /// # Arguments
    /// * `com` - The interface component ID to open as the main modal.
    /// * `side` - The interface component ID to open as the side modal.
    ///
    /// # Returns
    /// `true` if a chat modal was closed to make room.
    ///
    /// # Side Effects
    /// * Clears `MODAL_CHAT` if it was set.
    /// * Sets `MODAL_MAIN`, `MODAL_SIDE`, `self.modal_main`, and `self.modal_side`.
    /// * Sets `self.refresh_modal` to `true`.
    /// * Calls `clear_suspended_script`.
    pub fn open_main_side_modal(&mut self, com: u16, side: u16) -> bool {
        let mut needs_close = false;
        if self.modal_state & MODAL_CHAT != MODAL_NONE {
            needs_close = true;
            self.modal_state &= !MODAL_CHAT;
            self.modal_chat = None;
        }
        self.modal_state |= MODAL_MAIN;
        self.modal_main = Some(com);
        self.modal_state |= MODAL_SIDE;
        self.modal_side = Some(side);
        self.refresh_modal = true;
        self.clear_suspended_script();
        // A box opens with no buttons of its own yet: a last one's would refuse this one's click.
        #[cfg(since_530)]
        {
            self.resume_buttons = None;
        }
        needs_close
    }

    /// Opens a main (fullscreen) modal interface, closing any conflicting chat or side modals.
    ///
    /// # Arguments
    /// * `com` - The interface component ID to open as the main modal.
    ///
    /// # Returns
    /// `true` if a chat or side modal was closed to make room.
    ///
    /// # Side Effects
    /// * Clears `MODAL_CHAT` and `MODAL_SIDE` if they were set.
    /// * Sets `MODAL_MAIN` and `self.modal_main`.
    /// * Sets `self.refresh_modal` to `true`.
    /// * Calls `clear_suspended_script`.
    pub fn open_main_modal(&mut self, com: u16) -> bool {
        let mut needs_close = false;
        if self.modal_state & MODAL_CHAT != MODAL_NONE {
            needs_close = true;
            self.modal_state &= !MODAL_CHAT;
            self.modal_chat = None;
        }
        if self.modal_state & MODAL_SIDE != MODAL_NONE {
            needs_close = true;
            self.modal_state &= !MODAL_SIDE;
            self.modal_side = None;
        }
        self.modal_state |= MODAL_MAIN;
        self.modal_main = Some(com);
        self.refresh_modal = true;
        self.clear_suspended_script();
        // A box opens with no buttons of its own yet: a last one's would refuse this one's click.
        #[cfg(since_530)]
        {
            self.resume_buttons = None;
        }
        needs_close
    }

    /// Opens a side-panel modal interface.
    ///
    /// Unlike the main and chat openers, this does not close any conflicting
    /// modal.
    ///
    /// # Arguments
    /// * `com` - The interface component ID to open as the side modal.
    ///
    /// # Side Effects
    /// * Sets `MODAL_SIDE` and `self.modal_side`.
    /// * Sets `self.refresh_modal` to `true`.
    /// * Calls `clear_suspended_script` to cancel any pending dialog input.
    pub fn open_side_modal(&mut self, com: u16) {
        self.modal_state |= MODAL_SIDE;
        self.modal_side = Some(com);
        self.refresh_modal = true;
        self.clear_suspended_script();
        // A box opens with no buttons of its own yet: a last one's would refuse this one's click.
        #[cfg(since_530)]
        {
            self.resume_buttons = None;
        }
    }

    /// Records a tutorial interface as the active tutorial modal.
    ///
    /// The `TutOpen` packet itself is sent by the caller; this only updates the
    /// modal bookkeeping so the tutorial is tracked alongside any other open
    /// modals.
    ///
    /// # Arguments
    /// * `com` - The interface component ID opened as the tutorial.
    ///
    /// # Side Effects
    /// * Sets `MODAL_TUT` and `self.modal_tutorial`.
    pub fn open_tutorial(&mut self, com: u16) {
        self.modal_state |= MODAL_TUT;
        self.modal_tutorial = Some(com);
    }

    /// Updates the player's active zone list if they have crossed a zone boundary.
    ///
    /// Compares the player's current zone coordinate with `last_zone` and calls
    /// `rebuild_zones` if they differ, then updates `last_zone`.
    ///
    /// # Side Effects
    /// * May call `self.build_area.rebuild_zones`.
    /// * Updates `self.last_zone`.
    pub fn update_map(&mut self) {
        let zone = CoordGrid::new(
            self.pathing.coord.zone_x() << 3,
            self.pathing.coord.y(),
            self.pathing.coord.zone_z() << 3,
        );
        if self.last_zone != zone {
            self.build_area.rebuild_zones(self.pathing.coord);
            self.last_zone = zone;
        }
    }

    /// Updates AFK zone tracking for the anti-macro/idle detection system.
    ///
    /// Increments the `last_afk_zone` counter (capped at 1000). If the player is still
    /// within one of the two tracked AFK zones, does nothing. Otherwise, records the
    /// current position as a new AFK zone. On a jump (`MoveSpeed::Instant`), the second
    /// zone slot is set directly; otherwise, a move made a jump by its distance included,
    /// the second zone inherits the first and the first is updated, as upstream's
    /// `moveSpeed === INSTANT && jump`.
    ///
    /// # Side Effects
    /// * Updates `self.last_afk_zone`, `self.afk_zones`, and `self.afk_event_ready`.
    pub fn update_afk_zones(&mut self) {
        self.last_afk_zone = self.last_afk_zone.saturating_add(1).min(1000);
        if self.within_afk_zone() {
            return;
        }
        let coord = CoordGrid::new(
            self.pathing.coord.x().wrapping_sub(10),
            0,
            self.pathing.coord.z().wrapping_sub(10),
        )
        .raw();
        if self.pathing.move_speed == MoveSpeed::Instant && self.pathing.jump {
            self.afk_zones[1] = coord;
        } else {
            self.afk_zones[1] = self.afk_zones[0];
        }
        self.afk_zones[0] = coord;
        self.last_afk_zone = 0;
    }

    /// Returns `true` once the player has stayed inside their AFK zones for 1000
    /// ticks. Aggressive NPCs with `check_afk` stop hunting such players.
    ///
    /// # Call Stack
    /// **Called by:** `Engine::check_afk`, `Engine::npc_hunt_players`
    #[inline(always)]
    pub fn zones_afk(&self) -> bool {
        self.last_afk_zone == 1000
    }

    /// Returns `true` if the player's current position is within either of the two
    /// tracked 21x21 AFK zones.
    ///
    /// # Call Stack
    /// **Called by:** `update_afk_zones`
    fn within_afk_zone(&self) -> bool {
        for &zone in &self.afk_zones {
            let coord = CoordGrid::from(zone);
            if CoordGrid::intersects(
                self.pathing.coord.x(),
                self.pathing.coord.z(),
                1,
                1,
                coord.x(),
                coord.z(),
                21,
                21,
            ) {
                return true;
            }
        }
        false
    }

    /// Resets the player's pathing and per-tick state for the start of a new tick.
    ///
    /// When `respawn` is `true`, also calls `unfocus` to reset orientation (used when
    /// the player respawns after death).
    ///
    /// Always resets: info masks, walk step, jump flag, teleport flag, move_clicked, walk/run
    /// directions, last coordinate, steps taken, protect flag, opcalled flag,
    /// ap_range_called flag and a jump's `MoveSpeed::Instant`. Also calls
    /// `set_face_entity` to update the face-entity mask.
    ///
    /// # Side Effects
    /// * Mutates pathing, info, state, and interaction fields.
    /// * Calls `unfocus` (if respawning) and `set_face_entity`.
    pub fn reset_pathing_entity(&mut self) {
        self.info.reset();
        self.pathing.reset(self.move_speed);
        if self.move_clicked {
            self.move_clicked = false;
        }
        if self.state.protect {
            self.state.protect = false;
        }
        if self.opcalled {
            self.opcalled = false;
        }
        if self.interaction.ap_range_called {
            self.interaction.ap_range_called = false;
        }
        self.set_face_entity();
    }

    /// Marks a move of more than two tiles this tick as a jump, as upstream's
    /// `validateDistanceWalked` does, unless it was a forced move
    /// (`p_exactmove`).
    pub fn validate_distance_walked(&mut self) {
        if self.info.masks & PlayerInfoProt::ExactMove as u16 == 0 {
            self.pathing.validate_distance_walked();
        }
    }

    /// Sets the speed the player's steps take this tick: the route's
    /// temporary speed (a ctrl-click, `p_temprun`) or the player's own. A
    /// jump keeps `Instant` for its tick. Before 647 a player without a run
    /// animation walks: none set yet, or a script took it away
    /// (`runanim(null)`).
    pub fn update_move_speed(&mut self) {
        if self.pathing.move_speed == MoveSpeed::Instant {
            return;
        }
        let speed = self.temp_move_speed.unwrap_or(self.move_speed);
        #[cfg(before_530)]
        let speed = if self.info.runanim.is_some_and(|anim| !anim.is_null()) {
            speed
        } else {
            MoveSpeed::Walk
        };
        self.pathing.move_speed = speed;
    }

    /// Recovers or depletes the player's run energy for the current tick.
    ///
    /// Run energy is held in hundredths of a percent, so the `0..=10000`
    /// range maps to the client's `0..=100` orb. The model mirrors the
    /// reference engine:
    ///
    /// * **Delayed** players are skipped -- energy is frozen for the duration
    ///   of a delay.
    /// * **Standing or taking a single step** (`steps_taken < 2`) recovers
    ///   `floor(agility / 9) + 8`, capped at the 10000 maximum.
    /// * **Running** (`steps_taken >= 2`) drains energy as a function of the
    ///   carried run weight in kilograms (`runweight / 1000`), clamped to
    ///   `0..=64`: `floor(67 + 67 * weight / 64)`, floored at 0.
    ///
    /// When energy is exhausted, run mode is forced off; below 1% (100 units)
    /// a temporary run is cancelled too. The depleted value itself is
    /// transmitted to the client later in the tick by the engine's run-energy
    /// stat sync.
    ///
    /// This type lives in `rs-entity` and has no access to the config cache,
    /// so it cannot write the client's `run` varp directly. Instead, a `true`
    /// return tells the engine-layer caller to push the new run state to the
    /// client (via `ActivePlayer::sync_run`).
    ///
    /// # Returns
    /// `true` if run mode was switched off this tick because energy hit zero --
    /// signaling the caller to sync the `run` varp. `false` otherwise.
    ///
    /// # Side Effects
    /// * Mutates `self.runenergy`, and may set `self.move_speed` to a walk or
    ///   cancel a temporary run.
    ///
    /// # Call Stack
    /// **Called by:** `Engine::process_player`
    pub fn update_energy(&mut self, free_world: bool) -> bool {
        // Only revision 647 reads the world type: agility gives nothing on a
        // free world there. Older revisions ignore it.
        #[cfg(not(since_647))]
        let _ = free_world;
        if self.state.delayed {
            return false;
        }

        if self.pathing.steps_taken < 2 {
            #[cfg(rev = "225")]
            let recovered = self.stats.base_levels[PlayerStat::Agility as usize] / 9 + 8;
            #[cfg(all(since_244, not(since_647)))]
            // https://runescape.wiki/w/Update:Agility_improved_and_bug_fixes
            let recovered = self.stats.base_levels[PlayerStat::Agility as usize] / 6 + 8;
            #[cfg(since_647)]
            let recovered = idle_energy_per_tick(
                self.stats.base_levels[PlayerStat::Agility as usize],
                free_world,
            );
            self.runenergy = (self.runenergy + recovered).min(10000);
        } else {
            let weight_kg = self.runweight as f64 / 1000.0;
            let clamp_weight = weight_kg.clamp(0.0, 64.0);
            let loss = (67.0 + (67.0 * clamp_weight) / 64.0) as u16;
            self.runenergy = self.runenergy.saturating_sub(loss);
        }

        // Only signal a varp sync on the actual on->off transition, so a player
        // running at empty energy does not re-transmit the run varp every tick.
        let mut run_disabled = false;
        if self.runenergy == 0 && self.move_speed == MoveSpeed::Run {
            self.move_speed = MoveSpeed::Walk;
            run_disabled = true;
        }
        if self.runenergy < 100 && self.temp_move_speed == Some(MoveSpeed::Run) {
            self.temp_move_speed = None;
        }
        run_disabled
    }

    /// Stores the public, private and trade chat filters as `public << 4 |
    /// private << 2 | trade`: on, friends, off, and for public chat hide.
    /// Returns `false`, storing nothing, when one is out of range.
    pub const fn set_chat_filters(&mut self, public: u8, private: u8, trade: u8) -> bool {
        if !chat_filters_valid(public, private, trade) {
            return false;
        }
        self.chat_filters = (public << 4) | (private << 2) | trade;
        true
    }

    pub const fn public_chat(&self) -> u8 {
        self.chat_filters >> 4
    }

    pub const fn private_chat(&self) -> u8 {
        (self.chat_filters >> 2) & 0x3
    }

    pub const fn trade_chat(&self) -> u8 {
        self.chat_filters & 0x3
    }

    /// Rev-647: settles this tick's MoveSpeed and TempMoveSpeed blocks.
    ///
    /// The client stores one move speed per player (MoveSpeed, 0x8) and plays
    /// each step at it, unless the same update carries a one-tick override
    /// (TempMoveSpeed, 0x800). `Class244.method1590` reads both masks before it
    /// applies the step, so the override wins and a MoveSpeed sent this tick
    /// already counts.
    ///
    /// So the stored type has to follow `move_speed` however it changes -- the
    /// run orb, `p_run`, or energy running out mid-run -- and any step at another
    /// speed needs the override: the odd last tile of a run is a walk, a
    /// ctrl-click run with run off is a run, and a jump is `Instant` (127),
    /// a move of more than two tiles included
    /// ([`validate_distance_walked`](Self::validate_distance_walked)). Without
    /// it the client plays a run as a walk to a tile two away. Any other
    /// teleport is a walk, which a forced move carries to its end tile.
    ///
    /// # Side Effects
    /// * May set `info.move_speed`/`info.temp_move_speed` and their mask bits.
    /// * Updates `client_move_speed`.
    ///
    /// # Call Stack
    /// **Called by:** `Engine::compute_player_info`, once every source of
    /// movement and run changes has had its turn for the tick.
    #[cfg(since_592)]
    pub fn sync_move_speeds(&mut self) {
        if self.client_move_speed != Some(self.move_speed) {
            self.client_move_speed = Some(self.move_speed);
            self.info.move_speed = Some(self.move_speed as u8);
            self.info.masks |= PlayerInfoProt::MoveSpeed as u16;
        }
        let step = if self.pathing.tele {
            if self.pathing.jump {
                MoveSpeed::Instant
            } else {
                MoveSpeed::Walk
            }
        } else if self.pathing.run_dir != -1 {
            MoveSpeed::Run
        } else if self.pathing.walk_dir != -1 {
            MoveSpeed::Walk
        } else {
            return;
        };
        if step != self.move_speed {
            self.info.temp_move_speed = Some(step as u8);
            self.info.masks |= PlayerInfoProt::TempMoveSpeed as u16;
        }
    }
}

#[cfg(test)]
mod move_speed_tests {
    use super::*;
    use std::iter;

    fn make_player() -> Player {
        let uid = PlayerUid::new("test".into(), Pid::new(1));
        let vars = VarSet::new(iter::empty());
        Player::new(uid, CoordGrid::new(3222, 0, 3222), vars, false)
    }

    /// A ctrl-click's speed holds for its route either way: a run with run
    /// off, and at 647 a walk with run on.
    #[test]
    fn a_temporary_speed_wins_for_its_route() {
        let mut p = make_player();
        p.info.runanim = Some(TypeId::new(824));
        for (own, temp) in [
            (MoveSpeed::Walk, MoveSpeed::Run),
            (MoveSpeed::Run, MoveSpeed::Walk),
        ] {
            p.move_speed = own;
            p.temp_move_speed = Some(temp);
            p.update_move_speed();
            assert_eq!(p.pathing.move_speed, temp);
            p.temp_move_speed = None;
            p.update_move_speed();
            assert_eq!(p.pathing.move_speed, own);
        }
    }

    /// `runanim(null)` is how 289 content stops a player running (the
    /// Fishing Trawler's sinking boat, `~playerwalk`); the reference walks
    /// them at `runanim === -1`.
    #[cfg(before_530)]
    #[test]
    fn no_run_animation_walks() {
        let mut p = make_player();
        p.move_speed = MoveSpeed::Run;
        p.update_move_speed();
        assert_eq!(p.pathing.move_speed, MoveSpeed::Walk, "none set yet");
        p.info.runanim = Some(TypeId::new(824));
        p.update_move_speed();
        assert_eq!(p.pathing.move_speed, MoveSpeed::Run);
        p.info.runanim = Some(TypeId::NULL);
        p.update_move_speed();
        assert_eq!(p.pathing.move_speed, MoveSpeed::Walk, "runanim(null)");
        p.move_speed = MoveSpeed::Walk;
        p.temp_move_speed = Some(MoveSpeed::Run);
        p.update_move_speed();
        assert_eq!(p.pathing.move_speed, MoveSpeed::Walk, "a ctrl-click too");
    }

    /// A jump keeps `Instant` through the movement phase, so the player takes
    /// no steps that tick, and the tick's reset gives it its own speed back.
    #[test]
    fn a_jump_takes_no_steps_on_its_tick() {
        rsmod::allocate_if_absent(3222, 3222, 0);
        rsmod::allocate_if_absent(3224, 3222, 0);
        let mut p = make_player();
        p.info.runanim = Some(TypeId::new(824));
        p.move_speed = MoveSpeed::Run;
        p.reset_pathing_entity();
        p.pathing
            .teleport(CoordGrid::new(3223, 0, 3222), false)
            .unwrap();
        assert!(!p.pathing.jump);
        p.pathing
            .teleport(CoordGrid::new(3222, 0, 3222), true)
            .unwrap();
        assert!(p.pathing.jump);
        p.pathing.queue_waypoint(CoordGrid::new(3226, 0, 3222));
        p.update_move_speed();
        assert!(
            !p.pathing
                .process_movement(true, &mut p.info, FocusKind::Player)
        );
        assert_eq!(p.pathing.coord, CoordGrid::new(3222, 0, 3222));
        p.reset_pathing_entity();
        p.update_move_speed();
        assert!(
            p.pathing
                .process_movement(true, &mut p.info, FocusKind::Player)
        );
        assert_eq!(
            p.pathing.coord,
            CoordGrid::new(3224, 0, 3222),
            "runs the next"
        );
        rsmod::allocate_if_absent(3224, 3222, 1);
        p.pathing
            .teleport(CoordGrid::new(3224, 1, 3222), false)
            .unwrap();
        assert!(p.pathing.jump);
        assert_eq!(p.pathing.move_speed, MoveSpeed::Instant);
    }

    /// A move of more than two tiles in a tick is a jump, as upstream's
    /// `validateDistanceWalked`, unless it was a forced move; but not a jump's
    /// `Instant`, so it takes its steps.
    #[test]
    fn a_move_of_more_than_two_tiles_is_a_jump() {
        for (x, forced, jump) in [
            (3224, false, false),
            (3225, false, true),
            (3225, true, false),
        ] {
            let mut p = make_player();
            p.pathing.jump = false;
            p.pathing.coord = CoordGrid::new(x, 0, 3222);
            if forced {
                p.info.masks |= PlayerInfoProt::ExactMove as u16;
            }
            p.validate_distance_walked();
            assert_eq!(p.pathing.jump, jump, "to {x}, forced {forced}");
            assert_eq!(p.pathing.move_speed, MoveSpeed::Walk);
        }
    }

    /// Footprint to footprint: a 2x2 npc three tiles on leaves a gap of two.
    #[test]
    fn a_big_entity_measures_from_its_edge() {
        let mut pathing = PathingEntity::new(
            CoordGrid::new(3222, 0, 3222),
            2,
            MoveRestrict::Normal,
            MoveStrategy::Naive,
        );
        pathing.jump = false;
        pathing.coord = CoordGrid::new(3225, 0, 3222);
        pathing.validate_distance_walked();
        assert!(!pathing.jump);
        pathing.coord = CoordGrid::new(3226, 0, 3222);
        pathing.validate_distance_walked();
        assert!(pathing.jump);
    }
}

#[cfg(all(test, since_592))]
mod move_speed_block_tests {
    use super::*;
    use std::iter;

    fn make_player() -> Player {
        let uid = PlayerUid::new("test".into(), Pid::new(1));
        let vars = VarSet::new(iter::empty());
        Player::new(uid, CoordGrid::new(3222, 0, 3222), vars, false)
    }

    /// One tick: clear last tick's blocks, take the given step, settle.
    fn tick(p: &mut Player, walk_dir: i8, run_dir: i8, tele: bool) {
        p.info.masks = 0;
        p.info.move_speed = None;
        p.info.temp_move_speed = None;
        p.pathing.walk_dir = walk_dir;
        p.pathing.run_dir = run_dir;
        p.pathing.tele = tele;
        p.sync_move_speeds();
    }

    fn stored(p: &Player) -> Option<u8> {
        (p.info.masks & (PlayerInfoProt::MoveSpeed as u16) != 0).then(|| p.info.move_speed.unwrap())
    }

    fn temp(p: &Player) -> Option<u8> {
        (p.info.masks & (PlayerInfoProt::TempMoveSpeed as u16) != 0)
            .then(|| p.info.temp_move_speed.unwrap())
    }

    #[test]
    fn the_first_update_of_a_session_sends_the_stored_type() {
        let mut p = make_player();
        tick(&mut p, -1, -1, false);
        assert_eq!(stored(&p), Some(MoveSpeed::Walk as u8));
        tick(&mut p, -1, -1, false);
        assert_eq!(stored(&p), None, "unchanged, so not resent");
    }

    #[test]
    fn toggling_run_resends_the_stored_type() {
        let mut p = make_player();
        tick(&mut p, -1, -1, false);
        p.move_speed = MoveSpeed::Run;
        tick(&mut p, 1, 1, false);
        assert_eq!(stored(&p), Some(MoveSpeed::Run as u8));
        assert_eq!(temp(&p), None, "a run step at run mode needs no override");
        p.move_speed = MoveSpeed::Walk;
        tick(&mut p, 1, -1, false);
        assert_eq!(stored(&p), Some(MoveSpeed::Walk as u8));
        assert_eq!(temp(&p), None);
    }

    /// Energy runs out during a run step: `update_energy` turns run off in
    /// the same tick, so the client is told "walk" and has to be told this
    /// one step was still a run.
    #[test]
    fn a_run_step_on_the_tick_energy_runs_out_is_still_a_run() {
        let mut p = make_player();
        p.move_speed = MoveSpeed::Run;
        tick(&mut p, -1, -1, false);
        p.runenergy = 50;
        p.pathing.steps_taken = 2;
        assert!(p.update_energy(false));
        tick(&mut p, 1, 1, false);
        assert_eq!(stored(&p), Some(MoveSpeed::Walk as u8));
        assert_eq!(temp(&p), Some(MoveSpeed::Run as u8));
    }

    #[test]
    fn the_odd_last_tile_of_a_run_is_a_walk() {
        let mut p = make_player();
        p.move_speed = MoveSpeed::Run;
        tick(&mut p, 1, -1, false);
        assert_eq!(temp(&p), Some(MoveSpeed::Walk as u8));
    }

    #[test]
    fn a_ctrl_click_run_with_run_off_is_a_run() {
        let mut p = make_player();
        tick(&mut p, 1, 1, false);
        assert_eq!(temp(&p), Some(MoveSpeed::Run as u8));
    }

    #[test]
    fn a_jump_is_placed() {
        for speed in [MoveSpeed::Walk, MoveSpeed::Run] {
            for x in [3223, 3232] {
                let mut p = make_player();
                p.move_speed = speed;
                p.pathing.jump = true;
                p.pathing.coord = CoordGrid::new(x, 0, 3222);
                tick(&mut p, -1, -1, true);
                let want = Some(MoveSpeed::Instant as u8);
                assert_eq!(temp(&p), want, "{speed:?} to {x}");
            }
        }
    }

    /// A door's step: `p_teleport` one tile, walked as 289's client walks it.
    #[test]
    fn a_door_step_is_walked() {
        for speed in [MoveSpeed::Walk, MoveSpeed::Run] {
            let mut p = make_player();
            p.move_speed = speed;
            p.pathing.jump = false;
            p.pathing.coord = CoordGrid::new(3223, 0, 3222);
            p.validate_distance_walked();
            tick(&mut p, -1, -1, true);
            let want = (speed == MoveSpeed::Run).then_some(MoveSpeed::Walk as u8);
            assert_eq!(temp(&p), want, "{speed:?}");
        }
    }

    /// A `p_teleport` more than two tiles off is a jump by its distance.
    #[test]
    fn a_long_teleport_is_placed() {
        let mut p = make_player();
        p.pathing.jump = false;
        p.pathing.coord = CoordGrid::new(3232, 0, 3222);
        p.validate_distance_walked();
        tick(&mut p, -1, -1, true);
        assert_eq!(temp(&p), Some(MoveSpeed::Instant as u8));
    }

    /// `p_exactmove` over a wall three tiles deep: the player is on the far
    /// tile at once, and the forced move carries the model there.
    #[test]
    fn a_forced_move_of_any_length_is_not_placed() {
        for speed in [MoveSpeed::Walk, MoveSpeed::Run] {
            let mut p = make_player();
            p.move_speed = speed;
            p.pathing.jump = false;
            p.pathing.coord = CoordGrid::new(3222, 0, 3225);
            p.info.masks = PlayerInfoProt::ExactMove as u16;
            p.info.temp_move_speed = None;
            p.pathing.tele = true;
            p.validate_distance_walked();
            p.sync_move_speeds();
            let want = (speed == MoveSpeed::Run).then_some(MoveSpeed::Walk as u8);
            assert_eq!(temp(&p), want, "{speed:?}: a step, not 127");
        }
    }

    #[test]
    fn standing_still_sends_no_override() {
        let mut p = make_player();
        p.move_speed = MoveSpeed::Run;
        tick(&mut p, -1, -1, false);
        assert_eq!(temp(&p), None);
    }
}

#[cfg(test)]
mod combat_level_tests {
    use super::*;
    use std::iter;

    /// Faithful copy of the original f64 combat-level formula, parameterized by
    /// the already-reduced sums. This is the reference the integer rewrite of
    /// `get_combat_level` must reproduce exactly.
    fn float_ref(base_sum: u32, melee_sum: u32, range_sum: u32, magic_sum: u32) -> u8 {
        let base = 0.25 * base_sum as f64;
        let melee = 0.325 * melee_sum as f64;
        let range = 0.325 * range_sum as f64;
        let magic = 0.325 * magic_sum as f64;
        (base + melee.max(range).max(magic)).floor() as u8
    }

    /// The integer core of `Player::get_combat_level` (kept in sync with it).
    fn int_impl(base_sum: u32, max_sum: u32) -> u8 {
        let numerator =
            (base_sum << 3) + (base_sum << 1) + (max_sum << 3) + (max_sum << 2) + max_sum;
        (numerator / 40) as u8
    }

    /// Exhaustively proves the integer formula is bit-identical to the f64 one
    /// over the entire reachable domain. The result depends only on:
    ///   base_sum = Defence + Hitpoints + floor(Prayer/2)  <= 99+99+49 = 247
    ///   max_sum  = max(Atk+Str, floor(Rng/2)+Rng, ...)    <= 99+99    = 198
    /// 0.325 is not exactly representable in f64, so this is the test that
    /// guarantees no boundary case rounds differently.
    #[test]
    fn integer_combat_level_matches_float() {
        for base_sum in 0..=247u32 {
            for max_sum in 0..=198u32 {
                assert_eq!(
                    int_impl(base_sum, max_sum),
                    float_ref(base_sum, max_sum, 0, 0),
                    "mismatch at base_sum={base_sum} max_sum={max_sum}",
                );
            }
        }
    }

    fn player_with(levels: [u8; 7]) -> Player {
        let uid = PlayerUid::new("test".into(), Pid::new(1));
        let varps = VarSet::new(iter::empty());
        let mut player = Player::new(uid, CoordGrid::new(3222, 0, 3222), varps, false);
        // [Attack, Defence, Strength, Hitpoints, Ranged, Prayer, Magic]
        for (i, &lvl) in levels.iter().enumerate() {
            player.stats.base_levels[i] = lvl as u16;
        }
        player
    }

    /// 2011's (2011 wiki, Combat level, 18 May 2011): on a members' world Summoning counts
    /// outside the Wilderness and is shown apart in it ("79+6"); a free world leaves it out.
    #[cfg(all(since_647, before_742))]
    #[test]
    fn summoning_is_shown_apart_in_the_wilderness() {
        let mut p = player_with([60, 60, 60, 60, 1, 60, 1]);
        p.stats.base_levels[STAT_ANIMALLORE] = 80;
        let without = p.combat_level_counting(false);
        let with = p.get_combat_level();
        assert!(with > without);
        assert_eq!(p.appearance_levels(true), (with, with), "outside it counts");
        assert_eq!(
            p.appearance_levels(false),
            (without, without),
            "a free world has none"
        );
        p.pvp_range = 20;
        assert_eq!(
            p.appearance_levels(true),
            (without, with),
            "shown as without+extra"
        );
        assert_eq!(p.appearance_levels(false), (without, without));
    }

    /// 2011's: half the Summoning level joins Defence, Constitution and half Prayer (2011 wiki,
    /// Combat level, 18 May 2011); all 99s is 138.
    #[cfg(since_647)]
    #[test]
    fn summoning_counts_towards_combat_level() {
        let mut p = player_with([99, 99, 99, 99, 99, 99, 99]);
        assert_eq!(p.get_combat_level(), 126);
        p.stats.base_levels[STAT_ANIMALLORE] = 99;
        assert_eq!(p.get_combat_level(), 138);
        let mut p = player_with([40, 1, 50, 40, 1, 43, 1]);
        let before = p.get_combat_level();
        p.stats.base_levels[STAT_ANIMALLORE] = 1;
        assert_eq!(p.get_combat_level(), before);
    }

    /// Binds the real `get_combat_level` to the float reference for a spread of
    /// melee / ranged / magic / mixed profiles (so a future edit to the function
    /// that drifts from the verified math is caught here, not on the wire).
    #[test]
    fn real_function_matches_float_ref() {
        let cases = [
            [1, 1, 1, 1, 1, 1, 1],
            [99, 99, 99, 99, 99, 99, 99],
            [40, 1, 50, 40, 1, 43, 1],
            [1, 70, 1, 80, 99, 52, 1],
            [1, 70, 1, 80, 1, 52, 94],
            [70, 70, 70, 70, 70, 70, 70],
            [60, 60, 75, 73, 1, 44, 1],
        ];
        for c in cases {
            let p = player_with(c);
            let base_sum = c[1] as u32 + c[3] as u32 + (c[5] as u32 >> 1);
            let melee = c[0] as u32 + c[2] as u32;
            let range = (c[4] as u32 >> 1) + c[4] as u32;
            let magic = (c[6] as u32 >> 1) + c[6] as u32;
            assert_eq!(
                p.get_combat_level(),
                float_ref(base_sum, melee, range, magic),
                "real get_combat_level disagrees with float ref for {c:?}",
            );
        }
    }
}

#[cfg(test)]
mod afk_zone_tests {
    use super::*;
    use std::iter;

    /// `zones_afk` turns on after 1000 ticks inside the AFK zones and resets
    /// once the player leaves them, like 2004scape's `zonesAfk()`.
    #[test]
    fn zones_afk_after_1000_ticks_in_place() {
        let uid = PlayerUid::new("test".into(), Pid::new(1));
        let varps = VarSet::new(iter::empty());
        let mut player = Player::new(uid, CoordGrid::new(3222, 0, 3222), varps, false);

        // First tick records the zone and resets the counter.
        player.update_afk_zones();
        assert_eq!(player.last_afk_zone, 0);

        for _ in 0..999 {
            player.update_afk_zones();
        }
        assert!(!player.zones_afk());
        player.update_afk_zones();
        assert!(player.zones_afk());

        // Walking out of both zones resets it.
        player.pathing.coord = CoordGrid::new(3300, 0, 3300);
        player.update_afk_zones();
        assert!(!player.zones_afk());
    }

    /// Only a jump's `Instant` drops the zone the player left, as upstream's
    /// `moveSpeed === INSTANT && jump`: a move that is a jump by its distance
    /// keeps it.
    #[test]
    fn only_a_real_jump_drops_the_zone_left() {
        let uid = PlayerUid::new("test".into(), Pid::new(1));
        let varps = VarSet::new(iter::empty());
        let mut player = Player::new(uid, CoordGrid::new(3222, 0, 3222), varps, false);
        player.update_afk_zones();
        let first = player.afk_zones[0];

        player.pathing.coord = CoordGrid::new(3300, 0, 3300);
        player.pathing.jump = true;
        player.update_afk_zones();
        assert_eq!(player.afk_zones[1], first, "kept");

        player.pathing.coord = CoordGrid::new(3400, 0, 3400);
        player.pathing.jump();
        player.update_afk_zones();
        assert_eq!(player.afk_zones[1], player.afk_zones[0], "dropped");
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;
    use crate::interaction::InteractionTarget;
    use rs_pack::types::{LocAngle, LocLayer, LocShape};
    use rs_util::{LocSerial, Nid, ObjSerial};
    use rs_vm::trigger::ServerTriggerType;
    use std::iter;

    fn make_player() -> Player {
        let uid = PlayerUid::new("test".into(), Pid::new(1));
        let vars = VarSet::new(iter::empty());
        Player::new(uid, CoordGrid::new(3222, 0, 3222), vars, false)
    }

    fn obj_target() -> InteractionTarget {
        InteractionTarget::Obj {
            coord: CoordGrid::new(3225, 0, 3222),
            id: TypeId::new(100),
            serial: ObjSerial::FIRST,
        }
    }

    fn loc_target() -> InteractionTarget {
        InteractionTarget::Loc {
            coord: CoordGrid::new(3225, 0, 3222),
            id: TypeId::new(200),
            width: 1,
            length: 1,
            shape: LocShape::CentrepieceStraight,
            angle: LocAngle::North,
            layer: LocLayer::Ground,
            serial: LocSerial::FIRST,
        }
    }

    // ---- set_interaction ----

    #[test]
    fn set_interaction_stores_target() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        assert!(p.interaction.target.is_some());
        assert_eq!(
            p.interaction.target_op,
            Some(ServerTriggerType::ApObj1 as u8)
        );
    }

    #[test]
    fn set_interaction_resets_ap_range() {
        let mut p = make_player();
        p.interaction.ap_range = Some(5);
        p.interaction.ap_range_called = true;
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        assert_eq!(p.interaction.ap_range, Some(10));
        assert!(!p.interaction.ap_range_called);
    }

    #[test]
    fn set_interaction_stores_obj_type_as_subject() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        assert_eq!(p.interaction.target_subject_type, Some(TypeId::new(100))); // obj id
    }

    #[test]
    fn set_interaction_stores_loc_type_as_subject() {
        let mut p = make_player();
        p.set_interaction(loc_target(), ServerTriggerType::ApLoc1 as u8, true);
        assert_eq!(p.interaction.target_subject_type, Some(TypeId::new(200))); // loc id
    }

    #[test]
    fn set_interaction_npc_has_no_subject_type() {
        let mut p = make_player();
        p.set_interaction(
            InteractionTarget::Npc { nid: Nid::new(5) },
            ServerTriggerType::ApNpc1 as u8,
            true,
        );
        assert_eq!(p.interaction.target_subject_type, None);
    }

    #[test]
    fn set_interaction_player_has_no_subject_type() {
        let mut p = make_player();
        p.set_interaction(
            InteractionTarget::Player { pid: Pid::new(2) },
            ServerTriggerType::ApPlayer1 as u8,
            true,
        );
        assert_eq!(p.interaction.target_subject_type, None);
    }

    #[test]
    fn set_interaction_clears_subject_com() {
        let mut p = make_player();
        p.interaction.target_subject_com = Some(ComId::new(42));
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        assert_eq!(p.interaction.target_subject_com, None);
    }

    // ---- inventory transmit bindings (rev 647: whole component hashes) ----

    /// `inventory:inv` (149:0) and the bank's component 0 (762:0) share a
    /// component index. Cut to 16 bits they were the same key, so stopping one
    /// stopped the other.
    #[cfg(since_530)]
    #[test]
    fn stopping_one_component_leaves_another_with_the_same_index() {
        let mut p = make_player();
        let backpack = ComId::new(149 << 16);
        let bank = ComId::new(762 << 16);
        p.inv_transmits
            .entry(TypeId::new(93))
            .or_default()
            .push(backpack);
        p.inv_transmits
            .entry(TypeId::new(95))
            .or_default()
            .push(bank);
        p.clear_inv_transmits(bank);
        assert_eq!(p.inv_transmits[&TypeId::new(93)], vec![backpack]);
        assert!(!p.inv_transmits.contains_key(&TypeId::new(95)));
    }

    /// An inventory no component transmits any more is dropped and forgotten,
    /// so it stops going out and the next transmit sends it whole; one still
    /// transmitted elsewhere is kept.
    #[cfg(since_592)]
    #[test]
    fn an_inventory_nothing_transmits_is_forgotten() {
        let mut p = make_player();
        let backpack = ComId::new(149 << 16);
        let shop_side = ComId::new(621 << 16);
        let shop = ComId::new(620 << 16 | 25);
        p.inv_transmits
            .entry(TypeId::new(93))
            .or_default()
            .extend([backpack, shop_side]);
        p.inv_transmits
            .entry(TypeId::new(1))
            .or_default()
            .push(shop);
        p.inv_first_seen.extend([93, 1]);
        p.clear_inv_transmits(shop_side);
        p.clear_inv_transmits(shop);
        assert_eq!(p.inv_transmits[&TypeId::new(93)], vec![backpack]);
        assert!(p.inv_first_seen.contains(&93), "the backpack is still out");
        assert!(
            !p.inv_transmits.contains_key(&TypeId::new(1)),
            "the shop is dropped"
        );
        assert!(!p.inv_first_seen.contains(&1), "and goes whole next time");
    }

    /// Another player's inv is forgotten once no component shows it (a
    /// trade's other offer, when its screen closes), and kept while one does
    /// (the trade's confirm screen, after the offer screen stops).
    #[cfg(since_530)]
    #[test]
    fn another_players_inventory_nothing_shows_is_forgotten() {
        let mut p = make_player();
        let offer_screen = ComId::new(335 << 16 | 34);
        let confirm_screen = ComId::new(334 << 16 | 34);
        p.inv_other_transmits
            .insert(offer_screen, (7, TypeId::new(90)));
        p.inv_other_transmits
            .insert(confirm_screen, (7, TypeId::new(90)));
        p.inv_other_first_seen.insert(90);
        p.clear_inv_transmits(offer_screen);
        assert!(
            p.inv_other_first_seen.contains(&90),
            "the confirm screen shows it"
        );
        p.clear_inv_transmits(confirm_screen);
        assert!(p.inv_other_transmits.is_empty());
        assert!(
            !p.inv_other_first_seen.contains(&90),
            "and goes whole next time"
        );
    }

    // ---- clear_interaction ----

    #[test]
    fn clear_interaction_removes_target() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        p.clear_interaction();
        assert!(p.interaction.target.is_none());
    }

    #[test]
    fn clear_interaction_resets_all_fields() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj3 as u8, true);
        p.interaction.ap_range = Some(5);
        p.interaction.ap_range_called = true;
        p.clear_interaction();
        assert_eq!(p.interaction.target_op, None);
        assert_eq!(p.interaction.target_subject_type, None);
        assert_eq!(p.interaction.target_subject_com, None);
        assert_eq!(p.interaction.ap_range, Some(10));
        assert!(!p.interaction.ap_range_called);
    }

    // ---- has_interaction ----

    #[test]
    fn has_interaction_false_when_no_target() {
        let p = make_player();
        assert!(!p.has_interaction());
    }

    #[test]
    fn has_interaction_true_when_target_set() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        assert!(p.has_interaction());
    }

    #[test]
    fn has_interaction_false_after_clear() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        p.clear_interaction();
        assert!(!p.has_interaction());
    }

    // ---- can_access ----

    #[test]
    fn can_access_true_by_default() {
        let p = make_player();
        assert!(p.can_access());
    }

    #[test]
    fn can_access_false_when_protected() {
        let mut p = make_player();
        p.state.protect = true;
        assert!(!p.can_access());
    }

    #[test]
    fn can_access_false_when_delayed() {
        let mut p = make_player();
        p.state.delayed = true;
        assert!(!p.can_access());
    }

    #[test]
    fn can_access_false_when_modal_open() {
        let mut p = make_player();
        p.modal_state = MODAL_MAIN;
        assert!(!p.can_access());
    }

    // ---- next_target ----

    #[test]
    fn next_target_none_by_default() {
        let p = make_player();
        assert!(p.next_target.is_none());
    }

    #[test]
    fn next_target_take_clears_it() {
        let mut p = make_player();
        p.next_target = Some(obj_target());
        let taken = p.next_target.take();
        assert!(taken.is_some());
        assert!(p.next_target.is_none());
    }

    // ---- reset_pathing_entity ----

    #[test]
    fn reset_clears_ap_range_called() {
        let mut p = make_player();
        p.interaction.ap_range_called = true;
        p.reset_pathing_entity();
        assert!(!p.interaction.ap_range_called);
    }

    #[test]
    fn reset_clears_opcalled() {
        let mut p = make_player();
        p.opcalled = true;
        p.reset_pathing_entity();
        assert!(!p.opcalled);
    }

    #[test]
    fn reset_clears_steps_taken() {
        let mut p = make_player();
        p.pathing.steps_taken = 5;
        p.reset_pathing_entity();
        assert_eq!(p.pathing.steps_taken, 0);
    }

    #[test]
    fn reset_clears_walk_dir() {
        let mut p = make_player();
        p.pathing.walk_dir = 4;
        p.reset_pathing_entity();
        assert_eq!(p.pathing.walk_dir, -1);
    }

    #[test]
    fn reset_does_not_clear_interaction() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        p.reset_pathing_entity();
        assert!(p.interaction.target.is_some());
    }

    #[test]
    fn reset_does_not_clear_waypoints() {
        let mut p = make_player();
        p.pathing.queue_waypoint(CoordGrid::new(3225, 0, 3222));
        assert!(p.pathing.has_waypoints());
        p.reset_pathing_entity();
        assert!(p.pathing.has_waypoints());
    }

    // ---- waypoints ----

    #[test]
    fn no_waypoints_by_default() {
        let p = make_player();
        assert!(!p.pathing.has_waypoints());
    }

    #[test]
    fn queue_waypoint_sets_waypoints() {
        let mut p = make_player();
        p.pathing.queue_waypoint(CoordGrid::new(3225, 0, 3222));
        assert!(p.pathing.has_waypoints());
        assert_eq!(p.pathing.waypoints.index, 0);
    }

    #[test]
    fn clear_waypoints_removes_them() {
        let mut p = make_player();
        p.pathing.queue_waypoint(CoordGrid::new(3225, 0, 3222));
        p.clear_waypoints();
        assert!(!p.pathing.has_waypoints());
    }

    #[test]
    fn queue_waypoints_reverses_input() {
        let mut p = make_player();
        let wp = [
            CoordGrid::new(3223, 0, 3222).raw(),
            CoordGrid::new(3224, 0, 3222).raw(),
            CoordGrid::new(3225, 0, 3222).raw(),
        ];
        p.pathing.queue_waypoints(&wp);
        assert_eq!(p.pathing.waypoints.index, 2);
        // first walked = waypoints[2] = wp[0] (reversed)
        let first = p.pathing.waypoints[2];
        assert_eq!(first.x(), 3223);
    }

    // ---- trigger arithmetic ----

    #[test]
    fn ap_to_op_offset_is_7() {
        assert_eq!(
            ServerTriggerType::OpObj1 as u8 - ServerTriggerType::ApObj1 as u8,
            7
        );
        assert_eq!(
            ServerTriggerType::OpLoc1 as u8 - ServerTriggerType::ApLoc1 as u8,
            7
        );
        assert_eq!(
            ServerTriggerType::OpNpc1 as u8 - ServerTriggerType::ApNpc1 as u8,
            7
        );
        assert_eq!(
            ServerTriggerType::OpPlayer1 as u8 - ServerTriggerType::ApPlayer1 as u8,
            7
        );
    }

    #[test]
    fn ap_triggers_are_sequential() {
        assert_eq!(
            ServerTriggerType::ApObj2 as u8,
            ServerTriggerType::ApObj1 as u8 + 1
        );
        assert_eq!(
            ServerTriggerType::ApObj3 as u8,
            ServerTriggerType::ApObj1 as u8 + 2
        );
        assert_eq!(
            ServerTriggerType::ApObj4 as u8,
            ServerTriggerType::ApObj1 as u8 + 3
        );
        assert_eq!(
            ServerTriggerType::ApObj5 as u8,
            ServerTriggerType::ApObj1 as u8 + 4
        );
    }

    #[test]
    fn op_triggers_are_sequential() {
        assert_eq!(
            ServerTriggerType::OpLoc2 as u8,
            ServerTriggerType::OpLoc1 as u8 + 1
        );
        assert_eq!(
            ServerTriggerType::OpLoc3 as u8,
            ServerTriggerType::OpLoc1 as u8 + 2
        );
        assert_eq!(
            ServerTriggerType::OpLoc4 as u8,
            ServerTriggerType::OpLoc1 as u8 + 3
        );
        assert_eq!(
            ServerTriggerType::OpLoc5 as u8,
            ServerTriggerType::OpLoc1 as u8 + 4
        );
    }

    // ============================================================
    // Integration-style state machine tests
    // These simulate what process_interaction does tick-by-tick
    // by manipulating Player state directly.
    // ============================================================

    /// Simulates the cleanup phase at the end of process_interaction:
    /// if next_target is set, swap it in; else if interacted && !ap_range_called, clear.
    fn simulate_interaction_cleanup(p: &mut Player, interacted: bool) {
        if p.next_target.is_some() {
            p.interaction.target = p.next_target.take();
        } else if interacted && !p.interaction.ap_range_called {
            p.clear_interaction();
        }
    }

    // ---- Woodcutting pattern: p_oploc keeps interaction alive ----

    #[test]
    fn woodcutting_p_oploc_persists_interaction() {
        let mut p = make_player();

        // OpLoc handler sets interaction
        p.set_interaction(loc_target(), ServerTriggerType::ApLoc1 as u8, true);

        // OP fires, script calls p_oploc → sets next_target
        p.next_target = Some(loc_target());
        simulate_interaction_cleanup(&mut p, true);

        // Interaction persists via next_target
        assert!(p.interaction.target.is_some());
    }

    #[test]
    fn woodcutting_no_p_oploc_clears_interaction() {
        let mut p = make_player();
        p.set_interaction(loc_target(), ServerTriggerType::ApLoc1 as u8, true);

        // OP fires, script does NOT call p_oploc
        // next_target stays None
        simulate_interaction_cleanup(&mut p, true);

        // Interaction cleared
        assert!(p.interaction.target.is_none());
    }

    // ---- Firemaking pattern: world_delay after OP ----

    #[test]
    fn world_delay_no_p_opobj_clears_interaction() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj4 as u8, true);

        // OP fires, script calls world_delay (no p_opobj)
        // Script suspended to world queue, next_target = None
        simulate_interaction_cleanup(&mut p, true);

        // Interaction cleared - won't re-trigger OP next tick
        assert!(p.interaction.target.is_none());
    }

    #[test]
    fn firemaking_cycle_p_opobj_then_world_delay() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj4 as u8, true);

        // Tick 1-3: script calls p_opobj(4) to retry
        for _ in 0..3 {
            p.next_target = Some(obj_target()); // p_opobj sets this
            simulate_interaction_cleanup(&mut p, true);
            assert!(
                p.interaction.target.is_some(),
                "interaction should persist via p_opobj"
            );
            p.reset_pathing_entity(); // between ticks
        }

        // Tick 4: fire succeeds, script calls world_delay (no p_opobj)
        p.next_target = None;
        simulate_interaction_cleanup(&mut p, true);
        assert!(
            p.interaction.target.is_none(),
            "interaction should clear after world_delay"
        );
    }

    // ---- ap_range_called lifecycle ----

    #[test]
    fn ap_range_called_survives_within_tick() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);

        // AP trigger calls p_aprange
        p.interaction.ap_range = Some(10);
        p.interaction.ap_range_called = true;

        // OP fires, interacted = true, but ap_range_called prevents clear
        simulate_interaction_cleanup(&mut p, true);
        assert!(
            p.interaction.target.is_some(),
            "ap_range_called should prevent clear within tick"
        );
    }

    #[test]
    fn ap_range_called_reset_between_ticks() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);

        // Tick 1: AP sets ap_range_called, OP fires
        p.interaction.ap_range_called = true;
        simulate_interaction_cleanup(&mut p, true);
        assert!(p.interaction.target.is_some());

        // Between ticks: reset
        p.reset_pathing_entity();
        assert!(
            !p.interaction.ap_range_called,
            "reset should clear ap_range_called"
        );

        // Tick 2: no AP trigger (no ap_range_called set), OP fires again
        // If next_target is None, interaction should clear
        simulate_interaction_cleanup(&mut p, true);
        assert!(
            p.interaction.target.is_none(),
            "should clear after reset + no ap_range_called"
        );
    }

    // ---- active_script take vs clone (world suspend fix) ----
    // The fix: use .take() instead of .clone() when resuming active_script.
    // .take() moves ownership so there's only one copy.
    // .clone() leaves the original, causing repeated execution.
    // (Cannot unit test without Script construction - tested implicitly by engine.)

    // ---- Multi-tick interaction lifecycle ----

    #[test]
    fn full_obj_interaction_lifecycle() {
        let mut p = make_player();

        // Tick 0: Client clicks obj, handler sets interaction
        p.set_interaction(obj_target(), ServerTriggerType::ApObj3 as u8, true);
        p.opcalled = true;
        assert!(p.has_interaction());

        // Simulate process_in: opcalled reset at start of decode
        p.opcalled = false;

        // Tick 1: process_interaction - player walks, OP not yet in range
        p.pathing.steps_taken = 1; // walked
        simulate_interaction_cleanup(&mut p, false); // didn't interact
        assert!(
            p.interaction.target.is_some(),
            "target persists while walking"
        );

        // Between ticks
        p.reset_pathing_entity();

        // Tick 2: arrive, OP fires, script runs (pickup)
        p.pathing.steps_taken = 0;
        simulate_interaction_cleanup(&mut p, true); // interacted, no next_target
        assert!(
            p.interaction.target.is_none(),
            "interaction clears after successful OP"
        );
    }

    #[test]
    fn loc_interaction_with_p_oploc_chain() {
        let mut p = make_player();

        // Click door
        p.set_interaction(loc_target(), ServerTriggerType::ApLoc1 as u8, true);

        // Tick 1: OP fires, script calls p_oploc(1) to chain
        p.next_target = Some(loc_target());
        simulate_interaction_cleanup(&mut p, true);
        assert!(p.interaction.target.is_some(), "p_oploc chains interaction");

        p.reset_pathing_entity();

        // Tick 2: OP fires again, script finishes without p_oploc
        p.next_target = None;
        simulate_interaction_cleanup(&mut p, true);
        assert!(
            p.interaction.target.is_none(),
            "interaction clears when chain ends"
        );
    }

    // ---- "I can't reach that!" conditions ----

    #[test]
    fn cant_reach_requires_all_three_conditions() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);

        // All three must be true: !interacted && !has_waypoints && steps_taken == 0
        let interacted = false;
        let cant_reach = !interacted && !p.pathing.has_waypoints() && p.pathing.steps_taken == 0;
        assert!(cant_reach);
    }

    #[test]
    fn steps_taken_prevents_cant_reach() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        p.pathing.steps_taken = 1;

        let interacted = false;
        let cant_reach = !interacted && !p.pathing.has_waypoints() && p.pathing.steps_taken == 0;
        assert!(!cant_reach, "steps_taken > 0 prevents the message");
    }

    #[test]
    fn waypoints_prevent_cant_reach() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        p.pathing.queue_waypoint(CoordGrid::new(3225, 0, 3222));

        let interacted = false;
        let cant_reach = !interacted && !p.pathing.has_waypoints() && p.pathing.steps_taken == 0;
        assert!(!cant_reach, "having waypoints prevents the message");
    }

    #[test]
    fn interacted_prevents_cant_reach() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);

        let interacted = true;
        let cant_reach = !interacted && !p.pathing.has_waypoints() && p.pathing.steps_taken == 0;
        assert!(!cant_reach, "interaction success prevents the message");
    }

    // ---- p_stopaction during interaction ----

    #[test]
    fn p_stopaction_clears_interaction_and_waypoints() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj4 as u8, true);
        p.pathing.queue_waypoint(CoordGrid::new(3225, 0, 3222));

        // p_stopaction = clear_waypoints + clear_interaction
        p.clear_waypoints();
        p.clear_interaction();

        assert!(!p.pathing.has_waypoints());
        assert!(!p.has_interaction());
    }

    #[test]
    fn p_stopaction_then_p_opobj_replaces_interaction() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj4 as u8, true);

        // Script calls p_stopaction
        p.clear_waypoints();
        p.clear_interaction();

        // Then p_opobj(4) sets new interaction
        p.set_interaction(obj_target(), ServerTriggerType::ApObj4 as u8, true);

        assert!(p.has_interaction());
        assert_eq!(
            p.interaction.target_op,
            Some(ServerTriggerType::ApObj4 as u8)
        );
    }

    // ---- Interaction overwrite on new click ----

    #[test]
    fn new_click_replaces_existing_interaction() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        assert_eq!(p.interaction.target_subject_type, Some(TypeId::new(100))); // obj id

        // Player clicks a different loc
        p.clear_interaction();
        p.set_interaction(loc_target(), ServerTriggerType::ApLoc2 as u8, true);
        assert_eq!(
            p.interaction.target_op,
            Some(ServerTriggerType::ApLoc2 as u8)
        );
        assert_eq!(p.interaction.target_subject_type, Some(TypeId::new(200))); // loc id
    }

    // ---- Delayed player cannot interact ----

    #[test]
    fn delayed_player_skips_interaction() {
        let mut p = make_player();
        p.set_interaction(obj_target(), ServerTriggerType::ApObj1 as u8, true);
        p.state.delayed = true;

        // process_interaction checks can_access() which returns false
        assert!(!p.can_access());
        // Both try_interact calls are skipped
    }

    #[test]
    fn delay_expires_allows_interaction() {
        let mut p = make_player();
        p.state.delayed = true;
        assert!(!p.can_access());

        p.state.delayed = false;
        assert!(p.can_access());
    }
}

#[cfg(test)]
mod energy_tests {
    use super::*;
    use std::iter;

    fn make_player() -> Player {
        let uid = PlayerUid::new("test".into(), Pid::new(1));
        let vars = VarSet::new(iter::empty());
        Player::new(uid, CoordGrid::new(3222, 0, 3222), vars, false)
    }

    // ---- delayed players are frozen ----

    #[test]
    fn delayed_player_energy_unchanged() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.pathing.steps_taken = 5; // would deplete if not delayed
        p.state.delayed = true;
        assert!(!p.update_energy(false), "delayed returns no sync signal");
        assert_eq!(p.runenergy, 5000);
    }

    // ---- recovery branch (steps_taken < 2) ----

    #[cfg(not(since_647))]
    #[test]
    fn standing_recovers_from_agility() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.pathing.steps_taken = 0;
        p.stats.base_levels[PlayerStat::Agility as usize] = 99;
        // recovered = 99/9 + 8 = 19 (rev 225); 99/6 + 8 = 24 (since 244, June rate)
        #[cfg(rev = "225")]
        let recovered = 99 / 9 + 8;
        #[cfg(since_244)]
        let recovered = 99 / 6 + 8;
        p.update_energy(false);
        assert_eq!(p.runenergy, 5000 + recovered);
    }

    #[test]
    fn single_step_still_recovers() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.pathing.steps_taken = 1; // < 2, boundary still recovers
        p.stats.base_levels[PlayerStat::Agility as usize] = 9;
        p.update_energy(false);
        #[cfg(not(since_647))]
        assert_eq!(p.runenergy, 5009); // 9/9 + 8
        #[cfg(since_647)]
        assert_eq!(p.runenergy, 5000 + idle_energy_per_tick(9, false));
    }

    #[test]
    fn recovery_caps_at_max() {
        let mut p = make_player();
        p.runenergy = 9995;
        p.pathing.steps_taken = 0;
        p.stats.base_levels[PlayerStat::Agility as usize] = 99; // +19
        p.update_energy(false);
        assert_eq!(p.runenergy, 10000);
    }

    // ---- depletion branch (steps_taken >= 2) ----

    #[test]
    fn running_depletes_by_weight() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.pathing.steps_taken = 2; // running boundary
        p.runweight = 32000; // 32 kg
        // loss = floor(67 + 67*32/64) = floor(100.5) = 100
        p.update_energy(false);
        assert_eq!(p.runenergy, 4900);
    }

    #[test]
    fn running_zero_weight_min_loss() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.pathing.steps_taken = 2;
        p.runweight = 0;
        // loss = floor(67 + 0) = 67
        p.update_energy(false);
        assert_eq!(p.runenergy, 4933);
    }

    #[test]
    fn negative_weight_clamps_to_min_loss() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.pathing.steps_taken = 2;
        p.runweight = -5000; // weightKg clamps up to 0
        p.update_energy(false);
        assert_eq!(p.runenergy, 4933); // loss = 67
    }

    #[test]
    fn weight_clamps_at_64kg() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.pathing.steps_taken = 2;
        p.runweight = 100000; // 100 kg, clamps down to 64
        // loss = floor(67 + 67*64/64) = 134
        p.update_energy(false);
        assert_eq!(p.runenergy, 4866);
    }

    #[test]
    fn depletion_floors_at_zero() {
        let mut p = make_player();
        p.runenergy = 50;
        p.pathing.steps_taken = 2;
        p.runweight = 0; // loss 67 > 50
        p.update_energy(false);
        assert_eq!(p.runenergy, 0);
    }

    // ---- run toggle / temporary speed side effects ----

    #[test]
    fn zero_energy_disables_run_and_a_temporary_run() {
        let mut p = make_player();
        p.runenergy = 50;
        p.move_speed = MoveSpeed::Run;
        p.temp_move_speed = Some(MoveSpeed::Run);
        p.pathing.steps_taken = 2;
        p.runweight = 0; // depletes 50 -> 0
        assert!(
            p.update_energy(false),
            "on->off transition signals a varp sync"
        );
        assert_eq!(p.runenergy, 0);
        assert_eq!(p.move_speed, MoveSpeed::Walk, "run forced off at 0 energy");
        assert_eq!(p.temp_move_speed, None, "temporary run cancelled below 100");
    }

    #[test]
    fn zero_energy_with_run_already_off_does_not_signal() {
        let mut p = make_player();
        p.runenergy = 50;
        p.move_speed = MoveSpeed::Walk; // already walking
        p.pathing.steps_taken = 2;
        p.runweight = 0; // depletes 50 -> 0
        assert!(
            !p.update_energy(false),
            "no transition means no redundant varp sync"
        );
        assert_eq!(p.runenergy, 0);
        assert_eq!(p.move_speed, MoveSpeed::Walk);
    }

    #[test]
    fn low_energy_cancels_a_temporary_run_but_keeps_run() {
        let mut p = make_player();
        p.runenergy = 150;
        p.move_speed = MoveSpeed::Run;
        p.temp_move_speed = Some(MoveSpeed::Run);
        p.pathing.steps_taken = 2;
        p.runweight = 0; // 150 - 67 = 83, below 100 but above 0
        assert!(!p.update_energy(false), "run still on -> no sync signal");
        assert_eq!(p.runenergy, 83);
        assert_eq!(
            p.move_speed,
            MoveSpeed::Run,
            "run stays on while energy > 0"
        );
        assert_eq!(p.temp_move_speed, None, "temporary run cancelled below 100");
    }

    /// At 647 a ctrl-click with run on walks; low energy is no reason to run
    /// instead.
    #[test]
    fn low_energy_keeps_a_temporary_walk() {
        let mut p = make_player();
        p.runenergy = 50;
        p.move_speed = MoveSpeed::Run;
        p.temp_move_speed = Some(MoveSpeed::Walk);
        p.pathing.steps_taken = 1;
        p.update_energy(false);
        assert!(p.runenergy < 100);
        assert_eq!(p.temp_move_speed, Some(MoveSpeed::Walk));
    }

    #[test]
    fn healthy_energy_preserves_flags() {
        let mut p = make_player();
        p.runenergy = 5000;
        p.move_speed = MoveSpeed::Run;
        p.temp_move_speed = Some(MoveSpeed::Run);
        p.pathing.steps_taken = 2;
        p.runweight = 0; // 5000 - 67 = 4933, well above 100
        assert!(!p.update_energy(false));
        assert_eq!(p.move_speed, MoveSpeed::Run);
        assert_eq!(p.temp_move_speed, Some(MoveSpeed::Run));
    }
}

#[cfg(test)]
mod staff_mod_level_tests {
    use super::*;

    #[test]
    fn from_u8_round_trips_every_level() {
        // Persistence stores `level as u8` and restores it via from_u8; that
        // round-trip must be exact for all defined levels.
        for level in [
            StaffModLevel::Normal,
            StaffModLevel::PlayerModerator,
            StaffModLevel::JagexModerator,
            StaffModLevel::Maintainer,
        ] {
            assert_eq!(StaffModLevel::from_u8(level as u8), level);
        }
    }

    #[test]
    fn from_u8_unknown_falls_back_to_normal() {
        assert_eq!(StaffModLevel::from_u8(4), StaffModLevel::Normal);
        assert_eq!(StaffModLevel::from_u8(255), StaffModLevel::Normal);
    }

    #[test]
    fn jagex_moderators_and_up_are_isolated() {
        assert!(!StaffModLevel::Normal.is_isolated());
        assert!(!StaffModLevel::PlayerModerator.is_isolated());
        assert!(StaffModLevel::JagexModerator.is_isolated());
        assert!(StaffModLevel::Maintainer.is_isolated());
    }
}
