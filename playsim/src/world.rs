use crate::light::{Light, LightId};
use crate::mobj::{Mobj, MobjId};
use crate::mobj_types::MobjType;
use crate::mover::{Mover, MoverId};
use crate::player::{MAX_PLAYERS, PLAYER_STARTS, Player};
use crate::thinker::Thinker;
use crate::{MobjSnapshot, TicCmd, TicOutput, ViewpointSnapshot};
use glam::Vec2;
use levels::{Level, LevelState};
use std::sync::Arc;
use utils::angle::Angle;
use utils::arena::Arena;

pub struct World {
	pub(crate) level: Arc<Level>,
	pub(crate) state: LevelState,

	/// One per player slot; `None` for slots not in the game.
	pub(crate) players: [Option<Player>; MAX_PLAYERS],

	/// Every world thinker in creation order.
	thinkers: Vec<Thinker>,

	pub(crate) mobjs: Arena<Mobj>,
	pub(crate) movers: Arena<Mover>,
	pub(crate) lights: Arena<Light>,
}

impl World {
	/// Starts `level` from `state`, with no players in the game.
	pub fn new(level: Arc<Level>, state: LevelState) -> Self {
		let mut world = World {
			level,
			state,
			players: [const { None }; MAX_PLAYERS],
			thinkers: Vec::new(),
			mobjs: Arena::new(),
			movers: Arena::new(),
			lights: Arena::new(),
		};
		world.spawn_things();
		world
	}

	/// Spawns a mobj for each of the level's things.
	fn spawn_things(&mut self) {
		let level = Arc::clone(&self.level);
		for thing in level.things() {
			// TODO: the skill and game mode should come from the game's rules
			if !thing.normal || thing.multiplayer_only {
				continue;
			}
			let kind = MobjType::from_doomed_num(thing.doomed_num).unwrap_or(MobjType::Unknown);
			self.spawn_mobj(kind, thing.pos, thing.angle);
		}
	}

	/// Adds a player to the game in `slot` and spawns them at the player's start.
	///
	/// Panics if `slot` is already in-game.
	pub fn add_player(&mut self, slot: usize) {
		assert!(self.players[slot].is_none(), "player {slot} is already in the game");

		let mobj = self.spawn_player_bodies(slot).pop();
		self.players[slot] = Some(Player { mobj });
	}

	/// Spawns a body for player `slot` at each of its start spots, in spawn order,
	/// and returns the last one.
	fn spawn_player_bodies(&mut self, slot: usize) -> Vec<MobjId> {
		let start_kind = PLAYER_STARTS[slot];
		let start_spots: Vec<_> = self
			.thinkers
			.iter()
			.filter_map(|thinker| match *thinker {
				Thinker::Mobj(id) => self.mobjs.get(id).filter(|mobj| mobj.kind == start_kind),
				_ => None,
			})
			.map(|start| (start.pos, start.angle))
			.collect();

		start_spots
			.into_iter()
			.map(|(pos, angle)| {
				let id = self.spawn_mobj(MobjType::Player, pos.truncate(), angle);
				self.mobjs[id].player = Some(slot);
				id
			})
			.collect()
	}

	pub(crate) fn spawn_mobj(&mut self, kind: MobjType, pos: Vec2, angle: Angle) -> MobjId {
		let floor = self.state.sectors[self.level.sector_near(pos)].floor_height;
		self.add_mobj(Mobj { pos: pos.extend(floor), angle, floor_z: floor, ..Mobj::new(kind) })
	}

	pub(crate) fn add_mobj(&mut self, mut mobj: Mobj) -> MobjId {
		mobj.prev_pos = mobj.pos;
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
	pub fn tic(&mut self, cmd: &TicCmd) -> TicOutput {
		self.clear_interpolation();

		// TODO: assumes a single player
		Player::think(self, 0, cmd);

		// If a thinker is added mid-tic, it runs in that same tic
		let mut i = 0;
		while i < self.thinkers.len() {
			self.thinkers[i].think(self);
			i += 1;
		}

		self.compact_thinkers();

		TicOutput { view: self.view_position(), mobjs: self.mobj_snapshots() }
	}

	fn clear_interpolation(&mut self) {
		for mobj in self.mobjs.values_mut() {
			mobj.clear_interpolation();
		}
	}

	fn compact_thinkers(&mut self) {
		self.thinkers.retain(|thinker| match *thinker {
			Thinker::Mobj(id) => self.mobjs.contains(id),
			Thinker::Mover(id) => self.movers.contains(id),
			Thinker::Light(id) => self.lights.contains(id),
		});
	}

	fn view_position(&self) -> Option<ViewpointSnapshot> {
		// TODO: assumes player 1 is the viewer
		let player = self.players[0].as_ref()?;
		Some(ViewpointSnapshot::for_mobj(self.mobjs.get(player.mobj?)?))
	}

	fn mobj_snapshots(&self) -> Vec<MobjSnapshot> {
		// TODO: assumes player 1 is the viewer
		let viewer_id = self.players[0].as_ref().and_then(|player| player.mobj);
		self.mobjs
			.iter()
			.filter(|&(id, _)| Some(id) != viewer_id)
			.map(|(id, mobj)| MobjSnapshot::for_mobj(id, mobj))
			.collect()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::player::VIEW_HEIGHT;
	use glam::{Vec2, Vec3};
	use utils::angle::Angle;
	use wad::lumps::{linedefs, sectors, sidedefs, things, vertexes};
	use wad::{MapData, wad_string};

	/// A world with one 256 × 256 room, containing only a player 1 start.
	fn world() -> World {
		let map = MapData {
			things: vec![things::Thing {
				x_pos: 0,
				y_pos: 0,
				angle: 90,
				doomed_num: 1,
				flags: things::EASY | things::NORMAL | things::HARD,
			}],
			linedefs: (0..4)
				.map(|i| linedefs::Linedef {
					vertex_1: i,
					vertex_2: (i + 1) % 4,
					flags: 0,
					special: 0,
					tag: 0,
					front_sidedef: i,
					back_sidedef: linedefs::NO_SIDEDEF,
				})
				.collect(),
			sidedefs: (0..4)
				.map(|_| sidedefs::Sidedef {
					x_offset: 0,
					y_offset: 0,
					upper_tex: wad_string!("-"),
					mid_tex: wad_string!("STARTAN3"),
					lower_tex: wad_string!("-"),
					sector: 0,
				})
				.collect(),
			vertexes: [(-128, -128), (-128, 128), (128, 128), (128, -128)]
				.map(|(x, y)| vertexes::Vertex { x, y })
				.into(),
			sectors: vec![sectors::Sector {
				floor_height: 16,
				ceiling_height: 128,
				floor_flat: wad_string!("FLOOR4_8"),
				ceiling_flat: wad_string!("CEIL3_5"),
				light_level: 160,
				special: 0,
				tag: 0,
			}],
		};
		let compiled = levels::compile(&map).unwrap();
		World::new(Arc::new(compiled.level), compiled.state)
	}

	#[test]
	fn added_player_gets_mobj_at_its_start() {
		let mut world = world();
		world.add_player(0);

		let id = world.players[0].as_ref().unwrap().mobj.unwrap();
		let body = world.mobjs.get(id).unwrap();

		assert_eq!(body.kind, MobjType::Player);
		assert_eq!(body.pos, Vec3::new(0.0, 0.0, 16.0));
		assert_eq!(body.angle, Angle::from_degrees(90.0));
		assert_eq!(world.players[1], None);
	}

	#[test]
	fn player_without_a_start_gets_no_mobj() {
		let mut world = world();
		world.add_player(1);

		assert_eq!(world.players[1], Some(Player { mobj: None }));
		assert!(world.mobjs.values().all(|mobj| mobj.kind != MobjType::Player));
	}

	#[test]
	fn second_player_start_gets_voodoo_doll() {
		let mut world = world();
		world.spawn_mobj(MobjType::Player1Start, Vec2::new(32.0, 0.0), Angle::ZERO);
		world.add_player(0);

		let body = world.players[0].as_ref().unwrap().mobj.unwrap();
		assert_eq!(world.mobjs[body].pos, Vec3::new(32.0, 0.0, 16.0));

		let (_, doll) = world
			.mobjs
			.iter()
			.find(|&(id, mobj)| mobj.kind == MobjType::Player && id != body)
			.unwrap();
		assert_eq!(doll.pos, Vec3::new(0.0, 0.0, 16.0));
		assert_eq!(doll.player, Some(0));
	}

	#[test]
	#[should_panic = "already in the game"]
	fn adding_a_player_twice_panics() {
		let mut world = world();
		world.add_player(0);
		world.add_player(0);
	}

	#[test]
	fn add_returns_id_of_value() {
		let mut world = world();
		let mobj = world.add_mobj(Mobj::new(MobjType::Unknown));
		let mover = world.add_mover(Mover {});
		let light = world.add_light(Light {});

		assert!(world.mobjs.contains(mobj));
		assert!(world.movers.contains(mover));
		assert!(world.lights.contains(light));
	}

	#[test]
	fn thinkers_are_in_creation_order() {
		let mut world = world();
		let start = world.thinkers[0];
		let a = world.add_mobj(Mobj::new(MobjType::Unknown));
		let b = world.add_mover(Mover {});
		let c = world.add_light(Light {});
		let d = world.add_mobj(Mobj::new(MobjType::Unknown));

		let expected =
			[start, Thinker::Mobj(a), Thinker::Mover(b), Thinker::Light(c), Thinker::Mobj(d)];
		assert_eq!(world.thinkers, expected);
	}

	#[test]
	fn compaction_removes_dead_thinkers_in_order() {
		let mut world = world();
		let start = world.thinkers[0];
		let a = world.add_mobj(Mobj::new(MobjType::Unknown));
		let b = world.add_mobj(Mobj::new(MobjType::Unknown));
		let c = world.add_mover(Mover {});
		let d = world.add_light(Light {});
		let e = world.add_light(Light {});
		let f = world.add_mobj(Mobj::new(MobjType::Unknown));

		world.mobjs.remove(b);
		world.movers.remove(c);
		world.lights.remove(e);
		world.tic(&TicCmd::default());

		assert_eq!(world.thinkers, [start, Thinker::Mobj(a), Thinker::Light(d), Thinker::Mobj(f)]);
	}

	#[test]
	fn mobj_movement_interpolation() {
		let mut world = world();
		let start = Vec3::new(0.0, 0.0, 16.0);
		let id = world.add_mobj(Mobj { pos: start, vel: Vec3::X, ..Mobj::new(MobjType::Unknown) });
		assert_eq!(world.mobjs.get(id).unwrap().prev_pos, start);

		world.tic(&TicCmd::default());
		let mobj = world.mobjs.get(id).unwrap();
		assert_eq!(mobj.prev_pos, start);
		let first_pos = mobj.pos;

		world.tic(&TicCmd::default());
		let mobj = world.mobjs.get(id).unwrap();
		assert_eq!(mobj.prev_pos, first_pos);
		assert!(mobj.pos.x > first_pos.x);
	}

	#[test]
	fn player_view_is_at_body() {
		let mut world = world();
		world.add_player(0);
		let view = world.tic(&TicCmd::default()).view.unwrap();

		assert_eq!(view.pos, Vec3::new(0.0, 0.0, 16.0 + VIEW_HEIGHT));
		assert_eq!(view.angle, Angle::from_degrees(90.0));
		assert_eq!(view.pitch, Angle::ZERO);
	}

	#[test]
	fn turn_and_pitch_apply_to_body() {
		let mut world = world();
		world.add_player(0);
		world.tic(&TicCmd { turn: 0.5, pitch: -0.25, ..TicCmd::default() });

		let id = world.players[0].as_ref().unwrap().mobj.unwrap();
		let body = world.mobjs.get(id).unwrap();

		assert_eq!(body.angle, Angle::from_degrees(90.0) + Angle::from_radians(0.5));
		assert_eq!(body.pitch, Angle::from_radians(-0.25));
	}

	#[test]
	fn walks_and_strafes_relative_to_facing() {
		let cases = [
			(Vec2::new(0.0, 1.0), false, Vec2::new(0.0, 25.0 / 32.0)),
			(Vec2::new(0.0, -1.0), false, Vec2::new(0.0, -25.0 / 32.0)),
			(Vec2::new(1.0, 0.0), false, Vec2::new(24.0 / 32.0, 0.0)),
			(Vec2::new(0.0, 1.0), true, Vec2::new(0.0, 50.0 / 32.0)),
			(Vec2::new(-1.0, 0.0), true, Vec2::new(-40.0 / 32.0, 0.0)),
			(Vec2::new(0.0, 0.5), false, Vec2::new(0.0, 12.5 / 32.0)),
		];
		for (movement, run, step) in cases {
			let mut world = world();
			world.add_player(0);
			world.tic(&TicCmd { movement, run, ..TicCmd::default() });

			let id = world.players[0].as_ref().unwrap().mobj.unwrap();
			let body = world.mobjs.get(id).unwrap();

			let expected = step.extend(16.0);
			assert!(body.pos.abs_diff_eq(expected, 1e-4), "{movement} {run}");
		}
	}

	#[test]
	fn falls_with_gravity_onto_the_floor() {
		let mut world = world();
		world.add_player(0);
		let id = world.players[0].as_ref().unwrap().mobj.unwrap();
		world.mobjs.get_mut(id).unwrap().pos.z = 32.0;

		let heights: Vec<f32> = (0..7)
			.map(|_| {
				world.tic(&TicCmd::default());
				world.mobjs.get(id).unwrap().pos.z
			})
			.collect();

		assert_eq!(heights, [32.0, 30.0, 27.0, 23.0, 18.0, 16.0, 16.0]);
		assert_eq!(world.mobjs.get(id).unwrap().vel.z, 0.0);
	}

	#[test]
	fn no_thrust_or_friction_in_the_air() {
		let mut world = world();
		world.add_player(0);
		let id = world.players[0].as_ref().unwrap().mobj.unwrap();
		let body = world.mobjs.get_mut(id).unwrap();
		body.pos.z = 64.0;
		body.vel = Vec3::X;

		world.tic(&TicCmd::default());
		world.tic(&TicCmd { movement: Vec2::Y, ..TicCmd::default() });

		let body = world.mobjs.get(id).unwrap();
		assert_eq!(body.vel.truncate(), Vec2::X);
	}
}
