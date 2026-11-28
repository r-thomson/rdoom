use glam::Vec2;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::fmt;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// An angle in radians. Always normalized to (−π, π].
///
/// 0 faces east and angles increase counterclockwise, so north is
/// `Angle::QUARTER_TURN`.
///
/// ```
/// # use utils::angle::Angle;
/// let angle = Angle::from_degrees(270.0);
/// assert_eq!(angle, Angle::from_degrees(-90.0));
/// assert!((angle.degrees() + 90.0).abs() < 1e-4);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
pub struct Angle(f32);

impl Angle {
	pub const ZERO: Angle = Angle(0.0);
	pub const QUARTER_TURN: Angle = Angle(FRAC_PI_2);
	pub const HALF_TURN: Angle = Angle(PI);

	/// Creates an angle from `radians`, wrapped into (−π, π].
	///
	/// Panics if `radians` is NaN or infinite.
	#[track_caller]
	pub fn from_radians(radians: f32) -> Self {
		assert!(radians.is_finite(), "angle must be finite, not {radians}");

		Angle(wrap_angle(radians))
	}

	/// Creates an angle from `degrees`, wrapped into (−180, 180].
	///
	/// Panics if `degrees` is NaN or infinite.
	#[track_caller]
	pub fn from_degrees(degrees: f32) -> Self {
		assert!(degrees.is_finite(), "angle must be finite, not {degrees}");

		// Wrapping before converting reduces error
		let degrees = 180.0 - (180.0 - degrees).rem_euclid(360.0);
		Angle(degrees.to_radians())
	}

	/// Creates the angle of `dir`, or `None` if `dir` is zero.
	///
	/// Panics if either of `dir`'s components is NaN.
	#[track_caller]
	pub fn from_vec2(dir: Vec2) -> Option<Self> {
		if dir == Vec2::ZERO {
			return None;
		}
		Some(Angle::from_radians(dir.to_angle()))
	}

	pub fn radians(self) -> f32 {
		self.0
	}

	pub fn degrees(self) -> f32 {
		self.0.to_degrees()
	}

	pub fn sin_cos(self) -> (f32, f32) {
		self.0.sin_cos()
	}

	/// Returns the unit vector pointing in this direction.
	pub fn to_vec2(self) -> Vec2 {
		Vec2::from_angle(self.0)
	}

	/// Clamps to the arc running counterclockwise from `lo` to `hi` (in radians).
	///
	/// The arc is `hi - lo` radians long, and neither end needs to be in within
	/// (−π, π]. An angle outside it moves to whichever end is nearer.
	///
	/// Panics if `lo` > `hi`, or if `lo` or `hi` is NaN or infinite.
	#[track_caller]
	pub fn clamp(self, lo: f32, hi: f32) -> Self {
		assert!(lo.is_finite() && hi.is_finite(), "arc must be finite, not {lo} to {hi}");
		assert!(lo <= hi, "lo must not be greater than hi, but {lo} > {hi}");

		let sweep = hi - lo;
		let lo = wrap_angle(lo);
		let hi = wrap_angle(hi);

		// Arc from `lo` to this angle, in [0, 2π]
		let offset = (self.radians() - lo).rem_euclid(TAU);

		let in_arc = offset <= sweep;
		let to_hi = offset - sweep;
		let to_lo = TAU - offset;

		if in_arc {
			self
		} else if to_hi < to_lo {
			Angle(hi)
		} else {
			Angle(lo)
		}
	}
}

/// Wraps `radians` into (−π, π]. Assumes input is finite.
fn wrap_angle(radians: f32) -> f32 {
	// Only wrap if necessary to avoid rounding
	if radians > -PI && radians <= PI {
		return radians;
	}
	PI - (PI - radians).rem_euclid(TAU)
}

impl Add for Angle {
	type Output = Angle;

	fn add(self, other: Angle) -> Angle {
		Angle(wrap_angle(self.0 + other.0))
	}
}

impl Sub for Angle {
	type Output = Angle;

	fn sub(self, other: Angle) -> Angle {
		Angle(wrap_angle(self.0 - other.0))
	}
}

impl Neg for Angle {
	type Output = Angle;

	fn neg(self) -> Angle {
		Angle(wrap_angle(-self.0))
	}
}

impl AddAssign for Angle {
	fn add_assign(&mut self, other: Angle) {
		*self = *self + other;
	}
}

impl SubAssign for Angle {
	fn sub_assign(&mut self, other: Angle) {
		*self = *self - other;
	}
}

impl fmt::Display for Angle {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}°", self.degrees())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn assert_approx_eq(left: f32, right: f32) {
		assert!((left - right).abs() < 5e-5, "{left} != {right}");
	}

	#[test]
	fn from_radians() {
		assert_eq!(Angle::from_radians(0.0), Angle::ZERO);
		assert_eq!(Angle::from_radians(FRAC_PI_2), Angle::QUARTER_TURN);
		assert_eq!(Angle::from_radians(PI), Angle::HALF_TURN);
		assert_eq!(Angle::from_radians(-FRAC_PI_2), -Angle::QUARTER_TURN);
	}

	#[test]
	#[should_panic(expected = "angle must be finite")]
	fn nan_radians_panics() {
		Angle::from_radians(f32::NAN);
	}

	#[test]
	fn from_degrees() {
		assert_eq!(Angle::from_degrees(0.0), Angle::ZERO);
		assert_eq!(Angle::from_degrees(90.0), Angle::QUARTER_TURN);
		assert_eq!(Angle::from_degrees(180.0), Angle::HALF_TURN);
		assert_eq!(Angle::from_degrees(-90.), -Angle::QUARTER_TURN);
	}

	#[test]
	#[should_panic(expected = "angle must be finite")]
	fn nan_degrees_panics() {
		Angle::from_degrees(f32::NAN);
	}

	#[test]
	fn initialization_wraps() {
		assert_approx_eq(Angle::from_radians(TAU).radians(), 0.0);
		assert_approx_eq(Angle::from_radians(-PI).radians(), PI);
		assert_approx_eq(Angle::from_radians(FRAC_PI_2 * 3.0).radians(), -FRAC_PI_2);
		assert_approx_eq(Angle::from_radians(FRAC_PI_2 * -3.0).radians(), FRAC_PI_2);
		assert_approx_eq(Angle::from_radians(5.0 * TAU + 1.0).radians(), 1.0);

		assert_approx_eq(Angle::from_degrees(360.0).degrees(), 0.0);
		assert_approx_eq(Angle::from_degrees(-180.0).degrees(), 180.0);
		assert_approx_eq(Angle::from_degrees(270.0).degrees(), -90.0);
		assert_approx_eq(Angle::from_degrees(-270.0).degrees(), 90.0);
		assert_approx_eq(Angle::from_degrees(450.0).degrees(), 90.0);
	}

	#[test]
	fn arithmetic_wraps() {
		let angle = Angle::from_degrees(170.0) + Angle::from_degrees(20.0);
		assert_approx_eq(angle.degrees(), -170.0);

		let angle = Angle::from_degrees(-170.0) - Angle::from_degrees(20.0);
		assert_approx_eq(angle.degrees(), 170.0);

		assert_eq!(-Angle::HALF_TURN, Angle::HALF_TURN);
	}

	#[test]
	fn converts_to_and_from_vectors() {
		let north = Angle::QUARTER_TURN.to_vec2();
		assert_approx_eq(north.x, 0.0);
		assert_approx_eq(north.y, 1.0);
		assert_approx_eq(Angle::from_vec2(Vec2::new(-1.0, 0.0)).unwrap().radians(), PI);
		assert_approx_eq(Angle::from_vec2(Vec2::new(0.0, -5.0)).unwrap().radians(), -FRAC_PI_2);
	}

	#[test]
	fn zero_vector_has_no_angle() {
		assert_eq!(Angle::from_vec2(Vec2::ZERO), None);
		assert_eq!(Angle::from_vec2(Vec2::new(-0.0, 0.0)), None);
		assert_eq!(Angle::from_vec2(Vec2::new(-0.0, -0.0)), None);
	}

	#[test]
	#[should_panic(expected = "angle must be finite")]
	fn nan_vector_panics() {
		Angle::from_vec2(Vec2::new(1.0, f32::NAN));
	}

	fn clamp_degrees(degrees: f32, lo: f32, hi: f32) -> f32 {
		Angle::from_degrees(degrees).clamp(lo.to_radians(), hi.to_radians()).degrees()
	}

	#[test]
	fn clamp_within_arc() {
		assert_approx_eq(clamp_degrees(0.0, -89.0, 89.0), 0.0);
		assert_approx_eq(clamp_degrees(89.0, -89.0, 89.0), 89.0);
		assert_approx_eq(clamp_degrees(-89.0, -89.0, 89.0), -89.0);
	}

	#[test]
	fn clamp_within_half_turn() {
		assert_approx_eq(clamp_degrees(90.0, -89.0, 89.0), 89.0);
		assert_approx_eq(clamp_degrees(170.0, -89.0, 89.0), 89.0);
		assert_approx_eq(clamp_degrees(-120.0, -89.0, 89.0), -89.0);
		assert_approx_eq(clamp_degrees(-170.0, -89.0, 89.0), -89.0);
	}

	#[test]
	fn clamp_across_half_turn() {
		assert_approx_eq(clamp_degrees(180.0, 170.0, 190.0), 180.0);
		assert_approx_eq(clamp_degrees(-175.0, 170.0, 190.0), -175.0);
		assert_approx_eq(clamp_degrees(160.0, 170.0, 190.0), 170.0);
		assert_approx_eq(clamp_degrees(-160.0, 170.0, 190.0), -170.0);
	}

	#[test]
	fn clamp_beyond_full_turn() {
		assert_approx_eq(clamp_degrees(160.0, 530.0, 550.0), 170.0);
		assert_approx_eq(clamp_degrees(180.0, -190.0, -170.0), 180.0);
	}

	#[test]
	fn clamp_to_full_circle() {
		assert_approx_eq(clamp_degrees(123.0, 0.0, 360.0), 123.0);
		assert_approx_eq(clamp_degrees(-45.0, -500.0, 500.0), -45.0);
	}

	#[test]
	fn clamp_to_zero_arc() {
		assert_approx_eq(clamp_degrees(-45.0, 30.0, 30.0), 30.0);
	}

	#[test]
	#[should_panic(expected = "lo must not be greater than hi")]
	fn clamp_to_backward_arc_panics() {
		Angle::ZERO.clamp(1.0, -1.0);
	}

	#[test]
	#[should_panic(expected = "arc must be finite")]
	fn clamp_to_nan_arc_panics() {
		Angle::ZERO.clamp(f32::NAN, 1.0);
	}
}
