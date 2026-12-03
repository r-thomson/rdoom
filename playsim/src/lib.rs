#![forbid(unsafe_code)]

pub mod light;
pub mod mobj;
pub mod mover;
mod thinker;
mod world;

pub use world::World;

/// How many tics the simulation should run per second.
pub const TIC_RATE: u32 = 35;
