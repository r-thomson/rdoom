//! Compiles sectors from their records, and checks their outlines.

use super::CompileWarning;
use crate::level::{Line, LineId, Sector, SectorId, Side, Vertex, VertexId};
use crate::level_state::SectorState;
use glam::Vec2;
use std::collections::{BTreeMap, HashMap};
use wad::lumps;

/// Compiles sector record `sector_num`, clamping its light level to 0–255.
///
/// Its lines are filled in later by `group_lines_by_sector`.
pub(super) fn compile_sector(
	sector_num: usize,
	record: &lumps::sectors::Sector,
	warnings: &mut Vec<CompileWarning>,
) -> (Sector, SectorState) {
	let light = u8::try_from(record.light_level).unwrap_or_else(|_| {
		let light = record.light_level;
		warnings.push(CompileWarning::LightOutOfRange { sector: sector_num, light });
		record.light_level.clamp(0, 255) as u8
	});

	(
		Sector { tag: record.tag, lines: Box::default() },
		SectorState {
			floor_height: record.floor_height.into(),
			ceiling_height: record.ceiling_height.into(),
			light,
			special: record.special,
		},
	)
}

/// Fills in each sector's lines: those with a side in it, in line order.
pub(super) fn group_lines_by_sector(sectors: &mut [Sector], lines: &[Line], sides: &[Side]) {
	let mut lines_by_sector = vec![Vec::new(); sectors.len()];
	for (i, line) in lines.iter().enumerate() {
		let id = LineId::new(i);
		let front_sector = sides[line.front].sector;
		lines_by_sector[front_sector.index()].push(id);

		if let Some(back_sector) = line.back.map(|back| sides[back].sector)
			&& back_sector != front_sector
		{
			lines_by_sector[back_sector.index()].push(id);
		}
	}

	for (sector, lines) in sectors.iter_mut().zip(lines_by_sector) {
		sector.lines = lines.into_boxed_slice();
	}
}

/// Warns about each sector whose sides don't form closed loops, naming where
/// its outline is open.
pub(super) fn warn_for_unclosed_sectors(
	vertices: &[Vertex],
	lines: &[Line],
	sides: &[Side],
	warnings: &mut Vec<CompileWarning>,
) {
	let key = |sector: SectorId, vertex: VertexId| {
		// Keyed by vertex position, not ID, so overlapping vertices still join up
		(sector, vertices[vertex].pos.to_array().map(f32::to_bits))
	};
	let mut balance = HashMap::new();
	for line in lines {
		let front = sides[line.front].sector;
		let back = line.back.map(|back| sides[back].sector);
		if back == Some(front) {
			continue; // Totally inside the sector, doesn't count
		}

		// For a closed sector, as many sides start at each point as end there
		*balance.entry(key(front, line.v1)).or_insert(0) += 1;
		*balance.entry(key(front, line.v2)).or_insert(0) -= 1;
		if let Some(back) = back {
			*balance.entry(key(back, line.v1)).or_insert(0) -= 1;
			*balance.entry(key(back, line.v2)).or_insert(0) += 1;
		}
	}

	// The open ends: points where more of a sector's sides start than end, or
	// the other way round
	let mut sector_gaps: BTreeMap<SectorId, Vec<Vec2>> = BTreeMap::new();
	for ((sector, pos), balance) in balance {
		if balance != 0 {
			sector_gaps.entry(sector).or_default().push(Vec2::from_array(pos.map(f32::from_bits)));
		}
	}

	for (sector, mut gaps) in sector_gaps {
		gaps.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
		warnings.push(CompileWarning::UnclosedSector { sector: sector.index(), gaps });
	}
}
