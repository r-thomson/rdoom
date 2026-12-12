use crate::mobj_types::MobjType;
use crate::thinker::Think;
use crate::world::World;
use glam::{Vec3, Vec3Swizzles};
use utils::angle::Angle;
use utils::arena;

pub type MobjId = arena::Key<Mobj>;

/// The fraction of a moving mobj's velocity that is retained each tic.
pub(crate) const FRICTION: f32 = 0xE800 as f32 / 65536.0;

/// How fast a falling mobj accelerates, in map units/tic/tic.
pub(crate) const GRAVITY: f32 = 1.0;

/// A map object: monsters, projectiles, decorations, etc. Called "things" then
/// they are placed in the map.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Mobj {
	pub(crate) kind: MobjType,

	/// The slot of the player whose body this is, if any.
	pub(crate) player: Option<usize>,

	pub(crate) pos: Vec3,
	pub(crate) prev_pos: Vec3, // For interpolation
	pub(crate) vel: Vec3,
	pub(crate) angle: Angle,
	pub(crate) pitch: Angle,

	pub(crate) radius: f32,
	pub(crate) height: f32,

	/// The height of the floor under the mobj, as of its last move.
	pub(crate) floor_z: f32,
}

impl Mobj {
	/// Returns a mobj of type `kind` at the origin.
	pub(crate) fn new(kind: MobjType) -> Self {
		let info = kind.info();
		Mobj {
			kind,
			player: None,
			pos: Vec3::ZERO,
			prev_pos: Vec3::ZERO,
			vel: Vec3::ZERO,
			angle: Angle::ZERO,
			pitch: Angle::ZERO,
			radius: info.radius,
			height: info.height,
			floor_z: 0.0,
		}
	}

	pub(crate) fn on_ground(&self) -> bool {
		self.pos.z <= self.floor_z
	}

	pub(crate) fn clear_interpolation(&mut self) {
		self.prev_pos = self.pos;
	}
}

impl Think for Mobj {
	fn think(world: &mut World, id: MobjId) {
		let Some(mobj) = world.mobjs.get_mut(id) else { return };

		mobj.pos += mobj.vel.xy().extend(0.0);
		// TODO: floor_z should be the highest point in the mobj's radius
		mobj.floor_z = world.state.sectors[world.level.sector_near(mobj.pos.xy())].floor_height;

		if mobj.on_ground() {
			mobj.vel.x *= FRICTION;
			mobj.vel.y *= FRICTION;
		}

		// TODO: ceiling collision
		mobj.pos.z += mobj.vel.z;
		if mobj.on_ground() {
			// TODO: there's no step height limit
			mobj.pos.z = mobj.floor_z;
			mobj.vel.z = mobj.vel.z.max(0.0);
		} else {
			// Match vanilla behavior where mobjs start falling a twice gravity
			mobj.vel.z -= if mobj.vel.z == 0.0 { 2.0 * GRAVITY } else { GRAVITY };
		}

		// TODO: mobj state machine
	}
}
