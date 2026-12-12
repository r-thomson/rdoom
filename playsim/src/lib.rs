#![forbid(unsafe_code)]

pub mod light;
pub mod mobj;
pub mod mobj_types;
pub mod mover;
mod player;
mod thinker;
mod tic;
mod world;

pub use player::{MAX_PLAYERS, MAX_VIEW_PITCH};
pub use tic::{MobjSnapshot, TicCmd, TicOutput, ViewpointSnapshot};
pub use world::World;

/// How many tics the simulation should run per second.
pub const TIC_RATE: u32 = 35;
