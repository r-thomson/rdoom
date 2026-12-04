use glam::Vec2;
use std::collections::HashSet;
use winit::event::ElementState;
use winit::keyboard::KeyCode;

/// How far one count of mouse movement turns the view, in radians.
pub const RADIANS_PER_COUNT: f32 = 0.002;

/// The current state of keyboard and mouse input.
#[derive(Debug, Default)]
pub struct Input {
	/// Keys held down, by position on the keyboard.
	held: HashSet<KeyCode>,
	/// Whether the window has captured the mouse. Mouse movement is ignored
	/// while it hasn't, as the cursor is then free to roam other windows.
	mouse_captured: bool,
	/// Mouse movement since the last `take_look`, in counts: right and down
	/// are positive.
	pending_look: Vec2,
}

impl Input {
	pub fn key(&mut self, key: KeyCode, state: ElementState) {
		match state {
			ElementState::Pressed => self.held.insert(key),
			ElementState::Released => self.held.remove(&key),
		};
	}

	pub fn is_held(&self, key: KeyCode) -> bool {
		self.held.contains(&key)
	}

	/// 1 if `positive` is held, −1 if `negative` is, 0 if both or neither.
	pub fn axis(&self, positive: KeyCode, negative: KeyCode) -> f32 {
		f32::from(self.is_held(positive)) - f32::from(self.is_held(negative))
	}

	/// Records mouse movement. It counts only while the mouse is captured.
	pub fn mouse_moved(&mut self, delta: Vec2) {
		if self.mouse_captured {
			self.pending_look += delta;
		}
	}

	/// Returns the mouse movement since the last `take_look`, without clearing it.
	pub fn pending_look(&self) -> Vec2 {
		self.pending_look
	}

	/// Returns the mouse movement since the last call, and clears it.
	pub fn take_look(&mut self) -> Vec2 {
		std::mem::take(&mut self.pending_look)
	}

	/// Records whether the mouse is captured, discarding any movement so far.
	pub fn set_mouse_captured(&mut self, captured: bool) {
		self.mouse_captured = captured;
		self.pending_look = Vec2::ZERO;
	}

	/// Releases every key, as their releases won't arrive while the window is
	/// in the background.
	pub fn focus_lost(&mut self) {
		self.held.clear();
	}
}
