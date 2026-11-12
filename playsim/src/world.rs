use crate::light::{Light, LightId};
use crate::mobj::{Mobj, MobjId};
use crate::mover::{Mover, MoverId};
use crate::thinker::Thinker;
use utils::arena::Arena;

pub struct World {
	/// Every world thinker in creation order.
	thinkers: Vec<Thinker>,

	pub(crate) mobjs: Arena<Mobj>,
	pub(crate) movers: Arena<Mover>,
	pub(crate) lights: Arena<Light>,
}

impl World {
	pub fn new() -> Self {
		World {
			thinkers: Vec::new(),
			mobjs: Arena::new(),
			movers: Arena::new(),
			lights: Arena::new(),
		}
	}

	#[allow(dead_code)]
	pub(crate) fn add_mobj(&mut self, mobj: Mobj) -> MobjId {
		let id = self.mobjs.insert(mobj);
		self.thinkers.push(Thinker::Mobj(id));
		id
	}

	#[allow(dead_code)]
	pub(crate) fn add_mover(&mut self, mover: Mover) -> MoverId {
		let id = self.movers.insert(mover);
		self.thinkers.push(Thinker::Mover(id));
		id
	}

	#[allow(dead_code)]
	pub(crate) fn add_light(&mut self, light: Light) -> LightId {
		let id = self.lights.insert(light);
		self.thinkers.push(Thinker::Light(id));
		id
	}

	/// Runs every thinker once, in creation order. This effectively advances the
	/// game state by one tic.
	pub fn tic(&mut self) {
		// If a thinker is added mid-tic, it runs in that same tic
		let mut i = 0;
		while i < self.thinkers.len() {
			self.thinkers[i].think(self);
			i += 1;
		}

		self.compact_thinkers();
	}

	fn compact_thinkers(&mut self) {
		self.thinkers.retain(|thinker| match *thinker {
			Thinker::Mobj(id) => self.mobjs.contains(id),
			Thinker::Mover(id) => self.movers.contains(id),
			Thinker::Light(id) => self.lights.contains(id),
		});
	}
}

impl Default for World {
	fn default() -> Self {
		World::new()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn add_returns_id_of_value() {
		let mut world = World::new();
		let mobj = world.add_mobj(Mobj::default());
		let mover = world.add_mover(Mover {});
		let light = world.add_light(Light {});

		assert!(world.mobjs.contains(mobj));
		assert!(world.movers.contains(mover));
		assert!(world.lights.contains(light));
	}

	#[test]
	fn thinkers_are_in_creation_order() {
		let mut world = World::new();
		let a = world.add_mobj(Mobj::default());
		let b = world.add_mover(Mover {});
		let c = world.add_light(Light {});
		let d = world.add_mobj(Mobj::default());

		let expected = [Thinker::Mobj(a), Thinker::Mover(b), Thinker::Light(c), Thinker::Mobj(d)];
		assert_eq!(world.thinkers, expected);
	}

	#[test]
	fn compaction_removes_dead_thinkers_in_order() {
		let mut world = World::new();
		let a = world.add_mobj(Mobj::default());
		let b = world.add_mobj(Mobj::default());
		let c = world.add_mover(Mover {});
		let d = world.add_light(Light {});
		let e = world.add_light(Light {});
		let f = world.add_mobj(Mobj::default());

		world.mobjs.remove(b);
		world.movers.remove(c);
		world.lights.remove(e);
		world.tic();

		assert_eq!(world.thinkers, [Thinker::Mobj(a), Thinker::Light(d), Thinker::Mobj(f)]);
	}
}
