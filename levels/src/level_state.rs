use crate::level::{Line, Sector, Side};
use utils::typed_index::Indexed;

/// Everything about a map's geometry that can change at runtime.
#[derive(Debug, Clone)]
pub struct LevelState {
	pub sectors: Vec<SectorState>,
	pub lines: Vec<LineState>,
	pub sides: Vec<SideState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectorState {
	pub floor_height: f32,
	pub ceiling_height: f32,
	pub light: u8,
	pub special: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineState {
	/// Seen by a player, so drawn on the automap.
	pub mapped: bool,
	pub special: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SideState {}

impl Indexed for SectorState {
	type Kind = Sector;
}

impl Indexed for LineState {
	type Kind = Line;
}

impl Indexed for SideState {
	type Kind = Side;
}
