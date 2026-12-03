use crate::mobj::MobjId;

pub const MAX_PLAYERS: usize = 4;

pub(crate) const VIEW_HEIGHT: f32 = 41.0;

/// A player in the game. Not a mobj itself, but owns the mobj that is its body.
#[derive(Debug, Clone, Default, PartialEq)]
#[allow(dead_code)]
pub(crate) struct Player {
	/// The player's body, or `None` if it has none (e.g. no player start thing).
	pub(crate) mobj: Option<MobjId>,
}
