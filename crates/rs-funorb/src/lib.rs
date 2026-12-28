//! FunOrb game servers for the 2011 site.
//!
//! FunOrb's Java clients open one TCP socket per game, here a WebSocket, and
//! start with a handshake that names the game. The update stream that follows
//! serves the game's files the way RuneScape's JS5 does. The protocol follows
//! the open shattered-plans server (`funorb.shatteredplans.server`,
//! `ShatteredPlansServer.java`) and the bytes AlterOrb's server
//! (mgg-server.alterorb.net:43594) sends the Pool client.

mod game;
mod login;
mod session;
mod store;
mod ws;

pub use login::{Account, Credentials, Denied, Login, LoginRequest};
pub use session::{Event, Session};
pub use store::{Game, Games};
pub use ws::{PATH, router};
