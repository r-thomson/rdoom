//! Builds a map's subsectors: convex pieces of the map, each owned by one
//! sector, that together cover it without overlapping.
//!
//! It takes three steps:
//!
//! 1. **Partition.** A GL-style BSP along the map's lines cuts the map into
//!    convex leaves (`partition`).
//! 2. **Weld.** The leaves' corners are welded into one shared vertex array,
//!    and every vertex lying on a leaf's edge is added to it, so neighboring
//!    subsectors share vertices exactly and have no T-junctions (`weld`).
//! 3. **Assign owners.** Leaves are grouped into pieces of the map bounded by
//!    lines, and each piece goes to the lowest-numbered sector bordering it
//!    (`owners`).
//!
//! The BSP tree is kept, pruned of any leaves that welded away, to find the
//! subsector at a point.
//!
//! The work is done in `f64`, so corners that land on map vertices round back
//! to those vertices exactly when stored as `f32`.

// TODO: could use some refactoring, this is pretty vibe-coded currently.

mod owners;
mod partition;
mod weld;

use super::CompileWarning;
use crate::level::{
	Bsp, BspChild, BspNode, BspNodeId, EPSILON, Line, Side, Subsector, SubsectorId, Vertex,
};

/// Builds a map's subsectors, and the BSP tree that finds them.
///
/// Corners that aren't map vertices are appended to `vertices`.
pub(super) fn build_subsectors(
	vertices: &mut Vec<Vertex>,
	lines: &[Line],
	sides: &[Side],
	warnings: &mut Vec<CompileWarning>,
) -> (Vec<Subsector>, Bsp) {
	let (leaves, bsp) = partition::partition(vertices, lines, sides);
	let welded = weld::weld_polygons(vertices, &leaves);
	let polygons = weld::fill_edges(vertices, &welded);
	let owners = owners::assign_owners(&leaves, &polygons, vertices, warnings);

	// A leaf whose corners welded down to fewer than three has no area, and its
	// neighbors already share the vertices it welded to, so dropping it leaves
	// no gap. It's dropped only now, so it still joined its piece.
	let mut subsectors = Vec::new();
	let mut leaf_subsectors = Vec::with_capacity(leaves.len());
	for ((welded, polygon), sector) in welded.iter().zip(polygons).zip(owners) {
		if welded.len() >= 3 {
			leaf_subsectors.push(Some(SubsectorId::new(subsectors.len())));
			subsectors.push(Subsector { sector, vertices: polygon.into_boxed_slice() });
		} else {
			leaf_subsectors.push(None);
		}
	}

	(subsectors, prune(&bsp, &leaf_subsectors))
}

/// Returns `bsp` with each leaf renumbered to its subsector, given by
/// `leaf_subsectors`, and the leaves that were dropped removed.
///
/// A node left with one child is replaced by that child, so a dropped leaf's
/// cell, which is only a sliver and void space, goes to its sibling.
fn prune(bsp: &Bsp, leaf_subsectors: &[Option<SubsectorId>]) -> Bsp {
	let mut nodes = Vec::new();
	let root = prune_child(bsp, bsp.root, leaf_subsectors, &mut nodes)
		.expect("the bounding cell's margin leaves every map a leaf with area");
	Bsp { nodes, root }
}

/// Returns `child` pruned, adding its remaining nodes to `nodes`, or `None` if
/// none of its leaves remain.
fn prune_child(
	bsp: &Bsp,
	child: BspChild,
	leaf_subsectors: &[Option<SubsectorId>],
	nodes: &mut Vec<BspNode>,
) -> Option<BspChild> {
	match child {
		BspChild::Subsector(leaf) => leaf_subsectors[leaf.index()].map(BspChild::Subsector),
		BspChild::Node(node) => {
			let node = &bsp.nodes[node];
			let front = prune_child(bsp, node.front, leaf_subsectors, nodes);
			let back = prune_child(bsp, node.back, leaf_subsectors, nodes);
			match (front, back) {
				(Some(front), Some(back)) => {
					nodes.push(BspNode { front, back, ..*node });
					Some(BspChild::Node(BspNodeId::new(nodes.len() - 1)))
				}
				(only, None) | (None, only) => only,
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use glam::Vec2;

	/// A node splitting along the line x = `x`, west in front.
	fn vertical(x: f32, front: BspChild, back: BspChild) -> BspNode {
		BspNode { origin: Vec2::new(x, 0.0), dir: Vec2::NEG_Y, front, back }
	}

	fn leaf(i: usize) -> BspChild {
		BspChild::Subsector(SubsectorId::new(i))
	}

	fn node(i: usize) -> BspChild {
		BspChild::Node(BspNodeId::new(i))
	}

	#[test]
	fn pruning_replaces_a_node_with_its_remaining_child() {
		// Leaves 0, 1 and 2 from west to east, split at x = 0 and x = 10, with
		// leaf 1 dropped
		let bsp = Bsp {
			nodes: vec![vertical(10.0, leaf(1), leaf(2)), vertical(0.0, leaf(0), node(0))],
			root: node(1),
		};
		let leaf_subsectors = [Some(SubsectorId::new(0)), None, Some(SubsectorId::new(1))];
		let pruned = prune(&bsp, &leaf_subsectors);

		assert_eq!(pruned.nodes, [vertical(0.0, leaf(0), leaf(1))]);
		assert_eq!(pruned.root, node(0));

		// Leaf 1's cell now goes to leaf 2, renumbered to subsector 1
		assert_eq!(pruned.leaf_at(Vec2::new(5.0, 0.0)), SubsectorId::new(1));
		assert_eq!(pruned.leaf_at(Vec2::new(-5.0, 0.0)), SubsectorId::new(0));
	}
}
