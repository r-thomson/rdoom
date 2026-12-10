use glam::Vec3;

/// An infinite plane in 3D space. Its front is the side its normal points to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
	/// The unit vector pointing to the plane's front.
	normal: Vec3,
	/// The signed distance of the plane from the origin, along its normal.
	offset: f32,
}

impl Plane {
	/// Returns the plane facing `normal`, `offset` from the origin along it.
	///
	/// `normal` must be a unit vector.
	#[track_caller]
	pub fn new(normal: Vec3, offset: f32) -> Self {
		debug_assert!(normal.is_normalized(), "normal must be a unit vector, not {normal}");
		Plane { normal, offset }
	}

	/// Returns the unit vector pointing to the plane's front.
	pub fn normal(self) -> Vec3 {
		self.normal
	}

	/// Returns the signed distance of the plane from the origin, along its normal.
	pub fn offset(self) -> f32 {
		self.offset
	}

	/// Returns the signed distance from the plane to `p`: positive in front,
	/// negative behind.
	pub fn distance(self, p: Vec3) -> f32 {
		p.dot(self.normal) - self.offset
	}
}

/// The space strictly between two parallel planes.
///
/// The intersection of multiple slabs can be used to represent a convex region.
/// For example, an axis-aligned box is three slabs, one along each axis.
///
/// A slab where `max <= min` is empty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slab {
	/// The unit normal shared by both planes.
	axis: Vec3,
	/// The signed distance of the lower plane from the origin, along `axis`.
	min: f32,
	/// The signed distance of the upper plane from the origin, along `axis`.
	max: f32,
}

impl Slab {
	/// Returns the slab along `axis` whose planes are `min` and `max` from the
	/// origin along it.
	///
	/// `axis` must be a unit vector.
	#[track_caller]
	pub fn new(axis: Vec3, min: f32, max: f32) -> Self {
		debug_assert!(axis.is_normalized(), "axis must be a unit vector, not {axis}");
		Slab { axis, min, max }
	}

	/// Returns the slab along `axis` that spans from `a` to `b`.
	///
	/// `axis` must be a unit vector.
	#[track_caller]
	pub fn between(axis: Vec3, a: Vec3, b: Vec3) -> Self {
		let (a, b) = (a.dot(axis), b.dot(axis));
		Slab::new(axis, a.min(b), a.max(b))
	}

	/// Returns the unit normal shared by both planes.
	pub fn axis(self) -> Vec3 {
		self.axis
	}

	/// Returns the signed distance of the lower plane from the origin, along
	/// the axis.
	pub fn min(self) -> f32 {
		self.min
	}

	/// Returns the signed distance of the upper plane from the origin, along
	/// the axis.
	pub fn max(self) -> f32 {
		self.max
	}

	/// Returns this slab grown by `margin` on both sides.
	pub fn expanded(self, margin: f32) -> Self {
		Slab { min: self.min - margin, max: self.max + margin, ..self }
	}

	/// Returns whether `p` is strictly between the slab's planes.
	pub fn contains(self, p: Vec3) -> bool {
		let d = p.dot(self.axis);
		self.min < d && d < self.max
	}

	/// Returns the slab's lower and upper planes, both facing outward.
	pub fn faces(self) -> [Plane; 2] {
		[Plane::new(-self.axis, -self.min), Plane::new(self.axis, self.max)]
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn contains_only_points_strictly_between_the_planes() {
		let slab = Slab::new(Vec3::X, -1.0, 2.0);
		assert!(slab.contains(Vec3::new(1.5, 100.0, -100.0)));
		assert!(!slab.contains(Vec3::new(2.0, 0.0, 0.0)));
		assert!(!slab.contains(Vec3::new(-1.0, 0.0, 0.0)));
		assert!(!slab.contains(Vec3::new(-3.0, 0.0, 0.0)));
	}

	#[test]
	fn faces_point_out() {
		let [lower, upper] = Slab::new(Vec3::X, -1.0, 2.0).faces();
		assert_eq!(lower.distance(Vec3::new(-3.0, 5.0, 5.0)), 2.0);
		assert_eq!(upper.distance(Vec3::new(5.0, 5.0, 5.0)), 3.0);
		assert_eq!(lower.distance(Vec3::ZERO), -1.0);
		assert_eq!(upper.distance(Vec3::ZERO), -2.0);
	}
}
