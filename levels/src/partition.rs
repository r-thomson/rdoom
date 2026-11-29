//! Partitions a map into convex subsectors, each owned by one sector.
//!
//! It builds a GL-style BSP along the map's lines, then throws the tree away
//! and keeps only its leaves. Their polygons are welded into one shared vertex
//! array, and every vertex lying on a polygon's edge is added to that polygon,
//! so neighboring subsectors share vertices exactly and have no T-junctions.
//! Where more than one sector claims a piece of the map, the lowest-numbered
//! one gets it.
//!
//! The builder works in `f64`, so polygon corners that land on map vertices
//! round back to those vertices exactly when stored as `f32`.

// TODO: could use some refactoring, this is pretty vibe-coded currently.

use crate::compile::CompileWarning;
use crate::level::{Line, LineId, SectorId, Side, Subsector, Vertex, VertexId};
use glam::DVec2;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use utils::itertools::IteratorExt;

/// Points closer than this to a line, in map units, count as on it.
const EPSILON: f64 = 1.0 / 1024.0;

/// How far the outermost subsectors' starting cell extends past the map.
const MARGIN: f64 = 64.0;

/// How many segs of imbalance between a partition's two sides one split is
/// worth.
const SPLIT_COST: usize = 8;

/// Partitions a map into subsectors.
///
/// Corners that aren't map vertices are appended to `vertices`.
pub(crate) fn partition(
	vertices: &mut Vec<Vertex>,
	lines: &[Line],
	sides: &[Side],
	warnings: &mut Vec<CompileWarning>,
) -> Vec<Subsector> {
	let segs = initial_segs(vertices, lines, sides);
	let mut builder = BspBuilder { vertices: &vertices[..], lines, leaves: Vec::new() };
	builder.build(segs, bounding_cell(vertices));
	let leaves = builder.leaves;

	let mut pool = VertexPool::new(vertices);
	let welded: Vec<Vec<VertexId>> =
		leaves.iter().map(|leaf| weld_polygon(&mut pool, &leaf.polygon)).collect();
	let on_edges = VerticesByX::new(vertices);
	let polygons: Vec<Vec<VertexId>> =
		welded.iter().map(|polygon| on_edges.fill_edges(polygon)).collect();

	let owners = assign_owners(&leaves, &polygons, vertices, warnings);

	// A leaf whose corners welded down to fewer than three has no area, and its
	// neighbors already share the vertices it welded to, so dropping it leaves
	// no gap. It's dropped only now, so it still joined its piece.
	(welded.iter().zip(polygons).zip(owners))
		.filter(|((welded, _), _)| welded.len() >= 3)
		.map(|((_, polygon), sector)| Subsector { sector, vertices: polygon.into_boxed_slice() })
		.collect()
}

/// A piece of one side of a line. Its sector is to its right.
#[derive(Debug, Clone)]
struct Seg {
	start: DVec2,
	end: DVec2,
	line: LineId,
	sector: SectorId,
}

impl Seg {
	/// Returns the half-plane on this seg's side of its line.
	fn plane(&self) -> HalfPlane {
		HalfPlane::through(self.start, self.end)
	}

	fn length(&self) -> f64 {
		self.start.distance(self.end)
	}
}

/// A line through `origin` along `dir` (a unit vector), and everything to its
/// right: the front, as for lines.
#[derive(Debug, Clone, Copy)]
struct HalfPlane {
	origin: DVec2,
	dir: DVec2,
}

impl HalfPlane {
	/// Returns the half-plane to the right of `a` → `b`.
	fn through(a: DVec2, b: DVec2) -> Self {
		HalfPlane { origin: a, dir: (b - a).normalize() }
	}

	/// Returns the signed distance from the line: positive in front, negative
	/// behind.
	fn distance(self, p: DVec2) -> f64 {
		(p - self.origin).perp_dot(self.dir)
	}

	fn reversed(self) -> Self {
		HalfPlane { origin: self.origin, dir: -self.dir }
	}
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

/// A BSP leaf, before welding.
struct Leaf {
	/// Counterclockwise.
	polygon: Vec<DVec2>,
	/// The segs on its edges.
	segs: Vec<Seg>,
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

/// The level's vertices, looked up by position so that points within
/// `EPSILON` of each other become one vertex.
struct VertexPool<'a> {
	vertices: &'a mut Vec<Vertex>,
	/// Vertices by the whole-unit square they're in.
	cells: HashMap<(i64, i64), Vec<VertexId>>,
}

impl<'a> VertexPool<'a> {
	fn new(vertices: &'a mut Vec<Vertex>) -> Self {
		let mut cells: HashMap<_, Vec<VertexId>> = HashMap::new();
		for (i, vertex) in vertices.iter().enumerate() {
			cells.entry(cell(vertex.pos.as_dvec2())).or_default().push(VertexId::new(i));
		}
		VertexPool { vertices, cells }
	}

	/// Returns the vertex at `p`, adding one if there isn't one within
	/// `EPSILON`.
	fn weld(&mut self, p: DVec2) -> VertexId {
		let (x, y) = cell(p);
		let nearby = (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y)));
		for key in nearby {
			for &id in self.cells.get(&key).into_iter().flatten() {
				if self.vertices[id].pos.as_dvec2().distance(p) <= EPSILON {
					return id;
				}
			}
		}

		let id = VertexId::new(self.vertices.len());
		self.vertices.push(Vertex { pos: snap(p).as_vec2() });
		self.cells.entry((x, y)).or_default().push(id);
		id
	}
}

/// Returns the whole-unit square containing `p`.
fn cell(p: DVec2) -> (i64, i64) {
	(p.x.floor() as i64, p.y.floor() as i64)
}

/// Rounds each coordinate within `EPSILON` of a whole number to it, so
/// corners on map vertices, which are whole, land on them exactly.
fn snap(p: DVec2) -> DVec2 {
	let rounded = p.round();
	DVec2::select((p - rounded).abs().cmple(DVec2::splat(EPSILON)), rounded, p)
}

/// Welds a polygon's corners into the pool, dropping any that weld to the
/// same vertex as the corner before.
fn weld_polygon(pool: &mut VertexPool, polygon: &[DVec2]) -> Vec<VertexId> {
	let mut welded: Vec<VertexId> = Vec::with_capacity(polygon.len());
	for &p in polygon {
		let id = pool.weld(p);
		if welded.last() != Some(&id) {
			welded.push(id);
		}
	}
	while welded.len() > 1 && welded.first() == welded.last() {
		welded.pop();
	}
	welded
}

/// Every vertex, sorted by x, to find the ones lying on an edge.
struct VerticesByX<'a> {
	vertices: &'a [Vertex],
	sorted: Vec<(f64, VertexId)>,
}

impl<'a> VerticesByX<'a> {
	fn new(vertices: &'a [Vertex]) -> Self {
		let mut sorted: Vec<_> = (vertices.iter().enumerate())
			.map(|(i, vertex)| (f64::from(vertex.pos.x), VertexId::new(i)))
			.collect();
		sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
		VerticesByX { vertices, sorted }
	}

	/// Returns `polygon` with every vertex that lies on one of its edges
	/// inserted into that edge, in order.
	fn fill_edges(&self, polygon: &[VertexId]) -> Vec<VertexId> {
		let mut filled = Vec::with_capacity(polygon.len());
		for (a, b) in polygon.iter().copied().circular_pairwise() {
			filled.push(a);
			filled.extend(self.on_edge(a, b));
		}
		filled
	}

	/// Returns the vertices strictly between `a` and `b` and within `EPSILON`
	/// of the edge between them, from `a` to `b`, one per position.
	fn on_edge(&self, a: VertexId, b: VertexId) -> Vec<VertexId> {
		let (pa, pb) = (self.vertices[a].pos.as_dvec2(), self.vertices[b].pos.as_dvec2());
		let length = pa.distance(pb);
		if length <= EPSILON {
			return Vec::new();
		}
		let dir = (pb - pa) / length;

		let min_x = pa.x.min(pb.x) - EPSILON;
		let max_x = pa.x.max(pb.x) + EPSILON;
		let start = self.sorted.partition_point(|&(x, _)| x < min_x);

		let mut found: Vec<(f64, VertexId)> = (self.sorted[start..].iter())
			.take_while(|&&(x, _)| x <= max_x)
			.filter_map(|&(_, id)| {
				let offset = self.vertices[id].pos.as_dvec2() - pa;
				let along = offset.dot(dir);
				let across = offset.perp_dot(dir).abs();
				(across <= EPSILON && along > EPSILON && along < length - EPSILON)
					.then_some((along, id))
			})
			.collect();
		found.sort_by(|a, b| a.0.total_cmp(&b.0));

		// Of vertices at the same spot, keep only the first, so no edge has zero
		// length
		found.dedup_by(|(along, _), (prev_along, _)| *along - *prev_along <= EPSILON);
		found.into_iter().map(|(_, id)| id).collect()
	}
}

/// Returns each leaf's sector.
///
/// Leaves that meet along an edge with no line on it are parts of one piece of
/// the map, however the partition happened to cut it up, so they share an
/// owner: the lowest-numbered sector with a seg around the piece. Each piece
/// claimed by more than one sector is reported once.
fn assign_owners(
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
	let plane = seg.plane();
	let along = ((a + b) / 2.0 - seg.start).dot(plane.dir);
	plane.distance(a).abs() <= EPSILON
		&& plane.distance(b).abs() <= EPSILON
		&& along >= -EPSILON
		&& along <= seg.length() + EPSILON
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
	use glam::Vec2;

	fn square() -> Vec<DVec2> {
		[(0.0, 0.0), (64.0, 0.0), (64.0, 64.0), (0.0, 64.0)].map(DVec2::from).into()
	}

	fn seg(start: (f64, f64), end: (f64, f64), sector: usize) -> Seg {
		Seg {
			start: DVec2::from(start),
			end: DVec2::from(end),
			line: LineId::new(0),
			sector: SectorId::new(sector),
		}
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
		let plane = HalfPlane::through(DVec2::new(16.0, 0.0), DVec2::new(16.0, 64.0));
		let (front, back) = split_segs(vec![seg((0.0, 32.0), (64.0, 32.0), 0)], plane);

		let ends = |seg: &Seg| (seg.start, seg.end);
		assert_eq!(ends(&front[0]), (DVec2::new(16.0, 32.0), DVec2::new(64.0, 32.0)));
		assert_eq!(ends(&back[0]), (DVec2::new(0.0, 32.0), DVec2::new(16.0, 32.0)));
	}

	#[test]
	fn nearby_points_weld_to_one_vertex() {
		let mut vertices = vec![Vertex { pos: Vec2::new(64.0, 0.0) }];
		let mut pool = VertexPool::new(&mut vertices);

		assert_eq!(pool.weld(DVec2::new(64.0, 1e-9)), VertexId::new(0));
		let new = pool.weld(DVec2::new(10.5, 3.25));
		assert_eq!(pool.weld(DVec2::new(10.5 + 1e-6, 3.25)), new);
		assert_eq!(vertices.len(), 2);
		assert_eq!(vertices[1].pos, Vec2::new(10.5, 3.25));
	}

	#[test]
	fn fills_vertices_lying_on_edges() {
		// A square, plus a vertex halfway along its bottom edge and one just
		// off its right edge
		let positions =
			[(0.0, 0.0), (64.0, 0.0), (64.0, 64.0), (0.0, 64.0), (32.0, 0.0), (65.0, 32.0)];
		let vertices: Vec<Vertex> = positions.map(|(x, y)| Vertex { pos: Vec2::new(x, y) }).into();
		let square = [0, 1, 2, 3].map(VertexId::new);

		let filled = VerticesByX::new(&vertices).fill_edges(&square);
		assert_eq!(filled, [0, 4, 1, 2, 3].map(VertexId::new));
	}

	#[test]
	fn fills_one_of_several_vertices_at_the_same_spot() {
		let positions =
			[(0.0, 0.0), (64.0, 0.0), (64.0, 64.0), (0.0, 64.0), (32.0, 0.0), (32.0, 0.0)];
		let vertices: Vec<Vertex> = positions.map(|(x, y)| Vertex { pos: Vec2::new(x, y) }).into();
		let square = [0, 1, 2, 3].map(VertexId::new);

		let filled = VerticesByX::new(&vertices).fill_edges(&square);
		assert_eq!(filled.len(), 5);
		assert_eq!(vertices[filled[1]].pos, Vec2::new(32.0, 0.0));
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
