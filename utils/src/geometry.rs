use crate::itertools::IteratorExt;
use crate::vector::{Float, Vector2};
use glam::{DVec2, Vec3};

pub type DLine = Line<DVec2>;
pub type DSegment = Segment<DVec2>;
pub type DRect = Rect<DVec2>;

/// An infinite line with a direction. Its front is the side its normal points
/// to, which is to the right of its direction.
#[derive(Debug, Clone, Copy)]
pub struct Line<V: Vector2> {
	origin: V,
	normal: V,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSide {
	Front,
	Back,
	On,
}

impl<V: Vector2> Line<V> {
	/// Returns the line from `a` toward `b`. Its front is to the right, seen
	/// looking from `a` to `b`.
	///
	/// `a` and `b` must be different points.
	#[track_caller]
	pub fn through(a: V, b: V) -> Self {
		debug_assert_ne!(a, b, "a line needs two different points");
		Line { origin: a, normal: (a - b).perp().normalize() }
	}

	/// Returns the unit vector pointing to the line's front.
	pub fn normal(self) -> V {
		self.normal
	}

	/// Returns the unit vector the line runs along.
	pub fn dir(self) -> V {
		self.normal.perp()
	}

	/// Returns the signed distance from the line to `p`: positive in front,
	/// negative behind.
	pub fn distance(self, p: V) -> V::Scalar {
		(p - self.origin).dot(self.normal)
	}

	/// Returns the same line running the other way, so its front and back swap.
	pub fn reversed(self) -> Self {
		Line { origin: self.origin, normal: -self.normal }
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
	pub fn side_of(self, p: V, eps: V::Scalar) -> LineSide {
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

/// A finite line segment from `start` to `end`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment<V: Vector2> {
	pub start: V,
	pub end: V,
}

impl<V: Vector2> Segment<V> {
	pub fn length(self) -> V::Scalar {
		self.start.distance(self.end)
	}

	/// Returns the infinite line through the segment, running from `start` to `end`.
	///
	/// The segment must have nonzero length.
	pub fn line(self) -> Line<V> {
		Line::through(self.start, self.end)
	}

	/// Returns the point `t` of the way from `start` (0) to `end` (1).
	pub fn point_at(self, t: V::Scalar) -> V {
		self.start.lerp(self.end, t)
	}

	/// Returns the segment from `start` to `point_at(t)`, and from that point to `end`.
	pub fn split_at(self, t: V::Scalar) -> (Self, Self) {
		let mid = self.point_at(t);
		(Segment { start: self.start, end: mid }, Segment { start: mid, end: self.end })
	}

	/// Returns the length of `p`'s projection onto the segment. Negative values are before
	/// `start`, and values greater than `length()` are past the end.
	///
	/// The segment must have nonzero length.
	///
	/// ```
	/// # use glam::DVec2;
	/// # use utils::geometry::DSegment;
	/// let segment = DSegment { start: DVec2::new(1.0, 0.0), end: DVec2::new(5.0, 0.0) };
	/// assert_eq!(segment.along(DVec2::new(3.0, -2.0)), 2.0);
	/// assert_eq!(segment.along(DVec2::new(0.0, 7.0)), -1.0);
	/// ```
	pub fn along(self, p: V) -> V::Scalar {
		let span = self.end - self.start;
		(p - self.start).dot(span) / span.length()
	}

	/// Returns whether `p` lies on the open segment, strictly between its ends.
	///
	/// Points within `eps` of the segment, and not its ends, count as on it.
	pub fn open_contains(self, p: V, eps: V::Scalar) -> bool {
		let span = self.end - self.start;
		let length = span.length();
		let offset = p - self.start;

		let along = offset.dot(span) / length;
		let across = offset.perp_dot(span).abs() / length;
		across <= eps && along > eps && along < length - eps
	}

	/// Returns how far along this segment, from `start` (0) to `end` (1), it
	/// crosses `other`.
	///
	/// Segments that never cross or are parallel return `None`.
	///
	/// ```
	/// # use glam::Vec2;
	/// # use utils::geometry::Segment;
	/// let a = Segment { start: Vec2::ZERO, end: Vec2::new(4.0, 0.0) };
	/// let b = Segment { start: Vec2::new(1.0, -1.0), end: Vec2::new(1.0, 1.0) };
	/// assert_eq!(a.crossing(b), Some(0.25));
	/// ```
	pub fn crossing(self, other: Self) -> Option<V::Scalar> {
		let zero = V::Scalar::from(0.0);
		let one = V::Scalar::from(1.0);

		let span = self.end - self.start;
		let other_span = other.end - other.start;
		let cross = span.perp_dot(other_span);
		if cross == zero {
			return None; // Parallel lines
		}

		let offset = other.start - self.start;
		// How far the crossing point is along each span; start=0, end=1
		let t = offset.perp_dot(other_span) / cross;
		let s = offset.perp_dot(span) / cross;
		(zero <= t && t <= one && zero <= s && s <= one).then_some(t)
	}
}

/// An axis-aligned rectangle, from its lowest corner `min` to its highest
/// corner `max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect<V: Vector2> {
	pub min: V,
	pub max: V,
}

impl<V: Vector2> Rect<V> {
	pub const ZERO: Self = Rect { min: V::ZERO, max: V::ZERO };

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
	pub fn bounding_box(points: impl IntoIterator<Item = V>) -> Option<Self> {
		let mut points = points.into_iter();
		let first = points.next()?;
		let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
		Some(Rect { min, max })
	}

	/// Returns this rectangle grown by `margin` on every side.
	pub fn expand(self, margin: V::Scalar) -> Self {
		Rect { min: self.min - margin, max: self.max + margin }
	}

	/// Returns the rectangle's corners, counterclockwise from `min`.
	pub fn corners(self) -> [V; 4] {
		[self.min, V::new(self.max.x(), self.min.y()), self.max, V::new(self.min.x(), self.max.y())]
	}
}

/// Returns the part of the convex `polygon` in front of `line`.
///
/// Points within `eps` of the line count as on it. Adjacent points within `eps`
/// of each other are combined, so the result can have less than three corners.
pub fn clip_convex<V: Vector2>(polygon: &[V], line: Line<V>, eps: V::Scalar) -> Vec<V> {
	let mut clipped: Vec<V> = Vec::with_capacity(polygon.len() + 1);
	let mut push = |p: V| {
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
pub fn poly_area<V: Vector2>(polygon: &[V]) -> V::Scalar {
	polygon.iter().copied().circular_pairwise().map(|(a, b)| a.perp_dot(b)).sum::<V::Scalar>()
		/ V::Scalar::from(2.0)
}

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
		debug_assert!(
			normal.is_normalized(),
			"a plane's normal must be a unit vector, not {normal}"
		);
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
		debug_assert!(axis.is_normalized(), "a slab's axis must be a unit vector, not {axis}");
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
	fn split_meets_in_the_middle() {
		let segment = DSegment { start: DVec2::ZERO, end: DVec2::new(4.0, 8.0) };
		let (first, second) = segment.split_at(0.25);
		assert_eq!(first, DSegment { start: DVec2::ZERO, end: DVec2::new(1.0, 2.0) });
		assert_eq!(second, DSegment { start: DVec2::new(1.0, 2.0), end: DVec2::new(4.0, 8.0) });
	}

	#[test]
	fn along_measures_from_start_on_either_side() {
		let segment = DSegment { start: DVec2::new(0.0, 10.0), end: DVec2::new(0.0, 20.0) };
		assert_eq!(segment.along(DVec2::new(3.0, 15.0)), 5.0);
		assert_eq!(segment.along(DVec2::new(-3.0, 15.0)), 5.0);
		assert_eq!(segment.along(DVec2::new(-3.0, 5.0)), -5.0);
		assert_eq!(segment.along(DVec2::new(0.0, 25.0)), 15.0);
	}

	#[test]
	fn open_contains_only_points_between_the_ends() {
		let segment = DSegment { start: DVec2::ZERO, end: DVec2::new(1.0, 0.0) };
		assert!(segment.open_contains(DVec2::new(0.5, 0.0), EPS));
		assert!(segment.open_contains(DVec2::new(0.5, EPS / 2.0), EPS));
		assert!(!segment.open_contains(DVec2::new(0.5, EPS * 2.0), EPS));
		assert!(!segment.open_contains(DVec2::new(EPS / 2.0, 0.0), EPS));
		assert!(!segment.open_contains(DVec2::new(1.0, 0.0), EPS));
		assert!(!segment.open_contains(DVec2::new(1.5, 0.0), EPS));
	}

	#[test]
	fn zero_length_open_segment_contains_nothing() {
		let segment = DSegment { start: DVec2::ONE, end: DVec2::ONE };
		assert!(!segment.open_contains(DVec2::ONE, EPS));
	}

	#[test]
	fn segments_cross_only_within_both() {
		let path = |x: f64, y: f64| DSegment { start: DVec2::ZERO, end: DVec2::new(x, y) };
		let wall = DSegment { start: DVec2::new(10.0, -10.0), end: DVec2::new(10.0, 10.0) };
		assert_eq!(path(40.0, 0.0).crossing(wall), Some(0.25));
		assert_eq!(path(5.0, 0.0).crossing(wall), None);
		assert_eq!(path(40.0, 80.0).crossing(wall), None);
		assert_eq!(path(0.0, 40.0).crossing(wall), None);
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
