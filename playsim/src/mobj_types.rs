#[derive(Debug, Clone, PartialEq)]
pub struct MobjDef {
	pub doomed_num: Option<u16>,

	pub radius: f32,
	pub height: f32,
	pub mass: f32,
	pub is_solid: bool,
}

impl MobjDef {
	pub const DEFAULT: MobjDef =
		MobjDef { doomed_num: None, radius: 20.0, height: 16.0, mass: 100.0, is_solid: false };
}

macro_rules! mobj_types {
	($($(#[$attr:meta])* $kind:ident => $info:expr),* $(,)?) => {
		/// A type of mobj, such as the player or an imp.
		#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
		pub enum MobjType {
			$($(#[$attr])* $kind,)*
		}

		impl MobjType {
			/// Every type, in declaration order.
			pub const ALL: [MobjType; [$(stringify!($kind)),*].len()] = [$(MobjType::$kind),*];

			/// Returns the type's attributes.
			pub fn info(self) -> &'static MobjDef {
				static INFO: [MobjDef; MobjType::ALL.len()] = [$($info),*];
				&INFO[self as usize]
			}
		}
	};
}

mobj_types! {
	Unknown => UNKNOWN,
	Player => PLAYER,
}

impl MobjType {
	pub fn from_doomed_num(num: u16) -> Option<MobjType> {
		MobjType::ALL.into_iter().find(|kind| kind.info().doomed_num == Some(num))
	}
}

/// Fallback type for a `Thing` with an unknown `doomed_num`.
const UNKNOWN: MobjDef = MobjDef { ..MobjDef::DEFAULT };

pub(super) const PLAYER: MobjDef =
	MobjDef { radius: 16.0, height: 56.0, is_solid: true, ..MobjDef::DEFAULT };

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::HashSet;

	#[test]
	fn info_is_looked_up_by_type() {
		assert_eq!(MobjType::Player.info(), &PLAYER);
		assert_eq!(MobjType::Unknown.info(), &UNKNOWN);
	}

	#[test]
	fn doomed_nums_are_unique() {
		let mut seen = HashSet::new();
		for kind in MobjType::ALL {
			if let Some(num) = kind.info().doomed_num {
				assert!(seen.insert(num), "{kind:?} reuses doomednum {num}");
			}
		}
	}
}
