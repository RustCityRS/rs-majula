//! Every headless suite on a members' world, as one test binary: one build,
//! one link, and one world loaded per run, each test running on a fork of it
//! (see `rs_test::runner::on_loaded_world`). A suite is a module, so
//! `cargo test -p rs-test --test members demon_slayer::` runs one suite.
//!
//! Every other file in this folder is a suite: `build.rs` declares each as a
//! module, so adding a suite is adding its file.
//!
//! The free-to-play suites are the `free` binary: the collision map is the
//! process's, so a binary keeps to one kind of world.

/// This binary's worlds are members' worlds.
#[allow(dead_code)]
const MEMBERS: bool = true;

/// The client's packet encoders, shared by the suites that send raw packets.
#[cfg(since_530)]
#[allow(dead_code)]
#[path = "../../../../rs-protocol/tests/support/client_packet.rs"]
mod client_packet;

include!(concat!(env!("OUT_DIR"), "/members_suites.rs"));
