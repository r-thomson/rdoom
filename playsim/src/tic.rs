use glam::{Vec2, Vec3};
use utils::angle::Angle;

use crate::mobj::{Mobj, MobjId};
use crate::player::VIEW_HEIGHT;

/// The player's resolved intent for one tic.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TicCmd {
	/// Movement direction relative to the player's body. Each component is [-1, 1].
	pub movement: Vec2,
	/// Moves at running speed instead of walking speed.
	pub run: bool,
	/// How far to yaw this tic, in radians; counterclockwise is positive.
	pub turn: f32,
	/// How far to pitch this tic, in radians; up is positive.
	pub pitch: f32,
}

/// The result of a single game tic.
pub struct TicOutput {
	/// Where the player sees from, or `None` if the player has no body.
	pub view: Option<ViewpointSnapshot>,
	/// Every mobj except for the viewing player's body.
	pub mobjs: Vec<MobjSnapshot>,
}

/// The location of a player's viewpoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewpointSnapshot {
	pub pos: Vec3,
	pub prev_pos: Vec3, // For interpolation
	pub angle: Angle,
	pub pitch: Angle,
}

impl ViewpointSnapshot {
	pub(crate) fn for_mobj(mobj: &Mobj) -> Self {
		let eye = Vec3::Z * VIEW_HEIGHT;
		Self {
			pos: mobj.pos + eye,
			prev_pos: mobj.prev_pos + eye,
			angle: mobj.angle,
			pitch: mobj.pitch,
		}
	}
}

/// A mobj's position and size at the end of a tic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MobjSnapshot {
	pub id: MobjId,
	pub pos: Vec3,
	pub prev_pos: Vec3, // For interpolation
	pub angle: Angle,
	pub radius: f32,
	pub height: f32,
}

impl MobjSnapshot {
	pub(crate) fn for_mobj(id: MobjId, mobj: &Mobj) -> Self {
		Self {
			id,
			pos: mobj.pos,
			prev_pos: mobj.prev_pos,
			angle: mobj.angle,
			radius: mobj.radius,
			height: mobj.height,
		}
	}
}
