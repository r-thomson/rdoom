//! Welds leaves' corners into the level's shared vertex array, and fills in
//! the vertices lying along their edges.

use super::EPSILON;
use super::partition::Leaf;
use crate::level::{Vertex, VertexId};
use glam::DVec2;
use std::collections::HashMap;
use utils::itertools::IteratorExt;

/// Returns each leaf's corners as vertices, welding corners within `EPSILON`
/// of each other, or of a map vertex, into one. Corners with no existing
/// vertex are appended to `vertices`.
///
/// Consecutive corners that weld to the same vertex become one, so a leaf can
/// come out with fewer than three.
pub(super) fn weld_polygons(vertices: &mut Vec<Vertex>, leaves: &[Leaf]) -> Vec<Vec<VertexId>> {
	let mut pool = VertexPool::new(vertices);
	leaves.iter().map(|leaf| weld_polygon(&mut pool, &leaf.polygon)).collect()
}

/// Returns `polygons` with every vertex that lies on one of their edges
/// inserted into that edge, in order, so neighbors have no T-junctions.
pub(super) fn fill_edges(vertices: &[Vertex], polygons: &[Vec<VertexId>]) -> Vec<Vec<VertexId>> {
	let on_edges = VerticesByX::new(vertices);
	polygons.iter().map(|polygon| on_edges.fill_edges(polygon)).collect()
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

#[cfg(test)]
mod tests {
	use super::*;
	use glam::Vec2;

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
}
