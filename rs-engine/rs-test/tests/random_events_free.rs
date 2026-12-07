//! The random events suite (`random_events.rs`) again, on a free-to-play world, as World 1 runs
//! (`--members false`). The events' squares that free2play.csv leaves out, a free world loads
//! from the server's own `maps/free2play_server.csv`.

#![cfg(since_530)]

/// This binary's worlds are free-to-play.
const MEMBERS: bool = false;

#[path = "random_events.rs"]
mod random_events;
