use glam::DVec2;

/// An axis-aligned rectangle, from its lowest corner `min` to its highest
/// corner `max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DRect {
	pub min: DVec2,
	pub max: DVec2,
}

impl DRect {
	/// Returns the smallest rectangle containing every point in `points`, or
	/// `None` if there are none.
	///
	/// ```
	/// # use glam::DVec2;
	/// # use utils::geometry::DRect;
	/// let points = [DVec2::new(3.0, -1.0), DVec2::new(-2.0, 4.0), DVec2::new(0.0, 0.0)];
	/// let bounds = DRect::bounding_box(points).unwrap();
	/// assert_eq!(bounds, DRect { min: DVec2::new(-2.0, -1.0), max: DVec2::new(3.0, 4.0) });
	/// ```
	pub fn bounding_box(points: impl IntoIterator<Item = DVec2>) -> Option<Self> {
		let mut points = points.into_iter();
		let first = points.next()?;
		let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
		Some(DRect { min, max })
	}

	/// Returns this rectangle grown by `margin` on every side.
	pub fn expand(self, margin: f64) -> Self {
		DRect { min: self.min - margin, max: self.max + margin }
	}

	/// Returns the rectangle's corners, counterclockwise from `min`.
	pub fn corners(self) -> [DVec2; 4] {
		[self.min, DVec2::new(self.max.x, self.min.y), self.max, DVec2::new(self.min.x, self.max.y)]
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn no_points_have_no_bounding_box() {
		assert_eq!(DRect::bounding_box([]), None);
	}

	#[test]
	fn one_point_bounds_itself() {
		let p = DVec2::new(5.0, 7.0);
		assert_eq!(DRect::bounding_box([p]), Some(DRect { min: p, max: p }));
	}

	#[test]
	fn expands_on_every_side() {
		let rect = DRect { min: DVec2::new(0.0, 0.0), max: DVec2::new(10.0, 20.0) };
		let expected = DRect { min: DVec2::new(-2.0, -2.0), max: DVec2::new(12.0, 22.0) };
		assert_eq!(rect.expand(2.0), expected);
	}

	#[test]
	fn corners_are_counterclockwise() {
		let rect = DRect { min: DVec2::new(0.0, 0.0), max: DVec2::new(10.0, 20.0) };
		let expected = [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)].map(DVec2::from);
		assert_eq!(rect.corners(), expected);
	}
}
