#[cfg(since_530)]
pub mod asset;
#[cfg(since_592)]
pub mod defaults;
#[cfg(since_647)]
pub mod loading;
pub mod map;
pub mod map_references;
#[cfg(since_530)]
pub mod material;
#[cfg(since_647)]
pub mod shader;
#[cfg(since_647)]
mod shader_constants;
pub mod song;
#[cfg(since_592)]
pub mod wma;
#[cfg(before_530)]
pub mod worldmap;
#[cfg(all(since_530, before_592))]
pub mod worldmap_layers;
#[cfg(since_592)]
pub mod worldmap_source;
