use glam::{DVec2, Vec2};
use levels::{CompileWarning, CompiledLevel, Level, compile};
use std::sync::LazyLock;
use utils::geometry_2d;
use utils::itertools::IteratorExt;
use wad::{MapData, Wad};

const WAD_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/wads/DOOM1.WAD");
const MAPS: [&str; 9] = ["E1M1", "E1M2", "E1M3", "E1M4", "E1M5", "E1M6", "E1M7", "E1M8", "E1M9"];

static COMPILED_MAPS: LazyLock<Vec<(&'static str, MapData, CompiledLevel)>> = LazyLock::new(|| {
	let mut file = std::fs::File::open(WAD_PATH).expect("failed to open DOOM1.WAD");
	let wad = Wad::new(&mut file).expect("failed to parse DOOM1.WAD");

	MAPS.iter()
		.map(|&name| {
			let map_data = wad
				.read_map(&mut file, name.parse().unwrap())
				.unwrap_or_else(|err| panic!("{name}: {err}"));
			let compiled = compile(&map_data).unwrap_or_else(|err| panic!("{name}: {err}"));
			(name, map_data, compiled)
		})
		.collect()
});

// Compare counts of compiled maps against expected values from the Doom Wiki

#[test]
fn every_map_has_expected_thing_count() {
	let things = [138, 262, 380, 254, 293, 463, 358, 126, 237];
	for ((name, _, compiled), expected) in COMPILED_MAPS.iter().zip(things) {
		assert_eq!(compiled.level.things().len(), expected, "{name}");
	}
}

#[test]
fn every_map_has_expected_line_count() {
	let lines = [475, 1033, 1026, 830, 825, 1352, 958, 333, 653];
	for ((name, _, compiled), expected) in COMPILED_MAPS.iter().zip(lines) {
		assert_eq!(compiled.level.lines().len(), expected, "{name}");
	}
}

#[test]
fn every_map_has_expected_side_count() {
	let sides = [648, 1323, 1326, 1054, 1053, 1727, 1223, 511, 902];
	for ((name, _, compiled), expected) in COMPILED_MAPS.iter().zip(sides) {
		assert_eq!(compiled.level.sides().len(), expected, "{name}");
	}
}

#[test]
fn every_map_has_expected_sector_count() {
	let sectors = [85, 200, 177, 139, 143, 250, 170, 74, 147];
	for ((name, _, compiled), expected) in COMPILED_MAPS.iter().zip(sectors) {
		assert_eq!(compiled.level.sectors().len(), expected, "{name}");
	}
}

#[test]
fn every_map_has_expected_vertices() {
	// The node builder adds its own vertices after the map's, so check equality instead
	for (name, data, compiled) in COMPILED_MAPS.iter() {
		for (i, wad_vertex) in data.vertexes.iter().enumerate() {
			let pos = Vec2::new(wad_vertex.x.into(), wad_vertex.y.into());
			assert_eq!(compiled.level.vertices()[i].pos, pos, "{name}: vertex {i}");
		}
	}
}

#[test]
fn only_expected_map_warnings() {
	for (name, _, compiled) in COMPILED_MAPS.iter() {
		let expected: &[CompileWarning] = match *name {
			// https://doomwiki.org/wiki/E1M3:_Toxin_Refinery_(Doom)#Bugs
			"E1M3" => &[CompileWarning::UnclosedSector {
				sector: 7,
				gaps: vec![Vec2::new(-328.0, -1920.0), Vec2::new(-320.0, -1920.0)],
			}],
			_ => &[],
		};
		assert_eq!(compiled.warnings, expected, "{name}");
	}
}

#[test]
fn every_player_start_is_in_a_sector() {
	for (name, _, compiled) in COMPILED_MAPS.iter() {
		let level = &compiled.level;
		let starts = level.things().iter().filter(|thing| (1..=4).contains(&thing.doomed_num));
		for thing in starts {
			let sector = level.sector_at(thing.pos);
			assert!(sector.is_some(), "{name}: player start at {} is in void space", thing.pos);
		}
	}
}

fn subsector_to_polygon(level: &Level, subsector: &levels::Subsector) -> Vec<DVec2> {
	(subsector.vertices.iter())
		.map(|&vertex| level.vertices()[vertex.index()].pos.as_dvec2())
		.collect()
}

#[test]
fn every_subsector_is_convex_and_counterclockwise() {
	for (name, _, compiled) in COMPILED_MAPS.iter() {
		let level = &compiled.level;
		for (i, subsector) in level.subsectors().iter().enumerate() {
			let polygon = subsector_to_polygon(level, subsector);
			assert!(polygon.len() >= 3, "{name}: subsector {i} has fewer than 3 corners");

			// Check that every angle turns left or goes straight
			for j in 0..polygon.len() {
				let a = polygon[j];
				let b = polygon[(j + 1) % polygon.len()];
				let c = polygon[(j + 2) % polygon.len()];
				let chord = geometry_2d::DLine::through(a, c);
				assert!(
					chord.side_of(b, 1e-3) != geometry_2d::LineSide::Back,
					"{name}: subsector {i} turns right at {b}"
				);
			}

			let area = geometry_2d::poly_area(&polygon);
			assert!(area > 0.0, "{name}: subsector {i} is clockwise");
		}
	}
}

#[test]
fn every_subsector_is_found_inside_it() {
	for (name, _, compiled) in COMPILED_MAPS.iter() {
		let level = &compiled.level;
		for (i, subsector) in level.subsectors().iter().enumerate() {
			let polygon = subsector_to_polygon(level, subsector);
			let point_inside = polygon.iter().sum::<DVec2>() / polygon.len() as f64;
			let found = level.subsector_at(point_inside.as_vec2());

			assert_eq!(
				found.map(|id| id.index()),
				Some(i),
				"{name}: point {point_inside} in subsector {i} found in {found:?}"
			);
		}
	}
}

#[test]
fn subsectors_have_no_t_junctions() {
	// No vertex lies on a subsector's edge without being one of its corners
	for (name, _, compiled) in COMPILED_MAPS.iter() {
		let level = &compiled.level;
		for (i, subsector) in level.subsectors().iter().enumerate() {
			let polygon = subsector_to_polygon(level, subsector);
			for (a, b) in polygon.iter().copied().circular_pairwise() {
				let edge = geometry_2d::DSegment { start: a, end: b };

				for vertex in level.vertices() {
					assert!(
						!edge.open_contains(vertex.pos.as_dvec2(), 1e-3),
						"{name}: vertex {} lies inside subsector {i}'s edge {a} → {b}",
						vertex.pos,
					);
				}
			}
		}
	}
}

#[test]
fn subsectors_exactly_cover_each_closed_sector() {
	for (name, _, CompiledLevel { level, warnings, .. }) in COMPILED_MAPS.iter() {
		let is_closed = |i| {
			!(warnings.iter()).any(
				|warning| matches!(warning, CompileWarning::UnclosedSector { sector, .. } if *sector == i),
			)
		};

		let mut covered = vec![0.0; level.sectors().len()];
		for subsector in level.subsectors() {
			covered[subsector.sector.index()] +=
				geometry_2d::poly_area(&subsector_to_polygon(level, subsector));
		}

		// Find the area of each sector directly using the shoelace formula
		let mut expected = vec![0.0; level.sectors().len()];
		for (i, line) in level.lines().iter().enumerate() {
			let line_id = levels::LineId::new(i);
			let v1 = level.vertices()[line.v1.index()].pos.as_dvec2();
			let v2 = level.vertices()[line.v2.index()].pos.as_dvec2();
			expected[level.front_sector(line_id).index()] -= v1.perp_dot(v2) / 2.0;
			if let Some(back) = level.back_sector(line_id) {
				expected[back.index()] -= v2.perp_dot(v1) / 2.0;
			}
		}

		for (i, (covered, expected)) in covered.iter().zip(&expected).enumerate() {
			if !is_closed(i) {
				continue; // An unclosed sector's area is undefined
			}

			assert!(
				(covered - expected).abs() <= 0.01 + 1e-6 * expected,
				"{name}: sector {i} covers {covered}, expected {expected}"
			);
		}
	}
}
