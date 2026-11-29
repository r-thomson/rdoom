use glam::Vec2;
use utils::angle::Angle;
use utils::itertools::IteratorExt;
use utils::typed_index::{Index, Indexed};

pub type VertexId = Index<Vertex>;
pub type LineId = Index<Line>;
pub type SideId = Index<Side>;
pub type SectorId = Index<Sector>;
pub type SubsectorId = Index<Subsector>;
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
	///
	/// If a point lies exactly on an edge between two subsectors, this function
	/// chooses the sector whose edge runs upward (or rightward, if horizontal).
	pub fn sector_at(&self, pos: Vec2) -> Option<SectorId> {
		// TODO: optimize this O(N) search with something like the blockmap
		self.subsectors
			.iter()
			.find(|subsector| self.subsector_contains(subsector, pos))
			.map(|subsector| subsector.sector)
	}

	pub(crate) fn subsector_contains(&self, subsector: &Subsector, pos: Vec2) -> bool {
		let vertices = subsector.vertices.iter().map(|&vertex| self.vertices[vertex].pos);
		vertices.circular_pairwise().all(|(a, b)| {
			let runs_up = (a.y, a.x) < (b.y, b.x);

			// Which side of the edge `pos` is on: positive to the left, negative
			// to the right, zero on the line.
			let (low, high) = if runs_up { (a, b) } else { (b, a) };
			let left_of_upward = (high - low).perp_dot(pos - low);
			let left = if runs_up { left_of_upward } else { -left_of_upward };

			// Inside a counterclockwise polygon is left of every edge
			left > 0.0 || (left == 0.0 && runs_up)
		})
	}
}
