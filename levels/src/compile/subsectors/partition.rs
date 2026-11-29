//! Cuts a map into convex leaves with a GL-style BSP along its lines.

use super::EPSILON;
use crate::level::{Line, LineId, SectorId, Side, Vertex};
use glam::DVec2;
use std::collections::HashSet;
use utils::itertools::IteratorExt;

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
	pub(super) start: DVec2,
	pub(super) end: DVec2,
	pub(super) line: LineId,
	pub(super) sector: SectorId,
}

impl Seg {
	/// Returns the half-plane on this seg's side of its line.
	pub(super) fn plane(&self) -> HalfPlane {
		HalfPlane::through(self.start, self.end)
	}

	pub(super) fn length(&self) -> f64 {
		self.start.distance(self.end)
	}
}

/// A line through `origin` along `dir` (a unit vector), and everything to its
/// right: the front, as for lines.
#[derive(Debug, Clone, Copy)]
pub(super) struct HalfPlane {
	origin: DVec2,
	pub(super) dir: DVec2,
}

impl HalfPlane {
	/// Returns the half-plane to the right of `a` → `b`.
	fn through(a: DVec2, b: DVec2) -> Self {
		HalfPlane { origin: a, dir: (b - a).normalize() }
	}

	/// Returns the signed distance from the line: positive in front, negative
	/// behind.
	pub(super) fn distance(self, p: DVec2) -> f64 {
		(p - self.origin).perp_dot(self.dir)
	}

	fn reversed(self) -> Self {
		HalfPlane { origin: self.origin, dir: -self.dir }
	}
}

/// Cuts the map into convex leaves, each of whose segs all face into it.
pub(super) fn partition(vertices: &[Vertex], lines: &[Line], sides: &[Side]) -> Vec<Leaf> {
	let segs = initial_segs(vertices, lines, sides);
	let mut builder = BspBuilder { vertices, lines, leaves: Vec::new() };
	builder.build(segs, bounding_cell(vertices));
	builder.leaves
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

		segs.push(Seg { start: v1, end: v2, line: line_id, sector: front });
		if let Some(back) = back {
			segs.push(Seg { start: v2, end: v1, line: line_id, sector: back });
		}
	}
	segs
}

/// Returns a counterclockwise rectangle around every vertex, with a margin.
fn bounding_cell(vertices: &[Vertex]) -> Vec<DVec2> {
	let (min, max) = (vertices.iter().map(|vertex| vertex.pos.as_dvec2()))
		.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(min, max), p| (min.min(p), max.max(p)));
	let (min, max) = if min.x <= max.x { (min, max) } else { (DVec2::ZERO, DVec2::ZERO) };
	let (min, max) = (min - MARGIN, max + MARGIN);
	vec![min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)]
}

struct BspBuilder<'a> {
	vertices: &'a [Vertex],
	lines: &'a [Line],
	leaves: Vec<Leaf>,
}

impl BspBuilder<'_> {
	/// Partitions `segs`, which lie in the convex `cell`, into leaves.
	fn build(&mut self, segs: Vec<Seg>, cell: Vec<DVec2>) {
		let Some(line) = self.choose_partition(&segs) else {
			// The leaf's polygon is the cell cut down to its segs' side of each
			let polygon = segs.iter().fold(cell, |polygon, seg| clip(&polygon, seg.plane()));
			self.leaves.push(Leaf { polygon, segs });
			return;
		};

		let plane = self.line_plane(line);
		let (front_segs, back_segs) = split_segs(segs, plane);
		self.build(front_segs, clip(&cell, plane));
		self.build(back_segs, clip(&cell, plane.reversed()));
	}

	/// Returns the half-plane in front of `line`.
	fn line_plane(&self, line: LineId) -> HalfPlane {
		let line = &self.lines[line];
		HalfPlane::through(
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
		let plane = a.plane();
		segs.iter()
			.all(|b| plane.distance(b.start) >= -EPSILON && plane.distance(b.end) >= -EPSILON)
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
fn place(seg: &Seg, plane: HalfPlane) -> Placement {
	let d1 = plane.distance(seg.start);
	let d2 = plane.distance(seg.end);
	if d1.abs() <= EPSILON && d2.abs() <= EPSILON {
		// On the partition: its sector is in front if it faces the same way
		if (seg.end - seg.start).dot(plane.dir) > 0.0 { Placement::Front } else { Placement::Back }
	} else if d1 >= -EPSILON && d2 >= -EPSILON {
		Placement::Front
	} else if d1 <= EPSILON && d2 <= EPSILON {
		Placement::Back
	} else {
		Placement::Split(d1 / (d1 - d2))
	}
}

/// Sorts `segs` to the front and back of `plane`, splitting those that cross
/// it.
fn split_segs(segs: Vec<Seg>, plane: HalfPlane) -> (Vec<Seg>, Vec<Seg>) {
	let mut front = Vec::new();
	let mut back = Vec::new();
	for seg in segs {
		match place(&seg, plane) {
			Placement::Front => front.push(seg),
			Placement::Back => back.push(seg),
			Placement::Split(t) => {
				let mid = seg.start.lerp(seg.end, t);
				let first = Seg { end: mid, ..seg.clone() };
				let second = Seg { start: mid, ..seg };
				if plane.distance(first.start) > 0.0 {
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

/// Returns the part of the convex `polygon` in front of `plane`.
///
/// Keeps the polygon's winding, and drops corners that end up within `EPSILON`
/// of each other.
fn clip(polygon: &[DVec2], plane: HalfPlane) -> Vec<DVec2> {
	let mut clipped: Vec<DVec2> = Vec::with_capacity(polygon.len() + 1);
	let mut push = |p: DVec2| {
		if clipped.last().is_none_or(|&last| last.distance(p) > EPSILON) {
			clipped.push(p);
		}
	};

	for (a, b) in polygon.iter().copied().circular_pairwise() {
		let (da, db) = (plane.distance(a), plane.distance(b));
		if da >= -EPSILON {
			push(a);
		}
		if (da > EPSILON && db < -EPSILON) || (da < -EPSILON && db > EPSILON) {
			push(a.lerp(b, da / (da - db)));
		}
	}

	while clipped.len() > 1 && clipped[0].distance(clipped[clipped.len() - 1]) <= EPSILON {
		clipped.pop();
	}
	clipped
}

#[cfg(test)]
mod tests {
	use super::*;

	fn square() -> Vec<DVec2> {
		[(0.0, 0.0), (64.0, 0.0), (64.0, 64.0), (0.0, 64.0)].map(DVec2::from).into()
	}

	/// Returns twice the signed area of `polygon`: positive if it's
	/// counterclockwise.
	fn double_area(polygon: &[DVec2]) -> f64 {
		polygon.iter().circular_pairwise().map(|(a, b)| a.perp_dot(*b)).sum()
	}

	#[test]
	fn clip_keeps_front_and_winding() {
		// Pointing north, so the front is the east half
		let plane = HalfPlane::through(DVec2::new(16.0, 0.0), DVec2::new(16.0, 64.0));
		let clipped = clip(&square(), plane);

		let expected: Vec<DVec2> =
			[(16.0, 0.0), (64.0, 0.0), (64.0, 64.0), (16.0, 64.0)].map(DVec2::from).into();
		assert_eq!(clipped, expected);
		assert_eq!(double_area(&clipped), 2.0 * 48.0 * 64.0);
	}

	#[test]
	fn clip_along_an_edge_changes_nothing() {
		let plane = HalfPlane::through(DVec2::new(0.0, 0.0), DVec2::new(0.0, 64.0));
		assert_eq!(clip(&square(), plane), square());
	}

	#[test]
	fn clip_away_everything() {
		// Pointing north, so the front is everything east of x = 100
		let plane = HalfPlane::through(DVec2::new(100.0, 0.0), DVec2::new(100.0, 64.0));
		assert!(clip(&square(), plane).len() < 3);
	}

	#[test]
	fn split_seg_goes_to_both_sides() {
		let seg = Seg {
			start: DVec2::new(0.0, 32.0),
			end: DVec2::new(64.0, 32.0),
			line: LineId::new(0),
			sector: SectorId::new(0),
		};
		let plane = HalfPlane::through(DVec2::new(16.0, 0.0), DVec2::new(16.0, 64.0));
		let (front, back) = split_segs(vec![seg], plane);

		let ends = |seg: &Seg| (seg.start, seg.end);
		assert_eq!(ends(&front[0]), (DVec2::new(16.0, 32.0), DVec2::new(64.0, 32.0)));
		assert_eq!(ends(&back[0]), (DVec2::new(0.0, 32.0), DVec2::new(16.0, 32.0)));
	}
}
