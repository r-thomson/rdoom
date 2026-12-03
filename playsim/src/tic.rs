use glam::Vec3;
use utils::angle::Angle;

use crate::mobj::Mobj;
use crate::player::VIEW_HEIGHT;

/// The player's resolved intent for one tic.
pub struct TicCmd {}

/// The result of a single game tic.
pub struct TicOutput {
	/// Where the player sees from, or `None` if the player has no body.
	pub view: Option<ViewPosition>,
}

/// The location of a player's viewpoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewPosition {
	pub pos: Vec3,
	pub angle: Angle,
	pub pitch: Angle,
}

impl ViewPosition {
	pub(crate) fn for_mobj(mobj: &Mobj) -> Self {
		Self { pos: mobj.pos + Vec3::Z * VIEW_HEIGHT, angle: mobj.angle, pitch: mobj.pitch }
	}
}
