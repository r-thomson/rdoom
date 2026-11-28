use crate::thinker::Think;
use crate::world::World;
use glam::Vec3;
use utils::angle::Angle;
use utils::arena;

pub type MobjId = arena::Key<Mobj>;

/// A map object: monsters, projectiles, decorations, etc. Called "things" then
/// they are placed in the map.
#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct Mobj {
	pub(crate) pos: Vec3,
	pub(crate) vel: Vec3,
	pub(crate) angle: Angle,
	pub(crate) pitch: Angle,
	pub(crate) radius: f32,
	pub(crate) height: f32,
}

impl Think for Mobj {
	fn think(world: &mut World, id: MobjId) {
		let Some(mobj) = world.mobjs.get_mut(id) else { return };

		// TODO: placeholder for full think()
		mobj.pos += mobj.vel;
	}
}
