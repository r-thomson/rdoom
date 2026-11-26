use super::Lump;
use crate::WadString;
use crate::lump_parser::{LumpParser, Result};

pub use linedefs::LinedefsLump;
pub use sectors::SectorsLump;
pub use sidedefs::SidedefsLump;
pub use things::ThingsLump;
pub use vertexes::VertexesLump;

pub mod things {
	use super::*;

	#[derive(Debug, PartialEq)]
	pub struct ThingsLump {
		pub things: Vec<Thing>,
	}

	impl Lump for ThingsLump {
		fn parse(data: &[u8]) -> Result<Self> {
			let mut parser = LumpParser::new(data);
			let mut things = Vec::with_capacity(data.len() / Thing::SIZE);

			while parser.has_data_left() {
				things.push(Thing {
					x_pos: parser.read_i16()?,
					y_pos: parser.read_i16()?,
					angle: parser.read_i16()?,
					doomed_num: parser.read_u16()?,
					flags: parser.read_u16()?,
				});
			}

			Ok(Self { things })
		}
	}

	#[derive(Debug, PartialEq)]
	pub struct Thing {
		pub x_pos: i16,
		pub y_pos: i16,
		pub angle: i16,
		pub doomed_num: u16,
		pub flags: u16,
	}

	impl Thing {
		pub const SIZE: usize = 10;
	}

	/// Present on skills 1 and 2.
	pub const EASY: u16 = 0x0001;
	/// Present on skill 3.
	pub const NORMAL: u16 = 0x0002;
	/// Present on skills 4 and 5.
	pub const HARD: u16 = 0x0004;
	/// A monster waits until it sees a player.
	pub const AMBUSH: u16 = 0x0008;
	/// Present in multiplayer only.
	pub const NOT_SINGLE: u16 = 0x0010;
}

pub mod linedefs {
	use super::*;

	#[derive(Debug, PartialEq)]
	pub struct LinedefsLump {
		pub linedefs: Vec<Linedef>,
	}

	impl Lump for LinedefsLump {
		fn parse(data: &[u8]) -> Result<Self> {
			let mut parser = LumpParser::new(data);
			let mut linedefs = Vec::with_capacity(data.len() / Linedef::SIZE);

			while parser.has_data_left() {
				linedefs.push(Linedef {
					vertex_1: parser.read_u16()?,
					vertex_2: parser.read_u16()?,
					flags: parser.read_u16()?,
					special: parser.read_u16()?,
					tag: parser.read_u16()?,
					front_sidedef: parser.read_u16()?,
					back_sidedef: parser.read_u16()?,
				});
			}

			Ok(Self { linedefs })
		}
	}

	#[derive(Debug, PartialEq)]
	pub struct Linedef {
		pub vertex_1: u16,
		pub vertex_2: u16,
		pub flags: u16,
		pub special: u16,
		pub tag: u16,
		pub front_sidedef: u16,
		pub back_sidedef: u16,
	}

	impl Linedef {
		pub const SIZE: usize = 14;
	}

	/// The sidedef number that means "no sidedef".
	pub const NO_SIDEDEF: u16 = 0xFFFF;

	/// Blocks players and monsters.
	pub const BLOCKING: u16 = 0x0001;
	/// Blocks monsters.
	pub const BLOCK_MONSTERS: u16 = 0x0002;
	/// Has a back side.
	pub const TWO_SIDED: u16 = 0x0004;
	/// Upper texture is unpegged.
	pub const DONT_PEG_TOP: u16 = 0x0008;
	/// Lower texture is unpegged.
	pub const DONT_PEG_BOTTOM: u16 = 0x0010;
	/// Drawn as one-sided on the automap.
	pub const SECRET: u16 = 0x0020;
	/// Blocks sound from traveling through it (after one more line).
	pub const SOUND_BLOCK: u16 = 0x0040;
	/// Never shown on the automap.
	pub const DONT_DRAW: u16 = 0x0080;
	/// Always shown on the automap.
	pub const MAPPED: u16 = 0x0100;
}

pub mod sidedefs {
	use super::*;

	#[derive(Debug, PartialEq)]
	pub struct SidedefsLump {
		pub sidedefs: Vec<Sidedef>,
	}

	impl Lump for SidedefsLump {
		fn parse(data: &[u8]) -> Result<Self> {
			let mut parser = LumpParser::new(data);
			let mut sidedefs = Vec::with_capacity(data.len() / Sidedef::SIZE);

			while parser.has_data_left() {
				sidedefs.push(Sidedef {
					x_offset: parser.read_i16()?,
					y_offset: parser.read_i16()?,
					upper_tex: parser.read_string()?,
					mid_tex: parser.read_string()?,
					lower_tex: parser.read_string()?,
					sector: parser.read_u16()?,
				});
			}

			Ok(Self { sidedefs })
		}
	}

	#[derive(Debug, PartialEq)]
	pub struct Sidedef {
		pub x_offset: i16,
		pub y_offset: i16,
		pub upper_tex: WadString,
		pub mid_tex: WadString,
		pub lower_tex: WadString,
		pub sector: u16,
	}

	impl Sidedef {
		pub const SIZE: usize = 30;
	}
}

pub mod vertexes {
	use super::*;

	#[derive(Debug, PartialEq)]
	pub struct VertexesLump {
		pub vertexes: Vec<Vertex>,
	}

	impl Lump for VertexesLump {
		fn parse(data: &[u8]) -> Result<Self> {
			let mut parser = LumpParser::new(data);
			let mut vertexes = Vec::with_capacity(data.len() / Vertex::SIZE);

			while parser.has_data_left() {
				let x = parser.read_i16()?;
				let y = parser.read_i16()?;

				vertexes.push(Vertex { x, y });
			}

			Ok(Self { vertexes })
		}
	}

	#[derive(Debug, PartialEq)]
	pub struct Vertex {
		pub x: i16,
		pub y: i16,
	}

	impl Vertex {
		pub const SIZE: usize = 4;
	}
}

pub mod sectors {
	use super::*;

	#[derive(Debug, PartialEq)]
	pub struct SectorsLump {
		pub sectors: Vec<Sector>,
	}

	impl Lump for SectorsLump {
		fn parse(data: &[u8]) -> Result<Self> {
			let mut parser = LumpParser::new(data);
			let mut sectors = Vec::with_capacity(data.len() / Sector::SIZE);

			while parser.has_data_left() {
				sectors.push(Sector {
					floor_height: parser.read_i16()?,
					ceiling_height: parser.read_i16()?,
					floor_flat: parser.read_string()?,
					ceiling_flat: parser.read_string()?,
					light_level: parser.read_i16()?,
					special: parser.read_u16()?,
					tag: parser.read_u16()?,
				});
			}

			Ok(Self { sectors })
		}
	}

	#[derive(Debug, PartialEq)]
	pub struct Sector {
		pub floor_height: i16,
		pub ceiling_height: i16,
		pub floor_flat: WadString,
		pub ceiling_flat: WadString,
		pub light_level: i16,
		pub special: u16,
		pub tag: u16,
	}

	impl Sector {
		pub const SIZE: usize = 26;
	}
}
