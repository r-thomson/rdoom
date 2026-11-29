//! Compiles lines and sides from their records.

use super::{CompileWarning, checked_index};
use crate::level::{Line, SectorId, Side, SideId, VertexId};
use crate::level_state::{LineState, SideState};
use wad::lumps;

/// Compiles sidedef record `sidedef_num`, moving it to sector 0 if its sector
/// is missing.
pub(super) fn compile_side(
	sidedef_num: usize,
	record: &lumps::sidedefs::Sidedef,
	sector_count: usize,
	warnings: &mut Vec<CompileWarning>,
) -> (Side, SideState) {
	let sector = checked_index(record.sector, sector_count).unwrap_or_else(|| {
		warnings
			.push(CompileWarning::MissingSector { sidedef: sidedef_num, sector: record.sector });
		0
	});

	(Side { sector: SectorId::new(sector) }, SideState {})
}

/// Compiles linedef record `linedef_num`, or returns `None` if it has no usable
/// vertices or front side.
pub(super) fn compile_line(
	linedef_num: usize,
	record: &lumps::linedefs::Linedef,
	vertex_count: usize,
	side_count: usize,
	warnings: &mut Vec<CompileWarning>,
) -> Option<(Line, LineState)> {
	let (v1, v2) = match (
		checked_index(record.vertex_1, vertex_count),
		checked_index(record.vertex_2, vertex_count),
	) {
		(Some(v1), Some(v2)) => (v1, v2),
		(None, _) => {
			let vertex = record.vertex_1;
			warnings.push(CompileWarning::MissingVertex { linedef: linedef_num, vertex });
			return None;
		}
		(_, None) => {
			let vertex = record.vertex_2;
			warnings.push(CompileWarning::MissingVertex { linedef: linedef_num, vertex });
			return None;
		}
	};

	let Some(front) = checked_index(record.front_sidedef, side_count) else {
		let sidedef = record.front_sidedef;
		warnings.push(CompileWarning::MissingFrontSide { linedef: linedef_num, sidedef });
		return None;
	};

	let back = match checked_index(record.back_sidedef, side_count) {
		Some(back) => Some(SideId::new(back)),
		None if record.back_sidedef == lumps::linedefs::NO_SIDEDEF => None,
		None => {
			let sidedef = record.back_sidedef;
			warnings.push(CompileWarning::MissingBackSide { linedef: linedef_num, sidedef });
			None
		}
	};

	let has = |flag| record.flags & flag != 0;
	Some((
		Line {
			v1: VertexId::new(v1),
			v2: VertexId::new(v2),
			front: SideId::new(front),
			back,
			tag: record.tag,
			two_sided: has(lumps::linedefs::TWO_SIDED),
			upper_unpegged: has(lumps::linedefs::DONT_PEG_TOP),
			lower_unpegged: has(lumps::linedefs::DONT_PEG_BOTTOM),
			blocking: has(lumps::linedefs::BLOCKING),
			block_monsters: has(lumps::linedefs::BLOCK_MONSTERS),
			block_sound: has(lumps::linedefs::SOUND_BLOCK),
			secret: has(lumps::linedefs::SECRET),
			not_on_map: has(lumps::linedefs::DONT_DRAW),
		},
		LineState { mapped: has(lumps::linedefs::MAPPED), special: record.special },
	))
}
