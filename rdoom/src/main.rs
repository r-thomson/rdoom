#![forbid(unsafe_code)]

mod args;

use anyhow::Context;
use args::Args;
use levels::CompiledLevel;
use std::fs::File;
use std::path::Path;
use wad::{Wad, WadString};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

fn main() -> anyhow::Result<()> {
	let args = Args::from_env().map_err(anyhow::Error::msg)?;

	let compiled = load_level(&args.iwad, &args.map)?;
	let level = &compiled.level;
	eprintln!(
		"Loaded {}: {} sectors, {} lines, {} things",
		args.map,
		level.sectors().len(),
		level.lines().len(),
		level.things().len(),
	);

	let event_loop = EventLoop::new().context("failed to create event loop")?;
	event_loop.set_control_flow(ControlFlow::Poll);

	let mut app = App::default();
	event_loop.run_app(&mut app).context("event loop error")?;
	Ok(())
}

fn load_level(iwad: &Path, map: &str) -> anyhow::Result<CompiledLevel> {
	// Lump names are upper case, and looked up regardless of case
	let lump_name: WadString = map
		.to_ascii_uppercase()
		.parse()
		.with_context(|| format!("{map:?} is not a valid map lump name"))?;

	let mut file =
		File::open(iwad).with_context(|| format!("failed to open {}", iwad.display()))?;
	let wad = Wad::new(&mut file).with_context(|| format!("failed to read {}", iwad.display()))?;
	let data = wad
		.read_map(&mut file, lump_name)
		.with_context(|| format!("failed to read map {map} from {}", iwad.display()))?;
	let compiled =
		levels::compile(&data).with_context(|| format!("failed to compile map {map}"))?;

	for warning in &compiled.warnings {
		eprintln!("Warning: {map}: {warning}");
	}
	Ok(compiled)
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
