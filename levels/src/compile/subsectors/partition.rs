//! Cuts a map into convex leaves with a GL-style BSP along its lines.

use super::EPSILON;
use crate::level::{
	Bsp, BspChild, BspNode, BspNodeId, Line, LineId, SectorId, Side, SubsectorId, Vertex,
};
use glam::DVec2;
use std::collections::HashSet;
use utils::geometry_2d;

/// How far the outermost leaves' starting cell extends past the map.
const MARGIN: f64 = 64.0;

/// How many segs of imbalance between a partition's two sides one split is
/// worth.
const SPLIT_COST: usize = 8;

/// A BSP leaf: a convex piece of the map, and the segs on its edges.
pub(super) struct Leaf {
	/// Counterclockwise.
	pub(super) polygon: Vec<DVec2>,
	pub(super) segs: Vec<Seg>,
}

/// A piece of one side of a line. Its sector is to its right.
#[derive(Debug, Clone)]
pub(super) struct Seg {
	pub(super) segment: geometry_2d::DSegment,
	pub(super) line: LineId,
	pub(super) sector: SectorId,
}

/// Cuts the map into convex leaves, each of whose segs all face into it, and
/// returns them with the tree that finds them.
///
/// The tree's subsector IDs are indices into the leaves, which become subsector
/// IDs only once the leaves are pruned.
pub(super) fn partition(vertices: &[Vertex], lines: &[Line], sides: &[Side]) -> (Vec<Leaf>, Bsp) {
	let segs = initial_segs(vertices, lines, sides);
	let mut builder = BspBuilder { vertices, lines, leaves: Vec::new(), nodes: Vec::new() };
	let root = builder.build(segs, bounding_cell(vertices));
	(builder.leaves, Bsp { nodes: builder.nodes, root })
}

/// Returns one seg per side of each line. Lines with the same sector on both
/// sides are left out: they don't bound their sector.
fn initial_segs(vertices: &[Vertex], lines: &[Line], sides: &[Side]) -> Vec<Seg> {
	let mut segs = Vec::with_capacity(lines.len() * 2);
	for (i, line) in lines.iter().enumerate() {
		let line_id = LineId::new(i);
		let v1 = vertices[line.v1].pos.as_dvec2();
		let v2 = vertices[line.v2].pos.as_dvec2();
		let front = sides[line.front].sector;
		let back = line.back.map(|back| sides[back].sector);
		if v1 == v2 || back == Some(front) {
			continue;
		}

		let segment = geometry_2d::DSegment { start: v1, end: v2 };
		segs.push(Seg { segment, line: line_id, sector: front });
		if let Some(back) = back {
			let segment = geometry_2d::DSegment { start: v2, end: v1 };
			segs.push(Seg { segment, line: line_id, sector: back });
		}
	}
	segs
}

/// Returns a counterclockwise rectangle around every vertex, with a margin.
fn bounding_cell(vertices: &[Vertex]) -> Vec<DVec2> {
	let points = vertices.iter().map(|vertex| vertex.pos.as_dvec2());
	let bounds = geometry_2d::DRect::bounding_box(points).unwrap_or(geometry_2d::DRect::ZERO);
	bounds.expand(MARGIN).corners().into()
}

struct BspBuilder<'a> {
	vertices: &'a [Vertex],
	lines: &'a [Line],
	leaves: Vec<Leaf>,
	nodes: Vec<BspNode>,
}

impl BspBuilder<'_> {
	/// Partitions `segs`, which lie in the convex `cell`, into leaves, and
	/// returns the subtree that holds them.
	fn build(&mut self, segs: Vec<Seg>, cell: Vec<DVec2>) -> BspChild {
		let Some(line) = self.choose_partition(&segs) else {
			// The leaf's polygon is the cell cut down to its segs' side of each
			let polygon = segs.iter().fold(cell, |polygon, seg| {
				geometry_2d::clip_convex(&polygon, seg.segment.line(), EPSILON)
			});
			self.leaves.push(Leaf { polygon, segs });
			return BspChild::Subsector(SubsectorId::new(self.leaves.len() - 1));
		};

		let plane = self.line_plane(line);
		let (front_segs, back_segs) = split_segs(segs, plane);
		let front = self.build(front_segs, geometry_2d::clip_convex(&cell, plane, EPSILON));
		let back =
			self.build(back_segs, geometry_2d::clip_convex(&cell, plane.reversed(), EPSILON));

		// Map vertices are whole numbers, so the partition is exact in f32
		let line = &self.lines[line];
		let origin = self.vertices[line.v1].pos;
		let dir = self.vertices[line.v2].pos - origin;
		self.nodes.push(BspNode { origin, dir, front, back });
		BspChild::Node(BspNodeId::new(self.nodes.len() - 1))
	}

	/// Returns the half-plane in front of `line`.
	fn line_plane(&self, line: LineId) -> geometry_2d::DLine {
		let line = &self.lines[line];
		geometry_2d::DLine::through(
			self.vertices[line.v1].pos.as_dvec2(),
			self.vertices[line.v2].pos.as_dvec2(),
		)
	}

	/// Returns the line to partition `segs` along, or `None` if they already
	/// make a leaf, or can't be partitioned.
	fn choose_partition(&self, segs: &[Seg]) -> Option<LineId> {
		if is_convex(segs) && segs.iter().all(|seg| seg.sector == segs[0].sector) {
			return None;
		}

		let mut tried = HashSet::new();
		let mut best: Option<(usize, LineId)> = None;
		for seg in segs {
			if !tried.insert(seg.line) {
				continue;
			}

			let plane = self.line_plane(seg.line);
			let (mut front, mut back, mut splits) = (0_usize, 0_usize, 0);
			for seg in segs {
				match place(seg, plane) {
					Placement::Front => front += 1,
					Placement::Back => back += 1,
					Placement::Split(_) => splits += 1,
				}
			}
			if splits == 0 && (front == 0 || back == 0) {
				continue;
			}

			let cost = splits * SPLIT_COST + front.abs_diff(back);
			if best.is_none_or(|(best_cost, _)| cost < best_cost) {
				best = Some((cost, seg.line));
			}
		}
		best.map(|(_, line)| line)
	}
}

/// Returns whether every seg lies on or in front of every other seg's line.
fn is_convex(segs: &[Seg]) -> bool {
	segs.iter().all(|a| {
		let plane = a.segment.line();
		let behind = |p| plane.side_of(p, EPSILON) == geometry_2d::LineSide::Back;
		segs.iter().all(|b| !behind(b.segment.start) && !behind(b.segment.end))
	})
}

/// Where a seg lies relative to a partition.
enum Placement {
	Front,
	Back,
	/// Crosses the partition, at this fraction of the way from start to end.
	Split(f64),
}

/// Returns where `seg` lies relative to `plane`. Ends within `EPSILON` of the
/// line count as on it.
fn place(seg: &Seg, plane: geometry_2d::DLine) -> Placement {
	use geometry_2d::LineSide::{Back, Front, On};
	let geometry_2d::DSegment { start, end } = seg.segment;
	match (plane.side_of(start, EPSILON), plane.side_of(end, EPSILON)) {
		// On the partition: its sector is in front if it faces the same way
		(On, On) if (end - start).dot(plane.dir()) > 0.0 => Placement::Front,
		(On, On) => Placement::Back,
		(Front | On, Front | On) => Placement::Front,
		(Back | On, Back | On) => Placement::Back,
		_ => {
			let (d1, d2) = (plane.distance(start), plane.distance(end));
			Placement::Split(d1 / (d1 - d2))
		}
	}
}

/// Sorts `segs` to the front and back of `plane`, splitting those that cross
/// it.
fn split_segs(segs: Vec<Seg>, plane: geometry_2d::DLine) -> (Vec<Seg>, Vec<Seg>) {
	let mut front = Vec::new();
	let mut back = Vec::new();
	for seg in segs {
		match place(&seg, plane) {
			Placement::Front => front.push(seg),
			Placement::Back => back.push(seg),
			Placement::Split(t) => {
				let (first, second) = seg.segment.split_at(t);
				let first = Seg { segment: first, ..seg.clone() };
				let second = Seg { segment: second, ..seg };
				if plane.distance(first.segment.start) > 0.0 {
					front.push(first);
					back.push(second);
				} else {
					back.push(first);
					front.push(second);
				}
			}
		}
	}
	(front, back)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn split_seg_goes_to_both_sides() {
		let segment =
			geometry_2d::DSegment { start: DVec2::new(0.0, 32.0), end: DVec2::new(64.0, 32.0) };
		let seg = Seg { segment, line: LineId::new(0), sector: SectorId::new(0) };
		let plane = geometry_2d::DLine::through(DVec2::new(16.0, 0.0), DVec2::new(16.0, 64.0));
		let (front, back) = split_segs(vec![seg], plane);

		let segment = |start: (f64, f64), end: (f64, f64)| geometry_2d::DSegment {
			start: DVec2::from(start),
			end: DVec2::from(end),
		};
		assert_eq!(front[0].segment, segment((16.0, 32.0), (64.0, 32.0)));
		assert_eq!(back[0].segment, segment((0.0, 32.0), (16.0, 32.0)));
	}
}
