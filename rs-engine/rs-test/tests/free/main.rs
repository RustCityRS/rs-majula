//! Suites run again on a free-to-play world, as World 1 runs (`--members
//! false`), as one test binary. The collision map is the process's, so these
//! are not in the `members` binary.
//!
//! - Unstable Foundations: the cellar is a region copy of square 57_77, which
//!   free2play.csv leaves out: a free world loads it from the server's own
//!   `maps/free2play_server.csv`.
//! - Random events: the events' squares that free2play.csv leaves out, a free
//!   world loads from the server's own `maps/free2play_server.csv`.
//! - Pottery: the wheel's and oven's menus have no plant pot.

/// This binary's worlds are free-to-play.
#[allow(dead_code)]
const MEMBERS: bool = false;

#[cfg(since_647)]
#[path = "../members/pottery.rs"]
mod pottery;
#[path = "../members/random_events.rs"]
mod random_events;
#[cfg(since_647)]
#[path = "../members/ufoundations.rs"]
mod ufoundations;
