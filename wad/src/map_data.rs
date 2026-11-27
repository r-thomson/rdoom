use crate::lumps::{linedefs, sectors, sidedefs, things, vertexes};

/// One map's records, parsed from its lumps.
#[derive(Debug)]
pub struct MapData {
	pub things: Vec<things::Thing>,
	pub linedefs: Vec<linedefs::Linedef>,
	pub sidedefs: Vec<sidedefs::Sidedef>,
	pub vertexes: Vec<vertexes::Vertex>,
	pub sectors: Vec<sectors::Sector>,
}

/// The names of map lumps following its marker, in Doom's preferred order.
pub(crate) const MAP_LUMP_NAMES: [&str; 10] = [
	"THINGS", "LINEDEFS", "SIDEDEFS", "VERTEXES", "SEGS", "SSECTORS", "NODES", "SECTORS", "REJECT",
	"BLOCKMAP",
];
