#![forbid(unsafe_code)]

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

fn main() {
	let event_loop = EventLoop::new().expect("Failed to create event loop");

	event_loop.set_control_flow(ControlFlow::Poll);

	let mut app = App::default();
	event_loop.run_app(&mut app).expect("Event loop error");
}

#[derive(Default)]
struct App {
	window: Option<Window>,
}

impl ApplicationHandler for App {
	fn resumed(&mut self, event_loop: &ActiveEventLoop) {
		if self.window.is_some() {
			return;
		}

		let window_attributes = Window::default_attributes()
			.with_title("rdoom")
			.with_min_inner_size(LogicalSize::new(320, 240));
		self.window =
			Some(event_loop.create_window(window_attributes).expect("Failed to create window"));
	}

	fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
		#[allow(clippy::single_match)]
		match event {
			WindowEvent::CloseRequested => {
				event_loop.exit();
			}
			_ => (),
		}
	}
}
