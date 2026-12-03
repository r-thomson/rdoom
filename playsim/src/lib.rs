#![forbid(unsafe_code)]

pub mod light;
pub mod mobj;
pub mod mover;
mod player;
mod thinker;
mod world;

pub use player::MAX_PLAYERS;
pub use world::World;

/// How many tics the simulation should run per second.
pub const TIC_RATE: u32 = 35;
