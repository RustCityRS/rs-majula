//! The Unstable Foundations suite (`ufoundations.rs`) again, on a free-to-play world, as World 1
//! runs (`--members false`). The cellar is a region copy of square 57_77, which free2play.csv
//! leaves out: a free world loads it from the server's own `maps/free2play_server.csv`.

#![cfg(since_647)]

/// This binary's worlds are free-to-play.
const MEMBERS: bool = false;

#[path = "ufoundations.rs"]
mod ufoundations;
