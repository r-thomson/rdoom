#![forbid(unsafe_code)]

mod camera;
mod globals;
mod level_mesh;
mod level_pass;
mod prism_pass;

pub use camera::Camera;
pub use prism_pass::Prism;

use globals::Globals;
use level_pass::LevelPass;
use levels::{Level, LevelState, SectorId, SectorState};
use prism_pass::PrismPass;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Draws levels into textures. Knows nothing about windows or game logic.
pub struct Renderer {
	device: wgpu::Device,
	queue: wgpu::Queue,
	globals: Globals,
	level_pass: LevelPass,
	prism_pass: PrismPass,
	depth: Option<wgpu::TextureView>,
}

impl Renderer {
	/// Creates a renderer that draws into textures of `format`.
	pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
		let globals = Globals::new(&device);
		let level_pass = LevelPass::new(&device, format, globals.layout());
		let prism_pass = PrismPass::new(&device, format, globals.layout());
		Renderer { device, queue, globals, level_pass, prism_pass, depth: None }
	}

	/// Uploads a level's static geometry and its starting state, replacing any
	/// level loaded before.
	pub fn load_level(&mut self, level: &Level, start: &LevelState) {
		self.level_pass.load(&self.device, level, start);
	}

	/// Updates one sector's heights and light, from the next frame on. Does
	/// nothing if no level is loaded.
	pub fn set_sector(&mut self, sector: SectorId, state: &SectorState) {
		self.level_pass.set_sector(&self.queue, sector, state);
	}

	/// Draws a frame seen from `camera`, with the outlines of `prisms`, into
	/// `target`, which must have the format given to `new`.
	pub fn render(&mut self, camera: &Camera, prisms: &[Prism], target: &wgpu::TextureView) {
		let size = target.texture().size();
		let aspect = size.width as f32 / size.height.max(1) as f32;
		self.globals.write(&self.queue, camera, aspect);
		self.prism_pass.write(&self.device, &self.queue, prisms);

		let depth = self.depth_view(size);
		let mut encoder = self.device.create_command_encoder(&Default::default());
		{
			let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("level"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: target,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations {
						load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
						store: wgpu::StoreOp::Store,
					},
				})],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
					view: &depth,
					depth_ops: Some(wgpu::Operations {
						load: wgpu::LoadOp::Clear(0.0),
						store: wgpu::StoreOp::Discard,
					}),
					stencil_ops: None,
				}),
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});

			pass.set_bind_group(0, self.globals.bind_group(), &[]);
			self.level_pass.draw(&mut pass);
			self.prism_pass.draw(&mut pass);
		}
		self.queue.submit([encoder.finish()]);
	}

	/// The depth buffer, recreated if `size` has changed.
	fn depth_view(&mut self, size: wgpu::Extent3d) -> wgpu::TextureView {
		let size = wgpu::Extent3d { depth_or_array_layers: 1, ..size };
		if let Some(depth) = &self.depth
			&& depth.texture().size() == size
		{
			return depth.clone();
		}

		let texture = self.device.create_texture(&wgpu::TextureDescriptor {
			label: Some("depth"),
			size,
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: DEPTH_FORMAT,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
			view_formats: &[],
		});
		let view = texture.create_view(&Default::default());
		self.depth = Some(view.clone());
		view
	}
}
