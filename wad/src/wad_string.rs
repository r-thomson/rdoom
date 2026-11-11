use std::any::type_name;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;
use thiserror::Error;

/// The string format used for the name of lumps. It is an 8-byte-long ASCII
/// string, right-padded with null bytes.
///
/// ```
/// # use wad::WadString;
/// let wad_str = WadString::from_bytes(*b"PLAYPAL\0").unwrap();
/// assert_eq!(wad_str.to_string(), "PLAYPAL");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct WadString {
	bytes: [u8; 8],
}

impl WadString {
	pub fn from_bytes(bytes: [u8; 8]) -> Result<Self, WadStringError> {
		if bytes.iter().any(|byte| !byte.is_ascii()) {
			return Err(WadStringError::NonAsciiChars);
		}

		Ok(Self { bytes })
	}

	/// The bytes up to (but not including) the first null terminator.
	fn trimmed_bytes(&self) -> &[u8] {
		let len = self.bytes.iter().position(|&byte| byte == 0).unwrap_or(self.bytes.len());
		&self.bytes[..len]
	}
}

impl FromStr for WadString {
	type Err = WadStringError;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		// This is safe because we will check that each character is ASCII
		let s = s.as_bytes();

		if s.len() > 8 {
			return Err(WadStringError::TooLong);
		}
		if s.iter().any(|byte| !byte.is_ascii()) {
			return Err(WadStringError::NonAsciiChars);
		}

		let mut bytes = [0u8; 8];
		bytes[..s.len()].clone_from_slice(s);

		Ok(Self { bytes })
	}
}

impl fmt::Display for WadString {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		self.bytes
			.iter()
			.map_while(|byte| match byte {
				0 => None, // end of string
				1..=127 => Some(*byte as char),
				_ => panic!("Invalid (non-ASCII) character in {}", type_name::<Self>()),
			})
			.collect::<String>()
			.fmt(f)
	}
}

impl PartialEq for WadString {
	fn eq(&self, other: &Self) -> bool {
		self.trimmed_bytes() == other.trimmed_bytes()
	}
}

impl Eq for WadString {}

impl Hash for WadString {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.trimmed_bytes().hash(state);
	}
}

impl PartialEq<&str> for WadString {
	fn eq(&self, other: &&str) -> bool {
		self.trimmed_bytes() == other.as_bytes()
	}
}

#[non_exhaustive]
#[derive(Debug, Error, PartialEq)]
pub enum WadStringError {
	#[error("non-ASCII character in string")]
	NonAsciiChars,
	#[error("string is longer than 8 characters")]
	TooLong,
}

/// Shortcut for initializing a `WadString` from a string literal.
///
/// ```
/// # use wad::wad_string;
/// let wad_str = wad_string!("COLORMAP");
/// assert_eq!(wad_str.to_string(), "COLORMAP");
/// ```
#[macro_export]
macro_rules! wad_string {
	($lit:literal) => {{ <$crate::WadString as ::core::str::FromStr>::from_str($lit).unwrap() }};
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::hash::{BuildHasher, RandomState};

	#[test]
	fn from_bytes_returns_ok() {
		WadString::from_bytes(*b"MYSTRING").unwrap();
	}

	#[test]
	fn from_bytes_returns_err_on_invalid_ascii() {
		WadString::from_bytes(*b"INVALID\x80").unwrap_err();
	}

	#[test]
	fn from_str_returns_ok() {
		WadString::from_str("MYSTRING").unwrap();
	}

	#[test]
	fn from_str_returns_err_on_long_str() {
		WadString::from_str("TOODAMNLONG").unwrap_err();
	}

	#[test]
	fn from_str_returns_err_on_invalid_ascii() {
		WadString::from_str("INVALID§").unwrap_err();
	}

	#[test]
	fn eq_ignores_bytes_after_null() {
		let a = WadString::from_bytes(*b"AB\0\0\0\0\0\0").unwrap();
		let b = WadString::from_bytes(*b"AB\0\0\0\0\0Z").unwrap();
		assert_eq!(a, b);
		assert_eq!(a, "AB");
	}

	#[test]
	fn hash_ignores_bytes_after_null() {
		let a = WadString::from_bytes(*b"AB\0\0\0\0\0\0").unwrap();
		let b = WadString::from_bytes(*b"AB\0\0\0\0\0Z").unwrap();
		let state = RandomState::new();
		assert_eq!(state.hash_one(a), state.hash_one(b));
	}

	#[test]
	fn display() {
		let wad_str = WadString::from_bytes(*b"COLORMAP").unwrap();
		assert_eq!(format!("{}", wad_str), "COLORMAP");

		let wad_str = WadString::from_bytes(*b"DEMO1\0\0\0").unwrap();
		assert_eq!(format!("{}", wad_str), "DEMO1");
	}
}
