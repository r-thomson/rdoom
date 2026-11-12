#![forbid(unsafe_code)]

pub mod light;
pub mod mobj;
pub mod mover;
mod thinker;
mod world;

pub use world::World;
