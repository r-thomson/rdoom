use crate::free_camera::{self, MoveInput};
use crate::gpu::Graphics;
use crate::input::{Input, RADIANS_PER_COUNT};
use crate::tic_clock::TicClock;
use glam::Vec2;
use levels::{Level, LevelState};
use playsim::{TicCmd, World};
use renderer::Camera;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowId;

/// The longest step the camera takes in one frame, in seconds, so a stall
/// doesn't fling it across the map.
const MAX_FRAME_TIME: f32 = 0.1;

/// Shows one level and flies a camera through it.
pub struct App {
	level: Arc<Level>,
	/// The level's starting state, for the renderer.
	state: LevelState,
	world: World,
	tic_clock: TicClock,
	camera: Camera,
	input: Input,
	/// Mouse movement not yet sent in a tic command, in counts.
	// TODO: Input can own this once the free camera no longer needs the
	// per-frame movement
	pending_look: Vec2,
	last_frame: Option<Instant>,
	/// Created once the event loop starts.
	graphics: Option<Graphics>,
	/// What stopped the event loop, if anything went wrong.
	error: Option<anyhow::Error>,
}

impl App {
	pub fn new(level: Arc<Level>, state: LevelState) -> Self {
		let camera = free_camera::at_player_start(&level, &state);
		let mut world = World::new(Arc::clone(&level), state.clone());
		world.add_player(0);
		App {
			level,
			state,
			world,
			tic_clock: TicClock::default(),
			camera,
			input: Input::default(),
			pending_look: Vec2::ZERO,
			last_frame: None,
			graphics: None,
			error: None,
		}
	}

	/// Returns what stopped the event loop, if anything went wrong.
	pub fn finish(self) -> anyhow::Result<()> {
		self.error.map_or(Ok(()), Err)
	}

	fn update_and_render(&mut self) {
		let now = Instant::now();
		let seconds = self.last_frame.map_or(0.0, |last| (now - last).as_secs_f32());
		self.last_frame = Some(now);

		let look = self.input.take_look();
		self.pending_look += look;
		for _ in 0..self.tic_clock.advance(now) {
			let cmd = self.build_tic_cmd();
			self.world.tic(&cmd);
		}

		let move_input = self.move_input();
		free_camera::turn(&mut self.camera, look);
		free_camera::fly(&mut self.camera, move_input, seconds.min(MAX_FRAME_TIME));

		if let Some(graphics) = &mut self.graphics {
			graphics.render(&self.camera);
		}
	}

	/// Builds the next tic's command from the keys held now and the mouse
	/// movement since the last command, which it clears.
	fn build_tic_cmd(&mut self) -> TicCmd {
		let look = std::mem::take(&mut self.pending_look) * RADIANS_PER_COUNT;
		let input = &self.input;
		TicCmd {
			movement: Vec2::new(
				input.axis(KeyCode::KeyD, KeyCode::KeyA),
				input.axis(KeyCode::KeyW, KeyCode::KeyS),
			),
			run: input.is_held(KeyCode::ShiftLeft) || input.is_held(KeyCode::ShiftRight),
			// Mouse right and down are positive; turning left and looking up are
			turn: -look.x,
			pitch: -look.y,
		}
	}

	/// Captures the mouse while the window has focus. Releases it, and every
	/// held key, while it doesn't.
	fn set_focused(&mut self, focused: bool) {
		if !focused {
			self.input.focus_lost();
		}
		self.pending_look = Vec2::ZERO;
		let captured =
			(self.graphics.as_ref()).is_some_and(|graphics| graphics.capture_mouse(focused));
		self.input.set_mouse_captured(captured);
	}

	fn move_input(&self) -> MoveInput {
		let input = &self.input;
		MoveInput {
			forward: input.axis(KeyCode::KeyW, KeyCode::KeyS),
			right: input.axis(KeyCode::KeyD, KeyCode::KeyA),
			up: input.axis(KeyCode::Space, KeyCode::KeyC),
			fast: input.is_held(KeyCode::ShiftLeft) || input.is_held(KeyCode::ShiftRight),
		}
	}
}

impl ApplicationHandler for App {
	fn resumed(&mut self, event_loop: &ActiveEventLoop) {
		if self.graphics.is_some() {
			return;
		}

		match Graphics::new(event_loop, &self.level, &self.state) {
			Ok(graphics) => {
				// The window may already have focus, with no event to say so
				let focused = graphics.has_focus();
				self.graphics = Some(graphics);
				self.set_focused(focused);
			}
			Err(err) => {
				self.error = Some(err);
				event_loop.exit();
			}
		}
	}

	fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
		match event {
			WindowEvent::CloseRequested => event_loop.exit(),
			WindowEvent::Resized(size) => {
				if let Some(graphics) = &mut self.graphics {
					graphics.resize(size);
				}
			}
			WindowEvent::RedrawRequested => self.update_and_render(),
			WindowEvent::KeyboardInput { event, .. } => {
				if let PhysicalKey::Code(key) = event.physical_key {
					self.input.key(key, event.state);
				}
			}
			WindowEvent::Focused(focused) => self.set_focused(focused),
			_ => (),
		}
	}

	fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
		if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
			self.input.mouse_moved(Vec2::new(x as f32, y as f32));
		}
	}

	fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
		if let Some(graphics) = &self.graphics {
			graphics.request_redraw();
		}
	}
}
