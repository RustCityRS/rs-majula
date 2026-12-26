use crate::slot_id::impl_slot_id;

/// A player slot. The same slot can hold another player after logout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Pid(u16);

impl_slot_id!(Pid);

impl Pid {
    /// A script's packed player UID stores its slot in the low 11 bits.
    pub const fn from_uid(uid: i32) -> Self {
        Self((uid & 0x7ff) as u16)
    }

    /// Projectiles use negative IDs for players, with zero reserved for no entity.
    pub const fn projanim_id(self) -> i16 {
        (-self.int() - 1) as i16
    }
}
