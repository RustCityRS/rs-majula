use crate::EntityMasks;
use rs_grid::CoordGrid;
use rs_io::Packet;
#[cfg(since_530)]
use rs_protocol::network::game::info::health;
#[cfg(since_647)]
use rs_protocol::network::game::info::hit::Hit;
use rs_protocol::network::game::info::npc::{
    anim::NpcInfoAnim, changetype::NpcInfoChangeType, damage::NpcInfoDamage,
    face_coord::NpcInfoFaceCoord, face_entity::NpcInfoFaceEntity, say::NpcInfoSay,
    spotanim::NpcInfoSpotAnim,
};
#[cfg(all(since_530, before_647))]
use rs_protocol::network::game::info::npc::{
    damage::NpcInfoDamage2, model_anims::NpcInfoModelAnims,
};
use rs_protocol::network::game::info::player::{
    anim::PlayerInfoAnim, appearance::PlayerInfoAppearance, chat::PlayerInfoChat,
    damage::PlayerInfoDamage, exactmove::PlayerInfoExactMove, face_coord::PlayerInfoFaceCoord,
    face_entity::PlayerInfoFaceEntity, say::PlayerInfoSay, spotanim::PlayerInfoSpotAnim,
};
#[cfg(all(since_530, before_647))]
use rs_protocol::network::game::info::player::{
    damage::PlayerInfoDamage2, model_anims::PlayerInfoModelAnims,
};
#[cfg(since_592)]
use rs_protocol::network::game::info::player::{
    move_speed::PlayerInfoMoveSpeed, temp_move_speed::PlayerInfoTempMoveSpeed,
};
use rs_protocol::network::game::info_prot::{NpcInfoProt, PlayerInfoProt};
use rs_protocol::network::game::info_prot_message::InfoMessage;
#[cfg(since_530)]
use rs_protocol::network::game::server::npc_info::add_direction;
use rs_util::{Clock, Nid, Pid};
use rs_ver::TypeId;
use std::mem;

const MAX_PLAYERS: usize = 2048;
#[cfg(before_254)]
const MAX_NPCS: usize = 8192;
#[cfg(all(since_254, before_530))]
const MAX_NPCS: usize = 16384;
#[cfg(since_530)]
const MAX_NPCS: usize = 32768;

#[cfg(before_592)]
const SLOT_SIZE: usize = 8;
#[cfg(rev = "592")]
const SLOT_SIZE: usize = 9;
// Two soaked hits are the largest block: a count, then per hit 32767, mark,
// damage, soak mark, soak, delay and health bar (1 + 2 * 10 bytes). From 742
// one health bar follows the hits instead (1 + 2 * 9 + 1 + 4 bytes).
#[cfg(since_647)]
const SLOT_SIZE: usize = 24;
#[cfg(since_592)]
const DEFAULT_MOVE_SPEED: u8 = 1;

/// The size a player faces from, and before 647 an npc.
const ONE_TILE: u8 = 1;

/// The mask header an add's size estimate counts.
const LOW_HEADER: usize = 1;

/// One entity's block, encoded.
#[derive(Clone, Copy)]
#[repr(C)]
struct Slot {
    data: [u8; SLOT_SIZE],
    len: u8,
}

impl Slot {
    /// The encoded block (`data[..len]`), empty when the slot holds none.
    #[inline(always)]
    fn bytes(&self) -> &[u8] {
        unsafe { self.data.get_unchecked(..self.len as usize) }
    }

    /// Encodes `block` in place of the one the slot held.
    #[inline(always)]
    fn set(&mut self, block: &impl InfoMessage) {
        let mut buf = Packet::from(&mut self.data[..]);
        block.encode(&mut buf);
        self.len = buf.pos as u8;
    }
}

/// Encodes a block that can outgrow a [`Slot`] in place of the one `bytes`
/// held.
#[inline(always)]
fn set_bytes(bytes: &mut Option<Vec<u8>>, block: &impl InfoMessage) {
    let bytes = bytes.get_or_insert_with(Vec::new);
    bytes.clear();
    bytes.resize(block.sizeof(), 0);
    block.encode(&mut Packet::from(&mut bytes[..]));
}

/// Blocks as their bits in the mask header (`masks`) and as where they sit
/// in the order the client reads them (`order`, a bit per `to_index`).
#[derive(Clone, Copy, Default)]
struct Blocks {
    masks: u16,
    order: u16,
}

impl Blocks {
    const fn player(prot: PlayerInfoProt) -> Blocks {
        Blocks {
            masks: prot as u16,
            order: 1 << prot.to_index(),
        }
    }

    const fn npc(prot: NpcInfoProt) -> Blocks {
        Blocks {
            masks: prot as u16,
            order: 1 << prot.to_index(),
        }
    }

    const fn with(self, other: Blocks) -> Blocks {
        Blocks {
            masks: self.masks | other.masks,
            order: self.order | other.order,
        }
    }

    const fn without(self, other: Blocks) -> Blocks {
        Blocks {
            masks: self.masks & !other.masks,
            order: self.order & !other.order,
        }
    }
}

/// Where an entity's update block sits in this tick's block buffer.
#[derive(Clone, Copy, Default)]
struct Span {
    start: u32,
    end: u32,
}

impl Span {
    const fn new(start: usize, end: usize) -> Span {
        Span {
            start: start as u32,
            end: end as u32,
        }
    }
}

/// Which way an entity faces for an observer that adds it: the entity it
/// faces, if any, and the tile it faces, noted in the info phase.
#[derive(Clone, Copy, Default)]
struct LowFace<C> {
    entity: Option<u16>,
    coord: C,
}

/// The fine coords an entity of `size` tiles at `coord` faces: this tick's
/// face coord, else its orientation, else its own.
fn facing(info: &EntityMasks, coord: CoordGrid, size: u8) -> (u16, u16) {
    info.face_x
        .zip(info.face_z)
        .or_else(|| info.orientation_x.zip(info.orientation_z))
        .unwrap_or((
            CoordGrid::fine(coord.x(), size),
            CoordGrid::fine(coord.z(), size),
        ))
}

/// The facing an add entry carries for an entity of `size` tiles at
/// `coord`: this tick's face coord, else its orientation.
#[cfg(since_530)]
fn add_facing(info: &EntityMasks, coord: CoordGrid, size: u8) -> u8 {
    let facing = info
        .face_x
        .zip(info.face_z)
        .or_else(|| info.orientation_x.zip(info.orientation_z))
        .map(|(fx, fz)| {
            (
                CoordGrid::fine(coord.x(), size) as i32 - fx as i32,
                CoordGrid::fine(coord.z(), size) as i32 - fz as i32,
            )
        });
    add_direction(facing)
}

/// A player at `coord` facing fine coords `x`, `z`.
fn face_coord(
    x: u16,
    z: u16,
    #[cfg_attr(before_592, allow(unused_variables))] coord: CoordGrid,
) -> PlayerInfoFaceCoord {
    PlayerInfoFaceCoord {
        x,
        z,
        #[cfg(since_592)]
        from_x: CoordGrid::fine(coord.x(), ONE_TILE),
        #[cfg(since_592)]
        from_z: CoordGrid::fine(coord.z(), ONE_TILE),
    }
}

/// The player a block is written for and, before 592, where its client's
/// build area starts: an exact move is sent relative to it.
#[derive(Clone, Copy, Default)]
pub struct Observer {
    pub pid: Pid,
    #[cfg(before_592)]
    pub origin: CoordGrid,
}

/// A player's exact move this tick in world tiles, for each observer to get
/// relative to its build area.
#[cfg(before_592)]
#[derive(Clone, Copy, Default)]
struct ExactMove {
    start_x: u16,
    start_z: u16,
    end_x: u16,
    end_z: u16,
    begin: u16,
    finish: u16,
    dir: u8,
}

#[cfg(before_592)]
impl ExactMove {
    fn of(info: &EntityMasks) -> ExactMove {
        ExactMove {
            start_x: info.exactmove_start_x.unwrap(),
            start_z: info.exactmove_start_z.unwrap(),
            end_x: info.exactmove_end_x.unwrap(),
            end_z: info.exactmove_end_z.unwrap(),
            begin: info.exactmove_begin.unwrap(),
            finish: info.exactmove_finish.unwrap(),
            dir: info.exactmove_dir.unwrap(),
        }
    }

    /// The move as a client whose build area starts at `origin` reads it.
    fn block(&self, origin: CoordGrid) -> PlayerInfoExactMove {
        let (x, z) = (origin.zone_origin_x(), origin.zone_origin_z());
        PlayerInfoExactMove {
            start_x: (self.start_x - x) as u8,
            start_z: (self.start_z - z) as u8,
            end_x: (self.end_x - x) as u8,
            end_z: (self.end_z - z) as u8,
            begin: self.begin,
            finish: self.finish,
            dir: self.dir,
        }
    }
}

/// An entity's hits this tick and who sees each bright (its receiver, if a
/// player, and its dealer, if a player), with where the hits sit in the
/// entity's high block, so a bright view can be written in their place.
#[cfg(since_647)]
#[derive(Clone, Copy, Default)]
struct HitView {
    hits: [Hit; 2],
    count: u8,
    bright: [[Option<Pid>; 2]; 2],
    offset: u16,
    len: u16,
}

#[cfg(since_647)]
impl HitView {
    fn hits(&self) -> &[Hit] {
        &self.hits[..self.count as usize]
    }

    /// The hits `observer` sees bright, a bit each.
    fn bright(&self, observer: Pid) -> u8 {
        let mut bright = 0;
        for (i, who) in self.bright[..self.count as usize].iter().enumerate() {
            if who.contains(&Some(observer)) {
                bright |= 1 << i;
            }
        }
        bright
    }
}

/// `block` with its `len` bytes at `offset` replaced by what `write` writes.
#[cfg(since_647)]
#[cold]
#[inline(never)]
fn splice(buf: &mut Packet, block: &[u8], offset: u16, len: u16, write: impl FnOnce(&mut Packet)) {
    let (offset, len) = (offset as usize, len as usize);
    buf.pdata(block, 0, offset);
    write(buf);
    buf.pdata(block, offset + len, block.len() - offset - len);
}

/// Each hit's dealer, in [`hits`]' order.
#[cfg(since_647)]
fn hit_sources(info: &EntityMasks, first: bool, second: bool) -> [Option<Pid>; 2] {
    match (first, second) {
        (true, true) => [info.damage_source, info.damage2_source],
        (true, false) => [info.damage_source, None],
        (false, true) => [info.damage2_source, None],
        (false, false) => [None, None],
    }
}

#[cfg(since_647)]
fn hits(info: &EntityMasks, first: bool, second: bool) -> ([Hit; 2], usize) {
    let mut out = [Hit::default(); 2];
    let mut n = 0;
    if first {
        out[n] = Hit {
            hitmark: info.damage_type.unwrap_or(0),
            damage: info.damage_taken.unwrap_or(0),
            soak: info.damage_soak.unwrap_or(0),
            health: health(
                info.damage_current.unwrap_or(0),
                info.damage_base.unwrap_or(0),
            ),
        };
        n += 1;
    }
    if second {
        out[n] = Hit {
            hitmark: info.damage2_type.unwrap_or(0),
            damage: info.damage2_taken.unwrap_or(0),
            soak: info.damage2_soak.unwrap_or(0),
            health: health(
                info.damage2_current.unwrap_or(0),
                info.damage2_base.unwrap_or(0),
            ),
        };
        n += 1;
    }
    (out, n)
}

/// Every player's info blocks this tick, encoded once in the info phase and
/// copied into each observer's packet.
///
/// Fixed-size blocks live in inline [`Slot`]s, one row per block in the
/// client's read order, while the appearance, say, chat and on 530 and 592 the model
/// anims use `Vec<u8>` buffers. Each player's blocks are also kept together
/// under their mask header in one high block, with its length (`highs`) and
/// the most an add's blocks take (`lows`) for the output phase's capacity
/// checks.
pub struct PlayerRenderer {
    fixed: Box<[[Slot; MAX_PLAYERS]; PlayerInfoProt::COUNT]>,
    appearances: Vec<Option<Vec<u8>>>,
    says: Vec<Option<Vec<u8>>>,
    chats: Vec<Option<Vec<u8>>>,
    #[cfg(all(since_530, before_647))]
    model_anims: Vec<Option<Vec<u8>>>,
    #[cfg(since_647)]
    chatted: Box<[u64; MAX_PLAYERS >> 6]>,
    #[cfg(before_592)]
    exact_moves: Box<[ExactMove; MAX_PLAYERS]>,
    #[cfg(since_592)]
    move_speeds: Box<[u8; MAX_PLAYERS]>,
    #[cfg(since_647)]
    hit_views: Vec<HitView>,
    #[cfg(since_592)]
    regions: Box<[u32; MAX_PLAYERS]>,
    #[cfg(since_592)]
    next_regions: Box<[u32; MAX_PLAYERS]>,
    #[cfg(since_592)]
    region_moves: Box<[u64; MAX_PLAYERS >> 6]>,
    #[cfg(rev = "592")]
    last_local_regions: Box<[u32; MAX_PLAYERS]>,
    blocks: Vec<u8>,
    spans: Box<[Span; MAX_PLAYERS]>,
    highs: Box<[u16; MAX_PLAYERS]>,
    lows: Box<[u16; MAX_PLAYERS]>,
    ticks: Box<[Blocks; MAX_PLAYERS]>,
    low_faces: Box<[LowFace<PlayerInfoFaceCoord>; MAX_PLAYERS]>,
    #[cfg(all(since_530, before_592))]
    add_directions: Box<[u8; MAX_PLAYERS]>,
    appearance_clocks: Box<[Option<Clock>; MAX_PLAYERS]>,
    written: Vec<Pid>,
}

impl PlayerRenderer {
    #[inline]
    pub fn new() -> PlayerRenderer {
        PlayerRenderer {
            fixed: unsafe { Box::new_zeroed().assume_init() },
            appearances: vec![None; MAX_PLAYERS],
            says: vec![None; MAX_PLAYERS],
            chats: vec![None; MAX_PLAYERS],
            #[cfg(all(since_530, before_647))]
            model_anims: vec![None; MAX_PLAYERS],
            #[cfg(since_647)]
            chatted: Box::new([0; MAX_PLAYERS >> 6]),
            #[cfg(before_592)]
            exact_moves: Box::new([ExactMove::default(); MAX_PLAYERS]),
            #[cfg(since_592)]
            move_speeds: Box::new([DEFAULT_MOVE_SPEED; MAX_PLAYERS]),
            #[cfg(since_647)]
            hit_views: vec![HitView::default(); MAX_PLAYERS],
            #[cfg(since_592)]
            regions: Box::new([0; MAX_PLAYERS]),
            #[cfg(since_592)]
            next_regions: Box::new([0; MAX_PLAYERS]),
            #[cfg(since_592)]
            region_moves: Box::new([0; MAX_PLAYERS >> 6]),
            #[cfg(rev = "592")]
            last_local_regions: Box::new([0; MAX_PLAYERS]),
            blocks: Vec::new(),
            spans: Box::new([Span::default(); MAX_PLAYERS]),
            highs: Box::new([0; MAX_PLAYERS]),
            lows: Box::new([0; MAX_PLAYERS]),
            ticks: Box::new([Blocks::default(); MAX_PLAYERS]),
            low_faces: Box::new([LowFace::default(); MAX_PLAYERS]),
            #[cfg(all(since_530, before_592))]
            add_directions: Box::new([0; MAX_PLAYERS]),
            appearance_clocks: Box::new([None; MAX_PLAYERS]),
            written: Vec::new(),
        }
    }

    /// Notes what an observer adding player `pid` this tick gets besides its
    /// blocks: which way it faces (on 530 also the facing its add entry
    /// carries), and which appearance it has. Once a tick in the info phase,
    /// so an add doesn't read the player; [`ready_low`](Self::ready_low)
    /// writes the blocks it notes.
    #[inline(always)]
    pub fn cache_low(&mut self, pid: Pid, info: &EntityMasks, coord: CoordGrid) {
        let next = Self::low_face(info, coord);
        let face = &mut self.low_faces[pid.index()];
        face.entity = next.entity;
        if next.coord.x != CoordGrid::fine(coord.x(), ONE_TILE)
            || next.coord.z != CoordGrid::fine(coord.z(), ONE_TILE)
        {
            face.coord = next.coord;
        }
        self.appearance_clocks[pid.index()] = info.last_appearance;
        #[cfg(all(since_530, before_592))]
        {
            self.add_directions[pid.index()] = add_facing(info, coord, ONE_TILE);
        }
    }

    /// Which way player `pid` faces in its add entry this tick.
    #[cfg(all(since_530, before_592))]
    #[inline(always)]
    pub fn add_direction(&self, pid: Pid) -> u8 {
        self.add_directions[pid.index()]
    }

    /// Caches the facing blocks (and from 592 the move speed) that
    /// [`cache_low`](Self::cache_low) noted for player `pid`, for its adds.
    #[inline(always)]
    pub fn ready_low(&mut self, pid: Pid) {
        self.cache_face(pid, self.low_faces[pid.index()]);
        #[cfg(since_592)]
        self.cache_move_speed(pid);
    }

    /// Which appearance player `pid` has this tick, if it has one.
    #[inline(always)]
    pub fn appearance_clock(&self, pid: Pid) -> Option<Clock> {
        self.appearance_clocks[pid.index()]
    }

    /// Records the 18-bit region (`level << 16 | x >> 6 << 8 | z >> 6`)
    /// player `pid` is in this tick. Clients keep a region for each slot
    /// they don't track.
    #[cfg(since_592)]
    #[inline(always)]
    pub fn track_region(&mut self, pid: Pid, region: u32) {
        let idx = pid.index();
        self.next_regions[idx] = region;
        if region != self.regions[idx] {
            self.region_moves[idx >> 6] |= 1 << (idx & 63);
        }
    }

    /// The 592 client has a 5000-byte receive buffer. Defer excess region
    /// changes until the next tick's comparison with the published regions.
    #[cfg(rev = "592")]
    pub fn limit_region_moves(&mut self, mut remaining: usize) {
        for bits in self.region_moves.iter_mut() {
            if remaining == 0 {
                *bits = 0;
                continue;
            }
            let count = bits.count_ones() as usize;
            for _ in remaining..count {
                *bits &= *bits - 1;
            }
            remaining = remaining.saturating_sub(count);
        }
    }

    /// Removing a tracked player starts at its last tile, even if the
    /// client's region for an untracked player would still be older.
    #[cfg(rev = "592")]
    #[inline(always)]
    pub fn last_local_region(&self, pid: Pid) -> u32 {
        self.last_local_regions[pid.index()]
    }

    /// The region every client has for untracked slot `pid`, as of last tick.
    #[cfg(since_592)]
    #[inline(always)]
    pub fn last_region(&self, pid: Pid) -> u32 {
        self.regions[pid.index()]
    }

    /// The region clients will keep for untracked slot `pid` this tick.
    #[cfg(since_592)]
    #[inline(always)]
    pub fn region(&self, pid: Pid) -> u32 {
        let idx = pid.index();
        if (self.region_moves[idx >> 6] >> (idx & 63)) & 1 != 0 {
            self.next_regions[idx]
        } else {
            self.regions[idx]
        }
    }

    /// The slots whose region moved this tick, one bit each.
    #[cfg(since_592)]
    #[inline(always)]
    pub fn region_moves(&self) -> &[u64] {
        &self.region_moves[..]
    }

    /// Every slot's region as of last tick, for a new client's first
    /// `PLAYER_INFO` state.
    #[cfg(since_592)]
    #[inline(always)]
    pub fn regions(&self) -> &[u32] {
        &self.regions[..]
    }

    /// The slots whose player spoke this tick, one bit each.
    #[cfg(since_647)]
    #[inline(always)]
    pub fn chatted(&self) -> &[u64] {
        &self.chatted[..]
    }

    /// What player `pid` said this tick, as `MESSAGE_PUBLIC` carries it after
    /// the pid.
    #[cfg(since_647)]
    #[inline(always)]
    pub fn chat(&self, pid: Pid) -> &[u8] {
        self.chats[pid.index()].as_deref().unwrap_or_default()
    }

    /// Encodes player `pid`'s blocks this tick (`info.masks`) into its slots
    /// and, under their mask header, its high block, and notes their sizes.
    /// From 647 chat is no block: it is kept for [`chat`](Self::chat).
    #[inline]
    pub fn compute_info(&mut self, pid: Pid, info: &EntityMasks, coord: CoordGrid) {
        let masks = info.masks;
        let masks = if masks & PlayerInfoProt::FaceCoord as u16 != 0
            && info.face_x.zip(info.face_z).is_none_or(|(x, z)| {
                x == CoordGrid::fine(coord.x(), ONE_TILE)
                    && z == CoordGrid::fine(coord.z(), ONE_TILE)
            }) {
            masks & !(PlayerInfoProt::FaceCoord as u16)
        } else {
            masks
        };
        if masks == 0 {
            return;
        }
        self.written.push(pid);
        let slot = pid.index();

        let mut order = 0;
        if masks & PlayerInfoProt::Appearance as u16 != 0 {
            let bytes = info.last_appearance_info.as_deref().unwrap();
            set_bytes(&mut self.appearances[slot], &PlayerInfoAppearance { bytes });
            order |= 1 << PlayerInfoProt::Appearance.to_index();
        }
        if masks & PlayerInfoProt::Anim as u16 != 0 {
            let anim = PlayerInfoAnim {
                seq: info.anim_id.unwrap_or(TypeId::NULL),
                delay: info.anim_delay.unwrap_or(0),
            };
            order |= self.set(PlayerInfoProt::Anim, pid, &anim);
        }
        if masks & PlayerInfoProt::FaceEntity as u16 != 0 {
            let entity = info.face_entity.unwrap_or(u16::MAX);
            order |= self.set(
                PlayerInfoProt::FaceEntity,
                pid,
                &PlayerInfoFaceEntity { entity },
            );
        }
        if masks & PlayerInfoProt::Say as u16 != 0 {
            let say = info.say.as_deref().unwrap();
            set_bytes(&mut self.says[slot], &PlayerInfoSay { say });
            order |= 1 << PlayerInfoProt::Say.to_index();
        }
        #[cfg(before_530)]
        if masks & PlayerInfoProt::Damage as u16 != 0 {
            let damage = PlayerInfoDamage {
                damage: info.damage_taken.unwrap() as u8,
                damage_type: info.damage_type.unwrap(),
                current: info.damage_current.unwrap(),
                base: info.damage_base.unwrap(),
            };
            order |= self.set(PlayerInfoProt::Damage, pid, &damage);
        }
        #[cfg(all(since_530, before_647))]
        if masks & PlayerInfoProt::Damage as u16 != 0 {
            let damage = PlayerInfoDamage {
                damage: info.damage_taken.unwrap(),
                damage_type: info.damage_type.unwrap(),
                health: health(info.damage_current.unwrap(), info.damage_base.unwrap()),
            };
            order |= self.set(PlayerInfoProt::Damage, pid, &damage);
        }
        if masks & PlayerInfoProt::FaceCoord as u16 != 0 {
            let here = (
                CoordGrid::fine(coord.x(), ONE_TILE),
                CoordGrid::fine(coord.z(), ONE_TILE),
            );
            let (x, z) = info.face_x.zip(info.face_z).unwrap_or(here);
            order |= self.set(PlayerInfoProt::FaceCoord, pid, &face_coord(x, z, coord));
        }
        if masks & PlayerInfoProt::Chat as u16 != 0 {
            let chat = PlayerInfoChat {
                colour: info.chat_colour.unwrap(),
                effects: info.chat_effects.unwrap(),
                crown: info.chat_crown.unwrap(),
                bytes: info.chat_bytes.as_deref().unwrap(),
            };
            set_bytes(&mut self.chats[slot], &chat);
            #[cfg(before_647)]
            {
                order |= 1 << PlayerInfoProt::Chat.to_index();
            }
            #[cfg(since_647)]
            {
                self.chatted[slot >> 6] |= 1 << (slot & 63);
            }
        }
        if masks & PlayerInfoProt::SpotAnim as u16 != 0 {
            let spotanim = PlayerInfoSpotAnim {
                spotanim: info.spotanim.unwrap_or(TypeId::NULL),
                height: info.spotanim_height.unwrap_or(0),
                delay: info.spotanim_delay.unwrap_or(0),
            };
            order |= self.set(PlayerInfoProt::SpotAnim, pid, &spotanim);
        }
        if masks & PlayerInfoProt::ExactMove as u16 != 0 {
            #[cfg(before_592)]
            {
                self.exact_moves[slot] = ExactMove::of(info);
                order |= 1 << PlayerInfoProt::ExactMove.to_index();
            }
            // The client adds these to the player's own tile, where the move
            // has already put him (`Class244`, mask 0x4000): tile offsets
            // from `coord`, not world coordinates.
            #[cfg(since_592)]
            {
                let offset = |tile: Option<u16>, here: u16| {
                    (i32::from(tile.unwrap_or(here)) - i32::from(here)) as u8
                };
                let exactmove = PlayerInfoExactMove {
                    start_x: offset(info.exactmove_start_x, coord.x()),
                    start_z: offset(info.exactmove_start_z, coord.z()),
                    end_x: offset(info.exactmove_end_x, coord.x()),
                    end_z: offset(info.exactmove_end_z, coord.z()),
                    begin: info.exactmove_begin.unwrap_or(0),
                    finish: info.exactmove_finish.unwrap_or(0),
                    dir: info.exactmove_dir.unwrap_or(0),
                };
                order |= self.set(PlayerInfoProt::ExactMove, pid, &exactmove);
            }
        }
        #[cfg(all(since_244, before_530))]
        if masks & PlayerInfoProt::Damage2 as u16 != 0 {
            let damage = PlayerInfoDamage {
                damage: info.damage2_taken.unwrap() as u8,
                damage_type: info.damage2_type.unwrap(),
                current: info.damage2_current.unwrap(),
                base: info.damage2_base.unwrap(),
            };
            order |= self.set(PlayerInfoProt::Damage2, pid, &damage);
        }
        #[cfg(all(since_530, before_647))]
        {
            if masks & PlayerInfoProt::Damage2 as u16 != 0 {
                let damage = PlayerInfoDamage2 {
                    damage: info.damage2_taken.unwrap(),
                    damage_type: info.damage2_type.unwrap(),
                };
                order |= self.set(PlayerInfoProt::Damage2, pid, &damage);
            }
            if masks & PlayerInfoProt::ModelAnims as u16 != 0 {
                let anims = info.model_anims.as_deref().unwrap();
                set_bytes(&mut self.model_anims[slot], &PlayerInfoModelAnims { anims });
                order |= 1 << PlayerInfoProt::ModelAnims.to_index();
            }
        }
        #[cfg(since_592)]
        {
            if masks & PlayerInfoProt::MoveSpeed as u16 != 0 {
                let move_speed = info.move_speed.unwrap_or(0);
                self.move_speeds[slot] = move_speed;
                order |= self.set(
                    PlayerInfoProt::MoveSpeed,
                    pid,
                    &PlayerInfoMoveSpeed { move_speed },
                );
            }
            if masks & PlayerInfoProt::TempMoveSpeed as u16 != 0 {
                let move_speed = info.temp_move_speed.unwrap_or(0);
                order |= self.set(
                    PlayerInfoProt::TempMoveSpeed,
                    pid,
                    &PlayerInfoTempMoveSpeed { move_speed },
                );
            }
        }
        #[cfg(since_647)]
        {
            let first = masks & PlayerInfoProt::Damage as u16 != 0;
            let second = masks & PlayerInfoProt::Damage2 as u16 != 0;
            if first || second {
                let (hits, count) = hits(info, first, second);
                let damage = PlayerInfoDamage {
                    hits: &hits[..count],
                    bright: 0,
                };
                order |= self.set(PlayerInfoProt::Damage, pid, &damage);
                // The player takes each hit, so sees it bright, as its
                // dealer does.
                let me = Some(pid);
                self.hit_views[slot] = HitView {
                    hits,
                    count: count as u8,
                    bright: hit_sources(info, first, second).map(|by| [me, by]),
                    offset: 0,
                    len: 0,
                };
            }
        }
        if order == 0 {
            return;
        }
        self.ticks[slot] = Blocks { masks, order };

        let mut blocks = mem::take(&mut self.blocks);
        let start = blocks.len();
        let (header, len) = PlayerInfoProt::header(masks);
        blocks.extend_from_slice(&header[..len]);
        let mut bits = order;
        while bits != 0 {
            let index = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            blocks.extend_from_slice(self.bytes(index, pid));
            #[cfg(since_647)]
            if index == PlayerInfoProt::Damage.to_index() {
                let len = self.fixed[index][slot].len as usize;
                let view = &mut self.hit_views[slot];
                view.offset = (blocks.len() - len - start) as u16;
                view.len = len as u16;
            }
        }
        let high = blocks.len() - start;
        self.spans[slot] = Span::new(start, blocks.len());
        self.blocks = blocks;
        #[cfg(before_592)]
        let high = if masks & PlayerInfoProt::ExactMove as u16 != 0 {
            high + PlayerInfoExactMove::default().sizeof()
        } else {
            high
        };
        self.highs[slot] = high as u16;

        if masks
            & (PlayerInfoProt::Appearance as u16
                | PlayerInfoProt::FaceEntity as u16
                | PlayerInfoProt::FaceCoord as u16)
            != 0
        {
            let appearance = self.appearances[slot].as_ref().map_or(0, Vec::len);
            self.lows[slot] = (appearance + Self::low_facing()) as u16;
        }
    }

    /// Returns the precomputed high-definition block for a player.
    /// Before 592 it leaves out an exact move, which is relative to the
    /// observer.
    #[inline(always)]
    pub fn high_block(&self, pid: Pid) -> &[u8] {
        unsafe {
            let span = *self.spans.get_unchecked(pid.index());
            self.blocks
                .get_unchecked(span.start as usize..span.end as usize)
        }
    }

    /// Writes player `pid`'s blocks this tick as `observer` sees them: the
    /// high block, but before 530 a player doesn't get its own chat back (the
    /// 530 client doesn't show what it sends), and before 592 an exact
    /// move is relative to the observer's build area.
    #[cfg(before_647)]
    #[inline(always)]
    pub fn write_high_block_for(&self, buf: &mut Packet, pid: Pid, observer: Observer) {
        let tick = self.ticks[pid.index()];
        #[cfg(before_530)]
        let blocks = if pid == observer.pid {
            tick.without(Blocks::player(PlayerInfoProt::Chat))
        } else {
            tick
        };
        #[cfg(all(since_530, before_647))]
        let blocks = tick;
        if blocks.masks != tick.masks || tick.masks & PlayerInfoProt::ExactMove as u16 != 0 {
            self.write_blocks(buf, pid, blocks, observer);
        } else {
            let block = self.high_block(pid);
            buf.pdata(block, 0, block.len());
        }
    }

    /// Writes a player's high block as `observer` sees it: the block carries
    /// every hit as a bystander sees it, and the hits `observer` took or
    /// dealt are written bright in their place.
    #[cfg(since_647)]
    #[inline(always)]
    pub fn write_high_block_for(&self, buf: &mut Packet, pid: Pid, observer: Observer) {
        let block = self.high_block(pid);
        let view = &self.hit_views[pid.index()];
        let bright = view.bright(observer.pid);
        if bright == 0 {
            buf.pdata(block, 0, block.len());
        } else {
            splice(buf, block, view.offset, view.len, |buf| {
                PlayerInfoDamage {
                    hits: view.hits(),
                    bright,
                }
                .encode(buf)
            });
        }
    }

    /// Writes what `observer` gets of player `pid` as it adds it: this tick's
    /// blocks, which way the player faces (and from 592 its move speed), and
    /// its appearance if `appearance`.
    #[inline]
    pub fn write_low_block_for(
        &self,
        buf: &mut Packet,
        pid: Pid,
        observer: Observer,
        appearance: bool,
    ) {
        let mut blocks = self.ticks[pid.index()].with(Blocks::player(PlayerInfoProt::FaceCoord));
        if self.low_faces[pid.index()].entity.is_some() {
            blocks = blocks.with(Blocks::player(PlayerInfoProt::FaceEntity));
        }
        #[cfg(since_592)]
        {
            blocks = blocks.with(Blocks::player(PlayerInfoProt::MoveSpeed));
        }
        let appearance_block = Blocks::player(PlayerInfoProt::Appearance);
        blocks = if appearance {
            blocks.with(appearance_block)
        } else {
            blocks.without(appearance_block)
        };
        self.write_blocks(buf, pid, blocks, observer);
    }

    /// Writes what a session replay's keyframe shows of player `pid`: which
    /// way it faces, cached for the tick as for an add, and its appearance
    /// if it has one.
    pub fn write_keyframe_block(
        &mut self,
        buf: &mut Packet,
        pid: Pid,
        info: &EntityMasks,
        coord: CoordGrid,
    ) {
        let face = Self::low_face(info, coord);
        self.cache_face(pid, face);
        let mut blocks = Blocks::player(PlayerInfoProt::FaceCoord);
        if face.entity.is_some() {
            blocks = blocks.with(Blocks::player(PlayerInfoProt::FaceEntity));
        }
        if self.has(pid, PlayerInfoProt::Appearance) {
            blocks = blocks.with(Blocks::player(PlayerInfoProt::Appearance));
        }
        self.write_blocks(buf, pid, blocks, Observer::default());
    }

    /// Writes `blocks` of player `pid` under their mask header, in the order
    /// the client reads them, as `observer` sees them.
    fn write_blocks(&self, buf: &mut Packet, pid: Pid, blocks: Blocks, observer: Observer) {
        #[cfg(rev = "592")]
        let _ = observer;
        let (header, len) = PlayerInfoProt::header(blocks.masks);
        buf.pdata(&header, 0, len);
        let mut order = blocks.order;
        while order != 0 {
            let index = order.trailing_zeros() as usize;
            order &= order - 1;
            #[cfg(before_592)]
            if index == PlayerInfoProt::ExactMove.to_index() {
                self.exact_moves[pid.index()]
                    .block(observer.origin)
                    .encode(buf);
                continue;
            }
            #[cfg(since_647)]
            if index == PlayerInfoProt::Damage.to_index() {
                let view = &self.hit_views[pid.index()];
                PlayerInfoDamage {
                    hits: view.hits(),
                    bright: view.bright(observer.pid),
                }
                .encode(buf);
                continue;
            }
            let bytes = self.bytes(index, pid);
            buf.pdata(bytes, 0, bytes.len());
        }
    }

    /// Encodes `block` as player `pid`'s `prot` block, and returns its bit in
    /// the read order.
    #[inline(always)]
    fn set(&mut self, prot: PlayerInfoProt, pid: Pid, block: &impl InfoMessage) -> u16 {
        let index = prot.to_index();
        self.fixed[index][pid.index()].set(block);
        1 << index
    }

    /// Player `pid`'s encoded block at `index` in the read order, empty when
    /// it has none.
    #[inline(always)]
    fn bytes(&self, index: usize, pid: Pid) -> &[u8] {
        let slot = pid.index();
        unsafe {
            match index {
                i if i == PlayerInfoProt::Appearance.to_index() => self
                    .appearances
                    .get_unchecked(slot)
                    .as_deref()
                    .unwrap_or_default(),
                i if i == PlayerInfoProt::Say.to_index() => {
                    self.says.get_unchecked(slot).as_deref().unwrap_or_default()
                }
                #[cfg(before_647)]
                i if i == PlayerInfoProt::Chat.to_index() => self
                    .chats
                    .get_unchecked(slot)
                    .as_deref()
                    .unwrap_or_default(),
                #[cfg(all(since_530, before_647))]
                i if i == PlayerInfoProt::ModelAnims.to_index() => self
                    .model_anims
                    .get_unchecked(slot)
                    .as_deref()
                    .unwrap_or_default(),
                _ => self.fixed.get_unchecked(index).get_unchecked(slot).bytes(),
            }
        }
    }

    #[inline(always)]
    fn has(&self, pid: Pid, prot: PlayerInfoProt) -> bool {
        !self.bytes(prot.to_index(), pid).is_empty()
    }

    fn low_face(info: &EntityMasks, coord: CoordGrid) -> LowFace<PlayerInfoFaceCoord> {
        let (x, z) = facing(info, coord, ONE_TILE);
        LowFace {
            entity: info.face_entity,
            coord: face_coord(x, z, coord),
        }
    }

    /// The header and facing blocks an add carries besides the appearance
    /// and this tick's blocks.
    fn low_facing() -> usize {
        let facing = LOW_HEADER
            + PlayerInfoFaceEntity { entity: 0 }.sizeof()
            + PlayerInfoFaceCoord::default().sizeof();
        #[cfg(since_592)]
        let facing = facing + PlayerInfoMoveSpeed { move_speed: 0 }.sizeof();
        facing
    }

    /// Caches the blocks for which way player `pid` faces, for this tick's
    /// adds, unless it has them this tick.
    #[inline(always)]
    fn cache_face(&mut self, pid: Pid, face: LowFace<PlayerInfoFaceCoord>) {
        if let Some(entity) = face.entity
            && !self.has(pid, PlayerInfoProt::FaceEntity)
        {
            self.written.push(pid);
            self.set(
                PlayerInfoProt::FaceEntity,
                pid,
                &PlayerInfoFaceEntity { entity },
            );
        }
        if !self.has(pid, PlayerInfoProt::FaceCoord) {
            self.written.push(pid);
            self.set(PlayerInfoProt::FaceCoord, pid, &face.coord);
        }
    }

    #[cfg(since_592)]
    #[inline(always)]
    fn cache_move_speed(&mut self, pid: Pid) {
        let move_speed = self.move_speeds[pid.index()];
        let slot = &mut self.fixed[PlayerInfoProt::MoveSpeed.to_index()][pid.index()];
        if slot.bytes().is_empty() {
            self.written.push(pid);
        }
        slot.set(&PlayerInfoMoveSpeed { move_speed });
    }

    /// Returns the total pre-computed high-definition byte size for a player.
    #[inline(always)]
    pub const fn highdefinitions(&self, pid: Pid) -> usize {
        unsafe { *self.highs.as_ptr().add(pid.index()) as usize }
    }

    /// The most an add's blocks take besides this tick's: the mask header,
    /// the appearance and which way the player faces.
    #[inline(always)]
    pub const fn lowdefinitions(&self, pid: Pid) -> usize {
        unsafe { *self.lows.as_ptr().add(pid.index()) as usize }
    }

    /// Clears the blocks of every player written this tick. Appearances and
    /// add sizes persist; players never written this tick cost nothing.
    #[inline]
    pub fn remove_temporary(&mut self) {
        let written = mem::take(&mut self.written);
        for &pid in &written {
            let idx = pid.index();
            self.highs[idx] = 0;
            for slots in self.fixed.iter_mut() {
                slots[idx].len = 0;
            }
            if let Some(say) = &mut self.says[idx] {
                say.clear();
            }
            if let Some(chat) = &mut self.chats[idx] {
                chat.clear();
            }
            #[cfg(all(since_530, before_647))]
            if let Some(anims) = &mut self.model_anims[idx] {
                anims.clear();
            }
            #[cfg(since_647)]
            {
                self.chatted[idx >> 6] &= !(1 << (idx & 63));
                self.hit_views[idx].count = 0;
            }
            self.spans[idx] = Span::default();
            self.ticks[idx] = Blocks::default();
        }
        self.blocks.clear();
        self.written = written;
        self.written.clear();
        #[cfg(rev = "592")]
        self.last_local_regions
            .copy_from_slice(&self.next_regions[..]);
        #[cfg(since_592)]
        for (w, bits) in self.region_moves.iter_mut().enumerate() {
            while *bits != 0 {
                let idx = (w << 6) | bits.trailing_zeros() as usize;
                self.regions[idx] = self.next_regions[idx];
                *bits &= *bits - 1;
            }
        }
    }

    /// Drops everything kept for a player that logged out.
    #[inline]
    pub fn remove_permanent(&mut self, pid: Pid) {
        let idx = pid.index();
        #[cfg(since_592)]
        {
            self.move_speeds[idx] = DEFAULT_MOVE_SPEED;
        }
        self.low_faces[idx] = LowFace::default();
        self.highs[idx] = 0;
        self.lows[idx] = 0;
        self.spans[idx] = Span::default();
        self.appearances[idx] = None;
    }
}

/// Every NPC's info blocks this tick, encoded once in the info phase and
/// copied into each observer's packet: [`PlayerRenderer`]'s layout over the
/// NPC blocks and index space.
pub struct NpcRenderer {
    fixed: Box<[[Slot; MAX_NPCS]; NpcInfoProt::COUNT]>,
    says: Vec<Option<Vec<u8>>>,
    #[cfg(all(since_530, before_647))]
    model_anims: Vec<Option<Vec<u8>>>,
    #[cfg(since_647)]
    hit_views: Vec<HitView>,
    blocks: Vec<u8>,
    spans: Box<[Span; MAX_NPCS]>,
    highs: Box<[u16; MAX_NPCS]>,
    ticks: Box<[Blocks; MAX_NPCS]>,
    low_faces: Box<[LowFace<NpcInfoFaceCoord>; MAX_NPCS]>,
    #[cfg(since_530)]
    add_directions: Box<[u8; MAX_NPCS]>,
    written: Vec<Nid>,
}

impl NpcRenderer {
    #[inline]
    pub fn new() -> NpcRenderer {
        NpcRenderer {
            fixed: unsafe { Box::new_zeroed().assume_init() },
            says: vec![None; MAX_NPCS],
            #[cfg(all(since_530, before_647))]
            model_anims: vec![None; MAX_NPCS],
            #[cfg(since_647)]
            hit_views: vec![HitView::default(); MAX_NPCS],
            blocks: Vec::new(),
            spans: Box::new([Span::default(); MAX_NPCS]),
            highs: Box::new([0; MAX_NPCS]),
            ticks: Box::new([Blocks::default(); MAX_NPCS]),
            low_faces: Box::new([LowFace::default(); MAX_NPCS]),
            #[cfg(since_530)]
            add_directions: Box::new([0; MAX_NPCS]),
            written: Vec::new(),
        }
    }

    /// Notes what an observer adding NPC `nid` this tick gets besides its
    /// blocks: which way it faces, and from 530 the facing its add entry
    /// carries. Once a tick in the info phase, so an add doesn't read the
    /// NPC; [`ready_low`](Self::ready_low) writes the blocks it notes.
    #[inline(always)]
    pub fn cache_low(
        &mut self,
        nid: Nid,
        info: &EntityMasks,
        coord: CoordGrid,
        #[cfg_attr(before_530, allow(unused_variables))] size: u8,
    ) {
        #[cfg(before_530)]
        let size = ONE_TILE;
        self.low_faces[nid.index()] = Self::low_face(info, coord, size);
        #[cfg(since_530)]
        {
            self.add_directions[nid.index()] = add_facing(info, coord, size);
        }
    }

    /// Caches the facing blocks [`cache_low`](Self::cache_low) noted for NPC
    /// `nid`, for its adds.
    #[inline(always)]
    pub fn ready_low(&mut self, nid: Nid) {
        self.cache_face(nid, self.low_faces[nid.index()]);
    }

    /// Which way NPC `nid` faces in its add entry this tick.
    #[cfg(since_530)]
    #[inline(always)]
    pub fn add_direction(&self, nid: Nid) -> u8 {
        self.add_directions[nid.index()]
    }

    /// Encodes NPC `nid`'s blocks this tick (`info.masks`) into its slots
    /// and, under their mask header, its high block, and notes its size.
    #[inline]
    pub fn compute_info(&mut self, nid: Nid, info: &EntityMasks) {
        let masks = info.masks;
        if masks == 0 {
            return;
        }
        self.written.push(nid);
        let slot = nid.index();

        let mut order = 0;
        if masks & NpcInfoProt::Anim as u16 != 0 {
            let anim = NpcInfoAnim {
                seq: info.anim_id.unwrap_or(TypeId::NULL),
                delay: info.anim_delay.unwrap_or(0),
            };
            order |= self.set(NpcInfoProt::Anim, nid, &anim);
        }
        if masks & NpcInfoProt::FaceEntity as u16 != 0 {
            let entity = info.face_entity.unwrap_or(u16::MAX);
            order |= self.set(NpcInfoProt::FaceEntity, nid, &NpcInfoFaceEntity { entity });
        }
        if masks & NpcInfoProt::Say as u16 != 0 {
            let say = info.say.as_deref().unwrap();
            set_bytes(&mut self.says[slot], &NpcInfoSay { say });
            order |= 1 << NpcInfoProt::Say.to_index();
        }
        #[cfg(before_530)]
        if masks & NpcInfoProt::Damage as u16 != 0 {
            let damage = NpcInfoDamage {
                damage: info.damage_taken.unwrap() as u8,
                damage_type: info.damage_type.unwrap(),
                current: info.damage_current.unwrap(),
                base: info.damage_base.unwrap(),
            };
            order |= self.set(NpcInfoProt::Damage, nid, &damage);
        }
        #[cfg(all(since_530, before_647))]
        if masks & NpcInfoProt::Damage as u16 != 0 {
            let damage = NpcInfoDamage {
                #[cfg(rev = "530")]
                damage: u8::try_from(info.damage_taken.unwrap()).unwrap_or(u8::MAX),
                #[cfg(rev = "592")]
                damage: info.damage_taken.unwrap(),
                damage_type: info.damage_type.unwrap(),
                health: health(info.damage_current.unwrap(), info.damage_base.unwrap()),
            };
            order |= self.set(NpcInfoProt::Damage, nid, &damage);
        }
        if masks & NpcInfoProt::ChangeType as u16 != 0 {
            let ntype = info.changetype.unwrap();
            order |= self.set(NpcInfoProt::ChangeType, nid, &NpcInfoChangeType { ntype });
        }
        if masks & NpcInfoProt::SpotAnim as u16 != 0 {
            let spotanim = NpcInfoSpotAnim {
                spotanim: info.spotanim.unwrap_or(TypeId::NULL),
                height: info.spotanim_height.unwrap_or(0),
                delay: info.spotanim_delay.unwrap_or(0),
            };
            order |= self.set(NpcInfoProt::SpotAnim, nid, &spotanim);
        }
        if masks & NpcInfoProt::FaceCoord as u16 != 0 {
            let coord = NpcInfoFaceCoord {
                x: info.face_x.unwrap(),
                z: info.face_z.unwrap(),
            };
            order |= self.set(NpcInfoProt::FaceCoord, nid, &coord);
        }
        #[cfg(all(since_244, before_530))]
        if masks & NpcInfoProt::Damage2 as u16 != 0 {
            let damage = NpcInfoDamage {
                damage: info.damage2_taken.unwrap() as u8,
                damage_type: info.damage2_type.unwrap(),
                current: info.damage2_current.unwrap(),
                base: info.damage2_base.unwrap(),
            };
            order |= self.set(NpcInfoProt::Damage2, nid, &damage);
        }
        #[cfg(all(since_530, before_647))]
        {
            if masks & NpcInfoProt::Damage2 as u16 != 0 {
                let damage = NpcInfoDamage2 {
                    #[cfg(rev = "530")]
                    damage: u8::try_from(info.damage2_taken.unwrap()).unwrap_or(u8::MAX),
                    #[cfg(rev = "592")]
                    damage: info.damage2_taken.unwrap(),
                    damage_type: info.damage2_type.unwrap(),
                };
                order |= self.set(NpcInfoProt::Damage2, nid, &damage);
            }
            if masks & NpcInfoProt::ModelAnims as u16 != 0 {
                let anims = info.model_anims.as_deref().unwrap();
                set_bytes(&mut self.model_anims[slot], &NpcInfoModelAnims { anims });
                order |= 1 << NpcInfoProt::ModelAnims.to_index();
            }
        }
        #[cfg(since_647)]
        {
            let first = masks & NpcInfoProt::Damage as u16 != 0;
            let second = masks & NpcInfoProt::Damage2 as u16 != 0;
            if first || second {
                let (hits, count) = hits(info, first, second);
                let damage = NpcInfoDamage {
                    hits: &hits[..count],
                    bright: 0,
                };
                order |= self.set(NpcInfoProt::Damage, nid, &damage);
                // Only a hit's dealer sees an npc's hit bright.
                self.hit_views[slot] = HitView {
                    hits,
                    count: count as u8,
                    bright: hit_sources(info, first, second).map(|by| [by, None]),
                    offset: 0,
                    len: 0,
                };
            }
        }
        self.ticks[slot] = Blocks { masks, order };

        let mut blocks = mem::take(&mut self.blocks);
        let start = blocks.len();
        let (header, len) = NpcInfoProt::header(masks);
        blocks.extend_from_slice(&header[..len]);
        let mut bits = order;
        while bits != 0 {
            let index = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            blocks.extend_from_slice(self.bytes(index, nid));
            #[cfg(since_647)]
            if index == NpcInfoProt::Damage.to_index() {
                let len = self.fixed[index][slot].len as usize;
                let view = &mut self.hit_views[slot];
                view.offset = (blocks.len() - len - start) as u16;
                view.len = len as u16;
            }
        }
        self.highs[slot] = (blocks.len() - start) as u16;
        self.spans[slot] = Span::new(start, blocks.len());
        self.blocks = blocks;
    }

    /// Returns the pre-coalesced full high-definition block for an NPC (mask
    /// header + every block), written by the encoder with a single `pdata`.
    #[inline(always)]
    pub fn high_block(&self, nid: Nid) -> &[u8] {
        unsafe {
            let span = *self.spans.get_unchecked(nid.index());
            self.blocks
                .get_unchecked(span.start as usize..span.end as usize)
        }
    }

    /// Writes an NPC's high block as `observer` (a pid) sees it: on 647 the
    /// hits they dealt bright, the rest as a bystander sees them.
    #[inline(always)]
    pub fn write_high_block_for(
        &self,
        buf: &mut Packet,
        nid: Nid,
        #[cfg_attr(before_647, allow(unused_variables))] observer: Pid,
    ) {
        let block = self.high_block(nid);
        #[cfg(since_647)]
        {
            let view = &self.hit_views[nid.index()];
            let bright = view.bright(observer);
            if bright != 0 {
                splice(buf, block, view.offset, view.len, |buf| {
                    NpcInfoDamage {
                        hits: view.hits(),
                        bright,
                    }
                    .encode(buf)
                });
                return;
            }
        }
        buf.pdata(block, 0, block.len());
    }

    /// Writes what `observer` gets of NPC `nid` as it adds it: this tick's
    /// blocks and which way the NPC faces.
    #[inline]
    pub fn write_low_block_for(&self, buf: &mut Packet, nid: Nid, observer: Pid) {
        let mut blocks = self.ticks[nid.index()].with(Blocks::npc(NpcInfoProt::FaceCoord));
        if self.low_faces[nid.index()].entity.is_some() {
            blocks = blocks.with(Blocks::npc(NpcInfoProt::FaceEntity));
        }
        self.write_blocks(buf, nid, blocks, observer);
    }

    /// Writes what a session replay's keyframe shows of NPC `nid`: which way
    /// it faces, cached for the tick as for an add.
    pub fn write_keyframe_block(
        &mut self,
        buf: &mut Packet,
        nid: Nid,
        info: &EntityMasks,
        coord: CoordGrid,
    ) {
        let face = Self::low_face(info, coord, ONE_TILE);
        self.cache_face(nid, face);
        let mut blocks = Blocks::npc(NpcInfoProt::FaceCoord);
        if face.entity.is_some() {
            blocks = blocks.with(Blocks::npc(NpcInfoProt::FaceEntity));
        }
        self.write_blocks(buf, nid, blocks, Pid::new(0));
    }

    /// Writes `blocks` of NPC `nid` under their mask header, in the order the
    /// client reads them, as `observer` (a pid) sees them.
    fn write_blocks(
        &self,
        buf: &mut Packet,
        nid: Nid,
        blocks: Blocks,
        #[cfg_attr(before_647, allow(unused_variables))] observer: Pid,
    ) {
        let (header, len) = NpcInfoProt::header(blocks.masks);
        buf.pdata(&header, 0, len);
        let mut order = blocks.order;
        while order != 0 {
            let index = order.trailing_zeros() as usize;
            order &= order - 1;
            #[cfg(since_647)]
            if index == NpcInfoProt::Damage.to_index() {
                let view = &self.hit_views[nid.index()];
                NpcInfoDamage {
                    hits: view.hits(),
                    bright: view.bright(observer),
                }
                .encode(buf);
                continue;
            }
            let bytes = self.bytes(index, nid);
            buf.pdata(bytes, 0, bytes.len());
        }
    }

    /// Encodes `block` as NPC `nid`'s `prot` block, and returns its bit in
    /// the read order.
    #[inline(always)]
    fn set(&mut self, prot: NpcInfoProt, nid: Nid, block: &impl InfoMessage) -> u16 {
        let index = prot.to_index();
        self.fixed[index][nid.index()].set(block);
        1 << index
    }

    /// NPC `nid`'s encoded block at `index` in the read order, empty when it
    /// has none.
    #[inline(always)]
    fn bytes(&self, index: usize, nid: Nid) -> &[u8] {
        let slot = nid.index();
        unsafe {
            match index {
                i if i == NpcInfoProt::Say.to_index() => {
                    self.says.get_unchecked(slot).as_deref().unwrap_or_default()
                }
                #[cfg(all(since_530, before_647))]
                i if i == NpcInfoProt::ModelAnims.to_index() => self
                    .model_anims
                    .get_unchecked(slot)
                    .as_deref()
                    .unwrap_or_default(),
                _ => self.fixed.get_unchecked(index).get_unchecked(slot).bytes(),
            }
        }
    }

    #[inline(always)]
    fn has(&self, nid: Nid, prot: NpcInfoProt) -> bool {
        !self.bytes(prot.to_index(), nid).is_empty()
    }

    fn low_face(info: &EntityMasks, coord: CoordGrid, size: u8) -> LowFace<NpcInfoFaceCoord> {
        let (x, z) = facing(info, coord, size);
        LowFace {
            entity: info.face_entity,
            coord: NpcInfoFaceCoord { x, z },
        }
    }

    /// Caches the blocks for which way NPC `nid` faces, for this tick's adds,
    /// unless it has them this tick.
    #[inline(always)]
    fn cache_face(&mut self, nid: Nid, face: LowFace<NpcInfoFaceCoord>) {
        if let Some(entity) = face.entity
            && !self.has(nid, NpcInfoProt::FaceEntity)
        {
            self.written.push(nid);
            self.set(NpcInfoProt::FaceEntity, nid, &NpcInfoFaceEntity { entity });
        }
        if !self.has(nid, NpcInfoProt::FaceCoord) {
            self.written.push(nid);
            self.set(NpcInfoProt::FaceCoord, nid, &face.coord);
        }
    }

    #[inline(always)]
    pub const fn highdefinitions(&self, nid: Nid) -> usize {
        unsafe { *self.highs.as_ptr().add(nid.index()) as usize }
    }

    /// The most a low-definition update can be: the face coord is always
    /// sent, and the face entity with it when the NPC has one, under one
    /// mask header (two bytes on 530 and 592).
    pub const LOW_LEN: usize =
        NpcInfoProt::header(NpcInfoProt::FaceCoord as u16 | NpcInfoProt::FaceEntity as u16).1
            + size_of::<u16>()
            + 2 * size_of::<u16>();

    /// Clears the blocks of every NPC written this tick. NPCs never written
    /// this tick cost nothing.
    #[inline]
    pub fn remove_temporary(&mut self) {
        let written = mem::take(&mut self.written);
        for &nid in &written {
            let idx = nid.index();
            self.highs[idx] = 0;
            for slots in self.fixed.iter_mut() {
                slots[idx].len = 0;
            }
            if let Some(say) = &mut self.says[idx] {
                say.clear();
            }
            #[cfg(all(since_530, before_647))]
            if let Some(anims) = &mut self.model_anims[idx] {
                anims.clear();
            }
            #[cfg(since_647)]
            {
                self.hit_views[idx].count = 0;
            }
            self.spans[idx] = Span::default();
            self.ticks[idx] = Blocks::default();
        }
        self.blocks.clear();
        self.written = written;
        self.written.clear();
    }

    /// Drops everything kept for an NPC that despawned.
    #[inline]
    pub fn remove_permanent(&mut self, nid: Nid) {
        let idx = nid.index();
        #[cfg(since_647)]
        {
            self.says[idx] = None;
        }
        self.highs[idx] = 0;
        self.spans[idx] = Span::default();
    }
}

#[cfg(test)]
mod face_tests {
    use super::*;

    #[test]
    fn facing_the_current_tile_preserves_the_previous_direction() {
        let pid = Pid::new(7);
        let mut r = PlayerRenderer::new();
        let mut info = EntityMasks::new();
        let coord = CoordGrid::new(3222, 0, 3218);
        let (x, z) = (
            CoordGrid::fine(coord.x(), ONE_TILE),
            CoordGrid::fine(coord.z(), ONE_TILE),
        );
        info.focus_player(x + 2, z, true);
        r.compute_info(pid, &info, coord);
        r.cache_low(pid, &info, coord);
        let east = r.bytes(PlayerInfoProt::FaceCoord.to_index(), pid).to_vec();
        #[cfg(before_530)]
        assert_eq!(east, [0x19, 0x2F, 0x19, 0x25]);
        #[cfg(all(since_530, before_592))]
        assert_eq!(east, [0x19, 0x2F, 0xA5, 0x19]);
        #[cfg(rev = "592")]
        assert_eq!(east, [0x30, 0]);
        #[cfg(all(since_647, before_742))]
        assert_eq!(east, [0x30, 0x80]);
        #[cfg(since_742)]
        assert_eq!(east, [0, 0x30]);

        r.remove_temporary();
        info.reset();
        info.focus_player(x, z, true);
        r.compute_info(pid, &info, coord);
        r.cache_low(pid, &info, coord);
        assert!(
            r.high_block(pid).is_empty(),
            "no angle update for the player's own tile"
        );
        r.ready_low(pid);
        assert_eq!(r.bytes(PlayerInfoProt::FaceCoord.to_index(), pid), east);

        r.remove_temporary();
        info.masks |= PlayerInfoProt::Anim as u16;
        info.anim_id = Some(TypeId::new(733));
        info.anim_delay = Some(0);
        r.compute_info(pid, &info, coord);
        assert_eq!(r.ticks[pid.index()].masks, PlayerInfoProt::Anim as u16);
        assert!(!r.has(pid, PlayerInfoProt::FaceCoord));
        assert!(r.has(pid, PlayerInfoProt::Anim));

        r.remove_temporary();
        info.reset();
        info.focus_player(x, z - 2, true);
        r.compute_info(pid, &info, coord);
        #[cfg(before_530)]
        assert_eq!(
            r.bytes(PlayerInfoProt::FaceCoord.to_index(), pid),
            [0x19, 0x2D, 0x19, 0x23]
        );
        #[cfg(all(since_530, before_592))]
        assert_eq!(
            r.bytes(PlayerInfoProt::FaceCoord.to_index(), pid),
            [0x19, 0x2D, 0xA3, 0x19]
        );
        #[cfg(all(since_647, before_742))]
        assert_eq!(
            r.bytes(PlayerInfoProt::FaceCoord.to_index(), pid),
            [0, 0x80]
        );
        #[cfg(any(rev = "592", since_742))]
        assert_eq!(r.bytes(PlayerInfoProt::FaceCoord.to_index(), pid), [0, 0]);
    }
}

#[cfg(all(test, since_530, before_647))]
mod classic_tests {
    use super::*;
    use rs_protocol::network::game::info::player::model_anims::ModelAnim;

    const ANIMS: [ModelAnim; 1] = [ModelAnim {
        seq: 0x0102,
        delay: 3,
        slots: 0x0801,
    }];

    #[test]
    fn a_player_block_follows_the_client_read_order_and_reaches_its_speaker() {
        let pid = Pid::new(7);
        let mut r = PlayerRenderer::new();
        let mut info = EntityMasks::new();
        info.masks = PlayerInfoProt::Chat as u16
            | PlayerInfoProt::Damage as u16
            | PlayerInfoProt::Anim as u16
            | PlayerInfoProt::FaceEntity as u16
            | PlayerInfoProt::Damage2 as u16
            | PlayerInfoProt::ModelAnims as u16
            | PlayerInfoProt::SpotAnim as u16;
        info.chat_bytes = Some(vec![2, 0x48, 0x69].into_boxed_slice());
        info.chat_colour = Some(3);
        info.chat_effects = Some(1);
        info.chat_crown = Some(2);
        info.apply_damage(300, 1, 50, 100, PlayerInfoProt::Damage as u16);
        info.damage2_taken = Some(7);
        info.damage2_type = Some(2);
        info.anim_id = Some(TypeId::new(0x1234));
        info.anim_delay = Some(5);
        info.face_entity = Some(0x8005);
        info.model_anims = Some(Box::new(ANIMS));
        info.spotanim = Some(TypeId::new(0x0123));
        info.spotanim_height = Some(92);
        info.spotanim_delay = Some(5);
        r.compute_info(pid, &info, CoordGrid::new(3222, 0, 3218));
        #[cfg(rev = "592")]
        let expected = [
            0x9E, 0x31, 1, 1, 1, 2, 0x7D, 1, 8, 0x85, 0x80, 3, 0x81, 0x82, 0x83, 2, 0x48, 0x69,
            0x23, 1, 0, 0x5C, 0, 5, 0x80, 0x12, 0x34, 5, 0x81, 0x2C, 0x81, 0xFF, 7, 0x7E,
        ];
        #[cfg(rev = "530")]
        let expected = [
            0x9B, 0x0B, 1, 3, 2, 3, 0x69, 0x48, 2, 0x81, 0x2C, 0x81, 1, 0x12, 0x34, 5, 0x80, 0x85,
            7, 0x7E, 0xFF, 2, 1, 0x83, 8, 1, 0x23, 0x01, 0x5C, 0, 5, 0,
        ];
        assert_eq!(r.high_block(pid), expected);
        assert_eq!(r.highdefinitions(pid), expected.len());
        let mut buf = Packet::new(64);
        r.write_high_block_for(
            &mut buf,
            pid,
            Observer {
                pid,
                #[cfg(rev = "530")]
                origin: CoordGrid::default(),
            },
        );
        assert_eq!(&buf.data[..buf.pos], expected);

        r.remove_temporary();
        info.reset();
        assert!(r.high_block(pid).is_empty());
        assert!(!r.has(pid, PlayerInfoProt::ModelAnims));
    }

    #[test]
    fn an_npc_block_follows_the_client_read_order_under_two_mask_bytes() {
        let nid = Nid::new(9);
        let mut r = NpcRenderer::new();
        let mut info = EntityMasks::new();
        info.masks = NpcInfoProt::Damage2 as u16
            | NpcInfoProt::Anim as u16
            | NpcInfoProt::ChangeType as u16
            | NpcInfoProt::Say as u16
            | NpcInfoProt::ModelAnims as u16
            | NpcInfoProt::SpotAnim as u16
            | NpcInfoProt::FaceCoord as u16;
        info.apply_damage(300, 1, 200, 255, NpcInfoProt::Damage as u16);
        info.damage2_taken = Some(9);
        info.damage2_type = Some(3);
        info.anim_id = Some(TypeId::new(0x1234));
        info.anim_delay = Some(5);
        info.changetype = Some(TypeId::new(0x1087));
        info.say = Some("hi".into());
        info.model_anims = Some(Box::new(ANIMS));
        info.face_x = Some(0x192F);
        info.face_z = Some(0x1925);
        info.spotanim = Some(TypeId::new(0x0123));
        info.spotanim_height = Some(92);
        info.spotanim_delay = Some(5);
        r.compute_info(nid, &info);
        #[cfg(rev = "592")]
        let expected = [
            0xF7, 0x14, 0xFF, 1, 2, 0x83, 8, 1, 0x10, 0x87, 9, 0x83, 0x19, 0xAF, 0x25, 0x19, 0x34,
            0x12, 0x7B, 1, 0xA3, 0x5C, 0, 5, 0, 0x80, b'h', b'i', 0, 0x81, 0x2C, 0x81, 0x48,
        ];
        #[cfg(rev = "530")]
        let expected = [
            0xFB, 0x03, 0xFF, 0xFF, 0xB8, 0xF7, 0x7D, 0x12, 0x34, 5, 1, 0xA3, 5, 0, 0x5C, 0, 0x87,
            0x10, b'h', b'i', 0, 0xFF, 2, 1, 0x7D, 8, 1, 0x19, 0xAF, 0x19, 0x25,
        ];
        assert_eq!(r.high_block(nid), expected);
        assert_eq!(
            NpcRenderer::LOW_LEN,
            2 + 2 + 4,
            "the face coord takes two mask bytes"
        );
    }

    #[cfg(rev = "592")]
    #[test]
    fn deferred_regions_keep_the_last_tile_for_removals_and_retry_next_tick() {
        let mut renderer = PlayerRenderer::new();
        let (first, second) = (Pid::new(5), Pid::new(71));
        renderer.track_region(first, 0x1234);
        renderer.track_region(second, 0x5678);
        renderer.limit_region_moves(1);
        assert_eq!(renderer.region(first), 0x1234);
        assert_eq!(renderer.region(second), 0);

        renderer.remove_temporary();
        assert_eq!(renderer.last_local_region(second), 0x5678);
        assert_eq!(renderer.last_region(second), 0);
        renderer.track_region(second, 0x5678);
        renderer.limit_region_moves(1);
        assert_eq!(renderer.region(second), 0x5678);
    }

    #[cfg(rev = "530")]
    #[test]
    fn adds_carry_the_classic_index_of_the_way_they_face() {
        let pid = Pid::new(7);
        let nid = Nid::new(9);
        let coord = CoordGrid::new(3222, 0, 3218);
        let (x, z) = (
            CoordGrid::fine(coord.x(), ONE_TILE),
            CoordGrid::fine(coord.z(), ONE_TILE),
        );
        let mut players = PlayerRenderer::new();
        let mut info = EntityMasks::new();
        players.cache_low(pid, &info, coord);
        assert_eq!(players.add_direction(pid), 6, "south with no facing");
        info.focus_player(x + 2, z, false);
        players.cache_low(pid, &info, coord);
        assert_eq!(players.add_direction(pid), 4, "east");

        let mut npcs = NpcRenderer::new();
        let mut info = EntityMasks::new();
        info.focus_npc(CoordGrid::fine(coord.x(), 2), z + 8, false);
        npcs.cache_low(nid, &info, coord, 2);
        assert_eq!(
            npcs.add_direction(nid),
            1,
            "north of a two-tile npc's centre"
        );
    }
}

#[cfg(all(test, since_647))]
mod move_speed_tests {
    use super::*;

    fn move_speed_block(r: &PlayerRenderer, pid: Pid) -> Option<u8> {
        let byte = r.fixed[PlayerInfoProt::MoveSpeed.to_index()][pid.index()].data[0];
        #[cfg(since_742)]
        let byte = byte.wrapping_sub(128);
        r.has(pid, PlayerInfoProt::MoveSpeed).then_some(byte)
    }

    #[test]
    fn an_added_player_carries_the_move_speed_sent_ticks_earlier() {
        let pid = Pid::new(7);
        let mut r = PlayerRenderer::new();
        let mut info = EntityMasks::new();
        info.masks = PlayerInfoProt::MoveSpeed as u16;
        info.move_speed = Some(2);
        r.compute_info(pid, &info, CoordGrid::new(3222, 0, 3218));
        assert_eq!(move_speed_block(&r, pid), Some(2));

        r.remove_temporary();
        assert_eq!(move_speed_block(&r, pid), None, "the tick's block is gone");

        r.cache_move_speed(pid);
        assert_eq!(
            move_speed_block(&r, pid),
            Some(2),
            "and the add still says run"
        );
    }

    #[test]
    fn chat_is_kept_for_message_public_and_makes_no_block() {
        let pid = Pid::new(70);
        let mut r = PlayerRenderer::new();
        let mut info = EntityMasks::new();
        info.masks = PlayerInfoProt::Chat as u16;
        info.chat_bytes = Some(vec![2, 0x48, 0x69].into_boxed_slice());
        info.chat_colour = Some(3);
        info.chat_effects = Some(1);
        info.chat_crown = Some(2);
        r.compute_info(pid, &info, CoordGrid::new(3222, 0, 3218));
        assert_eq!(r.chat(pid), [3, 1, 2, 2, 0x48, 0x69]);
        assert_eq!(r.chatted()[1], 1 << 6);
        assert_eq!(r.highdefinitions(pid), 0, "chat alone is no update block");

        r.remove_temporary();
        assert!(r.chat(pid).is_empty());
        assert_eq!(r.chatted()[1], 0);
    }

    #[test]
    fn a_slot_freed_by_logout_goes_back_to_walk() {
        let pid = Pid::new(7);
        let mut r = PlayerRenderer::new();
        let mut info = EntityMasks::new();
        info.masks = PlayerInfoProt::MoveSpeed as u16;
        info.move_speed = Some(2);
        r.compute_info(pid, &info, CoordGrid::new(3222, 0, 3218));
        r.remove_temporary();
        r.remove_permanent(pid);
        r.cache_move_speed(pid);
        assert_eq!(move_speed_block(&r, pid), Some(DEFAULT_MOVE_SPEED));
    }

    #[test]
    fn observer_caches_do_not_change_the_ticks_update_block() {
        let pid = Pid::new(7);
        let nid = Nid::new(9);
        let mut player = PlayerRenderer::new();
        let mut npc = NpcRenderer::new();
        let coord = CoordGrid::new(3222, 0, 3218);
        let mut info = EntityMasks::new();
        info.last_appearance_info = Some(vec![1, 2, 3].into_boxed_slice());
        info.masks = PlayerInfoProt::Appearance as u16;
        player.compute_info(pid, &info, coord);
        player.remove_temporary();

        info.masks = PlayerInfoProt::MoveSpeed as u16;
        info.move_speed = Some(2);
        player.compute_info(pid, &info, coord);
        #[cfg(before_742)]
        let block: &[u8] = &[0x8, 2];
        #[cfg(since_742)]
        let block: &[u8] = &[0x80, 130];
        assert_eq!(player.high_block(pid), block);
        player.cache_face(
            pid,
            LowFace {
                entity: Some(42),
                coord: face_coord(6445, 6437, coord),
            },
        );
        player.cache_move_speed(pid);
        assert_eq!(player.high_block(pid), block);
        assert_eq!(player.highdefinitions(pid), 2);
        assert!(player.has(pid, PlayerInfoProt::Appearance));

        info.masks = NpcInfoProt::ChangeType as u16;
        info.changetype = Some(TypeId::new(4231));
        npc.compute_info(nid, &info);
        #[cfg(before_742)]
        let block: &[u8] = &[0x2, 0x10, 0x87];
        #[cfg(since_742)]
        let block: &[u8] = &[0x80, 0x10, 0x87];
        assert_eq!(npc.high_block(nid), block);
        npc.cache_face(
            nid,
            LowFace {
                entity: Some(42),
                coord: NpcInfoFaceCoord { x: 6445, z: 6437 },
            },
        );
        assert_eq!(npc.high_block(nid), block);
        assert_eq!(npc.highdefinitions(nid), 3);

        player.remove_temporary();
        npc.remove_temporary();
        assert!(player.high_block(pid).is_empty());
        assert!(npc.high_block(nid).is_empty());
        assert!(player.has(pid, PlayerInfoProt::Appearance));
    }
}
