//! Where the frame is seen from, and the matrices that project the world onto
//! the screen.

use glam::{Mat4, Vec3, camera};
use utils::angle::Angle;

/// Doom draws 320 × 200 pixels on a 4:3 screen, so each pixel is this many
/// times taller than it is wide. The world is stretched to match.
const PIXEL_ASPECT: f32 = 1.2;

/// The tangent of half the vertical field of view, after the stretch: what
/// vanilla's 90° horizontal view gives at 4:3. Wider windows see more to the
/// sides (Hor+).
const HALF_FOV_Y_TAN: f32 = 0.75;

/// The near clip plane's distance, in map units.
const Z_NEAR: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
	/// The eye's position, in map units.
	pub pos: Vec3,
	/// Counterclockwise from east, as for map things.
	pub yaw: Angle,
	/// Above the horizon.
	pub pitch: Angle,
}

impl Camera {
	/// The camera's view matrix, which also applies Doom's vertical stretch.
	/// Doom's z is up.
	pub(crate) fn view(&self) -> Mat4 {
		let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
		let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
		let forward = Vec3::new(cos_yaw * cos_pitch, sin_yaw * cos_pitch, sin_pitch);

		// Stretch before rotating, so free look stays geometrically correct
		camera::rh::view::look_to_mat4(Vec3::ZERO, forward, Vec3::Z)
			* Mat4::from_scale(Vec3::new(1.0, 1.0, PIXEL_ASPECT))
			* Mat4::from_translation(-self.pos)
	}
}

/// A perspective projection with reversed depth (1 at the near plane, 0 at
/// infinity) and no far plane, in WebGPU's conventions.
pub(crate) fn projection(aspect: f32) -> Mat4 {
	let fov_y = 2.0 * HALF_FOV_Y_TAN.atan();
	camera::rh::proj::directx::perspective_infinite_reverse(fov_y, aspect, Z_NEAR)
}

#[cfg(test)]
mod tests {
	use super::*;
	use glam::Vec4;

	fn camera(yaw_degrees: f32) -> Camera {
		let yaw = Angle::from_degrees(yaw_degrees);
		Camera { pos: Vec3::new(0.0, 0.0, 41.0), yaw, pitch: Angle::ZERO }
	}

	/// A world point's position in view space: x right, y up, −z forward.
	fn to_view(camera: &Camera, point: Vec3) -> Vec3 {
		(camera.view() * Vec4::from((point, 1.0))).truncate()
	}

	#[test]
	fn camera_looks_along_its_yaw() {
		// Facing north, a point to the north is straight ahead
		let ahead = to_view(&camera(90.0), Vec3::new(0.0, 100.0, 41.0));
		assert!(ahead.abs_diff_eq(Vec3::new(0.0, 0.0, -100.0), 1e-4), "{ahead}");

		// and a point to the east is to the right
		let right = to_view(&camera(90.0), Vec3::new(100.0, 0.0, 41.0));
		assert!(right.abs_diff_eq(Vec3::new(100.0, 0.0, 0.0), 1e-4), "{right}");
	}

	#[test]
	fn view_stretches_heights() {
		let above = to_view(&camera(0.0), Vec3::new(100.0, 0.0, 51.0));
		assert!(above.abs_diff_eq(Vec3::new(0.0, 12.0, -100.0), 1e-4), "{above}");
	}

	#[test]
	fn projection_reverses_depth() {
		let depth = |z: f32| {
			let clip = projection(16.0 / 9.0) * Vec4::new(0.0, 0.0, z, 1.0);
			clip.z / clip.w
		};
		assert!((depth(-Z_NEAR) - 1.0).abs() < 1e-6);
		assert!(depth(-100.0) > depth(-1000.0));
		assert!(depth(-1e9) < 1e-6);
	}
}
