use crate::thinker::Think;
use crate::world::World;
use utils::arena;

pub type MoverId = arena::Key<Mover>;

/// A sector mover: doors, lifts, crushers, etc.
#[derive(Debug, Clone)]
pub struct Mover {}

impl Think for Mover {
	fn think(world: &mut World, id: MoverId) {
		let Some(_mover) = world.movers.get_mut(id) else { return };

		// TODO: placeholder for full think()
	}
}
