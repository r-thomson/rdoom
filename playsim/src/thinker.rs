use crate::light::{Light, LightId};
use crate::mobj::{Mobj, MobjId};
use crate::mover::{Mover, MoverId};
use crate::world::World;
use utils::arena;

/// A thing that "thinks" every tic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thinker {
	Mobj(MobjId),
	Mover(MoverId),
	Light(LightId),
}

impl Thinker {
	pub(crate) fn think(self, world: &mut World) {
		match self {
			Thinker::Mobj(id) => Mobj::think(world, id),
			Thinker::Mover(id) => Mover::think(world, id),
			Thinker::Light(id) => Light::think(world, id),
		}
	}
}

pub(crate) trait Think: Sized {
	/// Runs one tic for the thinker `id`.
	///
	/// Thinkers can be removed during their own think; implementers are
	/// responsible for handling this.
	fn think(world: &mut World, id: arena::Key<Self>);
}
