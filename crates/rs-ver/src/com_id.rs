use std::fmt;

#[cfg(before_530)]
type Repr = u16;
#[cfg(since_530)]
type Repr = i32;

/// A component id before 530, then the packed `interface << 16 | component`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct ComId(Repr);

impl ComId {
    pub const fn new(id: Repr) -> Self {
        Self(id)
    }

    pub const fn from_int(id: i32) -> Self {
        Self(id as Repr)
    }

    pub const fn raw(self) -> Repr {
        self.0
    }

    #[cfg(before_530)]
    pub const fn int(self) -> i32 {
        self.0 as i32
    }

    #[cfg(since_530)]
    pub const fn int(self) -> i32 {
        self.0
    }

    #[cfg(since_530)]
    pub const fn interface(self) -> u16 {
        (self.0 >> 16) as u16
    }
}

impl From<u16> for ComId {
    fn from(id: u16) -> Self {
        Self(id as Repr)
    }
}

#[cfg(before_530)]
impl TryFrom<i32> for ComId {
    type Error = std::num::TryFromIntError;

    fn try_from(id: i32) -> Result<Self, Self::Error> {
        u16::try_from(id).map(Self)
    }
}

#[cfg(since_530)]
impl From<i32> for ComId {
    fn from(id: i32) -> Self {
        Self(id)
    }
}

impl From<ComId> for i32 {
    fn from(id: ComId) -> Self {
        id.int()
    }
}

impl fmt::Display for ComId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
