use crate::gpu::Graphics;
use crate::input::{Input, RADIANS_PER_COUNT};
use crate::tic_clock::TicClock;
use glam::{Vec2, Vec3};
use levels::{Level, LevelState};
use playsim::{MAX_VIEW_PITCH, MobjSnapshot, TicCmd, ViewpointSnapshot, World};
use renderer::{Camera, Prism};
use std::sync::Arc;
use std::time::Instant;
use utils::angle::Angle;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowId;

pub struct App {
	level: Arc<Level>,
	/// The level's starting state, for the renderer.
	state: LevelState,
	world: World,
	tic_clock: TicClock,
	/// Where player 1 saw from as of the latest tic.
	view: Option<ViewpointSnapshot>,
	/// Every mobj but player 1's body, as of the latest tic.
	mobjs: Vec<MobjSnapshot>,
	input: Input,
	/// Created once the event loop starts.
	graphics: Option<Graphics>,
	/// What stopped the event loop, if anything went wrong.
	error: Option<anyhow::Error>,
}

impl App {
	pub fn new(level: Arc<Level>, state: LevelState) -> Self {
		let mut world = World::new(Arc::clone(&level), state.clone());
		world.add_player(0);
		App {
			level,
			state,
			world,
			tic_clock: TicClock::default(),
			// The clock runs the first tic on the first frame, so it's set
			// before anything is rendered
			view: None,
			mobjs: Vec::new(),
			input: Input::default(),
			graphics: None,
			error: None,
		}
	}

	/// Returns what stopped the event loop, if anything went wrong.
	pub fn finish(self) -> anyhow::Result<()> {
		self.error.map_or(Ok(()), Err)
	}

	fn update_and_render(&mut self) {
		for _ in 0..self.tic_clock.advance(Instant::now()) {
			let cmd = self.build_tic_cmd();
			let output = self.world.tic(&cmd);
			self.view = output.view;
			self.mobjs = output.mobjs;
		}

		let camera = self.camera();
		let alpha = self.tic_clock.alpha();
		let prisms: Vec<Prism> = self.mobjs.iter().map(|mobj| prism(mobj, alpha)).collect();
		if let Some(graphics) = &mut self.graphics {
			graphics.render(&camera, &prisms);
		}
	}

	/// Builds the next tic's command from the keys held now and the mouse
	/// movement since the last command, which it clears.
	fn build_tic_cmd(&mut self) -> TicCmd {
		let look = look_radians(self.input.take_look());
		let input = &self.input;
		TicCmd {
			movement: Vec2::new(
				input.axis(KeyCode::KeyD, KeyCode::KeyA),
				input.axis(KeyCode::KeyW, KeyCode::KeyS),
			),
			run: input.is_held(KeyCode::ShiftLeft) || input.is_held(KeyCode::ShiftRight),
			turn: look.x,
			pitch: look.y,
		}
	}

	/// Returns the camera for this frame.
	///
	/// Its position is interpolated between the latest two tics. Pending mouse
	/// movement is added to the pitch and yaw for more responsive controls.
	fn camera(&self) -> Camera {
		// TODO: a map without a player 1 start should be a load error, not a panic
		let view = self.view.expect("map has no player 1 start");
		let look = look_radians(self.input.pending_look());
		let pitch = (view.pitch.radians() + look.y).clamp(-MAX_VIEW_PITCH, MAX_VIEW_PITCH);
		Camera {
			pos: view.prev_pos.lerp(view.pos, self.tic_clock.alpha()),
			yaw: view.angle + Angle::from_radians(look.x),
			pitch: Angle::from_radians(pitch),
		}
	}

	/// Captures the mouse while the window has focus. Releases it, and every
	/// held key, while it doesn't.
	fn set_focused(&mut self, focused: bool) {
		if !focused {
			self.input.focus_lost();
		}
		let captured =
			(self.graphics.as_ref()).is_some_and(|graphics| graphics.capture_mouse(focused));
		self.input.set_mouse_captured(captured);
	}
}

/// Returns the box `mobj` fills, interpolated between the latest two tics by
/// `alpha`.
fn prism(mobj: &MobjSnapshot, alpha: f32) -> Prism {
	let pos = mobj.prev_pos.lerp(mobj.pos, alpha);
	let half_width = Vec3::new(mobj.radius, mobj.radius, 0.0);
	Prism { min: pos - half_width, max: pos + half_width + Vec3::Z * mobj.height }
}

/// Converts mouse movement, in counts, to (turn, pitch) in radians. Mouse right
/// and down are positive; turning left and looking up are.
fn look_radians(counts: Vec2) -> Vec2 {
	-counts * RADIANS_PER_COUNT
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
