use glam::{Vec2, Vec3};
use levels::{Level, LevelState};
use renderer::Camera;
use utils::angle::Angle;

const PLAYER_1_START: u16 = 1;

const EYE_HEIGHT: f32 = 41.0;
const MAX_PITCH: f32 = (89.0f32).to_radians();

/// How far one count of mouse movement turns the view.
const RADIANS_PER_COUNT: f32 = 0.002;

/// Flying speeds, in map units per second.
const SPEED: f32 = 320.0;
const FAST_SPEED: f32 = 960.0;

/// Which way to fly. Each axis is −1 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveInput {
	pub forward: f32,
	pub right: f32,
	pub up: f32,
	pub fast: bool,
}

/// Returns a camera at the player 1 start's eye height, facing its angle.
///
/// Without a player 1 start, it starts at the origin; in the void, at height 0.
pub fn at_player_start(level: &Level, state: &LevelState) -> Camera {
	let start = level.things().iter().find(|thing| thing.doomed_num == PLAYER_1_START);
	let (pos, yaw) = start.map_or((Vec2::ZERO, Angle::ZERO), |thing| (thing.pos, thing.angle));
	let floor = level.sector_at(pos).map_or(0.0, |sector| state.sectors[sector].floor_height);
	Camera { pos: pos.extend(floor + EYE_HEIGHT), yaw, pitch: Angle::ZERO }
}

/// Turns by a mouse movement, in counts: right and down are positive.
pub fn turn(camera: &mut Camera, delta: Vec2) {
	camera.yaw -= Angle::from_radians(delta.x * RADIANS_PER_COUNT);
	camera.pitch = (camera.pitch - Angle::from_radians(delta.y * RADIANS_PER_COUNT))
		.clamp(-MAX_PITCH, MAX_PITCH);
}

/// Flies for `seconds`.
///
/// Forward and right follow the yaw only, so looking up or down doesn't change
/// where they go.
pub fn fly(camera: &mut Camera, input: MoveInput, seconds: f32) {
	let forward = camera.yaw.to_vec2().extend(0.0);
	let right = (camera.yaw - Angle::QUARTER_TURN).to_vec2().extend(0.0);
	let dir = forward * input.forward + right * input.right + Vec3::Z * input.up;

	let speed = if input.fast { FAST_SPEED } else { SPEED };
	camera.pos += dir.clamp_length_max(1.0) * speed * seconds;
}
