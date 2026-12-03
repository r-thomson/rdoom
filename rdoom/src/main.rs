#![forbid(unsafe_code)]

mod app;
mod args;
mod free_camera;
mod gpu;
mod input;
mod tic_clock;

use anyhow::Context;
use app::App;
use args::Args;
use levels::CompiledLevel;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use wad::{Wad, WadString};
use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> anyhow::Result<()> {
	let args = Args::from_env().map_err(anyhow::Error::msg)?;

	let compiled = load_level(&args.iwad, &args.map)?;

	let event_loop = EventLoop::new().context("failed to create event loop")?;
	event_loop.set_control_flow(ControlFlow::Poll);

	let mut app = App::new(Arc::new(compiled.level), compiled.state);
	event_loop.run_app(&mut app).context("event loop error")?;
	app.finish()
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
