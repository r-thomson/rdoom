//! Builds a level's static geometry: one vertex list holding every wall and
//! flat. Vertices carry no heights; the vertex shader reads them from the
//! sector buffer, so moving a floor or ceiling never rebuilds the mesh.

use bytemuck::{Pod, Zeroable};
use glam::Vec2;
use levels::{Level, LineId, SectorId, SubsectorId};

/// `Vertex::subsector` for walls, which belong to no subsector. Must match the
/// shader's `NO_SUBSECTOR`.
pub const NO_SUBSECTOR: u32 = u32::MAX;

/// Which of a sector's heights a vertex sits at. Must match the shader's
/// `HEIGHT_*` constants.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Height {
	Floor = 0,
	Ceiling = 1,
	/// The bottom of an upper wall: the other sector's ceiling, kept between
	/// this sector's floor and ceiling.
	UpperBottom = 2,
	/// The top of a lower wall: the other sector's floor, kept between this
	/// sector's floor and ceiling.
	LowerTop = 3,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
	pub pos: [f32; 2],
	/// The sector whose heights and light this vertex uses.
	pub sector: u32,
	/// The sector on the far side of a two-sided wall, for `UpperBottom` and
	/// `LowerTop`.
	pub other: u32,
	/// A `Height`.
	pub height: u32,
	/// Doom's fake contrast: −1 for walls running east–west, +1 for
	/// north–south, 0 for everything else.
	pub contrast: f32,
	/// The subsector a floor or ceiling vertex belongs to, or `NO_SUBSECTOR`.
	pub subsector: u32,
}

/// Every wall and flat in `level`, as a triangle list whose front faces are
/// counterclockwise.
pub fn build(level: &Level) -> Vec<Vertex> {
	let mut vertices = Vec::new();
	for i in 0..level.lines().len() {
		add_line(&mut vertices, level, LineId::new(i));
	}
	for (i, subsector) in level.subsectors().iter().enumerate() {
		let polygon: Vec<Vec2> =
			(subsector.vertices.iter()).map(|&vertex| level.vertices()[vertex].pos).collect();
		add_flats(&mut vertices, &polygon, subsector.sector, SubsectorId::new(i));
	}
	vertices
}

/// Adds the walls on each side of a line. A one-sided line has a middle wall;
/// each side of a two-sided line has an upper and a lower wall, which collapse
/// to nothing where the other sector doesn't step up or down.
fn add_line(vertices: &mut Vec<Vertex>, level: &Level, line_id: LineId) {
	let line = &level.lines()[line_id];
	let v1 = level.vertices()[line.v1].pos;
	let v2 = level.vertices()[line.v2].pos;
	let contrast = if v1.y == v2.y {
		-1.0
	} else if v1.x == v2.x {
		1.0
	} else {
		0.0
	};

	let front = level.front_sector(line_id);
	match level.back_sector(line_id) {
		None => {
			add_wall(vertices, [v1, v2], (front, front), Height::Floor, Height::Ceiling, contrast)
		}
		Some(back) => {
			// Each side faces its own sector, so the back side runs v2 → v1
			for (ends, sector, other) in [([v1, v2], front, back), ([v2, v1], back, front)] {
				let sectors = (sector, other);
				add_wall(vertices, ends, sectors, Height::UpperBottom, Height::Ceiling, contrast);
				add_wall(vertices, ends, sectors, Height::Floor, Height::LowerTop, contrast);
			}
		}
	}
}

/// Adds a wall quad facing the sector to the right of `start` → `end`.
fn add_wall(
	vertices: &mut Vec<Vertex>,
	[start, end]: [Vec2; 2],
	(sector, other): (SectorId, SectorId),
	bottom: Height,
	top: Height,
	contrast: f32,
) {
	let corner = |pos: Vec2, height: Height| Vertex {
		pos: pos.to_array(),
		sector: sector.index() as u32,
		other: other.index() as u32,
		height: height as u32,
		contrast,
		subsector: NO_SUBSECTOR,
	};

	// Seen from the sector, `start` is on the left
	let (bottom_left, bottom_right) = (corner(start, bottom), corner(end, bottom));
	let (top_left, top_right) = (corner(start, top), corner(end, top));
	vertices.extend([bottom_left, bottom_right, top_right, bottom_left, top_right, top_left]);
}

/// Adds a subsector's floor and ceiling as triangle fans. Its polygon is
/// counterclockwise seen from above, so the ceiling's triangles are reversed.
fn add_flats(
	vertices: &mut Vec<Vertex>,
	polygon: &[Vec2],
	sector: SectorId,
	subsector: SubsectorId,
) {
	let corner = |i: usize, height: Height| Vertex {
		pos: polygon[i].to_array(),
		sector: sector.index() as u32,
		other: sector.index() as u32,
		height: height as u32,
		contrast: 0.0,
		subsector: subsector.index() as u32,
	};

	for i in 1..polygon.len().saturating_sub(1) {
		vertices.extend([
			corner(0, Height::Floor),
			corner(i, Height::Floor),
			corner(i + 1, Height::Floor),
		]);
		vertices.extend([
			corner(0, Height::Ceiling),
			corner(i + 1, Height::Ceiling),
			corner(i, Height::Ceiling),
		]);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn heights(vertices: &[Vertex]) -> Vec<u32> {
		vertices.iter().map(|vertex| vertex.height).collect()
	}

	#[test]
	fn wall_faces_its_sector() {
		// Running east, so its sector is to the south
		let mut vertices = Vec::new();
		let ends = [Vec2::new(0.0, 0.0), Vec2::new(64.0, 0.0)];
		let sector = SectorId::new(0);
		add_wall(&mut vertices, ends, (sector, sector), Height::Floor, Height::Ceiling, -1.0);

		// Seen from the south, west is on the left: bottom-left, bottom-right,
		// top-right is counterclockwise on screen
		let corners: Vec<(f32, u32)> = vertices.iter().map(|v| (v.pos[0], v.height)).collect();
		assert_eq!(corners[..3], [(0.0, 0), (64.0, 0), (64.0, 1)]);
		assert_eq!(corners[3..], [(0.0, 0), (64.0, 1), (0.0, 1)]);
		assert!(vertices.iter().all(|v| v.subsector == NO_SUBSECTOR));
	}

	#[test]
	fn flats_are_fans_with_reversed_ceilings() {
		let square = [(0.0, 0.0), (64.0, 0.0), (64.0, 64.0), (0.0, 64.0)].map(Vec2::from);
		let mut vertices = Vec::new();
		add_flats(&mut vertices, &square, SectorId::new(3), SubsectorId::new(7));

		assert_eq!(vertices.len(), 12);
		assert_eq!(heights(&vertices), [0, 0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 1]);
		assert_eq!(vertices[1].pos, [64.0, 0.0]);
		assert_eq!(vertices[4].pos, [64.0, 64.0]);
		assert!(vertices.iter().all(|v| v.sector == 3 && v.subsector == 7));
	}

	#[test]
	fn degenerate_polygon_adds_nothing() {
		let mut vertices = Vec::new();
		add_flats(&mut vertices, &[], SectorId::new(0), SubsectorId::new(0));
		assert!(vertices.is_empty());
	}
}
