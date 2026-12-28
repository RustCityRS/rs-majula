#[cfg(before_647)]
use rs_engine as _;

#[cfg(since_647)]
mod engine;
#[cfg(since_647)]
mod interface;
#[cfg(since_647)]
mod links;
#[cfg(since_647)]
mod player;
#[cfg(since_647)]
mod script;
#[cfg(since_647)]
mod vars;

#[cfg(since_647)]
pub use engine::{LobbyConfig, LobbyEngine};
