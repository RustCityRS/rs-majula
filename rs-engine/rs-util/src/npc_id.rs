use crate::slot_id::impl_slot_id;

/// An NPC slot, independent of the NPC's current type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Nid(u16);

impl_slot_id!(Nid);

impl Nid {
    /// A script's packed NPC UID stores its slot in the low 16 bits.
    pub const fn from_uid(uid: i32) -> Self {
        Self(uid as u16)
    }

    /// Projectiles use positive IDs for NPCs, with zero reserved for no entity.
    pub const fn projanim_id(self) -> i16 {
        self.raw().wrapping_add(1) as i16
    }
}
