//! Draws a level's walls and flats. Its buffers are bind group 1.

use crate::DEPTH_FORMAT;
use crate::level_mesh;
use bytemuck::{Pod, Zeroable};
use levels::{Level, LevelState, SectorId, SectorState};
use wgpu::util::DeviceExt;

/// One sector's entry in the sector buffer. Must match the shader's `Sector`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuSector {
	floor: f32,
	ceiling: f32,
	light: f32,
}

impl From<&SectorState> for GpuSector {
	fn from(sector: &SectorState) -> Self {
		GpuSector {
			floor: sector.floor_height,
			ceiling: sector.ceiling_height,
			light: sector.light.into(),
		}
	}
}

pub struct LevelPass {
	pipeline: wgpu::RenderPipeline,
	layout: wgpu::BindGroupLayout,
	level: Option<LoadedLevel>,
}

/// A level's GPU buffers.
struct LoadedLevel {
	vertices: wgpu::Buffer,
	vertex_count: u32,
	/// One `GpuSector` per sector, read by the vertex shader.
	sectors: wgpu::Buffer,
	bind_group: wgpu::BindGroup,
}

impl LevelPass {
	/// Builds the pipeline, which draws into textures of `format`. Bind group
	/// 0 must have `globals_layout`.
	pub fn new(
		device: &wgpu::Device,
		format: wgpu::TextureFormat,
		globals_layout: &wgpu::BindGroupLayout,
	) -> Self {
		let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/level.wgsl"));

		let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("level"),
			entries: &[wgpu::BindGroupLayoutEntry {
				binding: 0,
				visibility: wgpu::ShaderStages::VERTEX,
				ty: wgpu::BindingType::Buffer {
					ty: wgpu::BufferBindingType::Storage { read_only: true },
					has_dynamic_offset: false,
					min_binding_size: None,
				},
				count: None,
			}],
		});

		let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
			label: Some("level"),
			bind_group_layouts: &[Some(globals_layout), Some(&layout)],
			immediate_size: 0,
		});

		let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some("level"),
			layout: Some(&pipeline_layout),
			vertex: wgpu::VertexState {
				module: &shader,
				entry_point: Some("vs_main"),
				compilation_options: Default::default(),
				buffers: &[Some(wgpu::VertexBufferLayout {
					array_stride: size_of::<level_mesh::Vertex>() as wgpu::BufferAddress,
					step_mode: wgpu::VertexStepMode::Vertex,
					attributes: &wgpu::vertex_attr_array![
						0 => Float32x2,
						1 => Uint32,
						2 => Uint32,
						3 => Uint32,
						4 => Float32,
						5 => Uint32,
					],
				})],
			},
			primitive: wgpu::PrimitiveState {
				topology: wgpu::PrimitiveTopology::TriangleList,
				front_face: wgpu::FrontFace::Ccw,
				cull_mode: Some(wgpu::Face::Back),
				..Default::default()
			},
			depth_stencil: Some(wgpu::DepthStencilState {
				format: DEPTH_FORMAT,
				depth_write_enabled: Some(true),
				// Reversed Z: nearer is greater
				depth_compare: Some(wgpu::CompareFunction::Greater),
				stencil: Default::default(),
				bias: Default::default(),
			}),
			multisample: Default::default(),
			fragment: Some(wgpu::FragmentState {
				module: &shader,
				entry_point: Some("fs_main"),
				compilation_options: Default::default(),
				targets: &[Some(format.into())],
			}),
			multiview_mask: None,
			cache: None,
		});

		LevelPass { pipeline, layout, level: None }
	}

	/// Uploads a level's static geometry and its starting state, replacing any
	/// level loaded before.
	pub fn load(&mut self, device: &wgpu::Device, level: &Level, start: &LevelState) {
		let mesh = level_mesh::build(level);
		let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
			label: Some("level vertices"),
			contents: bytemuck::cast_slice(&mesh),
			usage: wgpu::BufferUsages::VERTEX,
		});

		let sectors: Vec<GpuSector> = start.sectors.iter().map(GpuSector::from).collect();
		let sectors = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
			label: Some("sectors"),
			contents: bytemuck::cast_slice(&sectors),
			usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
		});

		let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("level"),
			layout: &self.layout,
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: sectors.as_entire_binding() }],
		});

		let vertex_count = mesh.len() as u32;
		self.level = Some(LoadedLevel { vertices, vertex_count, sectors, bind_group });
	}

	/// Updates one sector's heights and light. Does nothing if no level is
	/// loaded.
	pub fn set_sector(&self, queue: &wgpu::Queue, sector: SectorId, state: &SectorState) {
		if let Some(level) = &self.level {
			let offset = (sector.index() * size_of::<GpuSector>()) as wgpu::BufferAddress;
			queue.write_buffer(&level.sectors, offset, bytemuck::bytes_of(&GpuSector::from(state)));
		}
	}

	/// Draws the level, if one is loaded. Bind group 0 must already be set.
	pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
		if let Some(level) = &self.level {
			pass.set_pipeline(&self.pipeline);
			pass.set_bind_group(1, &level.bind_group, &[]);
			pass.set_vertex_buffer(0, level.vertices.slice(..));
			pass.draw(0..level.vertex_count, 0..1);
		}
	}
}

#[cfg(test)]
mod tests {
	#[test]
	fn shader_is_valid() {
		use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

		let source = include_str!("shaders/level.wgsl");
		let module = wgpu::naga::front::wgsl::parse_str(source)
			.unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
		Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module).unwrap();
	}
}
