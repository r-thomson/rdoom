//! The window, the GPU, and presenting the renderer's frames to the window.

use anyhow::Context;
use levels::{Level, LevelState};
use renderer::{Camera, Prism, Renderer};
use std::sync::Arc;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorGrabMode, Window};

/// The window and everything drawing into it.
pub struct Graphics {
	window: Arc<Window>,
	surface: wgpu::Surface<'static>,
	device: wgpu::Device,
	queue: wgpu::Queue,
	config: wgpu::SurfaceConfiguration,
	renderer: Renderer,
}

impl Graphics {
	/// Opens a window and a GPU device that can draw into it, and loads
	/// `level` into the renderer.
	pub fn new(
		event_loop: &ActiveEventLoop,
		level: &Level,
		state: &LevelState,
	) -> anyhow::Result<Self> {
		let attributes = Window::default_attributes()
			.with_title("rdoom")
			.with_inner_size(LogicalSize::new(1280, 800))
			.with_min_inner_size(LogicalSize::new(320, 240));
		let window =
			Arc::new(event_loop.create_window(attributes).context("failed to create window")?);

		let instance =
			wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
				Box::new(event_loop.owned_display_handle()),
			));
		let surface =
			instance.create_surface(window.clone()).context("failed to create surface")?;
		let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
			power_preference: wgpu::PowerPreference::HighPerformance,
			compatible_surface: Some(&surface),
			..Default::default()
		}))
		.context("no suitable GPU found")?;
		let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
			.context("failed to open GPU device")?;

		// Not sRGB: the renderer will write palette colours unchanged
		let caps = surface.get_capabilities(&adapter);
		let format = (caps.formats.iter().copied())
			.find(|format| !format.is_srgb())
			.or(caps.formats.first().copied())
			.context("surface supports no formats")?;
		let size = window.inner_size();
		let mut config =
			(surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)))
				.context("surface is incompatible with the GPU")?;
		config.format = format;
		config.present_mode = wgpu::PresentMode::AutoVsync;
		surface.configure(&device, &config);

		let mut renderer = Renderer::new(device.clone(), queue.clone(), format);
		renderer.load_level(level, state);

		Ok(Graphics { window, surface, device, queue, config, renderer })
	}

	pub fn request_redraw(&self) {
		self.window.request_redraw();
	}

	pub fn has_focus(&self) -> bool {
		self.window.has_focus()
	}

	/// Locks and hides the cursor so the mouse looks around, or releases it.
	/// Returns whether the mouse is now captured.
	pub fn capture_mouse(&self, capture: bool) -> bool {
		let window = &self.window;
		let grab = if capture {
			// Not every platform can lock the cursor in place
			(window.set_cursor_grab(CursorGrabMode::Locked))
				.or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
		} else {
			window.set_cursor_grab(CursorGrabMode::None)
		};
		match grab {
			Ok(()) => {
				window.set_cursor_visible(!capture);
				capture
			}
			Err(err) => {
				let verb = if capture { "capture" } else { "release" };
				eprintln!("Warning: failed to {verb} the mouse: {err}");
				false
			}
		}
	}

	/// Resizes the surface to match the window. Ignores a zero size, as when
	/// minimised.
	pub fn resize(&mut self, size: PhysicalSize<u32>) {
		if size.width > 0 && size.height > 0 {
			self.config.width = size.width;
			self.config.height = size.height;
			self.surface.configure(&self.device, &self.config);
		}
	}

	/// Renders a frame and presents it. Skips the frame if the surface isn't
	/// ready for one.
	pub fn render(&mut self, camera: &Camera, prisms: &[Prism]) {
		let (texture, suboptimal) = match self.surface.get_current_texture() {
			wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
			wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
			wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
				self.surface.configure(&self.device, &self.config);
				return;
			}
			// Skip this frame and try again next time
			_ => return,
		};

		let view = texture.texture.create_view(&Default::default());
		self.renderer.render(camera, prisms, &view);
		self.window.pre_present_notify();
		self.queue.present(texture);

		if suboptimal {
			self.surface.configure(&self.device, &self.config);
		}
	}
}
