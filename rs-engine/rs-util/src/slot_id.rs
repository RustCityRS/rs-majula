macro_rules! impl_slot_id {
    ($id:ident) => {
        impl $id {
            pub const fn new(slot: u16) -> Self {
                Self(slot)
            }

            pub const fn raw(self) -> u16 {
                self.0
            }

            pub const fn index(self) -> usize {
                self.0 as usize
            }

            pub const fn int(self) -> i32 {
                self.0 as i32
            }
        }

        impl From<u16> for $id {
            fn from(slot: u16) -> Self {
                Self(slot)
            }
        }

        impl TryFrom<i32> for $id {
            type Error = std::num::TryFromIntError;

            fn try_from(slot: i32) -> Result<Self, Self::Error> {
                u16::try_from(slot).map(Self)
            }
        }

        impl From<$id> for u16 {
            fn from(id: $id) -> Self {
                id.raw()
            }
        }

        impl From<$id> for usize {
            fn from(id: $id) -> Self {
                id.index()
            }
        }

        impl From<$id> for i32 {
            fn from(id: $id) -> Self {
                id.int()
            }
        }

        impl std::fmt::Display for $id {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

pub(super) use impl_slot_id;
