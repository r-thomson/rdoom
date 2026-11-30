use crate::itertools::IteratorExt;
use glam::DVec2;

/// An infinite line with a direction. Its front is the side its normal points
/// to, which is to the right of its direction.
#[derive(Debug, Clone, Copy)]
pub struct DLine {
	origin: DVec2,
	normal: DVec2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSide {
	Front,
	Back,
	On,
}

impl DLine {
	/// Returns the line from `a` toward `b`. Its front is to the right, seen
	/// looking from `a` to `b`.
	///
	/// `a` and `b` must be different points.
	pub fn through(a: DVec2, b: DVec2) -> Self {
		debug_assert_ne!(a, b, "a line needs two different points");
		DLine { origin: a, normal: (a - b).perp().normalize() }
	}

	/// Returns the unit vector pointing to the line's front.
	pub fn normal(self) -> DVec2 {
		self.normal
	}

	/// Returns the unit vector the line runs along.
	pub fn dir(self) -> DVec2 {
		self.normal.perp()
	}

	/// Returns the signed distance from the line to `p`: positive in front,
	/// negative behind.
	pub fn distance(self, p: DVec2) -> f64 {
		(p - self.origin).dot(self.normal)
	}

	/// Returns the same line running the other way, so its front and back swap.
	pub fn reversed(self) -> Self {
		DLine { origin: self.origin, normal: -self.normal }
	}

	/// Returns which side of the line `p` is on. Points within `eps` are
	/// considered on the line.
	///
	/// ```
	/// # use glam::DVec2;
	/// # use utils::geometry::{DLine, LineSide};
	/// // Pointing north, so the front faces east
	/// let line = DLine::through(DVec2::ZERO, DVec2::Y);
	/// assert_eq!(line.side_of(DVec2::new(1.0, 5.0), 0.01), LineSide::Front);
	/// assert_eq!(line.side_of(DVec2::new(-1.0, 5.0), 0.01), LineSide::Back);
	/// assert_eq!(line.side_of(DVec2::new(0.001, 5.0), 0.01), LineSide::On);
	/// ```
	pub fn side_of(self, p: DVec2, eps: f64) -> LineSide {
		let distance = self.distance(p);
		if distance > eps {
			LineSide::Front
		} else if distance < -eps {
			LineSide::Back
		} else {
			LineSide::On
		}
	}
}

/// An axis-aligned rectangle, from its lowest corner `min` to its highest
/// corner `max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DRect {
	pub min: DVec2,
	pub max: DVec2,
}

impl DRect {
	/// A zero-size rectangle at the origin.
	pub const ZERO: Self = DRect { min: DVec2::ZERO, max: DVec2::ZERO };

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

/// Returns the part of the convex `polygon` in front of `line`.
///
/// Points within `eps` of the line count as on it. Adjacent points within `eps`
/// of each other are combined, so the result can have less than three corners.
pub fn clip_convex(polygon: &[DVec2], line: DLine, eps: f64) -> Vec<DVec2> {
	let mut clipped: Vec<DVec2> = Vec::with_capacity(polygon.len() + 1);
	let mut push = |p: DVec2| {
		if clipped.last().is_none_or(|&last| last.distance(p) > eps) {
			clipped.push(p);
		}
	};

	for (a, b) in polygon.iter().copied().circular_pairwise() {
		let (da, db) = (line.distance(a), line.distance(b));
		if da >= -eps {
			push(a);
		}
		if (da > eps && db < -eps) || (da < -eps && db > eps) {
			push(a.lerp(b, da / (da - db)));
		}
	}

	// Remove duplicates across the ends of the array
	while clipped.len() > 1 && clipped[0].distance(clipped[clipped.len() - 1]) <= eps {
		clipped.pop();
	}

	clipped
}

/// Returns the signed area of `polygon`: positive for counterclockwise,
/// negative for clockwise.
///
/// ```
/// # use glam::DVec2;
/// # use utils::geometry::poly_area;
/// let mut triangle = [DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(0.0, 3.0)];
/// assert_eq!(poly_area(&triangle), 6.0);
/// triangle.reverse();
/// assert_eq!(poly_area(&triangle), -6.0);
/// ```
pub fn poly_area(polygon: &[DVec2]) -> f64 {
	polygon.iter().copied().circular_pairwise().map(|(a, b)| a.perp_dot(b)).sum::<f64>() / 2.0
}

#[cfg(test)]
mod tests {
	use super::*;

	const EPS: f64 = 1.0 / 1024.0;

	fn unit_square() -> Vec<DVec2> {
		[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(DVec2::from).into()
	}

	#[test]
	fn normal_points_right_of_dir() {
		let line = DLine::through(DVec2::new(1.0, 1.0), DVec2::new(1.0, 3.0));
		assert_eq!(line.dir(), DVec2::Y);
		assert_eq!(line.normal(), DVec2::X);
	}

	#[test]
	fn distance_is_signed_and_scaled() {
		let line = DLine::through(DVec2::ZERO, DVec2::new(0.0, 100.0));
		assert_eq!(line.distance(DVec2::new(3.0, 7.0)), 3.0);
		assert_eq!(line.distance(DVec2::new(-3.0, 8.0)), -3.0);
	}

	#[test]
	fn reversed_swaps_front_and_back() {
		let p = DVec2::new(10.0, 32.0);
		let line = DLine::through(DVec2::ZERO, DVec2::Y);
		assert_eq!(line.side_of(p, EPS), LineSide::Front);
		assert_eq!(line.reversed().side_of(p, EPS), LineSide::Back);
		assert_eq!(line.reversed().dir(), -DVec2::Y);
	}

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
	fn rect_corners_are_counterclockwise() {
		let rect = DRect { min: DVec2::new(0.0, 0.0), max: DVec2::new(10.0, 20.0) };
		let expected = [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)].map(DVec2::from);
		assert_eq!(rect.corners(), expected);
	}

	#[test]
	fn clip() {
		let line = DLine::through(DVec2::new(0.25, 0.0), DVec2::new(0.25, 1.0));
		let clipped = clip_convex(&unit_square(), line, EPS);

		let expected: Vec<_> =
			[(0.25, 0.0), (1.0, 0.0), (1.0, 1.0), (0.25, 1.0)].map(DVec2::from).into();
		assert_eq!(clipped, expected);
		assert_eq!(poly_area(&clipped), 0.75);
	}

	#[test]
	fn clip_along_edge_does_nothing() {
		let line = DLine::through(DVec2::ZERO, DVec2::Y);
		assert_eq!(clip_convex(&unit_square(), line, EPS), unit_square());
	}

	#[test]
	fn clip_away_everything() {
		let line = DLine::through(DVec2::new(2.0, 0.0), DVec2::new(2.0, 1.0));
		assert_eq!(clip_convex(&unit_square(), line, EPS).len(), 0);
	}
}
