//! Compiles a map's records into a `Level` and its starting `LevelState`.

mod lines;
mod sectors;
mod subsectors;

use crate::level::{Level, Thing, Vertex};
use crate::level_state::LevelState;
use glam::Vec2;
use lines::{compile_line, compile_side};
use sectors::{compile_sector, group_lines_by_sector, warn_for_unclosed_sectors};
use subsectors::build_subsectors;
use thiserror::Error;
use utils::angle::Angle;
use wad::{MapData, lumps};

#[derive(Debug)]
pub struct CompiledLevel {
	pub level: Level,
	pub state: LevelState,
	pub warnings: Vec<CompileWarning>,
}

/// A non-recoverable problem that occurred while compiling a map.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Error)]
pub enum CompileError {
	#[error("map has no sectors")]
	NoSectors,
	#[error("map has no usable lines")]
	NoLines,
}

/// A recoverable problem that occurred while compiling a map.
///
/// Indices are positions in the map's lumps, not the compiled `Level`.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Error)]
pub enum CompileWarning {
	#[error("linedef {linedef} references missing vertex {vertex}; linedef dropped")]
	MissingVertex { linedef: usize, vertex: u16 },
	#[error("linedef {linedef} references missing front sidedef {sidedef}; linedef dropped")]
	MissingFrontSide { linedef: usize, sidedef: u16 },
	#[error("linedef {linedef} references missing back sidedef {sidedef}; made one-sided")]
	MissingBackSide { linedef: usize, sidedef: u16 },
	#[error("sidedef {sidedef} references missing sector {sector}; moved to sector 0")]
	MissingSector { sidedef: usize, sector: u16 },
	#[error("sector {sector} has light level {light}; clamped to 0–255")]
	LightOutOfRange { sector: usize, light: i16 },
	#[error("sector {sector} is unclosed; it has gaps at {}", list_points(gaps))]
	UnclosedSector { sector: usize, gaps: Vec<Vec2> },
	#[error(
		"sectors {owner} and {} overlap near {}; assigning to sector {owner}",
		list_numbers(others),
		list_points(&[*at])
	)]
	OverlappingSectors { owner: usize, others: Vec<usize>, at: Vec2 },
}

/// Compiles a map's lumps into a `Level` and its initial `LevelState`.
///
/// The map is validated as it's compiled. Bad references are dropped or
/// repaired and reported as warnings; a map that can't be repaired is an error.
pub fn compile(map: &MapData) -> Result<CompiledLevel, CompileError> {
	let mut warnings = Vec::new();

	if map.sectors.is_empty() {
		return Err(CompileError::NoSectors);
	}

	let mut vertices: Vec<Vertex> = map.vertexes.iter().map(compile_vertex).collect();

	// Sectors are initially compiled here, but lines must be assigned later
	let (mut sectors, sector_states): (Vec<_>, Vec<_>) = (map.sectors.iter())
		.enumerate()
		.map(|(i, record)| compile_sector(i, record, &mut warnings))
		.unzip();

	let (sides, side_states): (Vec<_>, Vec<_>) = (map.sidedefs.iter())
		.enumerate()
		.map(|(i, record)| compile_side(i, record, sectors.len(), &mut warnings))
		.unzip();

	let (lines, line_states): (Vec<_>, Vec<_>) = (map.linedefs.iter())
		.enumerate()
		.filter_map(|(i, record)| {
			compile_line(i, record, vertices.len(), sides.len(), &mut warnings)
		})
		.unzip();

	if lines.is_empty() {
		return Err(CompileError::NoLines);
	}

	group_lines_by_sector(&mut sectors, &lines, &sides);
	warn_for_unclosed_sectors(&vertices, &lines, &sides, &mut warnings);

	let (subsectors, bsp) = build_subsectors(&mut vertices, &lines, &sides, &mut warnings);

	let things = map.things.iter().map(compile_thing).collect();

	Ok(CompiledLevel {
		level: Level { vertices, lines, sides, sectors, subsectors, bsp, things },
		state: LevelState { sectors: sector_states, lines: line_states, sides: side_states },
		warnings,
	})
}

fn compile_vertex(record: &lumps::vertexes::Vertex) -> Vertex {
	Vertex { pos: Vec2::new(record.x.into(), record.y.into()) }
}

fn compile_thing(record: &lumps::things::Thing) -> Thing {
	let has = |flag| record.flags & flag != 0;
	Thing {
		pos: Vec2::new(record.x_pos.into(), record.y_pos.into()),
		angle: Angle::from_degrees(record.angle.into()),
		doomed_num: record.doomed_num,
		easy: has(lumps::things::EASY),
		normal: has(lumps::things::NORMAL),
		hard: has(lumps::things::HARD),
		ambush: has(lumps::things::AMBUSH),
		multiplayer_only: has(lumps::things::NOT_SINGLE),
	}
}

/// Returns `raw` as an index into `count` records, or `None` if out of range.
fn checked_index(raw: u16, count: usize) -> Option<usize> {
	let index = usize::from(raw);
	(index < count).then_some(index)
}

/// Formats numbers for a warning, as `1, 2, …`.
fn list_numbers(numbers: &[usize]) -> String {
	let numbers: Vec<String> = numbers.iter().map(usize::to_string).collect();
	numbers.join(", ")
}

/// Formats points for a warning, as `(x, y), (x, y), …`.
fn list_points(points: &[Vec2]) -> String {
	let points: Vec<String> = points.iter().map(|p| format!("({}, {})", p.x, p.y)).collect();
	points.join(", ")
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::level::{LineId, SectorId, SideId, ThingId, VertexId};
	use wad::wad_string;

	fn vertex(x: i16, y: i16) -> lumps::vertexes::Vertex {
		lumps::vertexes::Vertex { x, y }
	}

	fn linedef(vertex_1: u16, vertex_2: u16, front: u16, back: u16) -> lumps::linedefs::Linedef {
		lumps::linedefs::Linedef {
			vertex_1,
			vertex_2,
			flags: 0,
			special: 0,
			tag: 0,
			front_sidedef: front,
			back_sidedef: back,
		}
	}

	fn sidedef(sector: u16) -> lumps::sidedefs::Sidedef {
		lumps::sidedefs::Sidedef {
			x_offset: 0,
			y_offset: 0,
			upper_tex: wad_string!("-"),
			mid_tex: wad_string!("-"),
			lower_tex: wad_string!("-"),
			sector,
		}
	}

	fn sector(floor_height: i16, light_level: i16) -> lumps::sectors::Sector {
		lumps::sectors::Sector {
			floor_height,
			ceiling_height: 128,
			floor_flat: wad_string!("FLOOR4_8"),
			ceiling_flat: wad_string!("CEIL3_5"),
			light_level,
			special: 0,
			tag: 0,
		}
	}

	fn thing(angle: i16) -> lumps::things::Thing {
		lumps::things::Thing { x_pos: 32, y_pos: 32, angle, doomed_num: 1, flags: 7 }
	}

	/// Two square rooms, side by side, joined by the two-sided line 1:
	///
	/// ```text
	/// 3 --- 2 --- 5
	/// |  0  |  1  |
	/// 0 --- 1 --- 4
	/// ```
	fn two_rooms() -> MapData {
		use lumps::linedefs::NO_SIDEDEF;
		MapData {
			things: vec![thing(90)],
			linedefs: vec![
				linedef(1, 0, 0, NO_SIDEDEF),
				linedef(2, 1, 1, 2),
				linedef(3, 2, 3, NO_SIDEDEF),
				linedef(0, 3, 4, NO_SIDEDEF),
				linedef(4, 1, 5, NO_SIDEDEF),
				linedef(5, 4, 6, NO_SIDEDEF),
				linedef(2, 5, 7, NO_SIDEDEF),
			],
			sidedefs: [0, 0, 1, 0, 0, 1, 1, 1].map(sidedef).into(),
			vertexes: vec![
				vertex(0, 0),
				vertex(64, 0),
				vertex(64, 64),
				vertex(0, 64),
				vertex(128, 0),
				vertex(128, 64),
			],
			sectors: vec![sector(0, 160), sector(16, 192)],
		}
	}

	#[test]
	fn compiles_valid_map_without_warnings() {
		let map = two_rooms();
		let CompiledLevel { level, state, warnings } = compile(&map).unwrap();

		assert_eq!(warnings, []);
		assert_eq!(level.vertices().len(), 6);
		assert_eq!(level.lines().len(), 7);
		assert_eq!(level.sides().len(), 8);
		assert_eq!(level.sectors().len(), 2);
		assert_eq!(level.vertices()[VertexId::new(4)].pos, Vec2::new(128.0, 0.0));

		let sector_1 = &state.sectors[SectorId::new(1)];
		assert_eq!(sector_1.floor_height, 16.0);
		assert_eq!(sector_1.ceiling_height, 128.0);
		assert_eq!(sector_1.light, 192);
	}

	#[test]
	fn shared_line_has_both_sectors() {
		let map = two_rooms();
		let level = compile(&map).unwrap().level;
		let shared = LineId::new(1);

		assert_eq!(level.front_sector(shared), SectorId::new(0));
		assert_eq!(level.back_sector(shared), Some(SectorId::new(1)));
		assert_eq!(level.back_sector(LineId::new(0)), None);
	}

	#[test]
	fn groups_lines_by_sector() {
		let map = two_rooms();
		let level = compile(&map).unwrap().level;

		let ids = |ids: &[usize]| ids.iter().copied().map(LineId::new).collect::<Box<[_]>>();
		assert_eq!(level.sectors()[SectorId::new(0)].lines, ids(&[0, 1, 2, 3]));
		assert_eq!(level.sectors()[SectorId::new(1)].lines, ids(&[1, 4, 5, 6]));
	}

	#[test]
	fn builds_one_subsector_per_room() {
		let map = two_rooms();
		let level = compile(&map).unwrap().level;

		let mut polygons: Vec<_> = (level.subsectors().iter())
			.map(|subsector| (subsector.sector.index(), sorted(&corners(&level, subsector))))
			.collect();
		polygons.sort_by_key(|(sector, _)| *sector);

		let square = |x: f32| sorted(&[(x, 0.0), (x + 64.0, 0.0), (x + 64.0, 64.0), (x, 64.0)]);
		assert_eq!(polygons, [(0, square(0.0)), (1, square(64.0))]);

		// Every corner is a map vertex, so the node builder adds none
		assert_eq!(level.vertices().len(), 6);
	}

	fn corners(level: &Level, subsector: &crate::level::Subsector) -> Vec<Vec2> {
		subsector.vertices.iter().map(|&vertex| level.vertices()[vertex].pos).collect()
	}

	/// A polygon's corners in a fixed order, to compare polygons that may
	/// start at different corners.
	fn sorted(polygon: &[impl Copy + Into<Vec2>]) -> Vec<(f32, f32)> {
		let mut corners: Vec<(f32, f32)> =
			polygon.iter().map(|&p| p.into()).map(|p: Vec2| (p.x, p.y)).collect();
		corners.sort_by(|a, b| a.partial_cmp(b).unwrap());
		corners
	}

	#[test]
	fn finds_sector_at_point() {
		let map = two_rooms();
		let level = compile(&map).unwrap().level;

		assert_eq!(level.sector_at(Vec2::new(32.0, 32.0)), Some(SectorId::new(0)));
		assert_eq!(level.sector_at(Vec2::new(96.0, 16.0)), Some(SectorId::new(1)));
		assert_eq!(level.sector_at(Vec2::new(200.0, 16.0)), None);

		// The map is split along the shared line, whose front faces room 0
		assert_eq!(level.sector_at(Vec2::new(64.0, 32.0)), Some(SectorId::new(0)));

		// Within `EPSILON` of the map's edge counts as inside it
		assert_eq!(level.sector_at(Vec2::new(-0.0005, 32.0)), Some(SectorId::new(0)));
		assert_eq!(level.sector_at(Vec2::new(-0.01, 32.0)), None);
	}

	#[test]
	fn void_is_near_the_sector_of_its_cell() {
		let map = two_rooms();
		let level = compile(&map).unwrap().level;

		assert_eq!(level.sector_near(Vec2::new(-100.0, 200.0)), SectorId::new(0));
		assert_eq!(level.sector_near(Vec2::new(5000.0, -16.0)), SectorId::new(1));
		assert_eq!(level.sector_near(Vec2::new(96.0, 16.0)), SectorId::new(1));
	}

	#[test]
	fn points_beside_a_diagonal_line_are_on_its_side() {
		// A rectangle cut corner to corner by a two-sided line: sector 0 below
		// it, sector 1 above
		use lumps::linedefs::NO_SIDEDEF;
		let map = MapData {
			things: Vec::new(),
			linedefs: vec![
				linedef(0, 2, 0, 1),
				linedef(2, 1, 2, NO_SIDEDEF),
				linedef(1, 0, 3, NO_SIDEDEF),
				linedef(0, 3, 4, NO_SIDEDEF),
				linedef(3, 2, 5, NO_SIDEDEF),
			],
			sidedefs: [0, 1, 0, 0, 1, 1].map(sidedef).into(),
			vertexes: vec![vertex(0, 0), vertex(1000, 0), vertex(1000, 700), vertex(0, 700)],
			sectors: vec![sector(0, 160), sector(0, 160)],
		};
		let level = compile(&map).unwrap().level;

		// A hair either side of the diagonal, pointing into sector 1
		let normal = Vec2::new(-700.0, 1000.0).normalize();
		for i in 1..1000 {
			let on_line = Vec2::new(1000.0, 700.0) * (i as f32 / 1000.0);
			let below = on_line - normal * 0.01;
			let above = on_line + normal * 0.01;
			assert_eq!(level.sector_at(below), Some(SectorId::new(0)), "{below}");
			assert_eq!(level.sector_at(above), Some(SectorId::new(1)), "{above}");
		}
	}

	/// One sector per rectangle, given as `(x0, y0, x1, y1)`, each walled by
	/// one-sided lines. Rectangles can overlap.
	fn rectangles(rects: &[(i16, i16, i16, i16)]) -> MapData {
		use lumps::linedefs::NO_SIDEDEF;
		let mut map = MapData {
			things: Vec::new(),
			linedefs: Vec::new(),
			sidedefs: Vec::new(),
			vertexes: Vec::new(),
			sectors: Vec::new(),
		};
		for (i, &(x0, y0, x1, y1)) in rects.iter().enumerate() {
			let first = map.vertexes.len() as u16;
			// Clockwise, so each sector is to its lines' right
			map.vertexes.extend([vertex(x0, y0), vertex(x0, y1), vertex(x1, y1), vertex(x1, y0)]);
			for corner in 0..4 {
				let side = map.sidedefs.len() as u16;
				map.sidedefs.push(sidedef(i as u16));
				let (v1, v2) = (first + corner, first + (corner + 1) % 4);
				map.linedefs.push(linedef(v1, v2, side, NO_SIDEDEF));
			}
			map.sectors.push(sector(0, 160));
		}
		map
	}

	#[test]
	fn overlap_goes_to_first_sector() {
		// Two rectangles crossing in a 16 × 32 overlap.
		let map = rectangles(&[(0, 16, 64, 48), (24, 0, 40, 64)]);
		let CompiledLevel { level, warnings, .. } = compile(&map).unwrap();

		assert_eq!(level.sector_at(Vec2::new(32.0, 32.0)), Some(SectorId::new(0)));
		assert_eq!(warnings.len(), 1);
		assert_eq!(
			warnings[0].to_string(),
			"sectors 0 and 1 overlap near (32, 32); assigning to sector 0"
		);
	}

	#[test]
	fn converts_things() {
		let mut map = two_rooms();
		map.things = [0, 90, 180, 270, 360, -90].map(thing).into();
		let level = compile(&map).unwrap().level;

		let angles: Vec<Angle> = level.things().iter().map(|thing| thing.angle).collect();
		let expected = [0.0, 90.0, 180.0, -90.0, 0.0, -90.0].map(Angle::from_degrees);
		assert_eq!(angles, expected);
		assert_eq!(angles[2], Angle::HALF_TURN);

		let thing = &level.things()[ThingId::new(0)];
		assert_eq!(thing.pos, Vec2::new(32.0, 32.0));
		assert!(thing.easy && thing.normal && thing.hard);
		assert!(!thing.ambush && !thing.multiplayer_only);
	}

	#[test]
	fn decodes_line_flags() {
		let mut map = two_rooms();
		map.linedefs[1].flags =
			lumps::linedefs::TWO_SIDED | lumps::linedefs::DONT_PEG_BOTTOM | lumps::linedefs::MAPPED;
		let CompiledLevel { level, state, .. } = compile(&map).unwrap();

		let line = &level.lines()[LineId::new(1)];
		assert!(line.two_sided && line.lower_unpegged);
		assert!(!line.blocking && !line.upper_unpegged);
		assert!(state.lines[LineId::new(1)].mapped);
		assert!(!state.lines[LineId::new(0)].mapped);
	}

	#[test]
	fn drops_line_with_missing_vertex() {
		let mut map = two_rooms();
		map.linedefs[2].vertex_2 = 99;
		let CompiledLevel { level, warnings, .. } = compile(&map).unwrap();

		let warning = CompileWarning::MissingVertex { linedef: 2, vertex: 99 };
		assert!(warnings.contains(&warning), "{warnings:?}");
		assert_eq!(level.lines().len(), 6);
	}

	#[test]
	fn reports_where_an_unclosed_sector_is_open() {
		// Dropping room 0's north wall leaves its ends open
		let mut map = two_rooms();
		map.linedefs[2].vertex_2 = 99;
		let CompiledLevel { warnings, .. } = compile(&map).unwrap();

		let gaps = vec![Vec2::new(0.0, 64.0), Vec2::new(64.0, 64.0)];
		let warning = CompileWarning::UnclosedSector { sector: 0, gaps };
		assert!(warnings.contains(&warning), "{warnings:?}");
		assert_eq!(warning.to_string(), "sector 0 is unclosed; it has gaps at (0, 64), (64, 64)");
	}

	#[test]
	fn drops_line_with_missing_front_side() {
		let mut map = two_rooms();
		map.linedefs[0].front_sidedef = lumps::linedefs::NO_SIDEDEF;
		let CompiledLevel { level, warnings, .. } = compile(&map).unwrap();

		let warning = CompileWarning::MissingFrontSide { linedef: 0, sidedef: 0xFFFF };
		assert!(warnings.contains(&warning), "{warnings:?}");
		assert_eq!(level.lines().len(), 6);
	}

	#[test]
	fn missing_back_side_makes_line_one_sided() {
		let mut map = two_rooms();
		map.linedefs[1].back_sidedef = 99;
		let CompiledLevel { level, warnings, .. } = compile(&map).unwrap();

		let warning = CompileWarning::MissingBackSide { linedef: 1, sidedef: 99 };
		assert!(warnings.contains(&warning), "{warnings:?}");
		assert_eq!(level.back_sector(LineId::new(1)), None);
	}

	#[test]
	fn side_with_missing_sector_moves_to_sector_0() {
		let mut map = two_rooms();
		map.sidedefs[5].sector = 99;
		let CompiledLevel { level, warnings, .. } = compile(&map).unwrap();

		let warning = CompileWarning::MissingSector { sidedef: 5, sector: 99 };
		assert!(warnings.contains(&warning), "{warnings:?}");
		assert_eq!(level.sides()[SideId::new(5)].sector, SectorId::new(0));
	}

	#[test]
	fn clamps_light_level() {
		let mut map = two_rooms();
		map.sectors[0].light_level = 300;
		map.sectors[1].light_level = -5;
		let CompiledLevel { state, warnings, .. } = compile(&map).unwrap();

		assert_eq!(
			warnings,
			[
				CompileWarning::LightOutOfRange { sector: 0, light: 300 },
				CompileWarning::LightOutOfRange { sector: 1, light: -5 },
			]
		);
		assert_eq!(state.sectors[SectorId::new(0)].light, 255);
		assert_eq!(state.sectors[SectorId::new(1)].light, 0);
	}

	#[test]
	fn map_without_sectors_is_an_error() {
		let mut map = two_rooms();
		map.sectors.clear();

		assert_eq!(compile(&map).unwrap_err(), CompileError::NoSectors);
	}

	#[test]
	fn map_without_lines_is_an_error() {
		let mut map = two_rooms();
		map.linedefs.clear();

		assert_eq!(compile(&map).unwrap_err(), CompileError::NoLines);
	}

	#[test]
	fn map_with_every_line_dropped_is_an_error() {
		let mut map = two_rooms();
		map.vertexes.clear();

		assert_eq!(compile(&map).unwrap_err(), CompileError::NoLines);
	}
}
