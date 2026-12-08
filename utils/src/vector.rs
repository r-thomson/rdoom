use glam::{DVec2, Vec2};
use std::fmt::Debug;
use std::iter::Sum;
use std::ops::{Add, Div, Mul, Neg, Sub};

pub use num_traits::Float;

/// A generic two-dimensional vector type. Use this trait to write code that is
/// generic over `Vec2` and `DVec2`.
///
/// ```
/// # use glam::{DVec2, Vec2};
/// # use utils::vector::Vector2;
/// fn midpoint<V: Vector2>(a: V, b: V) -> V {
///     a.lerp(b, V::Scalar::from(0.5))
/// }
///
/// assert_eq!(midpoint(Vec2::ZERO, Vec2::new(2.0, 4.0)), Vec2::new(1.0, 2.0));
/// assert_eq!(midpoint(DVec2::ZERO, DVec2::new(2.0, 4.0)), DVec2::new(1.0, 2.0));
/// ```
pub trait Vector2:
	Copy
	+ Debug
	+ PartialEq
	+ Add<Output = Self>
	+ Sub<Output = Self>
	+ Neg<Output = Self>
	+ Add<Self::Scalar, Output = Self>
	+ Sub<Self::Scalar, Output = Self>
	+ Mul<Self::Scalar, Output = Self>
	+ Div<Self::Scalar, Output = Self>
{
	type Scalar: Float + From<f32> + Sum + Debug;

	const ZERO: Self;
	const X: Self;
	const Y: Self;

	fn new(x: Self::Scalar, y: Self::Scalar) -> Self;
	fn x(self) -> Self::Scalar;
	fn y(self) -> Self::Scalar;

	fn dot(self, rhs: Self) -> Self::Scalar;
	fn min(self, rhs: Self) -> Self;
	fn max(self, rhs: Self) -> Self;
	fn length(self) -> Self::Scalar;
	fn distance(self, rhs: Self) -> Self::Scalar;
	fn normalize(self) -> Self;
	fn lerp(self, rhs: Self, s: Self::Scalar) -> Self;
	fn perp(self) -> Self;
	fn perp_dot(self, rhs: Self) -> Self::Scalar;
}

macro_rules! impl_vector2 {
	($vec:ty, $scalar:ty) => {
		impl Vector2 for $vec {
			type Scalar = $scalar;

			const ZERO: Self = <$vec>::ZERO;
			const X: Self = <$vec>::X;
			const Y: Self = <$vec>::Y;

			fn new(x: $scalar, y: $scalar) -> Self {
				<$vec>::new(x, y)
			}
			fn x(self) -> $scalar {
				self.x
			}
			fn y(self) -> $scalar {
				self.y
			}

			fn dot(self, rhs: Self) -> $scalar {
				<$vec>::dot(self, rhs)
			}
			fn min(self, rhs: Self) -> Self {
				<$vec>::min(self, rhs)
			}
			fn max(self, rhs: Self) -> Self {
				<$vec>::max(self, rhs)
			}
			fn length(self) -> $scalar {
				<$vec>::length(self)
			}
			fn distance(self, rhs: Self) -> $scalar {
				<$vec>::distance(self, rhs)
			}
			fn normalize(self) -> Self {
				<$vec>::normalize(self)
			}
			fn lerp(self, rhs: Self, s: $scalar) -> Self {
				<$vec>::lerp(self, rhs, s)
			}
			fn perp(self) -> Self {
				<$vec>::perp(self)
			}
			fn perp_dot(self, rhs: Self) -> $scalar {
				<$vec>::perp_dot(self, rhs)
			}
		}
	};
}

impl_vector2!(Vec2, f32);
impl_vector2!(DVec2, f64);
