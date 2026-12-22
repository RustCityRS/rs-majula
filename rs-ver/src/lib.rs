pub mod archive;
mod com_id;
mod revision;
mod type_id;

pub use com_id::ComId;
pub use revision::{REVS, compile_target_revision};
pub use type_id::TypeId;

#[cfg(before_530)]
pub const STRING_TERMINATOR: u8 = 10;
#[cfg(since_530)]
pub const STRING_TERMINATOR: u8 = 0;
