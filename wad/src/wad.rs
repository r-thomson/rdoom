use crate::lumps::{LinedefsLump, SectorsLump, SidedefsLump, ThingsLump, VertexesLump};
use crate::map_data::MAP_LUMP_NAMES;
use crate::{Lump, MapData, ParseError, WadString};
use std::io;
use std::io::SeekFrom;
use std::io::prelude::*;
use thiserror::Error;

/// Where's All the Data?
#[derive(Debug)]
pub struct Wad {
	pub header: WadHeader,
	pub directory: Vec<WadDirectoryEntry>,
}

impl Wad {
	pub fn new<T: Read + Seek>(reader: &mut T) -> Result<Self, WadError> {
		let mut header_buf = [0; WadHeader::SIZE];
		reader
			.seek(SeekFrom::Start(0))
			.and_then(|_| reader.read_exact(&mut header_buf))
			.map_err(WadError::IoError)?;

		let header = WadHeader::from_bytes(header_buf)?;

		let mut directory_buf = vec![0; header.num_lumps as usize * WadDirectoryEntry::SIZE];
		reader
			.seek(SeekFrom::Start(header.directory_offset_bytes as u64))
			.and_then(|_| reader.read_exact(&mut directory_buf))
			.map_err(WadError::IoError)?;

		let directory: Vec<WadDirectoryEntry> = directory_buf
			.chunks(WadDirectoryEntry::SIZE)
			.map(|chunk| chunk.try_into().unwrap())
			.map(WadDirectoryEntry::from_bytes)
			.collect::<Result<_, _>>()?;

		Ok(Wad { header, directory })
	}

	/// Returns the last lump called `name`.
	pub fn find_lump(&self, name: WadString) -> Option<&WadDirectoryEntry> {
		self.find_lump_index(name).map(|index| &self.directory[index])
	}

	/// Returns the index of the last lump called `name`.
	pub fn find_lump_index(&self, name: WadString) -> Option<usize> {
		self.directory.iter().rposition(|entry| entry.lump_name == name)
	}

	/// Returns the lumps that follow the last map marker lump called `name`.
	fn map_lumps(&self, name: WadString) -> Option<&[WadDirectoryEntry]> {
		let marker_index = self.find_lump_index(name)?;
		let lumps = &self.directory[(marker_index + 1)..];
		// Slice all the following lumps with a map lump name
		lumps.split(|entry| !MAP_LUMP_NAMES.iter().any(|&lump| entry.lump_name == lump)).next()
	}

	/// Reads and parses all relevant lumps for the given map.
	pub fn read_map<T: Read + Seek>(
		&self,
		reader: &mut T,
		name: WadString,
	) -> Result<MapData, MapError> {
		let lumps = self.map_lumps(name).ok_or(MapError::NotFound)?;
		let buf = &mut Vec::new();

		Ok(MapData {
			things: read_map_lump::<ThingsLump, _>("THINGS", lumps, reader, buf)?.things,
			linedefs: read_map_lump::<LinedefsLump, _>("LINEDEFS", lumps, reader, buf)?.linedefs,
			sidedefs: read_map_lump::<SidedefsLump, _>("SIDEDEFS", lumps, reader, buf)?.sidedefs,
			vertexes: read_map_lump::<VertexesLump, _>("VERTEXES", lumps, reader, buf)?.vertexes,
			sectors: read_map_lump::<SectorsLump, _>("SECTORS", lumps, reader, buf)?.sectors,
		})
	}
}

fn read_map_lump<L: Lump, T: Read + Seek>(
	name: &'static str,
	lumps: &[WadDirectoryEntry],
	reader: &mut T,
	buf: &mut Vec<u8>,
) -> Result<L, MapError> {
	let Some(entry) = lumps.iter().find(|entry| entry.lump_name == name) else {
		return Err(MapError::MissingLump(name));
	};

	buf.resize(entry.size_bytes as usize, 0);
	entry.read_lump(reader, buf).map_err(MapError::IoError)?;
	L::parse(buf).map_err(|error| MapError::ParseError { lump: name, error })
}

#[derive(Debug)]
pub struct WadHeader {
	pub iwad_or_pwad: WadType,
	pub num_lumps: i32,
	pub directory_offset_bytes: i32,
}

impl WadHeader {
	pub const SIZE: usize = 12;

	fn from_bytes(data: [u8; 12]) -> Result<Self, WadError> {
		Ok(WadHeader {
			iwad_or_pwad: WadType::new(data[0..4].try_into().unwrap())?,
			num_lumps: i32::from_le_bytes(data[4..8].try_into().unwrap()),
			directory_offset_bytes: i32::from_le_bytes(data[8..12].try_into().unwrap()),
		})
	}
}

#[derive(Debug, Eq, PartialEq)]
pub enum WadType {
	IWAD,
	PWAD,
}

impl WadType {
	pub const SIZE: usize = 4;

	pub fn new(from_bytes: [u8; Self::SIZE]) -> Result<Self, WadError> {
		match &from_bytes {
			b"IWAD" => Ok(Self::IWAD),
			b"PWAD" => Ok(Self::PWAD),
			_ => Err(WadError::NotWadFile),
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WadDirectoryEntry {
	pub offset_bytes: i32,
	pub size_bytes: i32,
	pub lump_name: WadString,
}

impl WadDirectoryEntry {
	pub const SIZE: usize = 16;

	pub fn from_bytes(data: [u8; Self::SIZE]) -> Result<Self, WadError> {
		Ok(WadDirectoryEntry {
			offset_bytes: i32::from_le_bytes(data[0..4].try_into().unwrap()),
			size_bytes: i32::from_le_bytes(data[4..8].try_into().unwrap()),
			lump_name: WadString::from_bytes(data[8..16].try_into().unwrap())
				.map_err(|_| WadError::InvalidString)?,
		})
	}

	pub fn is_virtual(&self) -> bool {
		self.size_bytes == 0
	}

	pub fn read_lump<T: Read + Seek>(&self, reader: &mut T, buf: &mut [u8]) -> std::io::Result<()> {
		assert!(buf.len() == self.size_bytes as usize);

		reader.seek(SeekFrom::Start(self.offset_bytes as u64))?;
		reader.read_exact(buf)
	}
}

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum WadError {
	#[error("must start with either 'IWAD' or 'PWAD'")]
	NotWadFile,
	#[error("invalid WAD string")]
	InvalidString,
	#[error("I/O error: {0}")]
	IoError(io::Error),
}

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum MapError {
	#[error("map not found")]
	NotFound,
	#[error("map has no {0} lump")]
	MissingLump(&'static str),
	#[error("invalid {lump} lump: {error}")]
	ParseError { lump: &'static str, error: ParseError },
	#[error("I/O error: {0}")]
	IoError(io::Error),
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::wad_string;

	#[test]
	fn wad_header_from_bytes() {
		let mut bytes = [0u8; 12];
		bytes[0..4].clone_from_slice(b"PWAD");
		bytes[4..8].clone_from_slice(&42i32.to_le_bytes()[..]);
		bytes[8..12].clone_from_slice(&1024i32.to_le_bytes()[..]);

		let header = WadHeader::from_bytes(bytes).unwrap();

		assert_eq!(header.iwad_or_pwad, WadType::PWAD);
		assert_eq!(header.num_lumps, 42);
		assert_eq!(header.directory_offset_bytes, 1024);
	}

	#[test]
	fn wad_directory_entry_from_bytes() {
		let mut bytes = [0u8; 16];
		bytes[0..4].clone_from_slice(&42i32.to_le_bytes()[..]);
		bytes[4..8].clone_from_slice(&1024i32.to_le_bytes()[..]);
		bytes[8..16].clone_from_slice(b"COLORMAP");

		let dir_entry = WadDirectoryEntry::from_bytes(bytes).unwrap();

		assert_eq!(dir_entry.offset_bytes, 42);
		assert_eq!(dir_entry.size_bytes, 1024);
		assert_eq!(dir_entry.lump_name, WadString::from_bytes(*b"COLORMAP").unwrap());
	}

	#[test]
	fn wad_type_from_bytes_returns_correct_variant() {
		let result = WadType::new(*b"IWAD");
		assert_eq!(result.unwrap(), WadType::IWAD);

		let result = WadType::new(*b"PWAD");
		assert_eq!(result.unwrap(), WadType::PWAD);

		let result = WadType::new(*b"ZWAD");
		result.unwrap_err(); // Panic on Ok
	}

	#[test]
	fn wad_dir_entry_is_virtual() {
		let nonvirtual_entry = WadDirectoryEntry {
			offset_bytes: 12,
			size_bytes: 10_752,
			lump_name: WadString::from_bytes(*b"PLAYPAL\0").unwrap(),
		};
		assert!(!nonvirtual_entry.is_virtual());

		let virtual_entry = WadDirectoryEntry {
			offset_bytes: 0,
			size_bytes: 0,
			lump_name: WadString::from_bytes(*b"S_START\0").unwrap(),
		};
		assert!(virtual_entry.is_virtual());
	}

	fn wad_with_entries(names: &[&str]) -> Wad {
		let header = WadHeader {
			iwad_or_pwad: WadType::PWAD,
			num_lumps: names.len().try_into().unwrap(),
			directory_offset_bytes: 0,
		};
		let entry = |name: &&str| WadDirectoryEntry {
			offset_bytes: 0,
			size_bytes: 0,
			lump_name: name.parse().unwrap(),
		};
		Wad { header, directory: names.iter().map(entry).collect() }
	}

	#[test]
	fn find_lump_index() {
		let wad = wad_with_entries(&["PLAYPAL", "COLORMAP", "PLAYPAL"]);

		assert_eq!(wad.find_lump_index(wad_string!("COLORMAP")), Some(1));
		assert_eq!(wad.find_lump_index(wad_string!("PLAYPAL")), Some(2));
		assert_eq!(wad.find_lump_index(wad_string!("ENDOOM")), None);
	}

	#[test]
	fn find_lump() {
		let wad = wad_with_entries(&["PLAYPAL", "COLORMAP", "PLAYPAL"]);

		let entry = wad.find_lump(wad_string!("PLAYPAL")).unwrap();
		assert!(std::ptr::eq(entry, &wad.directory[2]));
		assert_eq!(wad.find_lump(wad_string!("ENDOOM")), None);
	}

	#[test]
	fn map_lumps() {
		let wad = wad_with_entries(&["E1M1", "THINGS", "LINEDEFS", "E1M2", "THINGS", "PLAYPAL"]);

		assert_eq!(wad.map_lumps(wad_string!("E1M1")), Some(&wad.directory[1..3]));
		assert_eq!(wad.map_lumps(wad_string!("E1M2")), Some(&wad.directory[4..5]));
		assert_eq!(wad.map_lumps(wad_string!("E1M3")), None);
	}

	#[test]
	fn read_map() {
		let wad = wad_with_entries(&[&["E1M1"][..], &MAP_LUMP_NAMES[..]].concat());
		// The lumps are empty, so nothing is actually read from `reader`
		wad.read_map(&mut io::Cursor::new([]), wad_string!("E1M1")).unwrap();
	}
}
