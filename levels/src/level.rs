use glam::Vec2;
use utils::angle::Angle;
use utils::itertools::IteratorExt;
use utils::typed_index::{Index, Indexed};

/// Points closer than this to a line, in map units, count as on it.
pub(crate) const EPSILON: f64 = 1.0 / 1024.0;

pub type VertexId = Index<Vertex>;
pub type LineId = Index<Line>;
pub type SideId = Index<Side>;
pub type SectorId = Index<Sector>;
pub type SubsectorId = Index<Subsector>;
pub(crate) type BspNodeId = Index<BspNode>;
pub type ThingId = Index<Thing>;

impl Indexed for Vertex {
	type Kind = Vertex;
}

impl Indexed for Line {
	type Kind = Line;
}

impl Indexed for Side {
	type Kind = Side;
}

impl Indexed for Sector {
	type Kind = Sector;
}

impl Indexed for Subsector {
	type Kind = Subsector;
}

impl Indexed for BspNode {
	type Kind = BspNode;
}

impl Indexed for Thing {
	type Kind = Thing;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vertex {
	pub pos: Vec2,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
	pub v1: VertexId,
	pub v2: VertexId,
	/// The side to the right of `v1` → `v2`.
	pub front: SideId,
	pub back: Option<SideId>,
	pub tag: u16,
	/// Vanilla's `ML_TWOSIDED`. Set by the mapper, so it can disagree with `back`.
	pub two_sided: bool,
	/// Vanilla's `ML_DONTPEGTOP`.
	pub upper_unpegged: bool,
	/// Vanilla's `ML_DONTPEGBOTTOM`.
	pub lower_unpegged: bool,
	/// Blocks players and monsters.
	pub blocking: bool,
	/// Blocks monsters only.
	pub block_monsters: bool,
	/// Blocks sound from traveling through it (after one more line).
	pub block_sound: bool,
	/// Drawn as one-sided on the automap.
	pub secret: bool,
	/// Never drawn on the automap; vanilla's `ML_DONTDRAW`.
	pub not_on_map: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Side {
	pub sector: SectorId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sector {
	pub tag: u16,
	/// The lines with a side in this sector, in line order. A line with both
	/// sides in the sector appears once.
	pub lines: Box<[LineId]>,
}

/// A convex, closed piece of the map that belongs to one sector.
///
/// Neighboring subsectors share vertices exactly: each one's polygon includes
/// every vertex on its edges. Subsectors are guaranteed to have at least three
/// vertices, though they may have zero/near-zero area.
#[derive(Debug, Clone, PartialEq)]
pub struct Subsector {
	pub sector: SectorId,
	/// The subsector's corners, counterclockwise.
	pub vertices: Box<[VertexId]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Thing {
	pub pos: Vec2,
	pub angle: Angle,
	pub doomed_num: u16,
	/// Present on skills 1 and 2.
	pub easy: bool,
	/// Present on skill 3.
	pub normal: bool,
	/// Present on skills 4 and 5.
	pub hard: bool,
	/// A monster waits until it sees a player.
	pub ambush: bool,
	/// Present in multiplayer only.
	pub multiplayer_only: bool,
}

/// A BSP tree whose leaves are the level's subsectors.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Bsp {
	pub(crate) nodes: Vec<BspNode>,
	pub(crate) root: BspChild,
}

/// A BSP cell, split along a map line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BspNode {
	/// A point on the partition line.
	pub(crate) origin: Vec2,
	/// The direction the partition line runs. Its front is to the right.
	pub(crate) dir: Vec2,
	pub(crate) front: BspChild,
	pub(crate) back: BspChild,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BspChild {
	Node(BspNodeId),
	Subsector(SubsectorId),
}

impl Bsp {
	/// Returns the subsector whose cell holds `pos`. Points on a partition
	/// line go to its front.
	pub(crate) fn leaf_at(&self, pos: Vec2) -> SubsectorId {
		let mut child = self.root;
		loop {
			match child {
				BspChild::Subsector(subsector) => return subsector,
				BspChild::Node(node) => {
					let node = &self.nodes[node];
					child = if node.has_in_front(pos) { node.front } else { node.back };
				}
			}
		}
	}
}

impl BspNode {
	/// Returns whether `pos` is in front of (or on) the partition line.
	fn has_in_front(&self, pos: Vec2) -> bool {
		(pos - self.origin).perp_dot(self.dir) >= 0.0
	}
}

/// The complete static geometry of a map. Includes only parts of the map that
/// don't change at runtime.
#[derive(Debug)]
pub struct Level {
	pub(crate) vertices: Vec<Vertex>,
	pub(crate) lines: Vec<Line>,
	pub(crate) sides: Vec<Side>,
	pub(crate) sectors: Vec<Sector>,
	pub(crate) things: Vec<Thing>,
	pub(crate) subsectors: Vec<Subsector>,
	pub(crate) bsp: Bsp,
}

impl Level {
	/// Returns every vertex in the level. The map's own vertices come first,
	/// followed by vertices added while building subsectors.
	pub fn vertices(&self) -> &[Vertex] {
		&self.vertices
	}

	pub fn lines(&self) -> &[Line] {
		&self.lines
	}

	pub fn sides(&self) -> &[Side] {
		&self.sides
	}

	pub fn sectors(&self) -> &[Sector] {
		&self.sectors
	}

	pub fn subsectors(&self) -> &[Subsector] {
		&self.subsectors
	}

	pub fn things(&self) -> &[Thing] {
		&self.things
	}

	pub fn front_sector(&self, line: LineId) -> SectorId {
		self.sides[self.lines[line].front].sector
	}

	pub fn back_sector(&self, line: LineId) -> Option<SectorId> {
		self.lines[line].back.map(|back| self.sides[back].sector)
	}

	/// Returns the sector whose floor is at `pos`, or `None` if in void space.
	pub fn sector_at(&self, pos: Vec2) -> Option<SectorId> {
		self.subsector_at(pos).map(|subsector| self.subsectors[subsector].sector)
	}

	/// Returns the sector whose floor is at or near `pos`. See `subsector_near`.
	pub fn sector_near(&self, pos: Vec2) -> SectorId {
		self.subsectors[self.subsector_near(pos)].sector
	}

	/// Returns the subsector within `EPSILON` of `pos`, or `None` if in void space.
	pub fn subsector_at(&self, pos: Vec2) -> Option<SubsectorId> {
		let subsector = self.bsp.leaf_at(pos);
		self.subsector_contains(&self.subsectors[subsector], pos).then_some(subsector)
	}

	/// Returns the subsector at or near `pos`.
	///
	/// If `pos` is in void space, this function returns the nearest subsector in
	/// the BSP, which isn't necessarily the physically closest sector.
	pub fn subsector_near(&self, pos: Vec2) -> SubsectorId {
		self.bsp.leaf_at(pos)
	}

	/// Returns whether `pos` is inside `subsector`, or within `EPSILON` of it.
	fn subsector_contains(&self, subsector: &Subsector, pos: Vec2) -> bool {
		let corners = subsector.vertices.iter().map(|&vertex| self.vertices[vertex].pos);
		let epsilon = EPSILON as f32;

		// Inside a counterclockwise polygon is left of every edge
		corners.circular_pairwise().all(|(a, b)| {
			let edge = b - a;
			// The distance to the edge's left, times the edge's length
			let cross = edge.perp_dot(pos - a);
			cross >= 0.0 || cross.powi(2) <= epsilon.powi(2) * edge.length_squared()
		})
	}
}
