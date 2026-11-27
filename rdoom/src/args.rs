use std::path::PathBuf;

#[derive(Debug, PartialEq)]
pub struct Args {
	/// The IWAD to play, from `--iwad`.
	pub iwad: PathBuf,
	/// The map to start on, from `--map`, as given.
	pub map: String,
}

impl Args {
	pub fn from_env() -> Result<Self, lexopt::Error> {
		Self::parse(lexopt::Parser::from_env())
	}

	fn parse(mut parser: lexopt::Parser) -> Result<Self, lexopt::Error> {
		use lexopt::prelude::*;

		let mut iwad = None;
		let mut map = None;

		while let Some(arg) = parser.next()? {
			match arg {
				Long("iwad") => iwad = Some(PathBuf::from(parser.value()?)),
				Long("map") => map = Some(parser.value()?.string()?),
				_ => return Err(arg.unexpected()),
			}
		}

		Ok(Args { iwad: iwad.ok_or("--iwad is required")?, map: map.ok_or("--map is required")? })
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn parse(args: &[&str]) -> Result<Args, lexopt::Error> {
		Args::parse(lexopt::Parser::from_args(args))
	}

	#[test]
	fn reads_iwad_and_map() {
		let args = parse(&["--iwad", "wads/doom.wad", "--map=e2m3"]).unwrap();
		assert_eq!(args, Args { iwad: "wads/doom.wad".into(), map: "e2m3".to_string() });
	}

	#[test]
	fn requires_iwad_and_map() {
		parse(&[]).unwrap_err();
		parse(&["--map", "E1M1"]).unwrap_err();
		parse(&["--iwad", "doom.wad"]).unwrap_err();
	}

	#[test]
	fn rejects_unknown_flag() {
		parse(&["--iwad", "doom.wad", "--map", "E1M1", "--warp", "1"]).unwrap_err();
	}
}
