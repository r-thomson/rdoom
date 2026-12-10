//! Decides which sector owns each leaf.

use super::super::CompileWarning;
use super::EPSILON;
use super::partition::{Leaf, Seg};
use crate::level::{SectorId, Vertex, VertexId};
use glam::DVec2;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use utils::geometry_2d;
use utils::itertools::IteratorExt;

/// Returns each leaf's sector.
///
/// Leaves that meet along an edge with no line on it are parts of one piece of
/// the map, however the partition happened to cut it up, so they share an
/// owner: the lowest-numbered sector with a seg around the piece. Each piece
/// claimed by more than one sector is reported once.
pub(super) fn assign_owners(
	leaves: &[Leaf],
	polygons: &[Vec<VertexId>],
	vertices: &[Vertex],
	warnings: &mut Vec<CompileWarning>,
) -> Vec<SectorId> {
	// Edges with no seg on them, by their ends in the leaf's own order
	let mut open_edges = HashMap::new();
	for (i, (leaf, polygon)) in leaves.iter().zip(polygons).enumerate() {
		for (a, b) in polygon.iter().copied().circular_pairwise() {
			let (pa, pb) = (vertices[a].pos.as_dvec2(), vertices[b].pos.as_dvec2());
			if !leaf.segs.iter().any(|seg| covers(seg, pa, pb)) {
				open_edges.insert((a, b), i);
			}
		}
	}

	// A neighbor walks a shared edge the other way
	let mut pieces = Pieces::new(leaves.len());
	for (&(a, b), &i) in &open_edges {
		if let Some(&j) = open_edges.get(&(b, a)) {
			pieces.join(i, j);
		}
	}

	// Each piece is named by its lowest-numbered leaf, so its warning is in a
	// stable order
	let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
	for i in 0..leaves.len() {
		members.entry(pieces.find(i)).or_default().push(i);
	}

	let mut owners = vec![SectorId::new(0); leaves.len()];
	for leaf_indices in members.values() {
		let claimants: BTreeSet<SectorId> =
			leaf_indices.iter().flat_map(|&i| &leaves[i].segs).map(|seg| seg.sector).collect();
		let mut claimants = claimants.into_iter();
		let owner = claimants.next().unwrap_or(SectorId::new(0));
		let others: Vec<SectorId> = claimants.collect();
		for &i in leaf_indices {
			owners[i] = owner;
		}

		if !others.is_empty() {
			let corners: Vec<DVec2> =
				leaf_indices.iter().flat_map(|&i| leaves[i].polygon.iter().copied()).collect();
			let at = corners.iter().sum::<DVec2>() / corners.len().max(1) as f64;
			warnings.push(CompileWarning::OverlappingSectors {
				owner: owner.index(),
				others: others.iter().map(|sector| sector.index()).collect(),
				at: at.as_vec2(),
			});
		}
	}
	owners
}

/// Returns whether the edge `a` → `b` lies along `seg`, within `EPSILON`.
fn covers(seg: &Seg, a: DVec2, b: DVec2) -> bool {
	let plane = seg.segment.line();
	let along = seg.segment.along((a + b) / 2.0);
	plane.side_of(a, EPSILON) == geometry_2d::LineSide::On
		&& plane.side_of(b, EPSILON) == geometry_2d::LineSide::On
		&& along >= -EPSILON
		&& along <= seg.segment.length() + EPSILON
}

/// Disjoint sets of leaves, as a union–find forest. Each set's root is its
/// lowest-numbered leaf.
struct Pieces {
	parents: Vec<usize>,
}

impl Pieces {
	fn new(count: usize) -> Self {
		Pieces { parents: (0..count).collect() }
	}

	fn find(&mut self, mut i: usize) -> usize {
		while self.parents[i] != i {
			self.parents[i] = self.parents[self.parents[i]];
			i = self.parents[i];
		}
		i
	}

	fn join(&mut self, a: usize, b: usize) {
		let (a, b) = (self.find(a), self.find(b));
		self.parents[a.max(b)] = a.min(b);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::level::LineId;
	use glam::Vec2;

	fn seg(start: (f64, f64), end: (f64, f64), sector: usize) -> Seg {
		Seg {
			segment: geometry_2d::DSegment { start: DVec2::from(start), end: DVec2::from(end) },
			line: LineId::new(0),
			sector: SectorId::new(sector),
		}
	}

	#[test]
	fn leaves_of_one_piece_share_an_owner() {
		// A 32 × 32 overlap, sector 0 on its west and east sides and sector 1
		// on its south and north, cut by a partition at y = 20. The lower leaf
		// borders only sector 1, so alone it would go to sector 1; as part of
		// the piece, it goes to sector 0, the lowest-numbered claimant.
		let positions =
			[(16.0, 0.0), (48.0, 0.0), (48.0, 20.0), (16.0, 20.0), (48.0, 32.0), (16.0, 32.0)];
		let vertices: Vec<Vertex> = positions.map(|(x, y)| Vertex { pos: Vec2::new(x, y) }).into();
		let polygon = |corners: [usize; 4]| corners.map(VertexId::new).to_vec();
		let polygons = [polygon([0, 1, 2, 3]), polygon([3, 2, 4, 5])];

		let corners = |ids: [usize; 4]| ids.map(|i| Vec2::from(positions[i]).as_dvec2()).to_vec();
		let leaves = [
			Leaf { polygon: corners([0, 1, 2, 3]), segs: vec![seg((16.0, 0.0), (48.0, 0.0), 1)] },
			Leaf {
				polygon: corners([3, 2, 4, 5]),
				segs: vec![
					seg((16.0, 32.0), (16.0, 20.0), 0),
					seg((48.0, 20.0), (48.0, 32.0), 0),
					seg((48.0, 32.0), (16.0, 32.0), 1),
				],
			},
		];

		let mut warnings = Vec::new();
		let owners = assign_owners(&leaves, &polygons, &vertices, &mut warnings);
		assert_eq!(owners, [SectorId::new(0), SectorId::new(0)]);
		assert_eq!(
			warnings,
			[CompileWarning::OverlappingSectors {
				owner: 0,
				others: vec![1],
				at: Vec2::new(32.0, 18.0)
			}]
		);
	}
}
