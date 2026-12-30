//! Suites run again on a free-to-play world, as World 1 runs (`--members
//! false`), as one test binary. The collision map is the process's, so these
//! are not in the `members` binary.
//!
//! - The water altar: its temple moved off free2play.csv's square before 2011, and the
//!   server's own list has the new one.
//! - Unstable Foundations: the cellar is a region copy of square 57_77, which
//!   free2play.csv leaves out: a free world loads it from the server's own
//!   `maps/free2play_server.csv`.
//! - The Blood Pact: the Lumbridge Catacombs, squares 60_86 and 62_86, load
//!   from `maps/free2play_server.csv` too.
//! - Random events: the events' squares that free2play.csv leaves out, a free
//!   world loads from the server's own `maps/free2play_server.csv`.
//! - Wind Rush: a free spell, cast on a free world.
//! - A tool leprechaun's Teleport: Vinesweeper is in a members' square.

#[cfg(all(since_647, before_742))]
#[path = "water_altar.rs"]
mod water_altar;

// Pottery: the wheel's and oven's menus have no plant pot.
#[cfg(since_647)]
#[path = "../members/pottery.rs"]
mod pottery;

/// This binary's worlds are free-to-play.
#[allow(dead_code)]
const MEMBERS: bool = false;
#[cfg(since_647)]
#[path = "../members/idle_energy.rs"]
mod idle_energy;

#[cfg(since_647)]
#[path = "../members/blood_pact.rs"]
mod blood_pact;
#[path = "../members/random_events.rs"]
mod random_events;
#[path = "../members/wind_rush.rs"]
mod wind_rush;
#[path = "../members/wind_rush.rs"]
mod wind_rush;

#[cfg(all(since_647, before_742))]
#[path = "../members/christmas_2010.rs"]
mod christmas_2010;
mod leprechaun_teleport;
#[cfg(since_647)]
mod resting;
#[cfg(since_647)]
#[path = "../members/ufoundations.rs"]
mod ufoundations;
