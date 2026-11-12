use crate::thinker::Think;
use crate::world::World;
use utils::arena;

pub type LightId = arena::Key<Light>;

/// A sector light effect.
#[derive(Debug, Clone)]
pub struct Light {}

impl Think for Light {
	fn think(world: &mut World, id: LightId) {
		let Some(_light) = world.lights.get_mut(id) else { return };

		// TODO: placeholder for full think()
	}
}
