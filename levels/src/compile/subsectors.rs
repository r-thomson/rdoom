//! Builds a map's subsectors: convex pieces of the map, each owned by one
//! sector, that together cover it without overlapping.
//!
//! It takes three steps:
//!
//! 1. **Partition.** A GL-style BSP along the map's lines cuts the map into
//!    convex leaves; the tree itself is thrown away (`partition`).
//! 2. **Weld.** The leaves' corners are welded into one shared vertex array,
//!    and every vertex lying on a leaf's edge is added to it, so neighboring
//!    subsectors share vertices exactly and have no T-junctions (`weld`).
//! 3. **Assign owners.** Leaves are grouped into pieces of the map bounded by
//!    lines, and each piece goes to the lowest-numbered sector bordering it
//!    (`owners`).
//!
//! The work is done in `f64`, so corners that land on map vertices round back
//! to those vertices exactly when stored as `f32`.

// TODO: could use some refactoring, this is pretty vibe-coded currently.

mod owners;
mod partition;
mod weld;

use super::CompileWarning;
use crate::level::{Line, Side, Subsector, Vertex};

/// Points closer than this to a line, in map units, count as on it.
const EPSILON: f64 = 1.0 / 1024.0;

/// Builds a map's subsectors.
///
/// Corners that aren't map vertices are appended to `vertices`.
pub(super) fn build_subsectors(
	vertices: &mut Vec<Vertex>,
	lines: &[Line],
	sides: &[Side],
	warnings: &mut Vec<CompileWarning>,
) -> Vec<Subsector> {
	let leaves = partition::partition(vertices, lines, sides);
	let welded = weld::weld_polygons(vertices, &leaves);
	let polygons = weld::fill_edges(vertices, &welded);
	let owners = owners::assign_owners(&leaves, &polygons, vertices, warnings);

	// A leaf whose corners welded down to fewer than three has no area, and its
	// neighbors already share the vertices it welded to, so dropping it leaves
	// no gap. It's dropped only now, so it still joined its piece.
	(welded.iter().zip(polygons).zip(owners))
		.filter(|((welded, _), _)| welded.len() >= 3)
		.map(|((_, polygon), sector)| Subsector { sector, vertices: polygon.into_boxed_slice() })
		.collect()
}
