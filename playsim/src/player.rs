use crate::TicCmd;
use crate::mobj::MobjId;
use crate::mobj_types::MobjType;
use crate::world::World;
use glam::Vec2;
use utils::angle::Angle;

pub const MAX_PLAYERS: usize = 4;
pub const MAX_VIEW_PITCH: f32 = 89f32.to_radians();

pub(crate) const VIEW_HEIGHT: f32 = 41.0;

pub(crate) const PLAYER_STARTS: [MobjType; MAX_PLAYERS] = [
	MobjType::Player1Start,
	MobjType::Player2Start,
	MobjType::Player3Start,
	MobjType::Player4Start,
];

/// Maximum walking acceleration in map units/tic/tic, as (strafe, forward).
const WALK_THRUST: Vec2 = Vec2::new(24.0 / 32.0, 25.0 / 32.0);
/// Maximum running acceleration in map units/tic/tic, as (strafe, forward).
const RUN_THRUST: Vec2 = Vec2::new(40.0 / 32.0, 50.0 / 32.0);

/// A player in the game. Not a mobj itself, but owns the mobj that is its body.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Player {
	/// The player's body, or `None` if it has none (e.g. no player start thing).
	pub(crate) mobj: Option<MobjId>,
}

impl Player {
	/// Runs one tic for the player in `slot`, applying `cmd` to its body.
	pub(crate) fn think(world: &mut World, slot: usize, cmd: &TicCmd) {
		let Some(player) = &world.players[slot] else { return };
		let Some(body) = player.mobj.and_then(|id| world.mobjs.get_mut(id)) else { return };

		body.angle += Angle::from_radians(cmd.turn);
		body.pitch = Angle::from_radians(
			(body.pitch.radians() + cmd.pitch).clamp(-MAX_VIEW_PITCH, MAX_VIEW_PITCH),
		);

		if body.on_ground() {
			let thrust = cmd.movement * (if cmd.run { RUN_THRUST } else { WALK_THRUST });
			let forward = body.angle.to_vec2();
			let right = (body.angle - Angle::QUARTER_TURN).to_vec2();
			body.vel += (forward * thrust.y + right * thrust.x).extend(0.0);
		}
	}
}
